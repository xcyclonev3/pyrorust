//! Welcome messages of a chat (pyrofork
//! `types/messages_and_media/welcome_message.py`).

use std::collections::HashMap;

use pyrorust_tl::{enums, types};

use crate::types::{
    Animation, Audio, Contact, Document, Location, Message, MessageEntity, MessageMediaType, Photo,
    RichMessage, Sticker, Venue, Video, VideoNote, Voice, WebPagePreview,
};

/// A message a chat shows to the users who join it (pyrofork
/// `WelcomeMessage`). Its content is read as a message's is (D83).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WelcomeMessage {
    /// Its identifier among the chat's welcome messages.
    pub id: i32,
    /// Text, for text messages (never empty).
    pub text: Option<String>,
    /// Caption, for media messages (never empty).
    pub caption: Option<String>,
    /// Entities of the text or caption.
    pub entities: Vec<MessageEntity>,
    /// Media kind, if any.
    pub media: Option<MessageMediaType>,
    /// The media is hidden under a spoiler.
    pub has_media_spoiler: bool,
    /// The caption or link preview is shown above the media.
    pub invert_media: bool,
    /// The photo.
    pub photo: Option<Photo>,
    /// The video.
    pub video: Option<Video>,
    /// The audio file.
    pub audio: Option<Audio>,
    /// The file.
    pub document: Option<Document>,
    /// The animation.
    pub animation: Option<Animation>,
    /// The sticker.
    pub sticker: Option<Sticker>,
    /// The voice note.
    pub voice: Option<Voice>,
    /// The video note.
    pub video_note: Option<VideoNote>,
    /// The location.
    pub location: Option<Location>,
    /// The venue.
    pub venue: Option<Venue>,
    /// The contact.
    pub contact: Option<Contact>,
    /// The link preview (D159).
    pub web_page_preview: Option<Box<WebPagePreview>>,
    /// The rich message.
    pub rich_message: Option<Box<RichMessage>>,
}

impl WelcomeMessage {
    /// pyrofork `WelcomeMessage._parse`.
    pub fn from_raw(message: &enums::EphemeralMessage, users: &HashMap<i64, enums::User>) -> Self {
        let enums::EphemeralMessage::EphemeralMessage(m) = message;
        let parsed = parse_content(
            &m.message,
            m.entities.as_deref(),
            m.media.as_ref(),
            m.rich_message.as_ref(),
            None,
            m.invert_media,
            users,
        );
        WelcomeMessage {
            id: m.id,
            text: parsed.text,
            caption: parsed.caption,
            entities: parsed.entities,
            media: parsed.media,
            has_media_spoiler: parsed.has_media_spoiler,
            invert_media: parsed.invert_media,
            photo: parsed.photo,
            video: parsed.video,
            audio: parsed.audio,
            document: parsed.document,
            animation: parsed.animation,
            sticker: parsed.sticker,
            voice: parsed.voice,
            video_note: parsed.video_note,
            location: parsed.location,
            venue: parsed.venue,
            contact: parsed.contact,
            web_page_preview: parsed.web_page_preview,
            rich_message: parsed.rich_message,
        }
    }
}

/// pyrofork `utils.parse_message_content`: the content of a message that
/// isn't a regular one (ephemeral and welcome messages), parsed as the
/// content of a placeholder message of a placeholder private chat.
pub(crate) fn parse_content(
    message: &str,
    entities: Option<&[enums::MessageEntity]>,
    media: Option<&enums::MessageMedia>,
    rich_message: Option<&enums::RichMessage>,
    reply_markup: Option<&enums::ReplyMarkup>,
    invert_media: bool,
    users: &HashMap<i64, enums::User>,
) -> Message {
    // A user id that no real user has; the placeholder is never sent.
    let placeholder_id = -1;
    let placeholder: enums::Message = types::Message {
        out: false,
        mentioned: false,
        media_unread: false,
        silent: false,
        post: false,
        from_scheduled: false,
        legacy: false,
        edit_hide: false,
        pinned: false,
        noforwards: false,
        invert_media,
        offline: false,
        video_processing_pending: false,
        paid_suggested_post_stars: false,
        paid_suggested_post_ton: false,
        id: 0,
        from_id: None,
        from_boosts_applied: None,
        from_rank: None,
        peer_id: types::PeerUser {
            user_id: placeholder_id,
        }
        .into(),
        saved_peer_id: None,
        fwd_from: None,
        via_bot_id: None,
        via_business_bot_id: None,
        guestchat_via_from: None,
        reply_to: None,
        date: 0,
        message: message.to_string(),
        media: media.cloned(),
        reply_markup: reply_markup.cloned(),
        entities: entities.map(<[_]>::to_vec),
        views: None,
        forwards: None,
        replies: None,
        edit_date: None,
        post_author: None,
        grouped_id: None,
        reactions: None,
        restriction_reason: None,
        ttl_period: None,
        quick_reply_shortcut_id: None,
        effect: None,
        factcheck: None,
        report_delivery_until_date: None,
        paid_message_stars: None,
        suggested_post: None,
        schedule_repeat_period: None,
        summary_from_language: None,
        rich_message: rich_message.cloned(),
    }
    .into();
    // pyrofork adds a placeholder user for the placeholder chat; the
    // chat is not kept, so it is not needed here.
    // pyrofork adds a placeholder user for the placeholder chat; the chat
    // is not kept, so it is not needed here.
    Message::from_raw(&placeholder, users, &HashMap::new())
}
