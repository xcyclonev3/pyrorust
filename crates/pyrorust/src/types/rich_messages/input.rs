//! Rich messages to send (pyrofork `types/rich_messages/input_rich_message.py`,
//! `input_page_block.py`, `input_rich_message_media.py`,
//! `rich_message_source.py`, and the `write` methods of its texts, buttons,
//! captions and table cells).

use pyrorust_tl::{enums, functions, types};

use super::page_block::{
    ordered_list_label, PageBlockHorizontalAlignment, PageBlockVerticalAlignment,
};
use super::{InlineButton, PageBlockCaption, PageBlockTableCell, RichText};
use crate::methods::media::{input_media_from_file_id, InputFile};
use crate::types::{
    ButtonStyle, InlineButtonAction, InlineKeyboardButton, InputMedia, InputMediaAnimation,
    InputMediaAudio, InputMediaDocument, InputMediaPhoto, InputMediaVideo, Location,
};
use crate::{Client, ClientError, PeerRef};

/// A media of a rich message: a file, or an input media whose attributes
/// are sent with it (pyrofork takes a path, URL, file id, file object or
/// `InputMedia*`).
#[derive(Debug, Clone, PartialEq)]
pub enum RichMedia {
    /// The file alone.
    File(InputFile),
    /// The file with its attributes (file name, duration, size, thumbnail).
    Media(InputMedia),
}

impl From<InputFile> for RichMedia {
    fn from(file: InputFile) -> Self {
        RichMedia::File(file)
    }
}

macro_rules! rich_media_from {
    ($($t:ident => $v:ident),*) => {$(
        impl From<$t> for RichMedia {
            fn from(media: $t) -> Self {
                RichMedia::Media(InputMedia::$v(media))
            }
        }
    )*};
}

rich_media_from!(
    InputMediaPhoto => Photo,
    InputMediaVideo => Video,
    InputMediaAnimation => Animation,
    InputMediaAudio => Audio,
    InputMediaDocument => Document
);

impl RichMedia {
    fn file(&self) -> &InputFile {
        match self {
            RichMedia::File(f) => f,
            RichMedia::Media(m) => m.media(),
        }
    }

    fn media(&self) -> Option<&InputMedia> {
        match self {
            RichMedia::File(_) => None,
            RichMedia::Media(m) => Some(m),
        }
    }
}

/// A kind of media, as pyrofork's writer names them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Photo,
    Animation,
    Audio,
    Document,
    Video,
    Voice,
}

impl Kind {
    /// pyrofork `DEFAULT_FILE_NAMES`.
    fn default_file_name(self) -> &'static str {
        match self {
            Kind::Animation => "animation.mp4",
            Kind::Audio => "audio.mp3",
            Kind::Video => "video.mp4",
            Kind::Voice => "voice.ogg",
            Kind::Document | Kind::Photo => "file",
        }
    }

    /// pyrofork `DEFAULT_MIME_TYPES`.
    fn default_mime_type(self) -> &'static str {
        match self {
            Kind::Animation | Kind::Video => "video/mp4",
            Kind::Audio => "audio/mpeg",
            Kind::Voice => "audio/ogg",
            Kind::Document | Kind::Photo => "application/zip",
        }
    }
}

/// An uploaded media: a photo or a document.
enum Uploaded {
    Photo(enums::InputPhoto),
    Document(enums::InputDocument),
}

/// The media of a welcome or ephemeral message (pyrofork
/// `utils.get_input_message_content`): uploaded to `chat` (or Saved
/// Messages) as a rich message's media are, then sent by id; a photo with a
/// live video becomes a live photo.
pub(crate) async fn upload_input_media(
    client: &Client,
    chat: Option<PeerRef>,
    media: &InputMedia,
) -> Result<enums::InputMedia, ClientError> {
    let (kind, spoiler) = match media {
        InputMedia::Photo(m) => (Kind::Photo, m.has_spoiler),
        InputMedia::Video(m) => (Kind::Video, m.has_spoiler),
        InputMedia::Animation(m) => (Kind::Animation, m.has_spoiler),
        InputMedia::Audio(_) => (Kind::Audio, false),
        InputMedia::Document(_) => (Kind::Document, false),
    };
    let writer = RichMessageWriter::new(client, chat.clone(), None);
    let uploaded = writer
        .upload(kind, &RichMedia::Media(media.clone()), 0)
        .await?;
    let input_media: enums::InputMedia = match uploaded {
        Uploaded::Photo(id) => types::InputMediaPhoto {
            spoiler,
            live_photo: false,
            id,
            ttl_seconds: None,
            video: None,
        }
        .into(),
        Uploaded::Document(id) => types::InputMediaDocument {
            spoiler,
            id,
            video_cover: None,
            video_timestamp: None,
            ttl_seconds: None,
            query: None,
        }
        .into(),
    };
    match media {
        InputMedia::Photo(InputMediaPhoto {
            live_video: Some(video),
            ..
        }) => {
            let peer = match chat {
                Some(chat) => client.resolve_peer(chat).await?,
                None => enums::InputPeer::InputPeerSelf,
            };
            client
                .add_live_photo_video(&peer, input_media, video, None)
                .await
        }
        _ => Ok(input_media),
    }
}

/// pyrofork `get_input_user`.
pub(crate) fn input_user(peer: enums::InputPeer) -> Result<enums::InputUser, ClientError> {
    match peer {
        enums::InputPeer::InputPeerSelf => Ok(enums::InputUser::InputUserSelf),
        enums::InputPeer::InputPeerUser(p) => Ok(types::InputUser {
            user_id: p.user_id,
            access_hash: p.access_hash,
        }
        .into()),
        enums::InputPeer::InputPeerUserFromMessage(p) => Ok(types::InputUserFromMessage {
            peer: p.peer.clone(),
            msg_id: p.msg_id,
            user_id: p.user_id,
        }
        .into()),
        _ => Err(ClientError::InvalidArgument("The peer is not a user")),
    }
}

