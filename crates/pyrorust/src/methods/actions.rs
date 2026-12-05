//! What the account shows it is doing in a chat (pyrofork
//! `methods/messages/send_chat_action.py`).

use pyrorust_tl::{enums, functions, types};

use crate::types::ChatAction;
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
}
