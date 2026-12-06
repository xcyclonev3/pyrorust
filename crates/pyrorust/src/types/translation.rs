//! Texts given by Telegram's text services.

use pyrorust_tl::{enums, types};

use crate::types::MessageEntity;

fn entities(raw: &[enums::MessageEntity]) -> Vec<MessageEntity> {
    raw.iter().map(MessageEntity::from_raw).collect()
}

/// A translated text.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TranslatedText {
    /// The text (`None` when empty).
    pub text: Option<String>,
    /// Its entities (`None` without any).
    pub entities: Option<Vec<MessageEntity>>,
}

impl TranslatedText {
    /// Parses a raw `TextWithEntities`.
    pub fn from_raw(text: &enums::TextWithEntities) -> Self {
        let enums::TextWithEntities::TextWithEntities(t) = text;
        TranslatedText {
            text: Some(t.text.clone()).filter(|t| !t.is_empty()),
            entities: Some(entities(&t.entities)).filter(|e| !e.is_empty()),
        }
    }
}

/// A text with its entities.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FormattedText {
    /// The text.
    pub text: String,
    /// Its entities (`None` without any); a mentioned user is its id.
    pub entities: Option<Vec<MessageEntity>>,
}

impl FormattedText {
    /// Parses a raw `TextWithEntities`.
    pub fn from_raw(text: &enums::TextWithEntities) -> Self {
        let enums::TextWithEntities::TextWithEntities(t) = text;
        FormattedText {
            text: t.text.clone(),
            entities: Some(entities(&t.entities)).filter(|e| !e.is_empty()),
        }
    }
}

/// The transcription of a voice or video message.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TranscribedAudio {
    /// Its id.
    pub transcription_id: i64,
    /// The text (so far).
    pub text: String,
    /// More text is coming in updates.
    pub pending: bool,
    /// How many free transcriptions are left.
    pub trial_remains_num: Option<i32>,
    /// When the free transcriptions come back (Unix time).
    pub trial_remains_until_date: Option<i32>,
}

impl TranscribedAudio {
    /// Parses a raw `TranscribedAudio`.
    pub fn from_raw(r: &types::messages::TranscribedAudio) -> Self {
        TranscribedAudio {
            transcription_id: r.transcription_id,
            text: r.text.clone(),
            pending: r.pending,
            trial_remains_num: r.trial_remains_num,
            trial_remains_until_date: r.trial_remains_until_date,
        }
    }
}