/// pyrofork `RichMessageWriter`: what a rich message needs besides its
/// blocks (its media, uploaded, and the users it mentions), gathered while
/// it is written.
pub(crate) struct RichMessageWriter<'a> {
    client: &'a Client,
    chat: Option<PeerRef>,
    business_connection_id: Option<String>,
    photos: Vec<enums::InputPhoto>,
    documents: Vec<enums::InputDocument>,
    users: Vec<enums::InputUser>,
}

impl<'a> RichMessageWriter<'a> {
    pub(crate) fn new(
        client: &'a Client,
        chat: Option<PeerRef>,
        business_connection_id: Option<String>,
    ) -> Self {
        RichMessageWriter {
            client,
            chat,
            business_connection_id,
            photos: Vec::new(),
            documents: Vec::new(),
            users: Vec::new(),
        }
    }

    async fn get_input_user(&self, user: PeerRef) -> Result<enums::InputUser, ClientError> {
        input_user(self.client.resolve_peer(user).await?)
    }

    async fn add_user(&mut self, user: PeerRef) -> Result<enums::InputUser, ClientError> {
        let input = self.get_input_user(user).await?;
        if !self.users.contains(&input) {
            self.users.push(input.clone());
        }
        Ok(input)
    }

    async fn add_photo(&mut self, media: &RichMedia) -> Result<i64, ClientError> {
        let Uploaded::Photo(photo) = self.upload(Kind::Photo, media, 0).await? else {
            return Err(ClientError::UnexpectedAnswer("no photo in the answer"));
        };
        let id = match &photo {
            enums::InputPhoto::InputPhoto(p) => p.id,
            enums::InputPhoto::InputPhotoEmpty => 0,
        };
        self.photos.push(photo);
        Ok(id)
    }

    async fn add_document(
        &mut self,
        kind: Kind,
        media: &RichMedia,
        duration: i32,
    ) -> Result<i64, ClientError> {
        let Uploaded::Document(document) = self.upload(kind, media, duration).await? else {
            return Err(ClientError::UnexpectedAnswer("no document in the answer"));
        };
        let id = match &document {
            enums::InputDocument::InputDocument(d) => d.id,
            enums::InputDocument::InputDocumentEmpty => 0,
        };
        self.documents.push(document);
        Ok(id)
    }

