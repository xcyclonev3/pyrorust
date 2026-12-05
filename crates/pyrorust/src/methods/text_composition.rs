//! AI text composition (pyrofork `methods/messages/compose_text_with_ai.py`,
//! `fix_text_with_ai.py`, `compose_rich_message_with_ai.py` and the
//! `*_text_composition_style*.py` methods). The rich message translations and
//! `create_rich_message_with_ai` / `fix_rich_message_with_ai` are in
//! `rich_messages`.

use pyrorust_tl::{enums, functions, types};

use crate::methods::chat_members::users_by_id;
use crate::parser::ParseMode;
use crate::types::{
    FixedText, FormattedText, InputRichMessage, MessageEntity, RichMessage, TextCompositionStyle,
    TextCompositionStyleExample, TextCompositionStyleRef,
};
use crate::{Client, ClientError, SendOptions};

/// Options of [`Client::compose_text_with_ai`] (pyrofork's keyword
/// arguments).
#[derive(Debug, Clone, Default)]
pub struct ComposeTextOptions {
    /// Translate the text to this language.
    pub translate_to_language_code: Option<String>,
    /// Rewrite the text in this style.
    pub style: Option<TextCompositionStyleRef>,
    /// Add emojis.
    pub add_emojis: bool,
    /// Parse mode of the text (the client's when `None`).
    pub parse_mode: Option<ParseMode>,
    /// Entities of the text instead of parsing.
    pub entities: Option<Vec<MessageEntity>>,
}

/// Options of [`Client::compose_rich_message_with_ai`] (pyrofork's keyword
/// arguments).
#[derive(Debug, Clone, Default)]
pub struct ComposeRichMessageOptions {
    /// Translate the rich message to this language.
    pub translate_to_language_code: Option<String>,
    /// Rewrite it in this style.
    pub style: Option<TextCompositionStyleRef>,
    /// Rewrite it as this prompt asks instead of a style.
    pub custom_prompt: Option<String>,
    /// Add emojis.
    pub add_emojis: bool,
}

/// Options of [`Client::edit_text_composition_style`] (what is `None` stays).
#[derive(Debug, Clone, Default)]
pub struct EditTextCompositionStyleOptions {
    /// A new title.
    pub title: Option<String>,
    /// A new custom emoji.
    pub custom_emoji_id: Option<i64>,
    /// A new prompt.
    pub prompt: Option<String>,
    /// Show the user as the creator, or stop.
    pub show_creator: Option<bool>,
}

