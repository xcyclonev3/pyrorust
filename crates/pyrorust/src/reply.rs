//! What a sent message replies to (port of pyrofork `utils.get_reply_to` and
//! `types.InputReplyToMessage.write`).

use pyrorust_tl::{enums, types};

use crate::parser::ParseMode;
use crate::types::MessageEntity;
use crate::{Client, ClientError, PeerRef, SendOptions};

/// The reply parameters of a send method, borrowed from its options.
#[derive(Default)]
pub(crate) struct ReplyParams<'a> {
    pub(crate) reply_to_message_id: Option<i32>,
    pub(crate) message_thread_id: Option<i32>,
    pub(crate) reply_to_story_id: Option<i32>,
    pub(crate) reply_to_chat_id: Option<&'a PeerRef>,
    pub(crate) reply_to_monoforum_id: Option<&'a PeerRef>,
    pub(crate) quote_text: Option<&'a str>,
    pub(crate) quote_entities: Option<&'a [MessageEntity]>,
    /// Where the quote starts in the replied message (UTF-16 units).
    pub(crate) quote_offset: Option<i32>,
    /// Parse mode of the quote (the client's when `None`).
    pub(crate) parse_mode: Option<ParseMode>,
    pub(crate) poll_option: Option<&'a [u8]>,
}

impl<'a> From<&'a SendOptions> for ReplyParams<'a> {
    fn from(o: &'a SendOptions) -> Self {
        ReplyParams {
            reply_to_message_id: o.reply_to_message_id,
            message_thread_id: o.message_thread_id,
            reply_to_story_id: o.reply_to_story_id,
            reply_to_chat_id: o.reply_to_chat_id.as_ref(),
            reply_to_monoforum_id: o.reply_to_monoforum_id.as_ref(),
            quote_text: o.quote_text.as_deref(),
            quote_entities: o.quote_entities.as_deref(),
            parse_mode: o.quote_parse_mode.or(o.parse_mode),
            poll_option: o.reply_to_poll_option.as_deref(),
            ..ReplyParams::default()
        }
    }
}

impl Client {
    /// pyrofork `utils.get_reply_to`: a monoforum reply first, then a reply
    /// to a message and/or in a thread, then a reply to a story of `chat`.
    /// A message id of 0 counts as none, as in pyrofork. An empty quote is
    /// left out (D50).
    pub(crate) async fn reply_to(
        &self,
        chat: &enums::InputPeer,
        r: ReplyParams<'_>,
    ) -> Result<Option<enums::InputReplyTo>, ClientError> {
        let nonzero = |v: Option<i32>| v.filter(|v| *v != 0);
        let message_id = nonzero(r.reply_to_message_id);
        let thread_id = nonzero(r.message_thread_id);
        if let Some(monoforum) = r.reply_to_monoforum_id {
            let peer = self.resolve_peer(monoforum.clone()).await?;
            return Ok(Some(
                types::InputReplyToMonoForum {
                    monoforum_peer_id: peer,
                }
                .into(),
            ));
        }
        if message_id.is_some() || thread_id.is_some() {
            let options = SendOptions {
                parse_mode: r.parse_mode,
                entities: r.quote_entities.map(<[MessageEntity]>::to_vec),
                ..SendOptions::default()
            };
            let (text, entities) = self.parse_text(r.quote_text.unwrap_or(""), &options)?;
            let reply_to_peer_id = match r.reply_to_chat_id {
                Some(chat) => Some(self.resolve_peer(chat.clone()).await?),
                None => None,
            };
            // pyrofork InputReplyToMessage.write: a thread alone replies to
            // its first message.
            let reply_to_msg_id = message_id.or(thread_id).unwrap_or_default();
            return Ok(Some(
                types::InputReplyToMessage {
                    reply_to_msg_id,
                    top_msg_id: thread_id,
                    reply_to_peer_id,
                    quote_text: Some(text).filter(|t| !t.is_empty()),
                    quote_entities: entities,
                    quote_offset: r.quote_offset,
                    monoforum_peer_id: None,
                    todo_item_id: None,
                    poll_option: r.poll_option.map(<[u8]>::to_vec),
                    quote_rich: None,
                }
                .into(),
            ));
        }
        Ok(nonzero(r.reply_to_story_id).map(|story_id| {
            types::InputReplyToStory {
                peer: chat.clone(),
                story_id,
            }
            .into()
        }))
    }
}