    /// pyrofork `RichMessageWriter.upload`: a file id as it is, a URL or a
    /// file through messages.uploadMedia.
    async fn upload(
        &self,
        kind: Kind,
        media: &RichMedia,
        duration: i32,
    ) -> Result<Uploaded, ClientError> {
        let client = self.client;
        let file = media.file();
        if let InputFile::FileId(file_id) = file {
            return match input_media_from_file_id(file_id, None, false, None)? {
                enums::InputMedia::InputMediaPhoto(m) if kind == Kind::Photo => {
                    Ok(Uploaded::Photo(m.id.clone()))
                }
                enums::InputMedia::InputMediaDocument(m) if kind != Kind::Photo => {
                    Ok(Uploaded::Document(m.id.clone()))
                }
                _ => Err(ClientError::InvalidArgument(
                    "the file id can't be used for this media",
                )),
            };
        }
        let peer = match &self.chat {
            Some(chat) => client.resolve_peer(chat.clone()).await?,
            None => enums::InputPeer::InputPeerSelf,
        };
        let input_media: enums::InputMedia = if kind == Kind::Photo {
            match file {
                InputFile::Url(url) => types::InputMediaPhotoExternal {
                    spoiler: false,
                    url: url.clone(),
                    ttl_seconds: None,
                }
                .into(),
                other => types::InputMediaUploadedPhoto {
                    spoiler: false,
                    live_photo: false,
                    file: client.save_file(upload_source(other)?, None).await?,
                    stickers: None,
                    ttl_seconds: None,
                    video: None,
                }
                .into(),
            }
        } else if let InputFile::Url(url) = file {
            types::InputMediaDocumentExternal {
                spoiler: false,
                url: url.clone(),
                ttl_seconds: None,
                video_cover: None,
                video_timestamp: None,
            }
            .into()
        } else {
            let m = media.media();
            let given_name = match m {
                Some(InputMedia::Video(v)) => v.file_name.clone(),
                Some(InputMedia::Audio(a)) => a.file_name.clone(),
                Some(InputMedia::Document(d)) => d.file_name.clone(),
                _ => None,
            };
            let file_name = given_name
                .filter(|n| !n.is_empty())
                .or_else(|| file.file_name())
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| kind.default_file_name().to_owned());
            // pyrofork's os.path.basename.
            let file_name = file_name.rsplit('/').next().unwrap_or("").to_owned();
            let mut attributes: Vec<enums::DocumentAttribute> =
                vec![types::DocumentAttributeFilename {
                    file_name: file_name.clone(),
                }
                .into()];
            match kind {
                Kind::Animation | Kind::Video => {
                    let (supports_streaming, duration, w, h) = match m {
                        Some(InputMedia::Video(v)) => {
                            (v.supports_streaming, v.duration, v.width, v.height)
                        }
                        Some(InputMedia::Animation(a)) => (false, a.duration, a.width, a.height),
                        _ => (false, 0.0, 0, 0),
                    };
                    attributes.insert(
                        0,
                        types::DocumentAttributeVideo {
                            round_message: false,
                            supports_streaming: kind == Kind::Animation || supports_streaming,
                            nosound: false,
                            duration,
                            w,
                            h,
                            preload_prefix_size: None,
                            video_start_ts: None,
                            video_codec: None,
                        }
                        .into(),
                    );
                    if kind == Kind::Animation {
                        attributes.push(enums::DocumentAttribute::DocumentAttributeAnimated);
                    }
                }
                Kind::Audio => {
                    let (duration, performer, title) = match m {
                        Some(InputMedia::Audio(a)) => {
                            (a.duration, Some(a.performer.clone()), Some(a.title.clone()))
                        }
                        _ => (0, None, None),
                    };
                    attributes.insert(
                        0,
                        types::DocumentAttributeAudio {
                            voice: false,
                            duration,
                            title,
                            performer,
                            waveform: None,
                        }
                        .into(),
                    );
                }
                Kind::Voice => {
                    attributes = vec![types::DocumentAttributeAudio {
                        voice: true,
                        duration,
                        title: None,
                        performer: None,
                        waveform: None,
                    }
                    .into()];
                }
                Kind::Document | Kind::Photo => {}
            }
            let thumb = match m {
                Some(InputMedia::Video(v)) => v.thumb.as_ref(),
                Some(InputMedia::Animation(a)) => a.thumb.as_ref(),
                Some(InputMedia::Audio(a)) => a.thumb.as_ref(),
                Some(InputMedia::Document(d)) => d.thumb.as_ref(),
                _ => None,
            };
            let uploaded = client.save_file(upload_source(file)?, None).await?;
            let thumb = match thumb {
                Some(t) => Some(client.save_file(upload_source(t)?, None).await?),
                None => None,
            };
            types::InputMediaUploadedDocument {
                nosound_video: kind == Kind::Animation,
                force_file: false,
                spoiler: false,
                file: uploaded,
                thumb,
                mime_type: crate::mime::guess_mime_type(&file_name)
                    .unwrap_or(kind.default_mime_type())
                    .to_owned(),
                attributes,
                stickers: None,
                video_cover: None,
                video_timestamp: None,
                ttl_seconds: None,
            }
            .into()
        };
        let answer = client
            .invoke(&functions::messages::UploadMedia {
                business_connection_id: self.business_connection_id.clone(),
                peer,
                media: input_media,
            })
            .await?;
        match answer {
            enums::MessageMedia::MessageMediaPhoto(m) if kind == Kind::Photo => match m.photo {
                Some(enums::Photo::Photo(p)) => Ok(Uploaded::Photo(
                    types::InputPhoto {
                        id: p.id,
                        access_hash: p.access_hash,
                        file_reference: p.file_reference.clone(),
                    }
                    .into(),
                )),
                _ => Err(ClientError::UnexpectedAnswer("no photo in the answer")),
            },
            enums::MessageMedia::MessageMediaDocument(m) if kind != Kind::Photo => {
                match m.document {
                    Some(enums::Document::Document(d)) => Ok(Uploaded::Document(
                        types::InputDocument {
                            id: d.id,
                            access_hash: d.access_hash,
                            file_reference: d.file_reference.clone(),
                        }
                        .into(),
                    )),
                    _ => Err(ClientError::UnexpectedAnswer("no document in the answer")),
                }
            }
            _ => Err(ClientError::UnexpectedAnswer("unexpected uploaded media")),
        }
    }
}

fn upload_source(file: &InputFile) -> Result<crate::methods::files::UploadSource, ClientError> {
    file.upload()
        .ok_or(ClientError::InvalidArgument("this file can't be uploaded"))
}

