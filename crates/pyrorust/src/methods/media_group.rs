//! Media groups of a chat (port of pyrofork `get_media_group`,
//! `copy_media_group` and `forward_media_group`).

use pyrorust_tl::{enums, functions, types};

use crate::client::random_id;
use crate::methods::forward::ForwardOptions;
use crate::methods::media::{input_media_from_file_id, InputFile};
use crate::parser::ParseMode;
use crate::reply::ReplyParams;
use crate::types::{Message, MessageEntity};
use crate::{Client, ClientError, PeerRef, SendOptions};

/// How many ids around the message are read in a channel (pyrofork
/// `CHANNEL_WINDOW`).
const CHANNEL_WINDOW: i32 = 9;
/// ... and elsewhere, where the ids of all private chats and groups are
/// shared (pyrofork `SHARED_IDS_WINDOW`).
const SHARED_IDS_WINDOW: i32 = 49;

/// New captions of a copied media group (pyrofork's `captions`, a string or
/// a list).
#[derive(Debug, Clone, PartialEq)]
pub enum GroupCaptions {
    /// The caption of the first media; the others lose theirs.
    First(String),
    /// One caption per media, by position; `None`, or no item, keeps the
    /// original caption.
    Each(Vec<Option<String>>),
}

/// Spoilers of a copied media group (pyrofork's `has_spoilers`, a bool or a
/// list).
#[derive(Debug, Clone, PartialEq)]
pub enum GroupSpoilers {
    /// Every media.
    All(bool),
    /// One per media, by position; the media without an item keep theirs.
    Each(Vec<bool>),
}

/// Options of [`Client::copy_media_group`].
#[derive(Debug, Clone, Default)]
pub struct CopyMediaGroupOptions {
    /// New captions; the original ones (with their formatting) when `None`.
    pub captions: Option<GroupCaptions>,
    /// Spoilers; the original ones when `None`.
    pub has_spoilers: Option<GroupSpoilers>,
    /// Send silently.
    pub disable_notification: bool,
    /// Send in this forum topic / thread.
    pub message_thread_id: Option<i32>,
    /// Send as this chat (a channel of the account, ...).
    pub send_as: Option<PeerRef>,
    /// Reply to this message.
    pub reply_to_message_id: Option<i32>,
    /// The chat of the replied message, when it is another chat.
    pub reply_to_chat_id: Option<PeerRef>,
    /// Reply to this story of the chat.
    pub reply_to_story_id: Option<i32>,
    /// Quote this part of the replied message.
    pub quote_text: Option<String>,
    /// Parse mode of the new captions and of the quote (the client's when
    /// `None`).
    pub parse_mode: Option<ParseMode>,
    /// Entities of the quote instead of parsing.
    pub quote_entities: Option<Vec<MessageEntity>>,
    /// Where the quote starts in the replied message (UTF-16 units).
    pub quote_offset: Option<i32>,
    /// Schedule for this unix time.
    pub schedule_date: Option<i32>,
    /// Show the captions above the media (above if any original message
    /// shows them so, when `None`).
    pub invert_media: Option<bool>,
    /// Protect from forwarding and saving.
    pub protect_content: bool,
    /// Pay for sending above the free broadcast limit (bots).
    pub allow_paid_broadcast: bool,
    /// A message effect (private chats).
    pub message_effect_id: Option<i64>,
    /// The messages of the group, when they were read already (they are
    /// read with [`Client::get_media_group`] otherwise).
    pub media_group: Option<Vec<Message>>,
}

impl Client {
    /// The messages of the media group `message_id` belongs to, in order
    /// (pyrofork `get_media_group`). A message outside a media group is an
    /// error.
    pub async fn get_media_group(
        &self,
        chat: impl Into<PeerRef>,
        message_id: i32,
    ) -> Result<Vec<Message>, ClientError> {
        if message_id <= 0 {
            return Err(ClientError::InvalidArgument(
                "passed message_id is negative or equal to zero",
            ));
        }
        let peer = self.resolve_peer(chat).await?;
        let window = if matches!(peer, enums::InputPeer::InputPeerChannel(_)) {
            CHANNEL_WINDOW
        } else {
            SHARED_IDS_WINDOW
        };
        let first = message_id.saturating_sub(window).max(1);
        let ids = (first..=message_id.saturating_add(window))
            .map(|id| types::InputMessageID { id }.into())
            .collect();
        let mut raw = self.read_messages(&peer, ids, true, -1).await?;
        let group_id = raw
            .messages
            .iter()
            .find_map(|m| match m {
                enums::Message::Message(m) if m.id == message_id => m.grouped_id,
                _ => None,
            })
            .ok_or(ClientError::InvalidArgument(
                "the message doesn't belong to a media group",
            ))?;
        // Parsing can send requests, which must not depend on the messages
        // around the media group.
        raw.messages
            .retain(|m| matches!(m, enums::Message::Message(m) if m.grouped_id == Some(group_id)));
        raw.messages.sort_by_key(|m| match m {
            enums::Message::Message(m) => m.id,
            _ => 0,
        });
        self.parse_messages(raw, 0, -1).await
    }

