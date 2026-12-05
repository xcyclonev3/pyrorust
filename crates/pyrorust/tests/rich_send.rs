//! Sending and editing rich messages (pyrofork send_rich_message,
//! edit_message_rich_message, edit_inline_rich_message and
//! get_full_rich_message), compared byte for byte with every request
//! pyrofork makes, uploads included, and with what it gives
//! (tests/vectors/gen_rich_send_vectors.py). The fake server gives
//! pyrofork's answers, in order.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::VecDeque;
use std::path::Path;
use std::sync::{Arc, Mutex};

use pyrorust::methods::media::InputFile;
use pyrorust::types::{
    pack_inline_message_id, ButtonStyle, ChatType, InlineButton, InlineButtonAction,
    InlineKeyboardButton, InlineKeyboardMarkup, InputMedia, InputMediaAnimation, InputMediaAudio,
    InputMediaDocument, InputMediaPhoto, InputMediaVideo, InputPageBlock, InputPageBlockListItem,
    InputRichMessage, InputRichMessageMedia, Location, LoginUrl, Message, PageBlock,
    PageBlockCaption, PageBlockHorizontalAlignment as HA, PageBlockTableCell,
    PageBlockVerticalAlignment as VA, ReplyMarkup, RichMedia, RichMessage, RichMessageSource,
    RichText,
};
use pyrorust::{ClientError, PeerRef, SendRichMessageDraftOptions, SendRichMessageOptions};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, types, Deserializable, Identifiable, Serializable};
use serde_json::{json, Value};

use common::{raw_user, responder, started, WorkDir};

const ME: i64 = 5_000_000_001;
const WHEN: i32 = 1_700_000_000;
const WRAP: u32 =
    functions::InvokeWithBusinessConnection::<functions::help::GetConfig>::CONSTRUCTOR_ID;

/// The requests of these methods, answered from the vectors.
const REQUESTS: [u32; 10] = [
    functions::messages::SendMessage::CONSTRUCTOR_ID,
    functions::messages::SetTyping::CONSTRUCTOR_ID,
    functions::messages::TranslateRichMessage::CONSTRUCTOR_ID,
    functions::messages::ComposeRichMessageWithAI::CONSTRUCTOR_ID,
    functions::messages::EditMessage::CONSTRUCTOR_ID,
    functions::messages::EditInlineBotMessage::CONSTRUCTOR_ID,
    functions::messages::GetRichMessage::CONSTRUCTOR_ID,
    functions::messages::GetMessages::CONSTRUCTOR_ID,
    functions::messages::UploadMedia::CONSTRUCTOR_ID,
    WRAP,
];

/// The fixed files pyrofork's generator answers save_file with.
fn fixed_file(id: i64) -> enums::InputFile {
    types::InputFile {
        id,
        parts: 1,
        name: "f".into(),
        md5_checksum: String::new(),
    }
    .into()
}

/// The connection id prefix and the query of an invokeWithBusinessConnection.
fn unwrap(body: &[u8]) -> (&[u8], &[u8]) {
    if u32::from_le_bytes(body[..4].try_into().unwrap()) != WRAP {
        return (&[], body);
    }
    let (len, head) = match body[4] {
        254 => (
            u32::from_le_bytes([body[5], body[6], body[7], 0]) as usize,
            4,
        ),
        n => (n as usize, 1),
    };
    let end = 4 + (head + len).div_ceil(4) * 4;
    (&body[..end], &body[end..])
}

/// pyrofork replies with an empty `quote_text`; pyrorust leaves it out (D50).
fn without_empty_quote(reply_to: &mut Option<enums::InputReplyTo>) {
    if let Some(enums::InputReplyTo::InputReplyToMessage(r)) = reply_to {
        if r.quote_text.as_deref() == Some("") {
            r.quote_text = None;
        }
    }
}

/// A request as the generator records it: random ids 0, no empty quote and
/// (for pyrorust's requests, `ours`) uploads replaced by the fixed files.
fn normalise(body: &[u8], ours: bool) -> Vec<u8> {
    let (prefix, query) = unwrap(body);
    let id = u32::from_le_bytes(query[..4].try_into().unwrap());
    let query = if id == functions::messages::SendMessage::CONSTRUCTOR_ID {
        let mut q = functions::messages::SendMessage::from_bytes(query).unwrap();
        q.random_id = 0;
        without_empty_quote(&mut q.reply_to);
        q.to_bytes()
    } else if ours && id == functions::messages::UploadMedia::CONSTRUCTOR_ID {
        let mut q = functions::messages::UploadMedia::from_bytes(query).unwrap();
        match &mut q.media {
            enums::InputMedia::InputMediaUploadedPhoto(m) => m.file = fixed_file(1),
            enums::InputMedia::InputMediaUploadedDocument(m) => {
                m.file = fixed_file(1);
                if m.thumb.is_some() {
                    m.thumb = Some(fixed_file(2));
                }
            }
            _ => {}
        }
        q.to_bytes()
    } else {
        query.to_vec()
    };
    [prefix, &query].concat()
}

