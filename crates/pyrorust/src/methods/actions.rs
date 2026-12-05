//! What the account shows it is doing in a chat, and its reactions
//! (pyrofork `methods/messages/send_chat_action.py` and `send_reaction.py`).

use pyrorust_tl::{enums, functions, types};

use crate::methods::chat_members::{chats_by_id, users_by_id};
use crate::types::{ChatAction, MessageReactions, ReactionEmoji};
use crate::{Client, ClientError, PeerRef};

/// Options of [`Client::send_chat_action`], as pyrofork's keyword
/// arguments.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SendChatActionOptions {
    /// The thread or forum topic the action is shown in.
    pub message_thread_id: Option<i32>,
    /// Shows the action through this business connection.
    pub business_connection_id: Option<String>,
    /// The emoji of the emoji animations.
    pub emoji: Option<String>,
    /// The message with the emoji (TriggerEmojiAnimation).
    pub emoji_message_id: Option<i32>,
    /// The JSON of the interaction (TriggerEmojiAnimation): required, see
    /// D103.
    pub emoji_message_interaction: Option<String>,
}

/// Options of [`Client::send_reaction`], as pyrofork's keyword arguments.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SendReactionOptions {
    /// The message reacted to.
    pub message_id: Option<i32>,
    /// The story reacted to (when there is no `message_id`).
    pub story_id: Option<i32>,
    /// The reactions; none removes the account's reactions.
    pub emoji: Vec<ReactionEmoji>,
    /// A big reaction (messages).
    pub big: bool,
    /// Adds the reactions to the recent ones.
    pub add_to_recent: bool,
}

impl Client {
    /// Shows what the account is doing in a chat (pyrofork
    /// `send_chat_action`): uploads and history imports with a progress of
    /// 0, the emoji animations with their emoji (and message), else
    /// `InvalidArgument` before any request.
    pub async fn send_chat_action(
        &self,
        chat: impl Into<PeerRef>,
        action: ChatAction,
        options: SendChatActionOptions,
    ) -> Result<bool, ClientError> {
        use enums::SendMessageAction as A;
        let progress = 0;
        let action: A = match action {
            ChatAction::Typing => A::SendMessageTypingAction,
            ChatAction::UploadPhoto => types::SendMessageUploadPhotoAction { progress }.into(),
            ChatAction::RecordVideo => A::SendMessageRecordVideoAction,
            ChatAction::UploadVideo => types::SendMessageUploadVideoAction { progress }.into(),
            ChatAction::RecordAudio => A::SendMessageRecordAudioAction,
            ChatAction::UploadAudio => types::SendMessageUploadAudioAction { progress }.into(),
            ChatAction::UploadDocument => {
                types::SendMessageUploadDocumentAction { progress }.into()
            }
            ChatAction::FindLocation => A::SendMessageGeoLocationAction,
            ChatAction::RecordVideoNote => A::SendMessageRecordRoundAction,
            ChatAction::UploadVideoNote => types::SendMessageUploadRoundAction { progress }.into(),
            ChatAction::Playing => A::SendMessageGamePlayAction,
            ChatAction::ChooseContact => A::SendMessageChooseContactAction,
            ChatAction::Speaking => A::SpeakingInGroupCallAction,
            ChatAction::ImportHistory => types::SendMessageHistoryImportAction { progress }.into(),
            ChatAction::ChooseSticker => A::SendMessageChooseStickerAction,
            ChatAction::Cancel => A::SendMessageCancelAction,
            ChatAction::WatchEmojiAnimation => match options.emoji {
                Some(emoticon) => types::SendMessageEmojiInteractionSeen { emoticon }.into(),
                None => return Err(ClientError::InvalidArgument("Invalid Argument Provided")),
            },
            ChatAction::TriggerEmojiAnimation => {
                let (Some(emoticon), Some(msg_id)) = (options.emoji, options.emoji_message_id)
                else {
                    return Err(ClientError::InvalidArgument("Invalid Argument Provided"));
                };
                let Some(data) = options.emoji_message_interaction else {
                    return Err(ClientError::InvalidArgument(
                        "emoji_message_interaction is required (D103)",
                    ));
                };
                types::SendMessageEmojiInteraction {
                    emoticon,
                    msg_id,
                    interaction: types::DataJSON { data }.into(),
                }
                .into()
            }
        };
        let request = functions::messages::SetTyping {
            peer: self.resolve_peer(chat).await?,
            top_msg_id: options.message_thread_id,
            action,
        };
        let business = options
            .business_connection_id
            .as_deref()
            .filter(|id| !id.is_empty());
        self.invoke_through(business, &request, None).await
    }