    /// Copies a media group: sends its photos, videos, audios and documents
    /// again as an album (pyrofork `copy_media_group`).
    pub async fn copy_media_group(
        &self,
        chat: impl Into<PeerRef>,
        from_chat: impl Into<PeerRef>,
        message_id: i32,
        options: CopyMediaGroupOptions,
    ) -> Result<Vec<Message>, ClientError> {
        let group = match options.media_group {
            Some(group) => group,
            None => self.get_media_group(from_chat, message_id).await?,
        };
        let peer = self.resolve_peer(chat).await?;
        let invert_media = options
            .invert_media
            .unwrap_or_else(|| group.iter().any(|m| m.invert_media));
        let mut multi_media = Vec::with_capacity(group.len());
        for (i, message) in group.iter().enumerate() {
            let file_id = if let Some(photo) = &message.photo {
                &photo.file_id
            } else if let Some(audio) = &message.audio {
                &audio.info.file_id
            } else if let Some(document) = &message.document {
                &document.info.file_id
            } else if let Some(video) = &message.video {
                &video.info.file_id
            } else {
                return Err(ClientError::InvalidArgument(
                    "message with this type can't be copied",
                ));
            };
            let spoiler = match &options.has_spoilers {
                Some(GroupSpoilers::Each(list)) if i < list.len() => list[i],
                Some(GroupSpoilers::All(all)) => *all,
                _ => message.has_media_spoiler,
            };
            let mut media = input_media_from_file_id(file_id, None, spoiler, None)?;
            if let Some(live) = message.photo.as_ref().and_then(|p| p.live_video.as_ref()) {
                let video = InputFile::FileId(live.info.file_id.clone());
                media = self
                    .add_live_photo_video(&peer, media, &video, None)
                    .await?;
            }
            let caption = match &options.captions {
                Some(GroupCaptions::First(first)) => Some(if i == 0 { first.as_str() } else { "" }),
                Some(GroupCaptions::Each(list)) => list.get(i).and_then(Option::as_deref),
                None => None,
            };
            let (text, entities) = match caption {
                Some(caption) => self.parse_caption(caption, options.parse_mode, None)?,
                // The original text isn't markup: its formatting comes from
                // the entities, but the mentions of users this account can't
                // reach (pyrofork `utils.reachable_entities`).
                None => self.parse_text(
                    message.caption.as_deref().unwrap_or(""),
                    &SendOptions {
                        parse_mode: Some(ParseMode::Disabled),
                        entities: Some(self.reachable_entities(&message.entities).await?),
                        ..SendOptions::default()
                    },
                )?,
            };
            multi_media.push(
                types::InputSingleMedia {
                    media,
                    random_id: random_id(),
                    message: text,
                    entities,
                }
                .into(),
            );
        }
        let params = ReplyParams {
            reply_to_message_id: options.reply_to_message_id,
            message_thread_id: options.message_thread_id,
            reply_to_story_id: options.reply_to_story_id,
            reply_to_chat_id: options.reply_to_chat_id.as_ref(),
            quote_text: options.quote_text.as_deref(),
            quote_entities: options.quote_entities.as_deref(),
            quote_offset: options.quote_offset,
            parse_mode: options.parse_mode,
            ..ReplyParams::default()
        };
        let reply_to = self.reply_to(&peer, params).await?;
        let send_as = match options.send_as {
            Some(chat) => Some(self.resolve_peer(chat).await?),
            None => None,
        };
        let request = functions::messages::SendMultiMedia {
            silent: options.disable_notification,
            background: false,
            clear_draft: false,
            noforwards: options.protect_content,
            update_stickersets_order: false,
            invert_media,
            allow_paid_floodskip: options.allow_paid_broadcast,
            peer,
            reply_to,
            multi_media,
            schedule_date: options.schedule_date,
            send_as,
            quick_reply_shortcut: None,
            effect: options.message_effect_id,
            allow_paid_stars: None,
        };
        self.send_multi_media(&request, None).await
    }

    /// Forwards the media group `message_id` belongs to (pyrofork
    /// `forward_media_group`; its `hide_sender_name` / `hide_captions` are
    /// `drop_author` / `remove_caption`). Forward the messages of a group
    /// read already with [`Client::forward_messages`].
    pub async fn forward_media_group(
        &self,
        chat: impl Into<PeerRef>,
        from_chat: impl Into<PeerRef>,
        message_id: i32,
        options: ForwardOptions,
    ) -> Result<Vec<Message>, ClientError> {
        let from_chat = from_chat.into();
        let group = self.get_media_group(from_chat.clone(), message_id).await?;
        let ids = group.iter().map(|m| m.id).collect();
        self.forward_messages(chat, from_chat, ids, options).await
    }
}