/// Python's `urllib.parse.quote(name, safe="")`.
fn quote(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for b in name.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-' | b'~') {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// pyrofork `write_rich_text` with a text that may be missing: an empty
/// text for none.
async fn write_text(
    text: Option<&RichText>,
    w: &mut RichMessageWriter<'_>,
) -> Result<enums::RichText, ClientError> {
    match text {
        None => Ok(enums::RichText::TextEmpty),
        Some(t) => Box::pin(t.write(w)).await,
    }
}

impl RichText {
    /// pyrofork `RichText.write`: the raw text to send.
    pub(crate) async fn write(
        &self,
        w: &mut RichMessageWriter<'_>,
    ) -> Result<enums::RichText, ClientError> {
        macro_rules! styled {
            ($t:ident, $text:expr) => {
                types::$t {
                    text: write_text(Some($text), w).await?,
                }
                .into()
            };
        }
        Ok(match self {
            RichText::Plain(t) if t.is_empty() => enums::RichText::TextEmpty,
            RichText::Plain(t) => types::TextPlain { text: t.clone() }.into(),
            RichText::Bold(t) => styled!(TextBold, t),
            RichText::Italic(t) => styled!(TextItalic, t),
            RichText::Underline(t) => styled!(TextUnderline, t),
            RichText::Strikethrough(t) => styled!(TextStrike, t),
            RichText::Spoiler(t) => styled!(TextSpoiler, t),
            RichText::Subscript(t) => styled!(TextSubscript, t),
            RichText::Superscript(t) => styled!(TextSuperscript, t),
            RichText::Marked(t) => styled!(TextMarked, t),
            RichText::Fixed(t) => styled!(TextFixed, t),
            RichText::DateTime {
                text,
                date,
                relative,
                short_time,
                long_time,
                short_date,
                long_date,
                day_of_week,
            } => types::TextDate {
                relative: *relative,
                short_time: *short_time,
                long_time: *long_time,
                short_date: *short_date,
                long_date: *long_date,
                day_of_week: *day_of_week,
                text: write_text(Some(text), w).await?,
                date: *date,
            }
            .into(),
            // Detected by Telegram: only the text is sent.
            RichText::Mention { text, .. }
            | RichText::Hashtag { text, .. }
            | RichText::Cashtag { text, .. }
            | RichText::BankCardNumber { text, .. }
            | RichText::TonAddress { text, .. }
            | RichText::BotCommand { text, .. } => write_text(Some(text), w).await?,
            RichText::MentionName { text, user_id } => {
                w.add_user(PeerRef::Id(*user_id)).await?;
                types::TextMentionName {
                    text: write_text(Some(text), w).await?,
                    user_id: *user_id,
                }
                .into()
            }
            RichText::Url { text, url, .. } => types::TextUrl {
                text: write_text(Some(text), w).await?,
                url: url.clone(),
                webpage_id: 0,
            }
            .into(),
            RichText::EmailAddress {
                text,
                email_address,
            } => types::TextEmail {
                text: write_text(Some(text), w).await?,
                email: email_address.clone(),
            }
            .into(),
            RichText::PhoneNumber { text, phone_number } => types::TextPhone {
                text: write_text(Some(text), w).await?,
                phone: phone_number.clone(),
            }
            .into(),
            RichText::CustomEmoji {
                custom_emoji_id,
                alternative_text,
            } => types::TextCustomEmoji {
                document_id: *custom_emoji_id,
                alt: alternative_text.clone(),
            }
            .into(),
            RichText::Icon { .. } => {
                return Err(ClientError::InvalidArgument(
                    "RichTextIcon can't be sent in a rich message",
                ))
            }
            RichText::MathematicalExpression { expression } => types::TextMath {
                source: expression.clone(),
            }
            .into(),
            RichText::Button(button) => {
                let (text, kind, style) = Box::pin(button.write(w)).await?;
                types::TextButton {
                    text,
                    r#type: kind,
                    style,
                }
                .into()
            }
            RichText::Diff { .. } => {
                return Err(ClientError::InvalidArgument(
                    "RichTextDiff can't be sent in a rich message",
                ))
            }
            RichText::Reference { name, text } => types::TextAnchor {
                text: write_text(Some(text), w).await?,
                name: name.clone(),
            }
            .into(),
            RichText::ReferenceLink {
                text,
                reference_name: name,
                ..
            }
            | RichText::AnchorLink {
                text,
                anchor_name: name,
                ..
            } => types::TextUrl {
                text: write_text(Some(text), w).await?,
                url: format!("#{}", quote(name)),
                webpage_id: 0,
            }
            .into(),
            RichText::Anchor { name } => types::TextAnchor {
                text: enums::RichText::TextEmpty,
                name: name.clone(),
            }
            .into(),
            RichText::Texts(texts) if texts.is_empty() => enums::RichText::TextEmpty,
            RichText::Texts(texts) => {
                let mut out = Vec::with_capacity(texts.len());
                for t in texts {
                    out.push(write_text(Some(t), w).await?);
                }
                types::TextConcat { texts: out }.into()
            }
        })
    }
}

impl InlineButton {
    /// pyrofork `InlineButton.write`: the text, type and style of the raw
    /// button.
    pub(crate) async fn write(
        &self,
        w: &mut RichMessageWriter<'_>,
    ) -> Result<
        (
            enums::RichText,
            enums::InlineButtonType,
            Option<enums::RichButtonStyle>,
        ),
        ClientError,
    > {
        let kind: enums::InlineButtonType = match &self.action {
            Some(InlineButtonAction::UserProfile(id)) => types::InputInlineButtonTypeUserProfile {
                user_id: w.add_user(PeerRef::Id(*id)).await?,
            }
            .into(),
            Some(InlineButtonAction::LoginUrl(login)) => {
                let bot = match &login.bot_username {
                    Some(name) => PeerRef::from(name.as_str()),
                    None => PeerRef::Me,
                };
                types::InputInlineButtonTypeUrlAuth {
                    request_write_access: login.request_write_access,
                    fwd_text: login.forward_text.clone(),
                    url: login.url.clone(),
                    bot: Some(w.get_input_user(bot).await?),
                }
                .into()
            }
            None | Some(InlineButtonAction::Game) | Some(InlineButtonAction::Buy) => {
                return Err(ClientError::InvalidArgument(
                    "the rich message button has no action",
                ))
            }
            Some(action) => {
                let button = InlineKeyboardButton {
                    text: String::new(),
                    action: action.clone(),
                    style: None,
                    icon_custom_emoji_id: None,
                };
                let enums::KeyboardInlineButton::KeyboardInlineButton(raw) =
                    button.to_raw(&|_| None)?;
                raw.r#type
            }
        };
        let text = write_text(Some(&self.text), w).await?;
        Ok((text, kind, rich_button_style(self.style)))
    }
}

/// pyrofork `get_rich_button_style`: none for the default style.
fn rich_button_style(style: Option<ButtonStyle>) -> Option<enums::RichButtonStyle> {
    match style {
        None | Some(ButtonStyle::Default) => None,
        Some(s) => Some(
            types::RichButtonStyle {
                bg_primary: s == ButtonStyle::Primary,
                bg_danger: s == ButtonStyle::Danger,
                bg_success: s == ButtonStyle::Success,
                link: s == ButtonStyle::Link,
            }
            .into(),
        ),
    }
}

impl From<RichText> for PageBlockCaption {
    fn from(text: RichText) -> Self {
        PageBlockCaption { text, credit: None }
    }
}

impl From<&str> for PageBlockCaption {
    fn from(text: &str) -> Self {
        RichText::from(text).into()
    }
}

/// pyrofork `PageBlockCaption._write`: an empty caption for none
/// (pageCaption isn't optional).
async fn write_caption(
    caption: Option<&PageBlockCaption>,
    w: &mut RichMessageWriter<'_>,
) -> Result<enums::PageCaption, ClientError> {
    Ok(match caption {
        None => types::PageCaption {
            text: enums::RichText::TextEmpty,
            credit: enums::RichText::TextEmpty,
        }
        .into(),
        Some(c) => types::PageCaption {
            text: write_text(Some(&c.text), w).await?,
            credit: write_text(c.credit.as_ref(), w).await?,
        }
        .into(),
    })
}

impl PageBlockTableCell {
    /// A cell to send with pyrofork's defaults: one column and row, left
    /// and middle aligned.
    pub fn new(text: impl Into<RichText>) -> Self {
        PageBlockTableCell {
            text: Some(text.into()),
            is_header: false,
            colspan: 1,
            rowspan: 1,
            align: PageBlockHorizontalAlignment::Left,
            valign: PageBlockVerticalAlignment::Middle,
        }
    }

    /// pyrofork `PageBlockTableCell.write`.
    async fn write(
        &self,
        w: &mut RichMessageWriter<'_>,
    ) -> Result<enums::PageTableCell, ClientError> {
        if self.colspan < 0 || self.rowspan < 0 {
            return Err(ClientError::InvalidArgument(
                "Invalid table cell colspan or rowspan specified",
            ));
        }
        let colspan = self.colspan.max(1);
        let rowspan = self.rowspan.max(1);
        let text = match &self.text {
            None => None,
            Some(t) => match Box::pin(t.write(w)).await? {
                enums::RichText::TextEmpty => None,
                other => Some(other),
            },
        };
        Ok(types::PageTableCell {
            header: self.is_header,
            align_center: self.align == PageBlockHorizontalAlignment::Center,
            align_right: self.align == PageBlockHorizontalAlignment::Right,
            valign_middle: self.valign == PageBlockVerticalAlignment::Middle,
            valign_bottom: self.valign == PageBlockVerticalAlignment::Bottom,
            text,
            colspan: (colspan != 1).then_some(colspan),
            rowspan: (rowspan != 1).then_some(rowspan),
        }
        .into())
    }
}

/// An item of an [`InputPageBlock::List`] (pyrofork `InputPageBlockListItem`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct InputPageBlockListItem {
    /// Its content.
    pub blocks: Vec<InputPageBlock>,
    /// Whether it has a checkbox.
    pub has_checkbox: bool,
    /// Whether its checkbox is checked.
    pub is_checked: bool,
    /// Its number in an ordered list.
    pub value: i32,
    /// The numbering of an ordered list: "a", "A", "i", "I" or "1"; empty
    /// for other lists (pyrofork `type`).
    pub kind: String,
}

