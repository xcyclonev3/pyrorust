//! pyrofork `Message.click` (D174), compared with what pyrofork's finds,
//! gives, raises and sends (refused) for each argument
//! (tests/vectors/gen_message_click_vectors.py), on a client whose
//! platform is Android.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use pyrorust::types::{
    Chat, ChatType, ClientPlatform, InlineButtonAction, InlineKeyboardButton, InlineKeyboardMarkup,
    KeyboardButton, LoginUrl, Message, ReplyKeyboardMarkup, ReplyMarkup, User,
};
use pyrorust::{ButtonRef, ClickOptions, ClickResult, Client, ClientConfig, ClientError};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, Deserializable, Identifiable, Serializable};
use serde_json::{json, Value};

use common::{config, golden, raw_user, responder, session_file, WorkDir, BOT_ID};

const SUPERGROUP: i64 = -1_000_000_000_400;
const SEND_MESSAGE: u32 = functions::messages::SendMessage::CONSTRUCTOR_ID;
const REQUESTS: [u32; 5] = [
    SEND_MESSAGE,
    functions::messages::GetBotCallbackAnswer::CONSTRUCTOR_ID,
    functions::messages::RequestWebView::CONSTRUCTOR_ID,
    functions::account::GetPassword::CONSTRUCTOR_ID,
    functions::users::GetFullUser::CONSTRUCTOR_ID,
];

fn supergroup() -> enums::Chat {
    let enums::Chat::Channel(mut c) =
        enums::Chat::from_bytes(&golden("types.channel unset")).unwrap()
    else {
        panic!("not a channel")
    };
    c.id = 400;
    c.access_hash = Some(4);
    c.megagroup = true;
    c.title = "Super".into();
    enums::Chat::Channel(c)
}

/// The random id of messages.sendMessage of 0, without pyrofork's empty
/// quote (D50).
fn normalise(body: &[u8]) -> Vec<u8> {
    if body[..4] != SEND_MESSAGE.to_le_bytes() {
        return body.to_vec();
    }
    let mut q = functions::messages::SendMessage::from_bytes(body).unwrap();
    q.random_id = 0;
    if let Some(enums::InputReplyTo::InputReplyToMessage(r)) = &mut q.reply_to {
        if r.quote_text.as_deref() == Some("") {
            r.quote_text = None;
        }
    }
    q.to_bytes()
}

async fn android_client(server: &FakeServer, dir: &WorkDir) -> Client {
    session_file(dir, Some(BOT_ID));
    let client = Client::new(ClientConfig {
        client_platform: ClientPlatform::Android,
        ..config(server, dir)
    });
    client.start().await.unwrap();
    client
        .fetch_peers(
            &[
                raw_user(8, "Bob", None, false),
                raw_user(77, "Via", None, true),
                raw_user(78, "Sender", None, true),
            ],
            &[supergroup()],
        )
        .unwrap();
    client
}

fn refusing() -> impl Fn(&ReceivedRequest) -> Option<Vec<Reply>> + Send + Sync + 'static {
    |r: &ReceivedRequest| {
        REQUESTS
            .contains(&r.constructor_id())
            .then(|| vec![Reply::Error(400, "REFUSED".into())])
    }
}

fn message(markup: Option<ReplyMarkup>) -> Message {
    Message {
        id: 10,
        chat: Some(Box::new(Chat::new(SUPERGROUP, ChatType::Supergroup))),
        reply_markup: markup,
        ..Message::default()
    }
}

