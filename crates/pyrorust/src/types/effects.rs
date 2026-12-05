//! Message effects and the stake dice game (pyrofork
//! `types/messages_and_media/available_effect.py` and
//! `stake_dice_state.py`).

use pyrorust_tl::{enums, types};

use crate::types::Sticker;

/// A message effect (pyrofork `AvailableEffect`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AvailableEffect {
    /// Its id (a message's `message_effect_id`).
    pub id: i64,
    /// Its emoji.
    pub emoji: String,
    /// The id of its sticker.
    pub effect_sticker_id: i64,
    /// Its sticker, when Telegram gave it.
    pub sticker: Option<Sticker>,
    /// Only Premium users can send it.
    pub is_premium: bool,
    /// The id of its static icon.
    pub static_icon_id: Option<i64>,
    /// The id of its animation.
    pub effect_animation_id: Option<i64>,
}

impl AvailableEffect {
    /// pyrofork `AvailableEffect._parse`, with the effect's sticker document.
    pub fn from_raw(effect: &enums::AvailableEffect, document: Option<&types::Document>) -> Self {
        let enums::AvailableEffect::AvailableEffect(e) = effect;
        AvailableEffect {
            id: e.id,
            emoji: e.emoticon.clone(),
            effect_sticker_id: e.effect_sticker_id,
            sticker: document.and_then(Sticker::from_document),
            is_premium: e.premium_required,
            static_icon_id: e.static_icon_id,
            effect_animation_id: e.effect_animation_id,
        }
    }
}

/// The state of the stake dice game (pyrofork `StakeDiceState`); without a
/// hash, the stake dice can't be sent.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StakeDiceState {
    /// The hash to send the stake dice with.
    pub state_hash: Option<String>,
    /// The previous stake, in nanograms.
    pub stake_gram_amount: Option<i64>,
    /// The current streak of wins.
    pub current_streak: Option<i32>,
    /// The prizes of the outcomes 1-6, per mille of the stake.
    pub prize_per_mille: Option<Vec<i32>>,
    /// The prize of the streak, per mille of the stake.
    pub streak_prize_per_mille: Option<i32>,
    /// How many plays are left.
    pub plays_left: Option<i32>,
}

impl StakeDiceState {
    /// pyrofork `StakeDiceState._parse`: messages.emojiGameUnavailable is
    /// a state without hash, as TDLib's.
    pub fn from_raw(info: &enums::messages::EmojiGameInfo) -> Self {
        let enums::messages::EmojiGameInfo::EmojiGameDiceInfo(i) = info else {
            return StakeDiceState::default();
        };
        // The 7 parameters are the prizes of the outcomes 1-6 and of the
        // streak (TDLib's EmojiGameInfo.cpp).
        StakeDiceState {
            state_hash: Some(i.game_hash.clone()).filter(|h| !h.is_empty()),
            stake_gram_amount: Some(i.prev_stake),
            current_streak: Some(i.current_streak),
            prize_per_mille: Some(i.params.iter().take(6).copied().collect::<Vec<_>>())
                .filter(|p| !p.is_empty()),
            streak_prize_per_mille: i.params.get(6).copied(),
            plays_left: i.plays_left,
        }
    }
}