/// A block of a rich message to send (pyrofork `InputPageBlock` and its
/// subclasses, one variant each, named without the `InputPageBlock`
/// prefix).
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum InputPageBlock {
    /// A section heading.
    SectionHeading {
        /// The heading.
        text: RichText,
        /// Its level, 1 to 6.
        size: i32,
    },
    /// A paragraph.
    Paragraph {
        /// The text.
        text: RichText,
    },
    /// A preformatted text.
    Preformatted {
        /// The text.
        text: RichText,
        /// Its programming language.
        language: String,
    },
    /// A footer.
    Footer {
        /// The footer.
        footer: RichText,
    },
    /// The reasoning of an AI.
    Thinking {
        /// The text.
        text: RichText,
    },
    /// A divider.
    Divider,
    /// A formula.
    MathematicalExpression {
        /// Its source.
        expression: String,
    },
    /// A point that links can point to.
    Anchor {
        /// Its name.
        name: String,
    },
    /// A list, ordered when its items have a `kind`.
    List {
        /// Its items.
        items: Vec<InputPageBlockListItem>,
    },
    /// A quote.
    BlockQuote {
        /// Its content.
        blocks: Vec<InputPageBlock>,
        /// Its credit.
        credit: Option<RichText>,
    },
    /// A quote shown collapsed: of a text or of blocks.
    ExpandableBlockQuote {
        /// Its text.
        text: Option<RichText>,
        /// Its credit.
        credit: Option<RichText>,
        /// Its content.
        blocks: Option<Vec<InputPageBlock>>,
    },
    /// A pull quote.
    PullQuote {
        /// The text.
        text: RichText,
        /// Its credit.
        credit: Option<RichText>,
    },
    /// An animation.
    Animation {
        /// The animation.
        animation: RichMedia,
        /// Its caption.
        caption: Option<PageBlockCaption>,
        /// Whether it is covered by a spoiler.
        has_spoiler: bool,
    },
    /// An audio file.
    Audio {
        /// The audio file.
        audio: RichMedia,
        /// Its caption.
        caption: Option<PageBlockCaption>,
    },
    /// A file.
    Document {
        /// The file.
        document: RichMedia,
        /// Its caption.
        caption: Option<PageBlockCaption>,
    },
    /// A photo.
    Photo {
        /// The photo.
        photo: RichMedia,
        /// Its caption.
        caption: Option<PageBlockCaption>,
        /// Whether it is covered by a spoiler.
        has_spoiler: bool,
    },
    /// A video.
    Video {
        /// The video.
        video: RichMedia,
        /// Its caption.
        caption: Option<PageBlockCaption>,
        /// Whether it is covered by a spoiler.
        has_spoiler: bool,
    },
    /// A voice note.
    VoiceNote {
        /// The voice note.
        voice_note: InputFile,
        /// Its caption.
        caption: Option<PageBlockCaption>,
        /// Its duration in seconds.
        duration: i32,
    },
    /// A collage.
    Collage {
        /// Its items.
        blocks: Vec<InputPageBlock>,
        /// Its caption.
        caption: Option<PageBlockCaption>,
    },
    /// A slideshow.
    Slideshow {
        /// Its slides.
        blocks: Vec<InputPageBlock>,
        /// Its caption.
        caption: Option<PageBlockCaption>,
    },
    /// A table.
    Table {
        /// Its rows of cells.
        cells: Vec<Vec<PageBlockTableCell>>,
        /// Its caption.
        caption: Option<RichText>,
        /// Whether it has borders.
        is_bordered: bool,
        /// Whether its rows are striped.
        is_striped: bool,
        /// Whether it is compact.
        is_compact: bool,
    },
    /// A collapsible section.
    Details {
        /// Its header.
        header: RichText,
        /// Its content.
        blocks: Vec<InputPageBlock>,
        /// Whether it is open.
        is_open: bool,
    },
    /// A map.
    Map {
        /// The point shown.
        location: Location,
        /// The zoom, 0 to 24.
        zoom: i32,
        /// The width.
        width: i32,
        /// The height.
        height: i32,
        /// Its caption.
        caption: Option<PageBlockCaption>,
    },
    /// A row of buttons.
    ButtonRow {
        /// The buttons.
        buttons: Vec<InlineButton>,
        /// Their alignment.
        align: Option<PageBlockHorizontalAlignment>,
    },
}