/// The "biz" connection, on the client's data center.
fn business_connection() -> enums::Updates {
    let connection = types::BotBusinessConnection {
        disabled: false,
        connection_id: "biz".into(),
        user_id: 7,
        dc_id: 2,
        date: WHEN,
        rights: None,
    };
    types::Updates {
        updates: vec![types::UpdateBotBusinessConnect {
            connection: connection.into(),
            qts: 1,
        }
        .into()],
        users: vec![],
        chats: vec![],
        date: WHEN,
        seq: 0,
    }
    .into()
}

fn described(r: Result<Message, ClientError>) -> Value {
    match r {
        Ok(m) => {
            let chat = m.chat.as_deref();
            json!({"message": [
                m.id,
                chat.map(|c| c.id),
                chat.map(|c| match c.kind {
                    ChatType::Private => "PRIVATE",
                    ChatType::Group => "GROUP",
                    other => panic!("{other:?}"),
                }),
                m.date,
                m.outgoing,
                m.rich_message.is_some(),
                m.reply_markup.is_some(),
            ]})
        }
        Err(e) => error(e),
    }
}

/// A rich message as the generator describes it.
fn rich(r: Result<Option<RichMessage>, ClientError>) -> Value {
    match r {
        Err(e) => error(e),
        Ok(None) => json!({"value": null}),
        Ok(Some(rich)) => json!({
            "rich": rich.blocks.iter().map(|b| match b {
                PageBlock::Paragraph { .. } => "PageBlockParagraph",
                PageBlock::Divider => "PageBlockDivider",
                other => panic!("{other:?}"),
            }).collect::<Vec<_>>(),
            "is_full": rich.is_full,
        }),
    }
}

fn error(e: ClientError) -> Value {
    match e {
        ClientError::InvalidArgument(_) => json!({"error": "ValueError"}),
        // pyrofork's class of the error: TO_LANG_INVALID is ToLangInvalid.
        other => match other.rpc() {
            Some(rpc) => json!({"error": rpc
                .id
                .split('_')
                .map(|w| w[..1].to_owned() + &w[1..].to_lowercase())
                .collect::<String>()}),
            None => panic!("unexpected error {other:?}"),
        },
    }
}

fn plain(text: &str) -> RichText {
    text.into()
}

fn bold(text: impl Into<RichText>) -> RichText {
    RichText::Bold(Box::new(text.into()))
}

fn boxed(text: &str) -> Box<RichText> {
    Box::new(plain(text))
}

fn file(dir: &Path, name: &str) -> InputFile {
    InputFile::Path(dir.join(name))
}

fn button(text: impl Into<RichText>, action: InlineButtonAction) -> InlineButton {
    InlineButton {
        text: text.into(),
        style: None,
        action: Some(action),
    }
}

fn styled(mut b: InlineButton, style: ButtonStyle) -> InlineButton {
    b.style = Some(style);
    b
}

fn cell(text: Option<&str>) -> PageBlockTableCell {
    PageBlockTableCell {
        text: text.map(plain),
        ..PageBlockTableCell::new("")
    }
}

fn paragraph(text: impl Into<RichText>) -> InputPageBlock {
    InputPageBlock::Paragraph { text: text.into() }
}

fn photo(media: impl Into<RichMedia>) -> InputPageBlock {
    InputPageBlock::Photo {
        photo: media.into(),
        caption: None,
        has_spoiler: false,
    }
}

fn item(blocks: Vec<InputPageBlock>, kind: &str) -> InputPageBlockListItem {
    InputPageBlockListItem {
        blocks,
        kind: kind.into(),
        ..InputPageBlockListItem::default()
    }
}

fn blocks(list: Vec<InputPageBlock>) -> InputRichMessage {
    InputRichMessage::blocks(list)
}

fn keyboard() -> InlineKeyboardMarkup {
    InlineKeyboardMarkup {
        inline_keyboard: vec![vec![InlineKeyboardButton::callback("k", "kd")]],
        force_reply: false,
    }
}

