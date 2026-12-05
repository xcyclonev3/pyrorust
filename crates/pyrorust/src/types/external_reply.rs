//! A reply to a message of another chat (pyrofork `ExternalReplyInfo`,
//! D160).

use std::collections::HashMap;

use pyrorust_tl::{enums, types};

use super::message::{media_spoiler, media_type};
use crate::types::{
    Animation, Audio, Chat, Contact, Dice, Document, Game, Giveaway, GiveawayResult, Invoice,
    Location, Message, MessageMediaType, MessageOrigin, PaidMedia, Photo, Poll, Sticker, Story,
    Venue, Video, VideoNote, Voice,
};
use crate::utils::raw_peer_id;

/// The message a message replies to when it is in another chat, or is a
/// forward (pyrofork `ExternalReplyInfo`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ExternalReplyInfo {
    /// Where the replied message comes from.
    pub origin: Option<MessageOrigin>,
    /// Its chat, when it came with the message.
    pub chat: Option<Chat>,
    /// Its id in that chat.
    pub message_id: Option<i32>,
    /// The kind of its media.
    pub media: Option<MessageMediaType>,
    /// Its animation.
    pub animation: Option<Animation>,
    /// Its music file.
    pub audio: Option<Audio>,
    /// Its file.
    pub document: Option<Document>,
    /// Its paid media.
    pub paid_media: Option<Box<PaidMedia>>,
    /// Its photo.
    pub photo: Option<Photo>,
    /// Its sticker.
    pub sticker: Option<Sticker>,
    /// Its story (only the story that came with it, D160).
    pub story: Option<Box<Story>>,
    /// Its video.
    pub video: Option<Video>,
    /// Its video note.
    pub video_note: Option<VideoNote>,
    /// Its voice note.
    pub voice: Option<Voice>,
    /// Its photo, animation or video is hidden under a spoiler.
    pub has_media_spoiler: bool,
    /// Its contact.
    pub contact: Option<Contact>,
    /// Its dice.
    pub dice: Option<Dice>,
    /// Its game.
    pub game: Option<Box<Game>>,
    /// Its giveaway.
    pub giveaway: Option<Box<Giveaway>>,
    /// Its giveaway result.
    pub giveaway_result: Option<Box<GiveawayResult>>,
    /// Its invoice.
    pub invoice: Option<Box<Invoice>>,
    /// Its location.
    pub location: Option<Location>,
    /// Its poll.
    pub poll: Option<Box<Poll>>,
    /// Its venue.
    pub venue: Option<Venue>,
}

impl ExternalReplyInfo {
    /// pyrofork `ExternalReplyInfo._parse`: none without the header of the
    /// replied message.
    pub fn from_header(
        header: &types::MessageReplyHeader,
        users: &HashMap<i64, enums::User>,
        chats: &HashMap<i64, enums::Chat>,
    ) -> Option<ExternalReplyInfo> {
        use enums::MessageMedia as M;
        let origin = header.reply_from.as_ref()?;
        let mut info = ExternalReplyInfo {
            origin: MessageOrigin::from_raw(origin, users, chats),
            // pyrofork: the chat of that raw id, of any peer kind.
            chat: header
                .reply_to_peer_id
                .as_ref()
                .and_then(|p| chats.get(&raw_peer_id(p)))
                .and_then(Chat::from_raw),
            message_id: header.reply_to_msg_id,
            ..ExternalReplyInfo::default()
        };
        let Some(media) = &header.reply_media else {
            return Some(info);
        };
        let kind = match media {
            // pyrofork has no link previews, to-do lists or widgets here.
            M::MessageMediaWebPage(_) | M::MessageMediaToDo(_) | M::MessageMediaWidget(_) => None,
            other => media_type(other).0,
        };
        info.media = kind;
        info.has_media_spoiler = media_spoiler(media, kind);
        if let M::MessageMediaStory(s) = media {
            // pyrofork parses the media as a story item and fails (D160).
            info.story = match &s.story {
                Some(enums::StoryItem::StoryItem(item)) => Some(Box::new(Story::from_item(item))),
                _ => None,
            };
            return Some(info);
        }
        if kind.is_none() {
            return Some(info);
        }
        let mut m = Message::default();
        m.set_media_objects(media, users, chats);
        info.animation = m.animation;
        info.audio = m.audio;
        info.document = m.document;
        info.paid_media = m.paid_media;
        info.photo = m.photo;
        info.sticker = m.sticker;
        info.video = m.video;
        info.video_note = m.video_note;
        info.voice = m.voice;
        info.contact = m.contact;
        info.dice = m.dice;
        info.game = m.game;
        info.giveaway = m.giveaway;
        info.giveaway_result = m.giveaway_result;
        info.invoice = m.invoice;
        info.location = m.location;
        info.poll = m.poll;
        info.venue = m.venue;
        Some(info)
    }
}