async fn write_blocks(
    blocks: &[InputPageBlock],
    w: &mut RichMessageWriter<'_>,
) -> Result<Vec<enums::PageBlock>, ClientError> {
    let mut out = Vec::with_capacity(blocks.len());
    for block in blocks {
        out.push(Box::pin(block.write(w)).await?);
    }
    Ok(out)
}

impl InputPageBlockListItem {
    /// pyrofork `InputPageBlockListItem.write`.
    async fn write(&self, w: &mut RichMessageWriter<'_>) -> Result<ListItem, ClientError> {
        let blocks = write_blocks(&self.blocks, w).await?;
        let checked = self.has_checkbox && self.is_checked;
        if self.kind.is_empty() {
            return Ok(ListItem::Unordered(
                types::PageListItemBlocks {
                    checkbox: self.has_checkbox,
                    checked,
                    blocks,
                }
                .into(),
            ));
        }
        Ok(ListItem::Ordered(
            types::PageListOrderedItemBlocks {
                checkbox: self.has_checkbox,
                checked,
                num: Some(ordered_list_label(i64::from(self.value), &self.kind)),
                blocks,
                value: Some(self.value),
                r#type: Some(self.kind.clone()),
            }
            .into(),
        ))
    }
}

enum ListItem {
    Unordered(enums::PageListItem),
    Ordered(enums::PageListOrderedItem),
}