/// The heading of the "blocks" case: every rich text.
fn heading() -> RichText {
    RichText::Texts(vec![
        plain("Hi "),
        bold(RichText::Italic(boxed("you"))),
        RichText::Underline(boxed("u")),
        RichText::Strikethrough(boxed("s")),
        RichText::Spoiler(boxed("sp")),
        RichText::Subscript(boxed("2")),
        RichText::Superscript(boxed("3")),
        RichText::Marked(boxed("m")),
        RichText::Fixed(boxed("f")),
        plain(""),
        RichText::DateTime {
            text: boxed("when"),
            date: WHEN,
            relative: true,
            short_time: false,
            long_time: false,
            short_date: false,
            long_date: false,
            day_of_week: true,
        },
        RichText::Mention {
            text: boxed("@durov"),
            username: Some("durov".into()),
        },
        RichText::Hashtag {
            text: boxed("#h"),
            hashtag: None,
        },
        RichText::Cashtag {
            text: boxed("$C"),
            cashtag: None,
        },
        RichText::BankCardNumber {
            text: boxed("4242"),
            bank_card_number: None,
        },
        RichText::TonAddress {
            text: boxed("EQ"),
            address: None,
        },
        RichText::BotCommand {
            text: boxed("/start"),
            bot_command: None,
        },
        RichText::MentionName {
            text: boxed("Bob"),
            user_id: 8,
        },
        RichText::MentionName {
            text: Box::new(bold("Bob again")),
            user_id: 8,
        },
        RichText::Url {
            text: boxed("site"),
            url: "https://telegram.org".into(),
            is_cached: true,
        },
        RichText::EmailAddress {
            text: boxed("mail"),
            email_address: "a@b.c".into(),
        },
        RichText::PhoneNumber {
            text: boxed("call"),
            phone_number: "+1".into(),
        },
        RichText::CustomEmoji {
            custom_emoji_id: 5,
            alternative_text: "*".into(),
        },
        RichText::MathematicalExpression {
            expression: "x^2".into(),
        },
        RichText::Button(Box::new(styled(
            button("Profile", InlineButtonAction::UserProfile(9)),
            ButtonStyle::Success,
        ))),
        RichText::Reference {
            name: "note".into(),
            text: boxed("the note"),
        },
        RichText::ReferenceLink {
            text: boxed("see"),
            reference_name: "a b/é".into(),
            url: None,
        },
        RichText::Anchor {
            name: "here".into(),
        },
        RichText::AnchorLink {
            text: boxed("go"),
            anchor_name: "here".into(),
            url: None,
        },
        RichText::Texts(vec![]),
    ])
}

fn buttons() -> Vec<InlineButton> {
    use InlineButtonAction as A;
    vec![
        styled(
            button(
                "cb",
                A::Callback {
                    data: b"data".to_vec(),
                    requires_password: true,
                },
            ),
            ButtonStyle::Primary,
        ),
        styled(
            button(
                RichText::Texts(vec![
                    RichText::CustomEmoji {
                        custom_emoji_id: 6,
                        alternative_text: "!".into(),
                    },
                    plain("url"),
                ]),
                A::Url("https://u.org".into()),
            ),
            ButtonStyle::Link,
        ),
        styled(
            button("app", A::WebApp("https://app.org".into())),
            ButtonStyle::Default,
        ),
        styled(
            button(
                "login",
                A::LoginUrl(LoginUrl {
                    url: "https://l.org".into(),
                    forward_text: Some("fw".into()),
                    bot_username: Some("mybot".into()),
                    request_write_access: true,
                    ..LoginUrl::default()
                }),
            ),
            ButtonStyle::Danger,
        ),
        button(
            "login self",
            A::LoginUrl(LoginUrl {
                url: "https://l2.org".into(),
                ..LoginUrl::default()
            }),
        ),
        button("inline", A::SwitchInlineQuery("q".into())),
        button("here", A::SwitchInlineQueryCurrentChat("q2".into())),
        button("copy", A::CopyText("c".into())),
        button("off", A::Disabled),
        button(
            "bytes",
            A::Callback {
                data: vec![0xff],
                requires_password: false,
            },
        ),
        button("user", A::UserProfile(7)),
    ]
}

