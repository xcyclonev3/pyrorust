//! Texts given by Telegram's text services (pyrofork
//! `types/messages_and_media/translated_text.py`, `transcribed_audio.py` and
//! `formatted_text.py`).

use pyrorust_tl::{enums, types};

use crate::types::MessageEntity;

fn entities(raw: &[enums::MessageEntity]) -> Vec<MessageEntity> {
    raw.iter().map(MessageEntity::from_raw).collect()
}

/// A translated text (pyrofork `TranslatedText`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TranslatedText {
    /// The text (`None` when empty).
    pub text: Option<String>,
    /// Its entities (`None` without any).
    pub entities: Option<Vec<MessageEntity>>,
}

impl TranslatedText {
    /// pyrofork `TranslatedText._parse`.
    pub fn from_raw(text: &enums::TextWithEntities) -> Self {
        let enums::TextWithEntities::TextWithEntities(t) = text;
        TranslatedText {
            text: Some(t.text.clone()).filter(|t| !t.is_empty()),
            entities: Some(entities(&t.entities)).filter(|e| !e.is_empty()),
        }
    }
}

/// A text with its entities (pyrofork `FormattedText`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FormattedText {
    /// The text.
    pub text: String,
    /// Its entities (`None` without any); a mentioned user is its id.
    pub entities: Option<Vec<MessageEntity>>,
}

impl FormattedText {
    /// pyrofork `FormattedText._parse`.
    pub fn from_raw(text: &enums::TextWithEntities) -> Self {
        let enums::TextWithEntities::TextWithEntities(t) = text;
        FormattedText {
            text: t.text.clone(),
            entities: Some(entities(&t.entities)).filter(|e| !e.is_empty()),
        }
    }
}

/// The transcription of a voice or video message (pyrofork
/// `TranscribedAudio`).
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
    /// pyrofork `TranscribedAudio._parse`.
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