    /// Reacts to a message or, without one, a story (pyrofork
    /// `send_reaction`): the message's reactions from the answer's
    /// updateMessageReactions (`None` without one, and for stories);
    /// `InvalidArgument` before any request with neither.
    pub async fn send_reaction(
        &self,
        chat: impl Into<PeerRef>,
        options: SendReactionOptions,
    ) -> Result<Option<MessageReactions>, ClientError> {
        if let Some(msg_id) = options.message_id {
            let reaction: Vec<enums::Reaction> =
                options.emoji.iter().map(ReactionEmoji::to_raw).collect();
            let answer = self
                .invoke(&functions::messages::SendReaction {
                    big: options.big,
                    add_to_recent: options.add_to_recent,
                    peer: self.resolve_peer(chat).await?,
                    msg_id,
                    reaction: (!reaction.is_empty()).then_some(reaction),
                })
                .await?;
            let (updates, users, chats) = match answer {
                enums::Updates::Updates(u) => (u.updates, u.users, u.chats),
                enums::Updates::UpdatesCombined(u) => (u.updates, u.users, u.chats),
                enums::Updates::UpdateShort(u) => (vec![u.update], Vec::new(), Vec::new()),
                _ => (Vec::new(), Vec::new(), Vec::new()),
            };
            let (users, chats) = (users_by_id(users), chats_by_id(chats));
            return Ok(updates.iter().find_map(|u| match u {
                enums::Update::UpdateMessageReactions(u) => {
                    Some(MessageReactions::from_raw(&u.reactions, &users, &chats))
                }
                _ => None,
            }));
        }
        let Some(story_id) = options.story_id else {
            return Err(ClientError::InvalidArgument(
                "You need to pass one of message_id!",
            ));
        };
        let reaction = match options.emoji.as_slice() {
            [] => enums::Reaction::ReactionEmpty,
            [emoji] => emoji.to_raw(),
            _ => return Err(ClientError::InvalidArgument("a story takes one reaction")),
        };
        self.invoke(&functions::stories::SendReaction {
            add_to_recent: options.add_to_recent,
            peer: self.resolve_peer(chat).await?,
            story_id,
            reaction,
        })
        .await?;
        Ok(None)
    }

    /// Deletes the reactions of a sender to a message (pyrofork
    /// `delete_message_reactions_from_sender`); true also when it had none
    /// (MESSAGE_NOT_MODIFIED, as TDLib).
    pub async fn delete_message_reactions_from_sender(
        &self,
        chat: impl Into<PeerRef>,
        message_id: i32,
        sender: impl Into<PeerRef>,
    ) -> Result<bool, ClientError> {
        let request = functions::messages::DeleteParticipantReaction {
            peer: self.resolve_peer(chat).await?,
            msg_id: message_id,
            participant: self.resolve_peer(sender).await?,
        };
        match self.invoke(&request).await {
            Ok(_) => Ok(true),
            Err(e) if e.rpc().is_some_and(|r| r.id == "MESSAGE_NOT_MODIFIED") => Ok(true),
            Err(e) => Err(e),
        }
    }

    /// Deletes the recent reactions of a sender in a chat (pyrofork
    /// `delete_all_recent_message_reactions_from_sender`).
    pub async fn delete_all_recent_message_reactions_from_sender(
        &self,
        chat: impl Into<PeerRef>,
        sender: impl Into<PeerRef>,
    ) -> Result<bool, ClientError> {
        self.invoke(&functions::messages::DeleteParticipantReactions {
            peer: self.resolve_peer(chat).await?,
            participant: self.resolve_peer(sender).await?,
        })
        .await
    }
}