/// The blocks of the "blocks" case: every input block.
fn all_blocks(dir: &Path, files: &Value) -> Vec<InputPageBlock> {
    let photo_id = InputFile::FileId(files["photo"].as_str().unwrap().into());
    let document_id = InputFile::FileId(files["document"].as_str().unwrap().into());
    let f = |name: &str| file(dir, name);
    vec![
        InputPageBlock::SectionHeading {
            text: heading(),
            size: 2,
        },
        paragraph("para"),
        InputPageBlock::Preformatted {
            text: plain("code"),
            language: "py".into(),
        },
        InputPageBlock::Preformatted {
            text: plain("plain"),
            language: String::new(),
        },
        InputPageBlock::Footer {
            footer: plain("foot"),
        },
        InputPageBlock::Thinking {
            text: plain("think"),
        },
        InputPageBlock::Divider,
        InputPageBlock::MathematicalExpression {
            expression: "e=mc^2".into(),
        },
        InputPageBlock::Anchor { name: "sec".into() },
        InputPageBlock::List {
            items: vec![
                InputPageBlockListItem {
                    has_checkbox: true,
                    is_checked: true,
                    ..item(vec![paragraph("a")], "")
                },
                InputPageBlockListItem {
                    is_checked: true,
                    ..item(vec![], "")
                },
            ],
        },
        InputPageBlock::List {
            items: vec![
                InputPageBlockListItem {
                    value: 4,
                    ..item(vec![paragraph("i")], "i")
                },
                InputPageBlockListItem {
                    value: 28,
                    has_checkbox: true,
                    ..item(vec![paragraph("A")], "A")
                },
                item(vec![paragraph("1")], "1"),
            ],
        },
        InputPageBlock::BlockQuote {
            blocks: vec![paragraph("q")],
            credit: Some(plain("me")),
        },
        InputPageBlock::BlockQuote {
            blocks: vec![paragraph("q2")],
            credit: None,
        },
        InputPageBlock::ExpandableBlockQuote {
            text: Some(plain("long")),
            credit: Some(bold("c")),
            blocks: None,
        },
        InputPageBlock::ExpandableBlockQuote {
            text: None,
            credit: None,
            blocks: Some(vec![InputPageBlock::Divider]),
        },
        InputPageBlock::PullQuote {
            text: plain("pull"),
            credit: None,
        },
        InputPageBlock::Photo {
            photo: f("photo.jpg").into(),
            caption: Some("A photo".into()),
            has_spoiler: true,
        },
        InputPageBlock::Photo {
            photo: InputFile::Url("https://example.org/x.jpg".into()).into(),
            caption: Some(PageBlockCaption {
                text: plain("cap"),
                credit: Some(plain("credit")),
            }),
            has_spoiler: false,
        },
        InputPageBlock::Photo {
            photo: photo_id.clone().into(),
            caption: Some(bold("bold caption").into()),
            has_spoiler: false,
        },
        InputPageBlock::Video {
            video: InputMediaVideo {
                thumb: Some(f("thumb.jpg")),
                width: 640,
                height: 360,
                duration: 12.0,
                file_name: Some("renamed.mkv".into()),
                ..InputMediaVideo::new(f("clip.mp4"))
            }
            .into(),
            caption: None,
            has_spoiler: false,
        },
        InputPageBlock::Video {
            video: f("clip.mp4").into(),
            caption: None,
            has_spoiler: true,
        },
        InputPageBlock::Video {
            video: InputFile::Url("https://example.org/v.mp4".into()).into(),
            caption: None,
            has_spoiler: false,
        },
        InputPageBlock::Animation {
            animation: f("anim.gif").into(),
            caption: None,
            has_spoiler: true,
        },
        InputPageBlock::Animation {
            animation: InputMediaAnimation {
                width: 10,
                height: 20,
                duration: 3.0,
                ..InputMediaAnimation::new(f("anim.gif"))
            }
            .into(),
            caption: None,
            has_spoiler: false,
        },
        InputPageBlock::Audio {
            audio: InputMediaAudio {
                duration: 60,
                performer: "Band".into(),
                title: "Song".into(),
                ..InputMediaAudio::new(f("song.mp3"))
            }
            .into(),
            caption: None,
        },
        InputPageBlock::Audio {
            audio: f("song.mp3").into(),
            caption: Some("song".into()),
        },
        InputPageBlock::Document {
            document: InputMediaDocument {
                file_name: Some("dir/renamed.txt".into()),
                ..InputMediaDocument::new(f("report.pdf"))
            }
            .into(),
            caption: None,
        },
        InputPageBlock::Document {
            document: f("noext").into(),
            caption: None,
        },
        InputPageBlock::Document {
            document: document_id.into(),
            caption: None,
        },
        InputPageBlock::VoiceNote {
            voice_note: f("voice.ogg"),
            caption: None,
            duration: 7,
        },
        InputPageBlock::VoiceNote {
            voice_note: f("voice.ogg"),
            caption: None,
            duration: 0,
        },
        InputPageBlock::Collage {
            blocks: vec![photo(photo_id)],
            caption: Some("collage".into()),
        },
        InputPageBlock::Slideshow {
            blocks: vec![InputPageBlock::Divider],
            caption: None,
        },
        InputPageBlock::Table {
            cells: vec![
                vec![
                    PageBlockTableCell {
                        is_header: true,
                        colspan: 2,
                        align: HA::Center,
                        valign: VA::Bottom,
                        ..PageBlockTableCell::new("h")
                    },
                    PageBlockTableCell::new(""),
                    cell(None),
                ],
                vec![
                    PageBlockTableCell {
                        rowspan: 3,
                        align: HA::Right,
                        valign: VA::Top,
                        ..PageBlockTableCell::new("r")
                    },
                    PageBlockTableCell {
                        colspan: 0,
                        ..PageBlockTableCell::new("z")
                    },
                ],
            ],
            caption: Some(plain("Table")),
            is_bordered: true,
            is_striped: true,
            is_compact: true,
        },
        InputPageBlock::Table {
            cells: vec![vec![PageBlockTableCell::new("x")]],
            caption: None,
            is_bordered: false,
            is_striped: false,
            is_compact: false,
        },
        InputPageBlock::Details {
            header: plain("More"),
            blocks: vec![paragraph("in")],
            is_open: true,
        },
        InputPageBlock::Details {
            header: plain("Less"),
            blocks: vec![],
            is_open: false,
        },
        InputPageBlock::Map {
            location: location(1.5, 2.5),
            zoom: 10,
            width: 300,
            height: 200,
            caption: Some("map".into()),
        },
        InputPageBlock::ButtonRow {
            buttons: buttons(),
            align: Some(HA::Right),
        },
        InputPageBlock::ButtonRow {
            buttons: vec![button(
                "one",
                InlineButtonAction::Url("https://one.org".into()),
            )],
            align: None,
        },
    ]
}

