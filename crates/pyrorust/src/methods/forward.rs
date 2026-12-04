//! Forwarding messages (port of pyrofork `forward_messages`).

use std::collections::HashMap;

use pyrorust_tl::{enums, functions};

use crate::client::{random_id, raw_chat_id};
use crate::types::Message;
use crate::{Client, ClientError, PeerRef};

/// Options of [`Client::forward_messages`].
#[derive(Debug, Clone, Default)]
pub struct ForwardOptions {
    /// Forward into this forum topic / thread.
    pub message_thread_id: Option<i32>,
    /// Send silently.
    pub disable_notification: bool,
    /// Schedule for this unix time.
    pub schedule_date: Option<i32>,
    /// Protect from forwarding and saving.
    pub protect_content: bool,
    /// Pay for sending above the free broadcast limit (bots).
    pub allow_paid_broadcast: bool,
    /// Forward without the original sender (a copy).
    pub drop_author: bool,
    /// Leave out the captions of media (with `drop_author`).
    pub remove_caption: bool,
    /// Where forwarded videos start playing, in seconds.
    pub new_video_start_timestamp: Option<i32>,
    /// The messages are ephemeral messages of the chat.
    pub from_ephemeral: bool,
}

impl Client {
    /// Forwards messages (pyrofork `forward_messages`); returns the new
    /// messages, which are always a `Vec` (D46).
    pub async fn forward_messages(
        &self,
        chat: impl Into<PeerRef>,
        from_chat: impl Into<PeerRef>,
        message_ids: Vec<i32>,
        options: ForwardOptions,
    ) -> Result<Vec<Message>, ClientError> {
        if message_ids.is_empty() {
            return Err(ClientError::InvalidArgument("no message ids"));
        }
        let to_peer = self.resolve_peer(chat).await?;
        let from_peer = self.resolve_peer(from_chat).await?;
        let request = functions::messages::ForwardMessages {
            silent: options.disable_notification,
            background: false,
            with_my_score: false,
            drop_author: options.drop_author,
            drop_media_captions: options.remove_caption,
            noforwards: options.protect_content,
            allow_paid_floodskip: options.allow_paid_broadcast,
            from_ephemeral: options.from_ephemeral,
            from_peer,
            random_id: message_ids.iter().map(|_| random_id()).collect(),
            id: message_ids,
            to_peer,
            top_msg_id: options.message_thread_id,
            reply_to: None,
            schedule_date: options.schedule_date,
            schedule_repeat_period: None,
            send_as: None,
            quick_reply_shortcut: None,
            effect: None,
            video_timestamp: options.new_video_start_timestamp,
            allow_paid_stars: None,
            suggested_post: None,
        };
        let answer = self.invoke(&request).await?;
        Ok(self.new_messages(&answer, false).await)
    }

    /// The new messages of an answer, parsed as pyrofork's `Message._parse`
    /// does for them (`replies=1`: the replied messages are read).
    /// `business` takes the messages of business connections too.
    pub(crate) async fn new_messages(
        &self,
        answer: &enums::Updates,
        business: bool,
    ) -> Vec<Message> {
        let (list, users, chats) = match answer {
            enums::Updates::Updates(u) => (&u.updates, &u.users, &u.chats),
            enums::Updates::UpdatesCombined(u) => (&u.updates, &u.users, &u.chats),
            _ => return Vec::new(),
        };
        let users: HashMap<i64, enums::User> = users
            .iter()
            .map(|u| match u {
                enums::User::User(x) => (x.id, u.clone()),
                enums::User::UserEmpty(x) => (x.id, u.clone()),
            })
            .collect();
        let chats: HashMap<i64, enums::Chat> = chats
            .iter()
            .filter_map(|c| raw_chat_id(c).map(|id| (id, c.clone())))
            .collect();
        let mut messages = Vec::new();
        for update in list {
            let (raw, scheduled) = match update {
                enums::Update::UpdateNewMessage(u) => (&u.message, false),
                enums::Update::UpdateNewChannelMessage(u) => (&u.message, false),
                enums::Update::UpdateNewScheduledMessage(u) => (&u.message, true),
                enums::Update::UpdateBotNewBusinessMessage(u) if business => (&u.message, false),
                _ => continue,
            };
            let mut message = Message::from_raw(raw, &users, &chats);
            message.scheduled |= scheduled;
            messages.push(self.complete_message(raw, message, &users, &chats).await);
        }
        messages
    }
}