impl InputPageBlock {
    /// pyrofork `InputPageBlock.write`: the raw block to send.
    pub(crate) async fn write(
        &self,
        w: &mut RichMessageWriter<'_>,
    ) -> Result<enums::PageBlock, ClientError> {
        Ok(match self {
            InputPageBlock::SectionHeading { text, size } => {
                if !(1..=6).contains(size) {
                    return Err(ClientError::InvalidArgument(
                        "Invalid section heading size specified: must be 1-6",
                    ));
                }
                let text = write_text(Some(text), w).await?;
                match size {
                    1 => types::PageBlockHeading1 { text }.into(),
                    2 => types::PageBlockHeading2 { text }.into(),
                    3 => types::PageBlockHeading3 { text }.into(),
                    4 => types::PageBlockHeading4 { text }.into(),
                    5 => types::PageBlockHeading5 { text }.into(),
                    _ => types::PageBlockHeading6 { text }.into(),
                }
            }
            InputPageBlock::Paragraph { text } => types::PageBlockParagraph {
                text: write_text(Some(text), w).await?,
            }
            .into(),
            InputPageBlock::Preformatted { text, language } => types::PageBlockPreformatted {
                text: write_text(Some(text), w).await?,
                language: language.clone(),
            }
            .into(),
            InputPageBlock::Footer { footer } => types::PageBlockFooter {
                text: write_text(Some(footer), w).await?,
            }
            .into(),
            InputPageBlock::Thinking { text } => types::PageBlockThinking {
                text: write_text(Some(text), w).await?,
            }
            .into(),
            InputPageBlock::Divider => enums::PageBlock::PageBlockDivider,
            InputPageBlock::MathematicalExpression { expression } => types::PageBlockMath {
                source: expression.clone(),
            }
            .into(),
            InputPageBlock::Anchor { name } => types::PageBlockAnchor { name: name.clone() }.into(),
            InputPageBlock::List { items } => {
                if items.is_empty() {
                    return Err(ClientError::InvalidArgument("List must be non-empty"));
                }
                if items.iter().any(|i| {
                    !i.kind.is_empty()
                        && !(i.kind.chars().count() == 1 && "aAiI1".contains(&i.kind))
                }) {
                    return Err(ClientError::InvalidArgument("Invalid list item type"));
                }
                let ordered = !items[0].kind.is_empty();
                if items.iter().any(|i| i.kind.is_empty() == ordered) {
                    return Err(ClientError::InvalidArgument(
                        "List must be either ordered or unordered",
                    ));
                }
                let mut unordered = Vec::new();
                let mut numbered = Vec::new();
                for item in items {
                    match item.write(w).await? {
                        ListItem::Unordered(i) => unordered.push(i),
                        ListItem::Ordered(i) => numbered.push(i),
                    }
                }
                if ordered {
                    types::PageBlockOrderedList {
                        reversed: false,
                        items: numbered,
                        start: Some(0),
                        r#type: Some(String::new()),
                    }
                    .into()
                } else {
                    types::PageBlockList { items: unordered }.into()
                }
            }
            InputPageBlock::BlockQuote { blocks, credit } => types::PageBlockBlockquoteBlocks {
                collapsed: false,
                blocks: write_blocks(blocks, w).await?,
                caption: write_text(credit.as_ref(), w).await?,
            }
            .into(),
            InputPageBlock::ExpandableBlockQuote {
                text,
                credit,
                blocks,
            } => match (text, blocks) {
                (None, Some(blocks)) => types::PageBlockBlockquoteBlocks {
                    collapsed: true,
                    blocks: write_blocks(blocks, w).await?,
                    caption: write_text(credit.as_ref(), w).await?,
                }
                .into(),
                (Some(text), None) => types::PageBlockBlockquote {
                    collapsed: true,
                    text: write_text(Some(text), w).await?,
                    caption: write_text(credit.as_ref(), w).await?,
                }
                .into(),
                _ => return Err(ClientError::InvalidArgument("Pass either text or blocks")),
            },
            InputPageBlock::PullQuote { text, credit } => types::PageBlockPullquote {
                text: write_text(Some(text), w).await?,
                caption: write_text(credit.as_ref(), w).await?,
            }
            .into(),
            InputPageBlock::Animation {
                animation,
                caption,
                has_spoiler,
            } => {
                let video_id = w.add_document(Kind::Animation, animation, 0).await?;
                types::PageBlockVideo {
                    autoplay: true,
                    r#loop: true,
                    spoiler: *has_spoiler,
                    video_id,
                    caption: write_caption(caption.as_ref(), w).await?,
                }
                .into()
            }
            InputPageBlock::Audio { audio, caption } => {
                let audio_id = w.add_document(Kind::Audio, audio, 0).await?;
                types::PageBlockAudio {
                    audio_id,
                    caption: write_caption(caption.as_ref(), w).await?,
                }
                .into()
            }
            InputPageBlock::Document { document, caption } => {
                let document_id = w.add_document(Kind::Document, document, 0).await?;
                types::PageBlockDocument {
                    document_id,
                    caption: write_caption(caption.as_ref(), w).await?,
                }
                .into()
            }
            InputPageBlock::Photo {
                photo,
                caption,
                has_spoiler,
            } => {
                let photo_id = w.add_photo(photo).await?;
                types::PageBlockPhoto {
                    spoiler: *has_spoiler,
                    photo_id,
                    caption: write_caption(caption.as_ref(), w).await?,
                    url: None,
                    webpage_id: None,
                }
                .into()
            }
            InputPageBlock::Video {
                video,
                caption,
                has_spoiler,
            } => {
                let video_id = w.add_document(Kind::Video, video, 0).await?;
                types::PageBlockVideo {
                    autoplay: false,
                    r#loop: false,
                    spoiler: *has_spoiler,
                    video_id,
                    caption: write_caption(caption.as_ref(), w).await?,
                }
                .into()
            }
            InputPageBlock::VoiceNote {
                voice_note,
                caption,
                duration,
            } => {
                let media = RichMedia::File(voice_note.clone());
                let audio_id = w.add_document(Kind::Voice, &media, *duration).await?;
                types::PageBlockAudio {
                    audio_id,
                    caption: write_caption(caption.as_ref(), w).await?,
                }
                .into()
            }
            InputPageBlock::Collage { blocks, caption } => types::PageBlockCollage {
                items: write_blocks(blocks, w).await?,
                caption: write_caption(caption.as_ref(), w).await?,
            }
            .into(),
            InputPageBlock::Slideshow { blocks, caption } => types::PageBlockSlideshow {
                items: write_blocks(blocks, w).await?,
                caption: write_caption(caption.as_ref(), w).await?,
            }
            .into(),
            InputPageBlock::Table {
                cells,
                caption,
                is_bordered,
                is_striped,
                is_compact,
            } => {
                let mut rows = Vec::with_capacity(cells.len());
                for row in cells {
                    let mut out = Vec::with_capacity(row.len());
                    for cell in row {
                        out.push(cell.write(w).await?);
                    }
                    rows.push(types::PageTableRow { cells: out }.into());
                }
                types::PageBlockTable {
                    bordered: *is_bordered,
                    striped: *is_striped,
                    compact: *is_compact,
                    title: write_text(caption.as_ref(), w).await?,
                    rows,
                }
                .into()
            }
            InputPageBlock::Details {
                header,
                blocks,
                is_open,
            } => types::PageBlockDetails {
                open: *is_open,
                blocks: write_blocks(blocks, w).await?,
                title: write_text(Some(header), w).await?,
            }
            .into(),
            InputPageBlock::Map {
                location,
                zoom,
                width,
                height,
                caption,
            } => {
                let (zoom, width, height) = (*zoom, *width, *height);
                if !(0..=24).contains(&zoom)
                    || !(0..=10000).contains(&width)
                    || !(0..=10000).contains(&height)
                    || width + height > 10000
                    || i64::from(width) > i64::from(height) * 20
                    || i64::from(height) > i64::from(width) * 20
                {
                    return Err(ClientError::InvalidArgument(
                        "Invalid map properties specified",
                    ));
                }
                types::InputPageBlockMap {
                    geo: types::InputGeoPoint {
                        lat: location.latitude,
                        long: location.longitude,
                        accuracy_radius: None,
                    }
                    .into(),
                    zoom,
                    w: width,
                    h: height,
                    caption: write_caption(caption.as_ref(), w).await?,
                }
                .into()
            }
            InputPageBlock::ButtonRow { buttons, align } => {
                if buttons.is_empty() {
                    return Err(ClientError::InvalidArgument("Button row must be non-empty"));
                }
                let mut out = Vec::with_capacity(buttons.len());
                for button in buttons {
                    let (text, kind, style) = button.write(w).await?;
                    out.push(
                        types::PageButton {
                            text,
                            r#type: kind,
                            style,
                        }
                        .into(),
                    );
                }
                types::PageBlockButtonRow {
                    align_left: *align == Some(PageBlockHorizontalAlignment::Left),
                    align_center: *align == Some(PageBlockHorizontalAlignment::Center),
                    align_right: *align == Some(PageBlockHorizontalAlignment::Right),
                    buttons: out,
                }
                .into()
            }
        })
    }
}

