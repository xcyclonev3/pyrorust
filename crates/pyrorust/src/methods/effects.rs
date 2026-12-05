//! Message effects, custom emoji stickers and the stake dice (pyrofork
//! `methods/messages/get_available_effects.py`,
//! `get_custom_emoji_stickers.py`, `send_stake_dice.py` and
//! `get_stake_dice_state.py`).

use std::collections::HashMap;

use pyrorust_tl::{enums, functions, types};

use crate::client::random_id;
use crate::parser::ParseMode;
use crate::reply::ReplyParams;
use crate::types::{AvailableEffect, Message, MessageEntity, StakeDiceState, Sticker};
use crate::{Client, ClientError, PeerRef};

/// Options of [`Client::send_stake_dice`] (pyrofork's keyword arguments).
#[derive(Debug, Clone, Default)]
pub struct SendStakeDiceOptions {
    /// Send silently.
    pub disable_notification: bool,
    /// Send in this forum topic / thread.
    pub message_thread_id: Option<i32>,
    /// Reply to this message.
    pub reply_to_message_id: Option<i32>,
    /// The chat of the replied message, when it is another chat.
    pub reply_to_chat_id: Option<PeerRef>,
    /// The monoforum topic to reply in.
    pub reply_to_monoforum_id: Option<PeerRef>,
    /// Quote this part of the replied message.
    pub quote_text: Option<String>,
    /// Entities of the quote instead of parsing.
    pub quote_entities: Option<Vec<MessageEntity>>,
    /// Parse mode of the quote (the client's when `None`).
    pub parse_mode: Option<ParseMode>,
    /// Protect from forwarding and saving.
    pub protect_content: bool,
    /// A message effect (private chats).
    pub message_effect_id: Option<i64>,
}

impl Client {
    /// The message effects (pyrofork `get_available_effects`), each with its
    /// sticker when Telegram gave it.
    pub async fn get_available_effects(&self) -> Result<Vec<AvailableEffect>, ClientError> {
        let enums::messages::AvailableEffects::AvailableEffects(r) = self
            .invoke(&functions::messages::GetAvailableEffects { hash: 0 })
            .await?
        else {
            return Ok(Vec::new());
        };
        let documents: HashMap<i64, &types::Document> = r
            .documents
            .iter()
            .filter_map(|d| match d {
                enums::Document::Document(d) => Some((d.id, d.as_ref())),
                enums::Document::DocumentEmpty(_) => None,
            })
            .collect();
        let mut effects = Vec::with_capacity(r.effects.len());
        for e in &r.effects {
            let enums::AvailableEffect::AvailableEffect(raw) = e;
            let mut effect =
                AvailableEffect::from_raw(e, documents.get(&raw.effect_sticker_id).copied());
            if let Some(sticker) = &mut effect.sticker {
                self.name_sticker(sticker).await;
            }
            effects.push(effect);
        }
        Ok(effects)
    }

    /// The stickers of custom emojis (pyrofork `get_custom_emoji_stickers`;
    /// its single sticker for a single id is a list of one). A document
    /// that isn't a sticker is `UnexpectedAnswer` (pyrofork: KeyError).
    pub async fn get_custom_emoji_stickers(
        &self,
        custom_emoji_ids: &[i64],
    ) -> Result<Vec<Sticker>, ClientError> {
        let documents = self
            .invoke(&functions::messages::GetCustomEmojiDocuments {
                document_id: custom_emoji_ids.to_vec(),
            })
            .await?;
        let mut stickers = documents
            .iter()
            .map(|d| match d {
                enums::Document::Document(d) => Sticker::from_document(d),
                enums::Document::DocumentEmpty(_) => None,
            })
            .map(|s| {
                s.ok_or(ClientError::UnexpectedAnswer(
                    "a custom emoji that isn't a sticker",
                ))
            })
            .collect::<Result<Vec<_>, _>>()?;
        self.name_stickers(&mut stickers).await;
        Ok(stickers)
    }

    /// The state of the stake dice game (pyrofork `get_stake_dice_state`).
    pub async fn get_stake_dice_state(&self) -> Result<StakeDiceState, ClientError> {
        let info = self
            .invoke(&functions::messages::GetEmojiGameInfo {})
            .await?;
        Ok(StakeDiceState::from_raw(&info))
    }

    /// Sends a stake dice, staking nanograms (pyrofork `send_stake_dice`),
    /// with 32 random bytes as the client's seed, as TDLib's. The new
    /// message is read as pyrofork's `Message._parse`; `None` without one.
    pub async fn send_stake_dice(
        &self,
        chat: impl Into<PeerRef>,
        state_hash: &str,
        stake_gram_amount: i64,
        o: SendStakeDiceOptions,
    ) -> Result<Option<Message>, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        let reply_to = self
            .reply_to(
                &peer,
                ReplyParams {
                    reply_to_message_id: o.reply_to_message_id,
                    message_thread_id: o.message_thread_id,
                    reply_to_chat_id: o.reply_to_chat_id.as_ref(),
                    reply_to_monoforum_id: o.reply_to_monoforum_id.as_ref(),
                    quote_text: o.quote_text.as_deref(),
                    quote_entities: o.quote_entities.as_deref(),
                    parse_mode: o.parse_mode,
                    ..ReplyParams::default()
                },
            )
            .await?;
        let mut client_seed = vec![0u8; 32];
        pyrorust_mtproto::encryption::random_bytes(&mut client_seed)
            .map_err(|_| ClientError::Io("the system gave no random bytes".into()))?;
        let updates = self
            .invoke(&functions::messages::SendMedia {
                silent: o.disable_notification,
                background: false,
                clear_draft: false,
                noforwards: o.protect_content,
                update_stickersets_order: false,
                invert_media: false,
                allow_paid_floodskip: false,
                peer,
                reply_to,
                media: types::InputMediaStakeDice {
                    game_hash: state_hash.to_owned(),
                    ton_amount: stake_gram_amount,
                    client_seed,
                }
                .into(),
                message: String::new(),
                random_id: random_id(),
                reply_markup: None,
                entities: None,
                schedule_date: None,
                schedule_repeat_period: None,
                send_as: None,
                quick_reply_shortcut: None,
                effect: o.message_effect_id,
                allow_paid_stars: None,
                suggested_post: None,
            })
            .await?;
        self.message_from_updates(&updates, false).await
    }
}