fn inline() -> ReplyMarkup {
    let b = InlineKeyboardButton::new;
    let callback = |data: &str, requires_password| InlineButtonAction::Callback {
        data: data.as_bytes().to_vec(),
        requires_password,
    };
    let login = LoginUrl {
        url: "https://l.example".into(),
        ..LoginUrl::default()
    };
    ReplyMarkup::InlineKeyboard(InlineKeyboardMarkup {
        inline_keyboard: vec![
            vec![
                b("A", callback("a", false)),
                b("U", InlineButtonAction::Url("https://u.example".into())),
            ],
            vec![
                b("W", InlineButtonAction::WebApp("https://w.example".into())),
                b("S", InlineButtonAction::SwitchInlineQuery("q".into())),
                b(
                    "C",
                    InlineButtonAction::SwitchInlineQueryCurrentChat("cq".into()),
                ),
            ],
            vec![
                b("E", InlineButtonAction::SwitchInlineQuery(String::new())),
                b("G", InlineButtonAction::Game),
                b("P", callback("", true)),
                b("Q", callback("pq", true)),
            ],
            vec![
                b("L", InlineButtonAction::LoginUrl(login)),
                b("X", InlineButtonAction::CopyText("cp".into())),
                b("N", callback("", false)),
            ],
            vec![
                b("D", InlineButtonAction::Url("https://d1.example".into())),
                b("D", InlineButtonAction::Url("https://d2.example".into())),
                b("V", InlineButtonAction::Url(String::new())),
            ],
        ],
        ..InlineKeyboardMarkup::default()
    })
}

fn reply_keyboard() -> ReplyMarkup {
    ReplyMarkup::ReplyKeyboard(ReplyKeyboardMarkup {
        keyboard: vec![
            vec![KeyboardButton::from("one"), KeyboardButton::from("two")],
            vec![KeyboardButton::from("three")],
        ],
        ..ReplyKeyboardMarkup::default()
    })
}

fn bot(id: i64) -> User {
    User {
        id,
        is_bot: true,
        ..User::default()
    }
}

/// The JSON of pyrofork's case: the result it gives, or its ValueError.
fn outcome(r: Result<ClickResult, ClientError>) -> Value {
    match r {
        Ok(
            ClickResult::Url(s)
            | ClickResult::SwitchInlineQuery(s)
            | ClickResult::SwitchInlineQueryCurrentChat(s),
        ) => json!({ "result": s }),
        Ok(other) => panic!("unexpected result {other:?}"),
        Err(ClientError::InvalidArgument(_)) => json!({ "error": "ValueError" }),
        // Refused: pyrofork's Refused.
        Err(_) => json!({}),
    }
}

