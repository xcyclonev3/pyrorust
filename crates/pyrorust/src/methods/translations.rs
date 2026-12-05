//! Translations, transcriptions, summaries and listened music (pyrofork
//! `methods/messages/translate_text.py`, `transcribe_audio.py`,
//! `summarize_message.py` and `listen_to_audio.py`).

use pyrorust_tl::{enums, functions, types};

use crate::file_id::FileType;
use crate::methods::media::input_media_from_file_id;
use crate::parser::ParseMode;
use crate::types::{FormattedText, MessageEntity, TranscribedAudio, TranslatedText};
use crate::{Client, ClientError, PeerRef, SendOptions};

/// pyrofork `MIN_LISTENED_DURATION`: shorter listens aren't reported.
pub const MIN_LISTENED_DURATION: i32 = 3;

/// What [`Client::translate_message_text`] translates (pyrofork's keyword
/// arguments): `text`, else the messages `message_ids` of `chat_id`.
#[derive(Debug, Clone, Default)]
pub struct TranslateTextOptions {
    /// The chat of the messages.
    pub chat_id: Option<PeerRef>,
    /// The messages to translate.
    pub message_ids: Option<Vec<i32>>,
    /// A text to translate instead of messages.
    pub text: Option<String>,
    /// Parse mode of the text (the client's when `None`).
    pub parse_mode: Option<ParseMode>,
    /// Entities of the text instead of parsing.
    pub entities: Option<Vec<MessageEntity>>,
    /// The tone ("formal", "neutral" or "casual"; neutral isn't sent).
    pub tone: Option<String>,
}

/// pyrofork's tone: the neutral one is the default and isn't sent, as TDLib.
fn sent_tone(tone: Option<String>) -> Option<String> {
    tone.filter(|t| !t.is_empty() && t != "neutral")
}

impl Client {
    /// Translates a text or messages (pyrofork `translate_message_text`;
    /// its single translation for a single result is a list of one).
    /// Neither a text nor a chat with messages is `InvalidArgument`.
    pub async fn translate_message_text(
        &self,
        to_language_code: &str,
        o: TranslateTextOptions,
    ) -> Result<Vec<TranslatedText>, ClientError> {
        let request = match (o.text, o.chat_id, o.message_ids) {
            (Some(text), _, _) => {
                let (text, entities) = self.parse_text(
                    &text,
                    &SendOptions {
                        parse_mode: o.parse_mode,
                        entities: o.entities.filter(|e| !e.is_empty()),
                        ..SendOptions::default()
                    },
                )?;
                functions::messages::TranslateText {
                    peer: None,
                    id: None,
                    text: Some(vec![types::TextWithEntities {
                        text,
                        entities: entities.unwrap_or_default(),
                    }
                    .into()]),
                    to_lang: to_language_code.to_owned(),
                    tone: sent_tone(o.tone),
                }
            }
            (None, Some(chat), Some(ids)) => functions::messages::TranslateText {
                peer: Some(self.resolve_peer(chat).await?),
                id: Some(ids),
                text: None,
                to_lang: to_language_code.to_owned(),
                tone: sent_tone(o.tone),
            },
            _ => {
                return Err(ClientError::InvalidArgument(
                    "Either 'text' or both 'chat_id' and 'message_ids' must be provided.",
                ))
            }
        };
        let enums::messages::TranslatedText::TranslateResult(r) = self.invoke(&request).await?;
        Ok(r.result.iter().map(TranslatedText::from_raw).collect())
    }

    /// Transcribes a voice or video message (pyrofork `transcribe_audio`).
    pub async fn transcribe_audio(
        &self,
        chat: impl Into<PeerRef>,
        message_id: i32,
    ) -> Result<TranscribedAudio, ClientError> {
        let enums::messages::TranscribedAudio::TranscribedAudio(r) = self
            .invoke(&functions::messages::TranscribeAudio {
                peer: self.resolve_peer(chat).await?,
                msg_id: message_id,
            })
            .await?;
        Ok(TranscribedAudio::from_raw(&r))
    }

    /// Summarizes a message, translated to a language if given (pyrofork
    /// `summarize_message`); the tone is sent unless neutral.
    pub async fn summarize_message(
        &self,
        chat: impl Into<PeerRef>,
        message_id: i32,
        translate_to_language_code: Option<&str>,
        tone: Option<&str>,
    ) -> Result<FormattedText, ClientError> {
        let text = self
            .invoke(&functions::messages::SummarizeText {
                peer: self.resolve_peer(chat).await?,
                id: message_id,
                to_lang: translate_to_language_code
                    .filter(|l| !l.is_empty())
                    .map(str::to_owned),
                tone: sent_tone(tone.map(str::to_owned)),
            })
            .await?;
        Ok(FormattedText::from_raw(&text))
    }

    /// Reports that the user listened to an audio for `duration` seconds
    /// (pyrofork `listen_to_audio`): a listen shorter than
    /// [`MIN_LISTENED_DURATION`] isn't reported (true). A negative duration,
    /// or a file id that isn't an audio's, is `InvalidArgument`.
    pub async fn listen_to_audio(
        &self,
        audio_file_id: &str,
        duration: i32,
    ) -> Result<bool, ClientError> {
        if duration < 0 {
            return Err(ClientError::InvalidArgument("Invalid duration specified"));
        }
        let enums::InputMedia::InputMediaDocument(audio) =
            input_media_from_file_id(audio_file_id, Some(FileType::Audio), false, None)?
        else {
            return Err(ClientError::InvalidArgument("not an audio file id"));
        };
        if duration < MIN_LISTENED_DURATION {
            return Ok(true);
        }
        self.invoke(&functions::messages::ReportMusicListen {
            id: audio.id,
            listened_duration: duration,
        })
        .await
    }
}
