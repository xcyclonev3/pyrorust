//! High-level async Telegram MTProto client for users and bots.
//!
//! The [guide](https://xcyclonev3.github.io/pyrorust/) explains how to log in, handle updates,
//! send messages and files, and migrate from pyrofork; this reference documents every type and
//! method. [`Client`] is the place to start.
//!
//! ```no_run
//! use pyrorust::{Client, ClientConfig, SendOptions};
//!
//! # async fn run() -> Result<(), pyrorust::ClientError> {
//! let mut config = ClientConfig::new("my_bot", 12345, "0123456789abcdef0123456789abcdef");
//! config.bot_token = Some("123:ABC".into());
//! let client = Client::new(config);
//! let me = client.start().await?;
//! client.send_message("me", "**Hello** from pyrorust", SendOptions::default()).await?;
//! client.stop().await;
//! # let _ = me;
//! # Ok(())
//! # }
//! ```

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod cache;
mod client;
pub mod dispatcher;
pub mod emoji;
mod error;
pub mod file_id;
pub mod filters;
pub mod helpers;
pub mod methods;
pub mod mime;
pub mod nav;
pub mod parser;
mod python_re;
mod reply;
pub mod sync;
pub mod types;
pub mod utils;

pub use client::{rpc_error, Client, ClientConfig, PeerRef, SendOptions, UpdateGate};
pub use dispatcher::{
    DeletedBusinessMessages, Dispatcher, Handler, HandlerError, HandlerPanic, RawUpdate,
    SharedError, Update,
};
pub use error::ClientError;
pub use methods::actions::{SendChatActionOptions, SendReactionOptions};
pub use methods::auth::{ConsoleLogin, LoginFuture, LoginInput, StaticLogin};
pub use methods::bots::{
    AnswerCallbackOptions, AnswerInlineQueryOptions, SendGameOptions, SendInlineBotResultOptions,
    SetBotInfoOptions, SetMySettingsOptions, VerifyOptions, REQUEST_CALLBACK_ANSWER_TIMEOUT,
};
pub use methods::bound::{CallbackEdit, CallbackEditOptions};
pub use methods::business::SetBusinessAccountProfilePhotoOptions;
pub use methods::chat_extras::GetChatEventLogOptions;
pub use methods::chat_members::GetChatMembersOptions;
pub use methods::chat_photos::{ChatPhotoMedia, SetProfilePhotoOptions};
pub use methods::chats::InputChatPermissions;
pub use methods::contacts::AddContactOptions;
pub use methods::copy::{CopyOptions, CopyReplyMarkup};
pub use methods::drafts::{SendTextMessageDraftOptions, SetChatDraftOptions};
pub use methods::effects::SendStakeDiceOptions;
pub use methods::ephemeral_messages::{
    EditEphemeralMessageCaptionOptions, EditEphemeralMessageOptions, SendEphemeralMessageOptions,
    EPHEMERAL_CALLBACK_ANSWER_TIMEOUT,
};
pub use methods::files::{download_path, DownloadOptions, FileDownload, Progress, UploadSource};
pub use methods::folders::UpdateFolderOptions;
pub use methods::forward::ForwardOptions;
pub use methods::gift_extras::{GiftTextOptions, SearchGiftsForResaleOptions};
pub use methods::gifts::{ChatGiftsFilter, GetChatGiftsOptions, SendGiftOptions};
pub use methods::history::{
    DeleteChatHistoryOptions, GetChatHistoryOptions, SearchMessagesOptions,
};
pub use methods::input_media::{EditMessageMediaOptions, SendMediaGroupOptions};
pub use methods::invite_links::{CreateChatInviteLinkOptions, EditChatInviteLinkOptions};
pub use methods::media::{
    AnimationAttributes, AudioAttributes, DocumentAttributes, InputFile, MediaKind,
    SendMediaOptions, StickerAttributes, VideoAttributes, VideoNoteAttributes, VoiceAttributes,
    VIEW_ONCE_TTL,
};
pub use methods::media_group::{CopyMediaGroupOptions, GroupCaptions, GroupSpoilers};
pub use methods::media_misc::{
    ContactAttributes, LocationAttributes, VenueAttributes, DEFAULT_DICE_EMOJI,
};
pub use methods::message_click::{ButtonRef, ClickOptions, ClickResult};
pub use methods::message_edits::EditLiveLocationOptions;
pub use methods::message_replies::MessageReply;
pub use methods::messages::{GetMessagesOptions, MessageIds};
pub use methods::payments::{
    CreateInvoiceLinkOptions, GetStarsTransactionsOptions, SendInvoiceOptions, SendPaidMediaOptions,
};
pub use methods::polls::SendPollOptions;
pub use methods::posts::MessageViewMetrics;
pub use methods::pyromod::{
    AskOptions, Asked, ListenOptions, PyromodConfig, StoppedHandler, TimeoutHandler,
    UNALLOWED_CLICK_ALERT_TEXT,
};
pub use methods::rich_messages::{SendRichMessageDraftOptions, SendRichMessageOptions};
pub use methods::search::SearchGlobalOptions;
pub use methods::stickers::{ReplaceStickerOptions, DEFAULT_STICKER_EMOJI};
pub use methods::story_posts::{EditStoryOptions, ForwardStoryOptions, SendStoryOptions};
pub use methods::text_composition::{
    ComposeRichMessageOptions, ComposeTextOptions, EditTextCompositionStyleOptions,
};
pub use methods::todo::{EditChecklistOptions, SendTodoOptions};
pub use methods::translations::{TranslateTextOptions, MIN_LISTENED_DURATION};
pub use methods::utilities::{compose, idle};
pub use methods::wallet::CreateOnRampPaymentSessionOptions;
pub use methods::web_page::SendWebPageOptions;
pub use methods::welcome_messages::WelcomeMessageOptions;
pub use methods::widgets::WidgetOptions;
pub use types::{Downloadable, MediaFile};

// The types of ClientConfig's connection fields, so that setting them needs no other crate.
pub use pyrorust_mtproto::connection::{Proxy, ProxyKind};
pub use pyrorust_mtproto::transport::TransportKind;
pub use pyrorust_session::{InitParams, Internal, InvocationError, RequestGate, RequestInfo};