fn location(longitude: f64, latitude: f64) -> Location {
    Location {
        longitude,
        latitude,
        horizontal_accuracy: None,
        live_period: None,
        heading: None,
        proximity_alert_radius: None,
    }
}

fn options() -> SendRichMessageOptions {
    SendRichMessageOptions::default()
}

fn divider() -> InputRichMessage {
    blocks(vec![InputPageBlock::Divider])
}

#[tokio::test]
async fn requests_match_pyrofork() {
    let queue: Arc<Mutex<VecDeque<String>>> = Arc::default();
    let answers = queue.clone();
    let serve = responder(move |r: &ReceivedRequest| {
        let id = r.constructor_id();
        if id == functions::upload::SaveFilePart::CONSTRUCTOR_ID {
            return Some(vec![Reply::Result(true.to_bytes())]);
        }
        if id == functions::account::GetBotBusinessConnection::CONSTRUCTOR_ID {
            return Some(vec![Reply::Result(business_connection().to_bytes())]);
        }
        if !REQUESTS.contains(&id) {
            return None;
        }
        Some(vec![match answers.lock().unwrap().pop_front() {
            Some(answer) => match answer.strip_prefix("error:") {
                Some(error) => {
                    let (code, message) = error.split_once(':').unwrap();
                    Reply::Error(code.parse().unwrap(), message.to_string())
                }
                None => Reply::Result(hex::decode(answer).unwrap()),
            },
            // A request pyrofork doesn't make fails instead of waiting.
            None => Reply::Error(400, format!("UNEXPECTED_{id:08x}")),
        }])
    });
    let server = FakeServer::start(TransportKind::Abridged, serve)
        .await
        .unwrap();
    let dir = WorkDir::new("rich-send-golden");
    for name in [
        "photo.jpg",
        "clip.mp4",
        "anim.gif",
        "song.mp3",
        "voice.ogg",
        "report.pdf",
        "thumb.jpg",
        "noext",
    ] {
        std::fs::write(dir.0.join(name), b"x").unwrap();
    }
    let client = started(&server, &dir).await;
    client
        .fetch_peers(
            &[
                raw_user(7, "A", None, false),
                raw_user(8, "Bob", None, false),
                raw_user(9, "Carol", None, false),
                raw_user(20, "Bot", Some("mybot"), true),
            ],
            &[],
        )
        .unwrap();
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_rich_send.json")).unwrap();
    let files = &vectors["files"];
    let photo_id = InputFile::FileId(files["photo"].as_str().unwrap().into());
    let document_id = InputFile::FileId(files["document"].as_str().unwrap().into());
    let d = dir.0.to_path_buf();
    let f = |name: &str| file(&d, name);
    let inline_id = pack_inline_message_id(
        &types::InputBotInlineMessageID64 {
            dc_id: 2,
            owner_id: ME,
            id: 77,
            access_hash: -5,
        }
        .into(),
    );
    let invalid = |list: Vec<InputPageBlock>| blocks(list);
    let cases = vectors["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 49);
    for case in cases {
        let name = case["case"].as_str().unwrap();
        *queue.lock().unwrap() = case["answers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a.as_str().unwrap().to_string())
            .collect();
        let before = server.requests().len();
        let mut want = case.clone();
        for key in ["case", "requests", "answers"] {
            want.as_object_mut().unwrap().remove(key);
        }
        let send = |rich: InputRichMessage, o: SendRichMessageOptions| {
            let client = client.clone();
            async move { described(client.send_rich_message(7, &rich, o).await) }
        };
        let got = match name {
            "blocks" => {
                send(
                    blocks(all_blocks(&d, files)),
                    SendRichMessageOptions {
                        disable_notification: true,
                        reply_to_message_id: Some(5),
                        schedule_date: Some(WHEN),
                        protect_content: true,
                        allow_paid_broadcast: true,
                        message_effect_id: Some(99),
                        clear_draft: true,
                        reply_markup: Some(ReplyMarkup::InlineKeyboard(keyboard())),
                        ..options()
                    },
                )
                .await
            }
            "rtl autolink" => {
                send(
                    InputRichMessage {
                        is_rtl: true,
                        detect_automatic_blocks: true,
                        ..divider()
                    },
                    options(),
                )
                .await
            }
            "markdown" => {
                let media = |id: &str, media: InputMedia| InputRichMessageMedia {
                    id: id.into(),
                    media,
                };
                send(
                    InputRichMessage {
                        source: RichMessageSource::Markdown {
                            text: "**md** ![](p1)".into(),
                            media: vec![
                                media(
                                    "p1",
                                    InputMedia::Photo(InputMediaPhoto::new(f("photo.jpg"))),
                                ),
                                media(
                                    "d_2-x",
                                    InputMedia::Document(InputMediaDocument::new(
                                        document_id.clone(),
                                    )),
                                ),
                                media("v", InputMedia::Video(InputMediaVideo::new(f("clip.mp4")))),
                            ],
                        },
                        is_rtl: true,
                        detect_automatic_blocks: false,
                    },
                    options(),
                )
                .await
            }
            "html" => {
                send(
                    InputRichMessage {
                        source: RichMessageSource::Html {
                            text: "<b>html</b>".into(),
                            media: vec![],
                        },
                        is_rtl: false,
                        detect_automatic_blocks: true,
                    },
                    options(),
                )
                .await
            }
            "business" => {
                send(
                    blocks(vec![photo(f("photo.jpg"))]),
                    SendRichMessageOptions {
                        business_connection_id: Some("biz".into()),
                        ..options()
                    },
                )
                .await
            }
            "thread" => {
                send(
                    divider(),
                    SendRichMessageOptions {
                        message_thread_id: Some(3),
                        ..options()
                    },
                )
                .await
            }
            "short" | "short unreadable" | "short empty" => send(divider(), options()).await,
            "short business" => {
                send(
                    divider(),
                    SendRichMessageOptions {
                        business_connection_id: Some("biz".into()),
                        ..options()
                    },
                )
                .await
            }
            "short scheduled" => {
                send(
                    divider(),
                    SendRichMessageOptions {
                        schedule_date: Some(WHEN),
                        reply_markup: Some(ReplyMarkup::InlineKeyboard(keyboard())),
                        ..options()
                    },
                )
                .await
            }
            "short self" => described(
                client
                    .send_rich_message(
                        PeerRef::Me,
                        &divider(),
                        SendRichMessageOptions {
                            schedule_date: Some(WHEN),
                            ..options()
                        },
                    )
                    .await,
            ),
            "edit" => described(
                client
                    .edit_message_rich_message(
                        7,
                        12,
                        &blocks(vec![
                            paragraph(RichText::MentionName {
                                text: boxed("x"),
                                user_id: 8,
                            }),
                            photo(f("photo.jpg")),
                        ]),
                        Some(keyboard()),
                        None,
                    )
                    .await,
            ),
            "edit business" => described(
                client
                    .edit_message_rich_message(7, 12, &divider(), None, Some("biz".into()))
                    .await,
            ),
            "edit inline" => json!({"value": client
                .edit_inline_rich_message(
                    &inline_id,
                    &blocks(vec![photo(f("photo.jpg"))]),
                    Some(keyboard()),
                )
                .await
                .unwrap()}),
            "full" | "full none" => rich(client.get_full_rich_message(7, 12).await),
            "draft" => json!({"value": client
                .send_rich_message_draft(
                    7,
                    99,
                    &blocks(vec![
                        InputPageBlock::Thinking {
                            text: plain("Thinking..."),
                        },
                        photo(f("photo.jpg")),
                    ]),
                    SendRichMessageDraftOptions {
                        message_thread_id: Some(3),
                        can_stop: true,
                        keep_on_stop: true,
                    },
                )
                .await
                .unwrap()}),
            "draft plain" => json!({"value": client
                .send_rich_message_draft(7, 1, &divider(), SendRichMessageDraftOptions::default())
                .await
                .unwrap()}),
            "translate" => rich(
                client
                    .translate_rich_message(
                        &blocks(vec![paragraph("Ciao"), photo(f("photo.jpg"))]),
                        "en",
                        Some("formal"),
                    )
                    .await,
            ),
            "translate neutral" => rich(
                client
                    .translate_rich_message(
                        &InputRichMessage {
                            is_rtl: true,
                            ..divider()
                        },
                        "en",
                        Some("neutral"),
                    )
                    .await,
            ),
            "translate empty" => rich(
                client
                    .translate_rich_message(&divider(), "en", Some(""))
                    .await,
            ),
            "translate refused" => {
                rich(client.translate_rich_message(&divider(), "en", None).await)
            }
            "translate bad tone" => rich(
                client
                    .translate_rich_message(&divider(), "en", Some("angry"))
                    .await,
            ),
            "translate message" => rich(
                client
                    .translate_message_rich_message(7, 12, "de", Some("casual"))
                    .await,
            ),
            "create ai" => rich(
                client
                    .create_rich_message_with_ai("write", Some("en"), true)
                    .await
                    .map(Some),
            ),
            "create ai plain" => rich(
                client
                    .create_rich_message_with_ai("p", Some(""), false)
                    .await
                    .map(Some),
            ),
            "fix ai" => rich(
                client
                    .fix_rich_message_with_ai(&blocks(vec![
                        paragraph("teh"),
                        photo(f("photo.jpg")),
                    ]))
                    .await
                    .map(Some),
            ),
            "heading size" => {
                send(
                    invalid(vec![
                        photo(f("photo.jpg")),
                        InputPageBlock::SectionHeading {
                            text: plain("h"),
                            size: 7,
                        },
                    ]),
                    options(),
                )
                .await
            }
            "icon" => {
                send(
                    invalid(vec![paragraph(RichText::Icon {
                        document: None,
                        width: 1,
                        height: 1,
                    })]),
                    options(),
                )
                .await
            }
            "diff" => {
                send(
                    invalid(vec![paragraph(RichText::Diff {
                        text: boxed("a"),
                        old_text: boxed("b"),
                    })]),
                    options(),
                )
                .await
            }
            "empty list" => {
                send(
                    invalid(vec![InputPageBlock::List { items: vec![] }]),
                    options(),
                )
                .await
            }
            "mixed list" => {
                send(
                    invalid(vec![InputPageBlock::List {
                        items: vec![item(vec![], "1"), item(vec![], "")],
                    }]),
                    options(),
                )
                .await
            }
            "bad list type" => {
                send(
                    invalid(vec![InputPageBlock::List {
                        items: vec![item(vec![], "ii")],
                    }]),
                    options(),
                )
                .await
            }
            "empty row" => {
                send(
                    invalid(vec![InputPageBlock::ButtonRow {
                        buttons: vec![],
                        align: None,
                    }]),
                    options(),
                )
                .await
            }
            "no action" => {
                send(
                    invalid(vec![InputPageBlock::ButtonRow {
                        buttons: vec![InlineButton {
                            text: plain("x"),
                            style: None,
                            action: None,
                        }],
                        align: None,
                    }]),
                    options(),
                )
                .await
            }
            "bad map" => {
                send(
                    invalid(vec![InputPageBlock::Map {
                        location: location(0.0, 0.0),
                        zoom: 1,
                        width: 100,
                        height: 1,
                        caption: None,
                    }]),
                    options(),
                )
                .await
            }
            "negative colspan" => {
                send(
                    invalid(vec![InputPageBlock::Table {
                        cells: vec![vec![PageBlockTableCell {
                            colspan: -1,
                            ..PageBlockTableCell::new("x")
                        }]],
                        caption: None,
                        is_bordered: false,
                        is_striped: false,
                        is_compact: false,
                    }]),
                    options(),
                )
                .await
            }
            "bad media id" => {
                send(
                    InputRichMessage {
                        source: RichMessageSource::Markdown {
                            text: "x".into(),
                            media: vec![InputRichMessageMedia {
                                id: "bad id".into(),
                                media: InputMedia::Photo(InputMediaPhoto::new(f("photo.jpg"))),
                            }],
                        },
                        is_rtl: false,
                        detect_automatic_blocks: false,
                    },
                    options(),
                )
                .await
            }
            "photo id as video" => {
                send(
                    invalid(vec![InputPageBlock::Video {
                        video: photo_id.clone().into(),
                        caption: None,
                        has_spoiler: false,
                    }]),
                    options(),
                )
                .await
            }
            "document id as photo" => {
                send(invalid(vec![photo(document_id.clone())]), options()).await
            }
            "empty given name" => {
                send(
                    invalid(vec![InputPageBlock::Document {
                        document: InputMediaDocument {
                            file_name: Some(String::new()),
                            ..InputMediaDocument::new(f("report.pdf"))
                        }
                        .into(),
                        caption: None,
                    }]),
                    options(),
                )
                .await
            }
            "default names" => {
                let bytes = || InputFile::Bytes {
                    data: b"x".to_vec(),
                    name: String::new(),
                };
                send(
                    invalid(vec![
                        InputPageBlock::Document {
                            document: bytes().into(),
                            caption: None,
                        },
                        InputPageBlock::Audio {
                            audio: bytes().into(),
                            caption: None,
                        },
                        InputPageBlock::Video {
                            video: bytes().into(),
                            caption: None,
                            has_spoiler: false,
                        },
                        InputPageBlock::Animation {
                            animation: bytes().into(),
                            caption: None,
                            has_spoiler: false,
                        },
                        InputPageBlock::VoiceNote {
                            voice_note: bytes(),
                            caption: None,
                            duration: 0,
                        },
                    ]),
                    options(),
                )
                .await
            }
            "list type pair" => {
                send(
                    invalid(vec![InputPageBlock::List {
                        items: vec![item(vec![], "aA")],
                    }]),
                    options(),
                )
                .await
            }
            "map zoom" => {
                send(
                    invalid(vec![InputPageBlock::Map {
                        location: location(0.0, 0.0),
                        zoom: 25,
                        width: 100,
                        height: 100,
                        caption: None,
                    }]),
                    options(),
                )
                .await
            }
            "media id char" | "empty media id" | "long media id" => {
                let id = match name {
                    "media id char" => "a.b".to_owned(),
                    "empty media id" => String::new(),
                    _ => "a".repeat(65),
                };
                send(
                    InputRichMessage {
                        source: RichMessageSource::Markdown {
                            text: "x".into(),
                            media: vec![InputRichMessageMedia {
                                id,
                                media: InputMedia::Photo(InputMediaPhoto::new(f("photo.jpg"))),
                            }],
                        },
                        is_rtl: false,
                        detect_automatic_blocks: false,
                    },
                    options(),
                )
                .await
            }
            "expandable both" => {
                send(
                    invalid(vec![InputPageBlock::ExpandableBlockQuote {
                        text: Some(plain("t")),
                        credit: None,
                        blocks: Some(vec![]),
                    }]),
                    options(),
                )
                .await
            }
            other => panic!("no case {other}"),
        };
        let requests: Vec<String> = server.requests()[before..]
            .iter()
            .filter(|r| REQUESTS.contains(&r.constructor_id()))
            .map(|r| hex::encode(normalise(&r.body, true)))
            .collect();
        let want_requests: Vec<String> = case["requests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| hex::encode(normalise(&hex::decode(r.as_str().unwrap()).unwrap(), false)))
            .collect();
        assert_eq!(requests.len(), want_requests.len(), "{name}: requests");
        for (i, (got, want)) in requests.iter().zip(&want_requests).enumerate() {
            assert_eq!(got, want, "{name}: request {i}");
        }
        assert_eq!(got, want, "{name}");
    }
    drop(client);
}