/// pyrofork's `[\w-]+` (ASCII): a name that can be a slug.
fn is_slug(name: &str) -> bool {
    name.bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

impl Client {
    /// pyrofork `TextCompositionStyle._get_input`: a custom prompt, else the
    /// style; a name is looked for in the user's styles (Telegram's tone,
    /// or the id of a custom one), else taken as a slug. No style is `None`
    /// when `optional`, else `InvalidArgument`.
    async fn composition_tone(
        &self,
        style: Option<&TextCompositionStyleRef>,
        custom_prompt: Option<&str>,
        optional: bool,
    ) -> Result<Option<enums::InputAiComposeTone>, ClientError> {
        if let Some(prompt) = custom_prompt.filter(|p| !p.is_empty()) {
            return Ok(Some(
                types::InputAiComposeToneSingleUse {
                    custom_prompt: prompt.to_owned(),
                }
                .into(),
            ));
        }
        let name = match style {
            Some(TextCompositionStyleRef::Style(s)) => return Ok(Some(s.to_raw())),
            Some(TextCompositionStyleRef::Name(n)) if !n.is_empty() => n,
            _ if optional => return Ok(None),
            _ => {
                return Err(ClientError::InvalidArgument(
                    "A text composition style must be specified",
                ))
            }
        };
        let tones = match self
            .invoke(&functions::aicompose::GetTones { hash: 0 })
            .await?
        {
            enums::aicompose::Tones::Tones(t) => t.tones,
            enums::aicompose::Tones::TonesNotModified => Vec::new(),
        };
        for tone in tones {
            match tone {
                enums::AiComposeTone::AiComposeToneDefault(t) if &t.tone == name => {
                    return Ok(Some(
                        types::InputAiComposeToneDefault { tone: t.tone }.into(),
                    ))
                }
                enums::AiComposeTone::AiComposeTone(t) if &t.slug == name => {
                    return Ok(Some(
                        types::InputAiComposeToneID {
                            id: t.id,
                            access_hash: t.access_hash,
                        }
                        .into(),
                    ))
                }
                _ => {}
            }
        }
        if is_slug(name) {
            return Ok(Some(
                types::InputAiComposeToneSlug { slug: name.clone() }.into(),
            ));
        }
        Err(ClientError::InvalidArgument(
            "Text composition style not found",
        ))
    }

    /// pyrofork's `composition_tone` of a method that needs a style.
    async fn required_tone(
        &self,
        style: &TextCompositionStyleRef,
    ) -> Result<enums::InputAiComposeTone, ClientError> {
        self.composition_tone(Some(style), None, false)
            .await?
            .ok_or(ClientError::InvalidArgument(
                "A text composition style must be specified",
            ))
    }

    fn text_to_compose(
        &self,
        text: &str,
        parse_mode: Option<ParseMode>,
        entities: Option<Vec<MessageEntity>>,
    ) -> Result<enums::TextWithEntities, ClientError> {
        let (text, entities) = self.parse_text(
            text,
            &SendOptions {
                parse_mode,
                entities: entities.filter(|e| !e.is_empty()),
                ..SendOptions::default()
            },
        )?;
        Ok(types::TextWithEntities {
            text,
            entities: entities.unwrap_or_default(),
        }
        .into())
    }

    /// Rewrites a text with AI: translated, in a style, with emojis
    /// (pyrofork `compose_text_with_ai`).
    pub async fn compose_text_with_ai(
        &self,
        text: &str,
        o: ComposeTextOptions,
    ) -> Result<FormattedText, ClientError> {
        let text = self.text_to_compose(text, o.parse_mode, o.entities)?;
        let tone = self.composition_tone(o.style.as_ref(), None, true).await?;
        let enums::messages::ComposedMessageWithAI::ComposedMessageWithAI(r) = self
            .invoke(&functions::messages::ComposeMessageWithAI {
                proofread: false,
                emojify: o.add_emojis,
                text,
                translate_to_lang: o.translate_to_language_code.filter(|l| !l.is_empty()),
                tone,
            })
            .await?;
        Ok(FormattedText::from_raw(&r.result_text))
    }

    /// Fixes the spelling and grammar of a text with AI (pyrofork
    /// `fix_text_with_ai`).
    pub async fn fix_text_with_ai(
        &self,
        text: &str,
        parse_mode: Option<ParseMode>,
        entities: Option<Vec<MessageEntity>>,
    ) -> Result<FixedText, ClientError> {
        let text = self.text_to_compose(text, parse_mode, entities)?;
        let enums::messages::ComposedMessageWithAI::ComposedMessageWithAI(r) = self
            .invoke(&functions::messages::ComposeMessageWithAI {
                proofread: true,
                emojify: false,
                text,
                translate_to_lang: None,
                tone: None,
            })
            .await?;
        Ok(FixedText::from_raw(&r))
    }

    /// Rewrites a rich message with AI: translated, in a style or as a
    /// prompt asks, with emojis (pyrofork `compose_rich_message_with_ai`).
    pub async fn compose_rich_message_with_ai(
        &self,
        rich_message: &InputRichMessage,
        o: ComposeRichMessageOptions,
    ) -> Result<RichMessage, ClientError> {
        let tone = self
            .composition_tone(o.style.as_ref(), o.custom_prompt.as_deref(), true)
            .await?;
        let text = rich_message.write(self, None, None).await?;
        let enums::messages::ComposedRichMessageWithAI::ComposedRichMessageWithAI(r) = self
            .invoke(&functions::messages::ComposeRichMessageWithAI {
                proofread: false,
                emojify: o.add_emojis,
                text: Some(text),
                translate_to_lang: o.translate_to_language_code.filter(|l| !l.is_empty()),
                tone,
            })
            .await?;
        Ok(RichMessage::from_raw(&r.result))
    }

    /// The user's styles of AI text composition, Telegram's and custom ones
    /// (pyrofork `get_text_composition_styles`).
    pub async fn get_text_composition_styles(
        &self,
    ) -> Result<Vec<TextCompositionStyle>, ClientError> {
        let enums::aicompose::Tones::Tones(r) = self
            .invoke(&functions::aicompose::GetTones { hash: 0 })
            .await?
        else {
            return Ok(Vec::new());
        };
        let users = users_by_id(r.users);
        let me = self.me();
        Ok(r.tones
            .iter()
            .map(|t| TextCompositionStyle::from_raw(t, &users, me.as_ref()))
            .collect())
    }

    /// A style, by name or link slug (pyrofork
    /// `search_text_composition_style`); `None` unless Telegram gives
    /// exactly one.
    pub async fn search_text_composition_style(
        &self,
        style: impl Into<TextCompositionStyleRef>,
    ) -> Result<Option<TextCompositionStyle>, ClientError> {
        let tone = self.required_tone(&style.into()).await?;
        let enums::aicompose::Tones::Tones(r) =
            self.invoke(&functions::aicompose::GetTone { tone }).await?
        else {
            return Ok(None);
        };
        let [tone] = r.tones.as_slice() else {
            return Ok(None);
        };
        let me = self.me();
        Ok(Some(TextCompositionStyle::from_raw(
            tone,
            &users_by_id(r.users.clone()),
            me.as_ref(),
        )))
    }

    /// Adds a custom style to the user's styles (pyrofork
    /// `add_text_composition_style`).
    pub async fn add_text_composition_style(
        &self,
        style: impl Into<TextCompositionStyleRef>,
    ) -> Result<bool, ClientError> {
        let tone = self.required_tone(&style.into()).await?;
        self.invoke(&functions::aicompose::SaveTone {
            tone,
            unsave: false,
        })
        .await
    }

    /// Removes a custom style from the user's styles (pyrofork
    /// `remove_text_composition_style`).
    pub async fn remove_text_composition_style(
        &self,
        style: impl Into<TextCompositionStyleRef>,
    ) -> Result<bool, ClientError> {
        let tone = self.required_tone(&style.into()).await?;
        self.invoke(&functions::aicompose::SaveTone { tone, unsave: true })
            .await
    }

    /// Makes a custom style (pyrofork `create_text_composition_style`).
    pub async fn create_text_composition_style(
        &self,
        title: &str,
        custom_emoji_id: i64,
        prompt: &str,
        show_creator: bool,
    ) -> Result<TextCompositionStyle, ClientError> {
        let tone = self
            .invoke(&functions::aicompose::CreateTone {
                display_author: show_creator,
                emoji_id: custom_emoji_id,
                title: title.to_owned(),
                prompt: prompt.to_owned(),
            })
            .await?;
        let me = self.me();
        Ok(TextCompositionStyle::from_raw(
            &tone,
            &Default::default(),
            me.as_ref(),
        ))
    }

    /// Changes a custom style the user made (pyrofork
    /// `edit_text_composition_style`).
    pub async fn edit_text_composition_style(
        &self,
        style: impl Into<TextCompositionStyleRef>,
        o: EditTextCompositionStyleOptions,
    ) -> Result<TextCompositionStyle, ClientError> {
        let tone = self.required_tone(&style.into()).await?;
        let tone = self
            .invoke(&functions::aicompose::UpdateTone {
                tone,
                display_author: o.show_creator,
                emoji_id: o.custom_emoji_id,
                title: o.title,
                prompt: o.prompt,
            })
            .await?;
        let me = self.me();
        Ok(TextCompositionStyle::from_raw(
            &tone,
            &Default::default(),
            me.as_ref(),
        ))
    }

    /// Deletes a custom style the user made (pyrofork
    /// `delete_text_composition_style`).
    pub async fn delete_text_composition_style(
        &self,
        style: impl Into<TextCompositionStyleRef>,
    ) -> Result<bool, ClientError> {
        let tone = self.required_tone(&style.into()).await?;
        self.invoke(&functions::aicompose::DeleteTone { tone })
            .await
    }

    /// An example of a style (pyrofork
    /// `get_text_composition_style_example`; 0 is the first one).
    pub async fn get_text_composition_style_example(
        &self,
        style: impl Into<TextCompositionStyleRef>,
        example_number: i32,
    ) -> Result<TextCompositionStyleExample, ClientError> {
        let tone = self.required_tone(&style.into()).await?;
        let example = self
            .invoke(&functions::aicompose::GetToneExample {
                tone,
                num: example_number,
            })
            .await?;
        Ok(TextCompositionStyleExample::from_raw(&example))
    }
}