#[tokio::test]
async fn clicks_match_pyrofork() {
    let server = FakeServer::start(TransportKind::Abridged, responder(refusing()))
        .await
        .unwrap();
    let dir = WorkDir::new("message-click");
    let client = android_client(&server, &dir).await;
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_message_click.json")).unwrap();
    let cases = vectors["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 33);

    let plain = message(Some(inline()));
    let via = Message {
        via_bot: Some(Box::new(bot(77))),
        ..message(Some(inline()))
    };
    let sent_by_bot = Message {
        from_user: Some(bot(78)),
        ..message(Some(inline()))
    };
    let sent_by_user = Message {
        from_user: Some(User {
            id: 8,
            ..User::default()
        }),
        ..message(Some(inline()))
    };
    let keyboard = message(Some(reply_keyboard()));
    let none = message(None);
    let removed = message(Some(ReplyMarkup::ReplyKeyboardRemove { selective: false }));
    let with_password = || ClickOptions {
        password: Some("secret".into()),
        ..ClickOptions::default()
    };
    let at = |x, y| ButtonRef::At { x, y };

    for case in cases {
        let name = case["case"].as_str().unwrap();
        let before = server.requests().len();
        let (m, button, options): (&Message, ButtonRef, ClickOptions) = match name {
            "no keyboard" => (&none, 0.into(), ClickOptions::default()),
            "remove keyboard" => (&removed, 0.into(), ClickOptions::default()),
            "first" => (&plain, ButtonRef::default(), ClickOptions::default()),
            "index" => (&plain, 1.into(), ClickOptions::default()),
            "last" => (&plain, (-1).into(), ClickOptions::default()),
            "negative" => (&plain, (-12).into(), ClickOptions::default()),
            "too far" => (&plain, 15.into(), ClickOptions::default()),
            "too negative" => (&plain, (-16).into(), ClickOptions::default()),
            "position" => (&plain, (0, 1).into(), ClickOptions::default()),
            "position negative" => (&plain, at(-1, -3), ClickOptions::default()),
            "position out of row" => (&plain, (2, 0).into(), ClickOptions::default()),
            "position out of rows" => (&plain, (0, 5).into(), ClickOptions::default()),
            "label" => (&plain, "S".into(), ClickOptions::default()),
            "label missing" => (&plain, "Z".into(), ClickOptions::default()),
            "web app no bot" => (&plain, "W".into(), ClickOptions::default()),
            "web app user" => (&sent_by_user, "W".into(), ClickOptions::default()),
            "web app via bot" => (&via, "W".into(), ClickOptions::default()),
            "web app bot sender" => (&sent_by_bot, "W".into(), ClickOptions::default()),
            "current chat" => (&plain, "C".into(), ClickOptions::default()),
            "empty query" => (&plain, "E".into(), ClickOptions::default()),
            "game" => (&plain, "G".into(), ClickOptions::default()),
            "password none" => (&plain, "P".into(), ClickOptions::default()),
            "password" => (&plain, "P".into(), with_password()),
            "password with data" => (&plain, "Q".into(), with_password()),
            "login url" => (&plain, "L".into(), ClickOptions::default()),
            "copy text" => (&plain, "X".into(), ClickOptions::default()),
            "empty callback" => (&plain, "N".into(), ClickOptions::default()),
            "same label" => (&plain, "D".into(), ClickOptions::default()),
            "empty url" => (&plain, "V".into(), ClickOptions::default()),
            "last row" => (&plain, at(-1, -1), ClickOptions::default()),
            "reply keyboard" => (&keyboard, 1.into(), ClickOptions::default()),
            "reply keyboard position" => (&keyboard, (0, 1).into(), ClickOptions::default()),
            "reply keyboard missing" => (&keyboard, 3.into(), ClickOptions::default()),
            other => panic!("unknown case {other}"),
        };
        let got = outcome(m.click(&client, button, options).await);
        let mut want = case.clone();
        for key in ["case", "requests"] {
            want.as_object_mut().unwrap().remove(key);
        }
        assert_eq!(got, want, "{name}");
        let requests: Vec<String> = server.requests()[before..]
            .iter()
            .filter(|r| REQUESTS.contains(&r.constructor_id()))
            .map(|r| hex::encode(normalise(&r.body)))
            .collect();
        let expected: Vec<String> = case["requests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| hex::encode(normalise(&hex::decode(r.as_str().unwrap()).unwrap())))
            .collect();
        assert_eq!(requests, expected, "{name}");
    }
}

/// Where pyrofork fails, pyrorust does what its code means (D174): a user
/// profile button reads the user's chat (pyrofork's `get_chat(user_id,
/// force_full=False)` is a TypeError), a reply keyboard's button is found
/// by its text (pyrofork reads plain buttons as strings, whose `.text` is
/// an AttributeError).
#[tokio::test]
async fn what_pyrofork_cannot_do() {
    let server = FakeServer::start(TransportKind::Abridged, responder(refusing()))
        .await
        .unwrap();
    let dir = WorkDir::new("message-click-more");
    let client = android_client(&server, &dir).await;

    let profile = message(Some(ReplyMarkup::InlineKeyboard(InlineKeyboardMarkup {
        inline_keyboard: vec![vec![InlineKeyboardButton::new(
            "Bob",
            InlineButtonAction::UserProfile(8),
        )]],
        ..InlineKeyboardMarkup::default()
    })));
    assert!(profile
        .click(&client, 0, ClickOptions::default())
        .await
        .is_err());
    let full: Vec<functions::users::GetFullUser> = common::sent(&server);
    assert_eq!(
        full.last().unwrap().id,
        pyrorust_tl::types::InputUser {
            user_id: 8,
            access_hash: 56
        }
        .into()
    );

    let keyboard = message(Some(reply_keyboard()));
    let options = ClickOptions {
        quote: Some(false),
        ..ClickOptions::default()
    };
    assert!(keyboard.click(&client, "three", options).await.is_err());
    let sent: Vec<functions::messages::SendMessage> = common::sent(&server);
    let sent = sent.last().unwrap();
    assert_eq!((sent.message.as_str(), &sent.reply_to), ("three", &None));
}