/// A media of a Markdown or HTML rich message, referred to by its id
/// (pyrofork `InputRichMessageMedia`).
#[derive(Debug, Clone, PartialEq)]
pub struct InputRichMessageMedia {
    /// Its id in the text: 1-64 characters of `A-Za-z0-9_-`.
    pub id: String,
    /// The media: a photo, video, animation, audio file or file.
    pub media: InputMedia,
}

impl InputRichMessageMedia {
    /// pyrofork `InputRichMessageMedia.write`.
    async fn write(
        &self,
        w: &mut RichMessageWriter<'_>,
    ) -> Result<enums::InputRichFile, ClientError> {
        let valid = (1..=64).contains(&self.id.len())
            && self
                .id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
        if !valid {
            return Err(ClientError::InvalidArgument(
                "Invalid rich message media identifier: use 1-64 base64url characters",
            ));
        }
        let kind = match &self.media {
            InputMedia::Photo(_) => Kind::Photo,
            InputMedia::Animation(_) => Kind::Animation,
            InputMedia::Video(_) => Kind::Video,
            InputMedia::Audio(_) => Kind::Audio,
            InputMedia::Document(_) => Kind::Document,
        };
        let media = RichMedia::Media(self.media.clone());
        Ok(match w.upload(kind, &media, 0).await? {
            Uploaded::Photo(photo) => types::InputRichFilePhoto {
                id: self.id.clone(),
                photo,
            }
            .into(),
            Uploaded::Document(document) => types::InputRichFileDocument {
                id: self.id.clone(),
                document,
            }
            .into(),
        })
    }
}

/// What a rich message to send is made from (pyrofork `RichMessageSource`
/// and its subclasses).
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum RichMessageSource {
    /// Blocks (pyrofork `RichMessageSourceBlocks`).
    Blocks(Vec<InputPageBlock>),
    /// A Markdown text parsed by Telegram, for bots only (pyrofork
    /// `RichMessageSourceMarkdown`).
    Markdown {
        /// The text.
        text: String,
        /// The media it refers to.
        media: Vec<InputRichMessageMedia>,
    },
    /// An HTML text parsed by Telegram, for bots only (pyrofork
    /// `RichMessageSourceHtml`).
    Html {
        /// The text.
        text: String,
        /// The media it refers to.
        media: Vec<InputRichMessageMedia>,
    },
}

/// A rich message to send (pyrofork `InputRichMessage`).
#[derive(Debug, Clone, PartialEq)]
pub struct InputRichMessage {
    /// What it is made from.
    pub source: RichMessageSource,
    /// Whether it is shown from right to left.
    pub is_rtl: bool,
    /// Whether Telegram finds links, mentions and the like in its texts.
    pub detect_automatic_blocks: bool,
}

impl InputRichMessage {
    /// A message of these blocks, left to right, without automatic blocks.
    pub fn blocks(blocks: Vec<InputPageBlock>) -> Self {
        InputRichMessage {
            source: RichMessageSource::Blocks(blocks),
            is_rtl: false,
            detect_automatic_blocks: false,
        }
    }

    /// pyrofork `InputRichMessage.write`: the raw message, its media
    /// uploaded to `chat` (or Saved Messages).
    pub(crate) async fn write(
        &self,
        client: &Client,
        chat: Option<PeerRef>,
        business_connection_id: Option<String>,
    ) -> Result<enums::InputRichMessage, ClientError> {
        let mut w = RichMessageWriter::new(client, chat, business_connection_id);
        let rtl = self.is_rtl;
        let noautolink = !self.detect_automatic_blocks;
        Ok(match &self.source {
            RichMessageSource::Blocks(blocks) => {
                let blocks = write_blocks(blocks, &mut w).await?;
                types::InputRichMessage {
                    rtl,
                    noautolink,
                    blocks,
                    photos: Some(std::mem::take(&mut w.photos)).filter(|p| !p.is_empty()),
                    documents: Some(std::mem::take(&mut w.documents)).filter(|d| !d.is_empty()),
                    users: Some(std::mem::take(&mut w.users)).filter(|u| !u.is_empty()),
                }
                .into()
            }
            RichMessageSource::Markdown { text, media } => types::InputRichMessageMarkdown {
                rtl,
                noautolink,
                markdown: text.clone(),
                files: write_files(media, &mut w).await?,
            }
            .into(),
            RichMessageSource::Html { text, media } => types::InputRichMessageHTML {
                rtl,
                noautolink,
                html: text.clone(),
                files: write_files(media, &mut w).await?,
            }
            .into(),
        })
    }
}

async fn write_files(
    media: &[InputRichMessageMedia],
    w: &mut RichMessageWriter<'_>,
) -> Result<Option<Vec<enums::InputRichFile>>, ClientError> {
    let mut files = Vec::with_capacity(media.len());
    for m in media {
        files.push(m.write(w).await?);
    }
    Ok(Some(files).filter(|f| !f.is_empty()))
}
