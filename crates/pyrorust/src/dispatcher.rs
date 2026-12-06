//! Handlers and the dispatcher.
//!
//! Every raw update is parsed (when the client knows how) and offered once to the handler groups,
//! in ascending group order: typed handlers see the parsed update, raw handlers the raw one. In a
//! group, the first handler that matches handles the update and the next group is tried; returning
//! [`HandlerError::ContinuePropagation`] lets the next handler of the same group try too, and
//! [`HandlerError::StopPropagation`] skips every later group. A handler that fails with
//! [`HandlerError::Other`] counts as having handled the update; the error goes to the error
//! handlers ([`Handler::error`]) in order until one handles it, and is logged otherwise.

use std::collections::{BTreeMap, HashMap};
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use pyrorust_tl::enums;

use crate::filters::Filter;
use crate::types::{
    BotBusinessConnection, BusinessConnectedBot, CallbackQuery, ChatJoinRequest, ChatJoinResult,
    ChatMemberUpdated, ChosenInlineResult, EphemeralMessage, GuestQuery, Identifier, InlineQuery,
    ManagedBotUpdated, Message, MessageDraftStopped, MessageReactionCountUpdated,
    MessageReactionUpdated, PendingMessage, Poll, PreCheckoutQuery, PurchasedPaidMedia,
    SharedWidgetQuery, ShippingQuery, StoryItem, TonConnectPendingDisconnect, TonConnectSession,
    TonWalletGaslessTransfersInfo, TonWalletState, User, UserSubscriptionUpdated, WidgetQuery,
};
use crate::utils::get_channel_id;
use crate::Client;

/// A raw update with the users and chats that came with it.
#[derive(Debug, Clone, PartialEq)]
pub struct RawUpdate {
    /// The update.
    pub update: enums::Update,
    /// Users by id.
    pub users: HashMap<i64, enums::User>,
    /// Chats by (raw) id.
    pub chats: HashMap<i64, enums::Chat>,
}

/// A parsed update, as typed handlers see it.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum Update {
    /// A new message (`updateNewMessage`, `updateNewChannelMessage`,
    /// `updateNewScheduledMessage`).
    NewMessage(Message),
    /// An edited message (`updateEditMessage`, `updateEditChannelMessage`).
    EditedMessage(Message),
    /// A press of an inline keyboard button (`updateBotCallbackQuery`,
    /// `updateInlineBotCallbackQuery`, `updateBusinessBotCallbackQuery`,
    /// `updateEphemeralBotCallbackQuery`).
    CallbackQuery(CallbackQuery),
    /// A query to the bot in inline mode (`updateBotInlineQuery`).
    InlineQuery(InlineQuery),
    /// An inline result a user chose (`updateBotInlineSend`).
    ChosenInlineResult(ChosenInlineResult),
    /// A member of a chat changed (`updateChatParticipant`,
    /// `updateChannelParticipant`), or a user stopped or restarted the bot
    /// (`updateBotStopped`).
    ChatMemberUpdated(Box<ChatMemberUpdated>),
    /// A request to join a chat the bot manages
    /// (`updateBotChatInviteRequester`).
    ChatJoinRequest(Box<ChatJoinRequest>),
    /// A poll's results changed, or the poll was closed
    /// (`updateMessagePoll`).
    Poll(Box<Poll>),
    /// A user's online status changed (`updateUserStatus`): a user with only
    /// its id and status fields.
    UserStatus(User),
    /// A business account connected the bot, or changed or ended its
    /// connection (`updateBotBusinessConnect`).
    BotBusinessConnection(BotBusinessConnection),
    /// A new message of a business account the bot is connected to
    /// (`updateBotNewBusinessMessage`).
    BotBusinessMessage(Message),
    /// An edited message of a business account
    /// (`updateBotEditBusinessMessage`).
    EditedBotBusinessMessage(Message),
    /// Deleted messages of a business account
    /// (`updateBotDeleteBusinessMessage`).
    DeletedBotBusinessMessages(DeletedBusinessMessages),
    /// A new ephemeral message (`updateNewEphemeralMessage`).
    EphemeralMessage(Box<EphemeralMessage>),
    /// An edited ephemeral message (`updateEditEphemeralMessage`).
    EditedEphemeralMessage(Box<EphemeralMessage>),
    /// Deleted ephemeral (or welcome) messages of a chat, with only their id
    /// and chat (`updateDeleteEphemeralMessages`).
    DeletedEphemeralMessages(Vec<EphemeralMessage>),
    /// A shipping query of an invoice (`updateBotShippingQuery`).
    ShippingQuery(Box<ShippingQuery>),
    /// A pre-checkout query of an invoice (`updateBotPrecheckoutQuery`).
    PreCheckoutQuery(Box<PreCheckoutQuery>),
    /// Paid media of the bot was bought (`updateBotPurchasedPaidMedia`).
    PurchasedPaidMedia(Box<PurchasedPaidMedia>),
    /// A story was posted, edited or deleted: read with requests, by [`Client::parse_update`].
    Story(Box<StoryItem>),
    /// A business bot was connected to the account
    /// (`updateNewBotConnection`).
    BusinessConnectedBot(Box<BusinessConnectedBot>),
    /// The account's TON wallet changed (`updateWalletState`).
    TonWalletState(Box<TonWalletState>),
    /// The wallet's gasless transfers changed (`updateWalletGaslessInfo`).
    TonWalletGaslessTransfersInfo(Box<TonWalletGaslessTransfersInfo>),
    /// A TON Connect session was created or changed
    /// (`updateWalletTonConnectSession`).
    TonConnectSession(Box<TonConnectSession>),
    /// TON Connect sessions are about to be closed
    /// (`updateWalletTonConnectPendingDisconnect`).
    TonConnectPendingDisconnect(TonConnectPendingDisconnect),
    /// A query of a widget of a message (`updateBotWidgetQuery`,
    /// `updateInlineBotWidgetQuery`).
    WidgetQuery(Box<WidgetQuery>),
    /// A query of a shared widget (`updateBotWidgetCopyQuery`).
    SharedWidgetQuery(Box<SharedWidgetQuery>),
    /// A user changed its reactions to a message
    /// (`updateBotMessageReaction`).
    MessageReactionUpdated(Box<MessageReactionUpdated>),
    /// The anonymous reactions to a message changed
    /// (`updateBotMessageReactions`).
    MessageReactionCountUpdated(Box<MessageReactionCountUpdated>),
    /// A guard bot decided about joining a chat
    /// (`updateJoinChatWebViewDecision`).
    ChatJoinResult(Box<ChatJoinResult>),
    /// A user's subscription to the bot changed
    /// (`updateBotStarsSubscription`).
    UserSubscriptionUpdated(Box<UserSubscriptionUpdated>),
    /// A bot managed by the bot was created or changed
    /// (`updateManagedBot`).
    ManagedBotUpdated(Box<ManagedBotUpdated>),
    /// A user writes a message draft to the bot (`updateUserTyping` with a
    /// draft action; the other actions reach raw handlers only).
    PendingMessage(Box<PendingMessage>),
    /// A user stopped a message draft (`updateUserTyping`).
    MessageDraftStopped(Box<MessageDraftStopped>),
    /// A query of the bot in guest mode (`updateBotGuestChatQuery`).
    GuestQuery(Box<GuestQuery>),
    /// Deleted messages.
    DeletedMessages {
        /// Message ids.
        ids: Vec<i32>,
        /// The channel's peer id, for channel messages.
        channel_id: Option<i64>,
    },
}

/// Messages deleted in a chat of a business account.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeletedBusinessMessages {
    /// The business connection they came through.
    pub business_connection_id: String,
    /// The chat they were deleted in.
    pub chat_id: i64,
    /// Their ids.
    pub ids: Vec<i32>,
}

/// A business message: its connection set.
fn business_message(
    message: &enums::Message,
    connection_id: &str,
    users: &HashMap<i64, enums::User>,
    chats: &HashMap<i64, enums::Chat>,
) -> Message {
    let mut message = Message::from_raw(message, users, chats);
    message.business_connection_id = Some(connection_id.to_string());
    message
}

impl Update {
    /// Parses a raw update; `None` when only raw handlers can see it.
    pub fn parse(raw: &RawUpdate) -> Option<Update> {
        use enums::Update as U;
        let (users, chats) = (&raw.users, &raw.chats);
        Some(match &raw.update {
            U::UpdateNewMessage(u) => {
                Update::NewMessage(Message::from_raw(&u.message, users, chats))
            }
            U::UpdateNewChannelMessage(u) => {
                Update::NewMessage(Message::from_raw(&u.message, users, chats))
            }
            U::UpdateNewScheduledMessage(u) => {
                let mut message = Message::from_raw(&u.message, users, chats);
                message.scheduled = true;
                Update::NewMessage(message)
            }
            U::UpdateEditMessage(u) => {
                Update::EditedMessage(Message::from_raw(&u.message, users, chats))
            }
            U::UpdateEditChannelMessage(u) => {
                Update::EditedMessage(Message::from_raw(&u.message, users, chats))
            }
            U::UpdateDeleteMessages(u) => Update::DeletedMessages {
                ids: u.messages.clone(),
                channel_id: None,
            },
            U::UpdateDeleteChannelMessages(u) => Update::DeletedMessages {
                ids: u.messages.clone(),
                channel_id: Some(get_channel_id(u.channel_id)),
            },
            U::UpdateUserStatus(u) => Update::UserStatus(User::from_status_update(u)),
            U::UpdateBotInlineQuery(q) => Update::InlineQuery(InlineQuery::from_raw(q, users)),
            U::UpdateBotInlineSend(r) => {
                Update::ChosenInlineResult(ChosenInlineResult::from_raw(r, users))
            }
            U::UpdateChatParticipant(u) => Update::ChatMemberUpdated(Box::new(
                ChatMemberUpdated::from_chat_participant(u, users, chats),
            )),
            U::UpdateChannelParticipant(u) => Update::ChatMemberUpdated(Box::new(
                ChatMemberUpdated::from_channel_participant(u, users, chats),
            )),
            U::UpdateBotStopped(u) => {
                Update::ChatMemberUpdated(Box::new(ChatMemberUpdated::from_bot_stopped(u, users)))
            }
            U::UpdateMessagePoll(u) => Update::Poll(Box::new(Poll::from_update(u, users))),
            U::UpdateBotChatInviteRequester(u) => {
                Update::ChatJoinRequest(Box::new(ChatJoinRequest::from_raw(u, users, chats)))
            }
            U::UpdateBotNewBusinessMessage(u) => Update::BotBusinessMessage(business_message(
                &u.message,
                &u.connection_id,
                users,
                chats,
            )),
            U::UpdateBotEditBusinessMessage(u) => Update::EditedBotBusinessMessage(
                business_message(&u.message, &u.connection_id, users, chats),
            ),
            U::UpdateBotDeleteBusinessMessage(u) => {
                Update::DeletedBotBusinessMessages(DeletedBusinessMessages {
                    business_connection_id: u.connection_id.clone(),
                    chat_id: crate::utils::peer_id(&u.peer),
                    ids: u.messages.clone(),
                })
            }
            U::UpdateBotBusinessConnect(u) => {
                Update::BotBusinessConnection(BotBusinessConnection::from_raw(&u.connection, users))
            }
            // The message of a bot's query is read by the client (Client::parse_update).
            U::UpdateBotCallbackQuery(q) => Update::CallbackQuery(CallbackQuery {
                id: q.query_id,
                from_user: users.get(&q.user_id).and_then(User::from_raw),
                chat_instance: Some(q.chat_instance),
                data: q.data.clone(),
                game_short_name: q.game_short_name.clone(),
                ..CallbackQuery::default()
            }),
            U::UpdateInlineBotCallbackQuery(q) => Update::CallbackQuery(CallbackQuery {
                id: q.query_id,
                from_user: users.get(&q.user_id).and_then(User::from_raw),
                chat_instance: Some(q.chat_instance),
                inline_message_id: Some(crate::types::pack_inline_message_id(&q.msg_id)),
                data: q.data.clone(),
                game_short_name: q.game_short_name.clone(),
                ..CallbackQuery::default()
            }),
            U::UpdateBusinessBotCallbackQuery(q) => Update::CallbackQuery(CallbackQuery {
                id: q.query_id,
                from_user: users.get(&q.user_id).and_then(User::from_raw),
                chat_instance: Some(q.chat_instance),
                message: Some(Box::new(Message::from_raw(
                    &q.message,
                    users,
                    &HashMap::new(),
                ))),
                data: q.data.clone(),
                ..CallbackQuery::default()
            }),
            // Queries of ephemeral messages that can't be parsed (no chat) are dropped, as TDLib
            // does.
            U::UpdateEphemeralBotCallbackQuery(q) => Update::CallbackQuery(CallbackQuery {
                id: q.query_id,
                from_user: users.get(&q.user_id).and_then(User::from_raw),
                chat_instance: q.chat_instance,
                data: Some(q.data.clone()),
                ephemeral_message: Some(Box::new(EphemeralMessage::from_raw(
                    &q.message, users, chats,
                )?)),
                ..CallbackQuery::default()
            }),
            // Welcome templates and messages without a chat are dropped.
            U::UpdateNewEphemeralMessage(u) => Update::EphemeralMessage(Box::new(
                EphemeralMessage::from_raw(&u.message, users, chats)?,
            )),
            U::UpdateEditEphemeralMessage(u) => Update::EditedEphemeralMessage(Box::new(
                EphemeralMessage::from_raw(&u.message, users, chats)?,
            )),
            U::UpdateDeleteEphemeralMessages(u) => {
                let chat = EphemeralMessage::parse_chat(&u.peer, users, chats);
                Update::DeletedEphemeralMessages(
                    u.ids
                        .iter()
                        .map(|id| EphemeralMessage::deleted(*id, chat.clone()))
                        .collect(),
                )
            }
            U::UpdateBotShippingQuery(q) => {
                Update::ShippingQuery(Box::new(ShippingQuery::from_raw(q, users)))
            }
            U::UpdateBotPrecheckoutQuery(q) => {
                Update::PreCheckoutQuery(Box::new(PreCheckoutQuery::from_raw(q, users)))
            }
            U::UpdateBotPurchasedPaidMedia(u) => {
                Update::PurchasedPaidMedia(Box::new(PurchasedPaidMedia::from_raw(u, users)))
            }
            U::UpdateNewBotConnection(u) => {
                Update::BusinessConnectedBot(Box::new(BusinessConnectedBot::from_raw(u, users)))
            }
            U::UpdateBotWidgetQuery(u) => {
                Update::WidgetQuery(Box::new(WidgetQuery::from_raw(u, users, chats)))
            }
            U::UpdateInlineBotWidgetQuery(u) => {
                Update::WidgetQuery(Box::new(WidgetQuery::from_inline(u, users)))
            }
            U::UpdateBotWidgetCopyQuery(u) => {
                Update::SharedWidgetQuery(Box::new(SharedWidgetQuery::from_raw(u, users)))
            }
            U::UpdateBotMessageReaction(u) => Update::MessageReactionUpdated(Box::new(
                MessageReactionUpdated::from_raw(u, users, chats)?,
            )),
            U::UpdateBotMessageReactions(u) => Update::MessageReactionCountUpdated(Box::new(
                MessageReactionCountUpdated::from_raw(u, users, chats)?,
            )),
            U::UpdateJoinChatWebViewDecision(u) => {
                Update::ChatJoinResult(Box::new(ChatJoinResult::from_raw(u, users, chats)))
            }
            U::UpdateBotStarsSubscription(u) => Update::UserSubscriptionUpdated(Box::new(
                UserSubscriptionUpdated::from_raw(u, users),
            )),
            U::UpdateManagedBot(u) => {
                Update::ManagedBotUpdated(Box::new(ManagedBotUpdated::from_raw(u, users)))
            }
            U::UpdateUserTyping(u) => match PendingMessage::from_raw(u, users) {
                Some(m) => Update::PendingMessage(Box::new(m)),
                None => {
                    Update::MessageDraftStopped(Box::new(MessageDraftStopped::from_raw(u, users)?))
                }
            },
            U::UpdateBotGuestChatQuery(u) => {
                Update::GuestQuery(Box::new(GuestQuery::from_raw(u, users, chats)))
            }
            U::UpdateWalletState(u) => {
                Update::TonWalletState(Box::new(TonWalletState::from_raw(&u.state)))
            }
            U::UpdateWalletGaslessInfo(u) => Update::TonWalletGaslessTransfersInfo(Box::new(
                TonWalletGaslessTransfersInfo::from_raw(u),
            )),
            U::UpdateWalletTonConnectSession(u) => {
                Update::TonConnectSession(Box::new(TonConnectSession::from_raw(&u.session)))
            }
            U::UpdateWalletTonConnectPendingDisconnect(u) => {
                Update::TonConnectPendingDisconnect(TonConnectPendingDisconnect {
                    session_ids: u.session_ids.clone(),
                })
            }
            _ => return None,
        })
    }
}

/// How a handler ends (`Ok(())` handles the update for its group).
#[derive(Debug, thiserror::Error)]
pub enum HandlerError {
    /// Stop: no later group sees the update.
    #[error("stop propagation")]
    StopPropagation,
    /// Let the next handler of the same group try too.
    #[error("continue propagation")]
    ContinuePropagation,
    /// The handler failed.
    #[error(transparent)]
    Other(Box<dyn std::error::Error + Send + Sync>),
}

impl HandlerError {
    /// Wraps any error as [`HandlerError::Other`].
    pub fn other(error: impl std::error::Error + Send + Sync + 'static) -> HandlerError {
        HandlerError::Other(Box::new(error))
    }
}

impl From<crate::ClientError> for HandlerError {
    fn from(error: crate::ClientError) -> Self {
        HandlerError::other(error)
    }
}

/// A handler, filter or error handler that panicked, as the error handlers get it: the panic is
/// caught, so the update goes on to the next group and the client keeps handling updates.
#[derive(Debug, thiserror::Error)]
#[error("handler panicked: {0}")]
pub struct HandlerPanic(pub String);

/// The message of a panic payload.
pub(crate) fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        (*s).to_string()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "a panic without a message".to_string()
    }
}

/// Runs `future`, catching a panic of any of its polls as `Err` with the panic's message.
pub(crate) async fn catch_panic<F: Future>(future: F) -> Result<F::Output, String> {
    let mut future = std::pin::pin!(future);
    std::future::poll_fn(move |cx| {
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| future.as_mut().poll(cx))) {
            Ok(std::task::Poll::Ready(output)) => std::task::Poll::Ready(Ok(output)),
            Ok(std::task::Poll::Pending) => std::task::Poll::Pending,
            Err(payload) => std::task::Poll::Ready(Err(panic_message(&*payload))),
        }
    })
    .await
}

type BoxFuture = Pin<Box<dyn Future<Output = Result<(), HandlerError>> + Send>>;
type Callback<T> = Arc<dyn Fn(Client, T) -> BoxFuture + Send + Sync>;

/// The error a handler failed with, as error handlers get it.
pub type SharedError = Arc<dyn std::error::Error + Send + Sync>;
type ErrorCallback = Arc<
    dyn Fn(Client, Update, SharedError) -> Pin<Box<dyn Future<Output = bool> + Send>> + Send + Sync,
>;
type DisconnectCallback =
    Arc<dyn Fn(Client) -> Pin<Box<dyn Future<Output = ()> + Send>> + Send + Sync>;

/// A handler.
#[derive(Clone)]
#[non_exhaustive]
pub enum Handler {
    /// New messages.
    Message(Callback<Message>, Option<Filter>),
    /// Edited messages (`EditedMessageHandler`).
    EditedMessage(Callback<Message>, Option<Filter>),
    /// Deleted messages: their ids, and the channel for channel messages
    /// (`DeletedMessagesHandler`).
    DeletedMessages(Callback<(Vec<i32>, Option<i64>)>),
    /// Callback queries (`CallbackQueryHandler`).
    CallbackQuery(Callback<CallbackQuery>, Option<Filter<CallbackQuery>>),
    /// Inline queries (`InlineQueryHandler`).
    InlineQuery(Callback<InlineQuery>, Option<Filter<InlineQuery>>),
    /// Chosen inline results (`ChosenInlineResultHandler`).
    ChosenInlineResult(
        Callback<ChosenInlineResult>,
        Option<Filter<ChosenInlineResult>>,
    ),
    /// Chat member changes (`ChatMemberUpdatedHandler`).
    ChatMemberUpdated(
        Callback<ChatMemberUpdated>,
        Option<Filter<ChatMemberUpdated>>,
    ),
    /// Join requests (`ChatJoinRequestHandler`).
    ChatJoinRequest(Callback<ChatJoinRequest>, Option<Filter<ChatJoinRequest>>),
    /// Poll updates (`PollHandler`).
    Poll(Callback<Poll>, Option<Filter<Poll>>),
    /// Online status changes (`UserStatusHandler`).
    UserStatus(Callback<User>, Option<Filter<User>>),
    /// New messages of business accounts (`BotBusinessMessageHandler`).
    BotBusinessMessage(Callback<Message>, Option<Filter>),
    /// Edited messages of business accounts
    /// (`EditedBotBusinessMessageHandler`).
    EditedBotBusinessMessage(Callback<Message>, Option<Filter>),
    /// Deleted messages of business accounts
    /// (`DeletedBotBusinessMessagesHandler`).
    DeletedBotBusinessMessages(Callback<DeletedBusinessMessages>),
    /// New ephemeral messages (`EphemeralMessageHandler`).
    EphemeralMessage(Callback<EphemeralMessage>, Option<Filter<EphemeralMessage>>),
    /// Edited ephemeral messages (`EditedEphemeralMessageHandler`).
    EditedEphemeralMessage(Callback<EphemeralMessage>, Option<Filter<EphemeralMessage>>),
    /// Deleted ephemeral messages (`DeletedEphemeralMessagesHandler`): called
    /// when at least one of them passes the filter.
    DeletedEphemeralMessages(
        Callback<Vec<EphemeralMessage>>,
        Option<Filter<EphemeralMessage>>,
    ),
    /// Business connections of the bot (`BotBusinessConnectHandler`).
    BotBusinessConnect(
        Callback<BotBusinessConnection>,
        Option<Filter<BotBusinessConnection>>,
    ),
    /// Shipping queries (`ShippingQueryHandler`).
    ShippingQuery(Callback<ShippingQuery>, Option<Filter<ShippingQuery>>),
    /// Pre-checkout queries (`PreCheckoutQueryHandler`).
    PreCheckoutQuery(Callback<PreCheckoutQuery>, Option<Filter<PreCheckoutQuery>>),
    /// Bought paid media (`PurchasedPaidMediaHandler`).
    PurchasedPaidMedia(
        Callback<PurchasedPaidMedia>,
        Option<Filter<PurchasedPaidMedia>>,
    ),
    /// Business bots connected to the account
    /// (`BusinessConnectedBotHandler`).
    BusinessConnectedBot(
        Callback<BusinessConnectedBot>,
        Option<Filter<BusinessConnectedBot>>,
    ),
    /// Stories (`StoryHandler`).
    Story(Callback<StoryItem>, Option<Filter<StoryItem>>),
    /// Queries of widgets of messages (`WidgetQueryHandler`).
    WidgetQuery(Callback<WidgetQuery>, Option<Filter<WidgetQuery>>),
    /// Queries of shared widgets (`SharedWidgetQueryHandler`).
    SharedWidgetQuery(
        Callback<SharedWidgetQuery>,
        Option<Filter<SharedWidgetQuery>>,
    ),
    /// Changes of a user's reactions (`MessageReactionUpdatedHandler`).
    MessageReactionUpdated(
        Callback<MessageReactionUpdated>,
        Option<Filter<MessageReactionUpdated>>,
    ),
    /// Changes of anonymous reactions
    /// (`MessageReactionCountUpdatedHandler`).
    MessageReactionCountUpdated(
        Callback<MessageReactionCountUpdated>,
        Option<Filter<MessageReactionCountUpdated>>,
    ),
    /// Decisions of guard bots (`ChatJoinResultHandler`).
    ChatJoinResult(Callback<ChatJoinResult>, Option<Filter<ChatJoinResult>>),
    /// Changes of users' subscriptions (`UserSubscriptionUpdatedHandler`).
    UserSubscriptionUpdated(
        Callback<UserSubscriptionUpdated>,
        Option<Filter<UserSubscriptionUpdated>>,
    ),
    /// Created or changed managed bots (`ManagedBotUpdatedHandler`).
    ManagedBotUpdated(
        Callback<ManagedBotUpdated>,
        Option<Filter<ManagedBotUpdated>>,
    ),
    /// Message drafts (`PendingMessageHandler`).
    PendingMessage(Callback<PendingMessage>, Option<Filter<PendingMessage>>),
    /// Stopped message drafts (`MessageDraftStoppedHandler`).
    MessageDraftStopped(
        Callback<MessageDraftStopped>,
        Option<Filter<MessageDraftStopped>>,
    ),
    /// Guest queries (`GuestQueryHandler`).
    GuestQuery(Callback<GuestQuery>, Option<Filter<GuestQuery>>),
    /// Changes of the TON wallet (`TonWalletStateHandler`).
    TonWalletState(Callback<TonWalletState>, Option<Filter<TonWalletState>>),
    /// Changes of the gasless transfers
    /// (`TonWalletGaslessTransfersInfoHandler`).
    TonWalletGaslessTransfersInfo(
        Callback<TonWalletGaslessTransfersInfo>,
        Option<Filter<TonWalletGaslessTransfersInfo>>,
    ),
    /// TON Connect sessions (`TonConnectSessionHandler`).
    TonConnectSession(
        Callback<TonConnectSession>,
        Option<Filter<TonConnectSession>>,
    ),
    /// TON Connect sessions about to be closed
    /// (`TonConnectPendingDisconnectHandler`).
    TonConnectPendingDisconnect(
        Callback<TonConnectPendingDisconnect>,
        Option<Filter<TonConnectPendingDisconnect>>,
    ),
    /// Every update, raw (`RawUpdateHandler`).
    RawUpdate(Callback<RawUpdate>),
    /// Errors of the other handlers (`ErrorHandler`): returns whether it handled the error.
    Error(ErrorCallback),
    /// The connection to Telegram was lost or closed (`DisconnectHandler`).
    Disconnect(DisconnectCallback),
}

impl std::fmt::Debug for Handler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Handler::Message(..) => "Handler::Message",
            Handler::EditedMessage(..) => "Handler::EditedMessage",
            Handler::DeletedMessages(..) => "Handler::DeletedMessages",
            Handler::CallbackQuery(..) => "Handler::CallbackQuery",
            Handler::InlineQuery(..) => "Handler::InlineQuery",
            Handler::ChosenInlineResult(..) => "Handler::ChosenInlineResult",
            Handler::ChatMemberUpdated(..) => "Handler::ChatMemberUpdated",
            Handler::ChatJoinRequest(..) => "Handler::ChatJoinRequest",
            Handler::Poll(..) => "Handler::Poll",
            Handler::UserStatus(..) => "Handler::UserStatus",
            Handler::BotBusinessMessage(..) => "Handler::BotBusinessMessage",
            Handler::EditedBotBusinessMessage(..) => "Handler::EditedBotBusinessMessage",
            Handler::DeletedBotBusinessMessages(..) => "Handler::DeletedBotBusinessMessages",
            Handler::EphemeralMessage(..) => "Handler::EphemeralMessage",
            Handler::EditedEphemeralMessage(..) => "Handler::EditedEphemeralMessage",
            Handler::DeletedEphemeralMessages(..) => "Handler::DeletedEphemeralMessages",
            Handler::BotBusinessConnect(..) => "Handler::BotBusinessConnect",
            Handler::ShippingQuery(..) => "Handler::ShippingQuery",
            Handler::PreCheckoutQuery(..) => "Handler::PreCheckoutQuery",
            Handler::PurchasedPaidMedia(..) => "Handler::PurchasedPaidMedia",
            Handler::BusinessConnectedBot(..) => "Handler::BusinessConnectedBot",
            Handler::Story(..) => "Handler::Story",
            Handler::WidgetQuery(..) => "Handler::WidgetQuery",
            Handler::SharedWidgetQuery(..) => "Handler::SharedWidgetQuery",
            Handler::MessageReactionUpdated(..) => "Handler::MessageReactionUpdated",
            Handler::MessageReactionCountUpdated(..) => "Handler::MessageReactionCountUpdated",
            Handler::ChatJoinResult(..) => "Handler::ChatJoinResult",
            Handler::UserSubscriptionUpdated(..) => "Handler::UserSubscriptionUpdated",
            Handler::ManagedBotUpdated(..) => "Handler::ManagedBotUpdated",
            Handler::PendingMessage(..) => "Handler::PendingMessage",
            Handler::MessageDraftStopped(..) => "Handler::MessageDraftStopped",
            Handler::GuestQuery(..) => "Handler::GuestQuery",
            Handler::TonWalletState(..) => "Handler::TonWalletState",
            Handler::TonWalletGaslessTransfersInfo(..) => "Handler::TonWalletGaslessTransfersInfo",
            Handler::TonConnectSession(..) => "Handler::TonConnectSession",
            Handler::TonConnectPendingDisconnect(..) => "Handler::TonConnectPendingDisconnect",
            Handler::RawUpdate(..) => "Handler::RawUpdate",
            Handler::Error(..) => "Handler::Error",
            Handler::Disconnect(..) => "Handler::Disconnect",
        })
    }
}

impl Handler {
    /// A new-message handler.
    pub fn message<F, Fut>(callback: F, filter: Option<Filter>) -> Handler
    where
        F: Fn(Client, Message) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), HandlerError>> + Send + 'static,
    {
        Handler::Message(Arc::new(move |c, m| Box::pin(callback(c, m))), filter)
    }

    /// An edited-message handler.
    pub fn edited_message<F, Fut>(callback: F, filter: Option<Filter>) -> Handler
    where
        F: Fn(Client, Message) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), HandlerError>> + Send + 'static,
    {
        Handler::EditedMessage(Arc::new(move |c, m| Box::pin(callback(c, m))), filter)
    }

    /// A deleted-messages handler.
    pub fn deleted_messages<F, Fut>(callback: F) -> Handler
    where
        F: Fn(Client, (Vec<i32>, Option<i64>)) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), HandlerError>> + Send + 'static,
    {
        Handler::DeletedMessages(Arc::new(move |c, m| Box::pin(callback(c, m))))
    }

    /// A callback query handler.
    pub fn callback_query<F, Fut>(callback: F, filter: Option<Filter<CallbackQuery>>) -> Handler
    where
        F: Fn(Client, CallbackQuery) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), HandlerError>> + Send + 'static,
    {
        Handler::CallbackQuery(Arc::new(move |c, q| Box::pin(callback(c, q))), filter)
    }

    /// An inline query handler.
    pub fn inline_query<F, Fut>(callback: F, filter: Option<Filter<InlineQuery>>) -> Handler
    where
        F: Fn(Client, InlineQuery) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), HandlerError>> + Send + 'static,
    {
        Handler::InlineQuery(Arc::new(move |c, q| Box::pin(callback(c, q))), filter)
    }

    /// A chosen inline result handler.
    pub fn chosen_inline_result<F, Fut>(
        callback: F,
        filter: Option<Filter<ChosenInlineResult>>,
    ) -> Handler
    where
        F: Fn(Client, ChosenInlineResult) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), HandlerError>> + Send + 'static,
    {
        Handler::ChosenInlineResult(Arc::new(move |c, r| Box::pin(callback(c, r))), filter)
    }

    /// A chat member updated handler.
    pub fn chat_member_updated<F, Fut>(
        callback: F,
        filter: Option<Filter<ChatMemberUpdated>>,
    ) -> Handler
    where
        F: Fn(Client, ChatMemberUpdated) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), HandlerError>> + Send + 'static,
    {
        Handler::ChatMemberUpdated(Arc::new(move |c, u| Box::pin(callback(c, u))), filter)
    }

    /// A poll handler.
    pub fn poll<F, Fut>(callback: F, filter: Option<Filter<Poll>>) -> Handler
    where
        F: Fn(Client, Poll) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), HandlerError>> + Send + 'static,
    {
        Handler::Poll(Arc::new(move |c, p| Box::pin(callback(c, p))), filter)
    }

    /// A chat join request handler.
    pub fn chat_join_request<F, Fut>(
        callback: F,
        filter: Option<Filter<ChatJoinRequest>>,
    ) -> Handler
    where
        F: Fn(Client, ChatJoinRequest) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), HandlerError>> + Send + 'static,
    {
        Handler::ChatJoinRequest(Arc::new(move |c, r| Box::pin(callback(c, r))), filter)
    }

    /// A user status handler.
    pub fn user_status<F, Fut>(callback: F, filter: Option<Filter<User>>) -> Handler
    where
        F: Fn(Client, User) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), HandlerError>> + Send + 'static,
    {
        Handler::UserStatus(Arc::new(move |c, u| Box::pin(callback(c, u))), filter)
    }

    /// A handler of new business messages.
    pub fn bot_business_message<F, Fut>(callback: F, filter: Option<Filter>) -> Handler
    where
        F: Fn(Client, Message) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), HandlerError>> + Send + 'static,
    {
        Handler::BotBusinessMessage(Arc::new(move |c, m| Box::pin(callback(c, m))), filter)
    }

    /// A handler of edited business messages.
    pub fn edited_bot_business_message<F, Fut>(callback: F, filter: Option<Filter>) -> Handler
    where
        F: Fn(Client, Message) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), HandlerError>> + Send + 'static,
    {
        Handler::EditedBotBusinessMessage(Arc::new(move |c, m| Box::pin(callback(c, m))), filter)
    }

    /// A handler of deleted business messages.
    pub fn deleted_bot_business_messages<F, Fut>(callback: F) -> Handler
    where
        F: Fn(Client, DeletedBusinessMessages) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), HandlerError>> + Send + 'static,
    {
        Handler::DeletedBotBusinessMessages(Arc::new(move |c, d| Box::pin(callback(c, d))))
    }

    /// A business connection handler.
    pub fn bot_business_connect<F, Fut>(
        callback: F,
        filter: Option<Filter<BotBusinessConnection>>,
    ) -> Handler
    where
        F: Fn(Client, BotBusinessConnection) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), HandlerError>> + Send + 'static,
    {
        Handler::BotBusinessConnect(Arc::new(move |c, b| Box::pin(callback(c, b))), filter)
    }

    /// A shipping query handler.
    pub fn shipping_query<F, Fut>(callback: F, filter: Option<Filter<ShippingQuery>>) -> Handler
    where
        F: Fn(Client, ShippingQuery) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), HandlerError>> + Send + 'static,
    {
        Handler::ShippingQuery(Arc::new(move |c, q| Box::pin(callback(c, q))), filter)
    }

    /// A pre-checkout query handler.
    pub fn pre_checkout_query<F, Fut>(
        callback: F,
        filter: Option<Filter<PreCheckoutQuery>>,
    ) -> Handler
    where
        F: Fn(Client, PreCheckoutQuery) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), HandlerError>> + Send + 'static,
    {
        Handler::PreCheckoutQuery(Arc::new(move |c, q| Box::pin(callback(c, q))), filter)
    }

    /// A story handler.
    pub fn story<F, Fut>(callback: F, filter: Option<Filter<StoryItem>>) -> Handler
    where
        F: Fn(Client, StoryItem) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), HandlerError>> + Send + 'static,
    {
        Handler::Story(Arc::new(move |c, s| Box::pin(callback(c, s))), filter)
    }

    /// A handler of bought paid media.
    pub fn purchased_paid_media<F, Fut>(
        callback: F,
        filter: Option<Filter<PurchasedPaidMedia>>,
    ) -> Handler
    where
        F: Fn(Client, PurchasedPaidMedia) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), HandlerError>> + Send + 'static,
    {
        Handler::PurchasedPaidMedia(Arc::new(move |c, p| Box::pin(callback(c, p))), filter)
    }

    /// A handler of queries of widgets of messages.
    pub fn widget_query<F, Fut>(callback: F, filter: Option<Filter<WidgetQuery>>) -> Handler
    where
        F: Fn(Client, WidgetQuery) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), HandlerError>> + Send + 'static,
    {
        Handler::WidgetQuery(Arc::new(move |c, q| Box::pin(callback(c, q))), filter)
    }

    /// A handler of queries of shared widgets.
    pub fn shared_widget_query<F, Fut>(
        callback: F,
        filter: Option<Filter<SharedWidgetQuery>>,
    ) -> Handler
    where
        F: Fn(Client, SharedWidgetQuery) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), HandlerError>> + Send + 'static,
    {
        Handler::SharedWidgetQuery(Arc::new(move |c, q| Box::pin(callback(c, q))), filter)
    }

    /// A handler of changes of a user's reactions to messages.
    pub fn message_reaction_updated<F, Fut>(
        callback: F,
        filter: Option<Filter<MessageReactionUpdated>>,
    ) -> Handler
    where
        F: Fn(Client, MessageReactionUpdated) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), HandlerError>> + Send + 'static,
    {
        Handler::MessageReactionUpdated(Arc::new(move |c, u| Box::pin(callback(c, u))), filter)
    }

    /// A handler of changes of anonymous reactions to messages.
    pub fn message_reaction_count_updated<F, Fut>(
        callback: F,
        filter: Option<Filter<MessageReactionCountUpdated>>,
    ) -> Handler
    where
        F: Fn(Client, MessageReactionCountUpdated) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), HandlerError>> + Send + 'static,
    {
        Handler::MessageReactionCountUpdated(Arc::new(move |c, u| Box::pin(callback(c, u))), filter)
    }

    /// A handler of the decisions of guard bots about joining chats.
    pub fn chat_join_result<F, Fut>(callback: F, filter: Option<Filter<ChatJoinResult>>) -> Handler
    where
        F: Fn(Client, ChatJoinResult) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), HandlerError>> + Send + 'static,
    {
        Handler::ChatJoinResult(Arc::new(move |c, r| Box::pin(callback(c, r))), filter)
    }

    /// A handler of changes of users' subscriptions to the bot.
    pub fn user_subscription_updated<F, Fut>(
        callback: F,
        filter: Option<Filter<UserSubscriptionUpdated>>,
    ) -> Handler
    where
        F: Fn(Client, UserSubscriptionUpdated) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), HandlerError>> + Send + 'static,
    {
        Handler::UserSubscriptionUpdated(Arc::new(move |c, u| Box::pin(callback(c, u))), filter)
    }

    /// A handler of created or changed managed bots.
    pub fn managed_bot_updated<F, Fut>(
        callback: F,
        filter: Option<Filter<ManagedBotUpdated>>,
    ) -> Handler
    where
        F: Fn(Client, ManagedBotUpdated) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), HandlerError>> + Send + 'static,
    {
        Handler::ManagedBotUpdated(Arc::new(move |c, u| Box::pin(callback(c, u))), filter)
    }

    /// A handler of message drafts users write to the bot.
    pub fn pending_message<F, Fut>(callback: F, filter: Option<Filter<PendingMessage>>) -> Handler
    where
        F: Fn(Client, PendingMessage) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), HandlerError>> + Send + 'static,
    {
        Handler::PendingMessage(Arc::new(move |c, m| Box::pin(callback(c, m))), filter)
    }

    /// A handler of stopped message drafts.
    pub fn message_draft_stopped<F, Fut>(
        callback: F,
        filter: Option<Filter<MessageDraftStopped>>,
    ) -> Handler
    where
        F: Fn(Client, MessageDraftStopped) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), HandlerError>> + Send + 'static,
    {
        Handler::MessageDraftStopped(Arc::new(move |c, s| Box::pin(callback(c, s))), filter)
    }

    /// A handler of queries of the bot in guest mode.
    pub fn guest_query<F, Fut>(callback: F, filter: Option<Filter<GuestQuery>>) -> Handler
    where
        F: Fn(Client, GuestQuery) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), HandlerError>> + Send + 'static,
    {
        Handler::GuestQuery(Arc::new(move |c, q| Box::pin(callback(c, q))), filter)
    }

    /// A handler of the TON wallet's changes.
    pub fn ton_wallet_state<F, Fut>(callback: F, filter: Option<Filter<TonWalletState>>) -> Handler
    where
        F: Fn(Client, TonWalletState) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), HandlerError>> + Send + 'static,
    {
        Handler::TonWalletState(Arc::new(move |c, s| Box::pin(callback(c, s))), filter)
    }

    /// A handler of the changes of the wallet's gasless transfers.
    pub fn ton_wallet_gasless_transfers_info<F, Fut>(
        callback: F,
        filter: Option<Filter<TonWalletGaslessTransfersInfo>>,
    ) -> Handler
    where
        F: Fn(Client, TonWalletGaslessTransfersInfo) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), HandlerError>> + Send + 'static,
    {
        Handler::TonWalletGaslessTransfersInfo(
            Arc::new(move |c, i| Box::pin(callback(c, i))),
            filter,
        )
    }

    /// A TON Connect session handler.
    pub fn ton_connect_session<F, Fut>(
        callback: F,
        filter: Option<Filter<TonConnectSession>>,
    ) -> Handler
    where
        F: Fn(Client, TonConnectSession) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), HandlerError>> + Send + 'static,
    {
        Handler::TonConnectSession(Arc::new(move |c, s| Box::pin(callback(c, s))), filter)
    }

    /// A handler of TON Connect sessions about to be closed.
    pub fn ton_connect_pending_disconnect<F, Fut>(
        callback: F,
        filter: Option<Filter<TonConnectPendingDisconnect>>,
    ) -> Handler
    where
        F: Fn(Client, TonConnectPendingDisconnect) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), HandlerError>> + Send + 'static,
    {
        Handler::TonConnectPendingDisconnect(Arc::new(move |c, d| Box::pin(callback(c, d))), filter)
    }

    /// A handler of business bots connected to the account.
    pub fn business_connected_bot<F, Fut>(
        callback: F,
        filter: Option<Filter<BusinessConnectedBot>>,
    ) -> Handler
    where
        F: Fn(Client, BusinessConnectedBot) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), HandlerError>> + Send + 'static,
    {
        Handler::BusinessConnectedBot(Arc::new(move |c, b| Box::pin(callback(c, b))), filter)
    }

    /// A new ephemeral message handler.
    pub fn ephemeral_message<F, Fut>(
        callback: F,
        filter: Option<Filter<EphemeralMessage>>,
    ) -> Handler
    where
        F: Fn(Client, EphemeralMessage) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), HandlerError>> + Send + 'static,
    {
        Handler::EphemeralMessage(Arc::new(move |c, m| Box::pin(callback(c, m))), filter)
    }

    /// An edited ephemeral message handler.
    pub fn edited_ephemeral_message<F, Fut>(
        callback: F,
        filter: Option<Filter<EphemeralMessage>>,
    ) -> Handler
    where
        F: Fn(Client, EphemeralMessage) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), HandlerError>> + Send + 'static,
    {
        Handler::EditedEphemeralMessage(Arc::new(move |c, m| Box::pin(callback(c, m))), filter)
    }

    /// A deleted ephemeral messages handler.
    pub fn deleted_ephemeral_messages<F, Fut>(
        callback: F,
        filter: Option<Filter<EphemeralMessage>>,
    ) -> Handler
    where
        F: Fn(Client, Vec<EphemeralMessage>) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), HandlerError>> + Send + 'static,
    {
        Handler::DeletedEphemeralMessages(Arc::new(move |c, m| Box::pin(callback(c, m))), filter)
    }

    /// A raw update handler.
    pub fn raw_update<F, Fut>(callback: F) -> Handler
    where
        F: Fn(Client, RawUpdate) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), HandlerError>> + Send + 'static,
    {
        Handler::RawUpdate(Arc::new(move |c, u| Box::pin(callback(c, u))))
    }

    /// An error handler: gets the parsed update and the error of a failed handler, and returns
    /// `true` when it handled it. Unhandled errors are logged.
    pub fn error<F, Fut>(callback: F) -> Handler
    where
        F: Fn(Client, Update, SharedError) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = bool> + Send + 'static,
    {
        Handler::Error(Arc::new(move |c, u, e| Box::pin(callback(c, u, e))))
    }

    /// A disconnect handler: runs when the connection of the client's session is lost (before
    /// reconnecting) or closed by `stop`. There is one per client: adding another replaces it.
    pub fn disconnect<F, Fut>(callback: F) -> Handler
    where
        F: Fn(Client) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = ()> + Send + 'static,
    {
        Handler::Disconnect(Arc::new(move |c| Box::pin(callback(c))))
    }

    /// The handler's future for this update, if it matches.
    fn run(&self, client: &Client, raw: &RawUpdate, parsed: Option<&Update>) -> Option<BoxFuture> {
        match (self, parsed) {
            // Pyromod's listeners get the new messages of the handlers that see them.
            (Handler::Message(cb, filter), Some(Update::NewMessage(m)))
            | (Handler::BotBusinessMessage(cb, filter), Some(Update::BotBusinessMessage(m))) => {
                match client.listener_of(&Identifier::from_message(m), m) {
                    Some((listener, true)) => {
                        let (client, m) = (client.clone(), m.clone());
                        Some(Box::pin(async move {
                            client.resolve_listener(listener, m).await
                        }))
                    }
                    _ => filter
                        .as_ref()
                        .is_none_or(|f| f.check_with(client, m))
                        .then(|| cb(client.clone(), m.clone())),
                }
            }
            (Handler::EditedMessage(cb, filter), Some(Update::EditedMessage(m)))
            | (
                Handler::EditedBotBusinessMessage(cb, filter),
                Some(Update::EditedBotBusinessMessage(m)),
            ) => filter
                .as_ref()
                .is_none_or(|f| f.check_with(client, m))
                .then(|| cb(client.clone(), m.clone())),
            // And the callback queries; a press the listener's filter refuses gets its alert, and
            // the next handler tries it.
            (Handler::CallbackQuery(cb, filter), Some(Update::CallbackQuery(q))) => {
                let listener = client.listener_of(&Identifier::from_callback_query(q), q);
                let handler_matches = filter.as_ref().is_none_or(|f| f.check_with(client, q));
                if let Some((refusing, false)) = &listener {
                    if let Some(alert) = client.unallowed_click_alert(refusing) {
                        let (client, id) = (client.clone(), q.id);
                        return Some(Box::pin(async move {
                            client.answer_unallowed_click(id, alert).await
                        }));
                    }
                }
                match listener {
                    Some((listener, true)) => {
                        let (client, q) = (client.clone(), q.clone());
                        Some(Box::pin(async move {
                            client.resolve_listener(listener, q).await
                        }))
                    }
                    _ => handler_matches.then(|| cb(client.clone(), q.clone())),
                }
            }
            (Handler::InlineQuery(cb, filter), Some(Update::InlineQuery(q))) => filter
                .as_ref()
                .is_none_or(|f| f.check_with(client, q))
                .then(|| cb(client.clone(), q.clone())),
            (Handler::ChosenInlineResult(cb, filter), Some(Update::ChosenInlineResult(r))) => {
                filter
                    .as_ref()
                    .is_none_or(|f| f.check_with(client, r))
                    .then(|| cb(client.clone(), r.clone()))
            }
            (Handler::ChatMemberUpdated(cb, filter), Some(Update::ChatMemberUpdated(u))) => filter
                .as_ref()
                .is_none_or(|f| f.check_with(client, u))
                .then(|| cb(client.clone(), (**u).clone())),
            (Handler::ChatJoinRequest(cb, filter), Some(Update::ChatJoinRequest(r))) => filter
                .as_ref()
                .is_none_or(|f| f.check_with(client, r))
                .then(|| cb(client.clone(), (**r).clone())),
            (Handler::Poll(cb, filter), Some(Update::Poll(p))) => filter
                .as_ref()
                .is_none_or(|f| f.check_with(client, p))
                .then(|| cb(client.clone(), (**p).clone())),
            (Handler::UserStatus(cb, filter), Some(Update::UserStatus(u))) => filter
                .as_ref()
                .is_none_or(|f| f.check_with(client, u))
                .then(|| cb(client.clone(), u.clone())),
            (Handler::BotBusinessConnect(cb, filter), Some(Update::BotBusinessConnection(b))) => {
                filter
                    .as_ref()
                    .is_none_or(|f| f.check_with(client, b))
                    .then(|| cb(client.clone(), b.clone()))
            }
            (Handler::EphemeralMessage(cb, filter), Some(Update::EphemeralMessage(m)))
            | (
                Handler::EditedEphemeralMessage(cb, filter),
                Some(Update::EditedEphemeralMessage(m)),
            ) => filter
                .as_ref()
                .is_none_or(|f| f.check_with(client, m))
                .then(|| cb(client.clone(), (**m).clone())),
            (
                Handler::DeletedEphemeralMessages(cb, filter),
                Some(Update::DeletedEphemeralMessages(list)),
            ) => filter
                .as_ref()
                .is_none_or(|f| list.iter().any(|m| f.check_with(client, m)))
                .then(|| cb(client.clone(), list.clone())),
            (Handler::DeletedMessages(cb), Some(Update::DeletedMessages { ids, channel_id })) => {
                Some(cb(client.clone(), (ids.clone(), *channel_id)))
            }
            (
                Handler::DeletedBotBusinessMessages(cb),
                Some(Update::DeletedBotBusinessMessages(d)),
            ) => Some(cb(client.clone(), d.clone())),
            (Handler::ShippingQuery(cb, filter), Some(Update::ShippingQuery(q))) => filter
                .as_ref()
                .is_none_or(|f| f.check_with(client, q))
                .then(|| cb(client.clone(), (**q).clone())),
            (Handler::PreCheckoutQuery(cb, filter), Some(Update::PreCheckoutQuery(q))) => filter
                .as_ref()
                .is_none_or(|f| f.check_with(client, q))
                .then(|| cb(client.clone(), (**q).clone())),
            (Handler::Story(cb, filter), Some(Update::Story(s))) => filter
                .as_ref()
                .is_none_or(|f| f.check_with(client, s))
                .then(|| cb(client.clone(), (**s).clone())),
            (Handler::PurchasedPaidMedia(cb, filter), Some(Update::PurchasedPaidMedia(p))) => {
                filter
                    .as_ref()
                    .is_none_or(|f| f.check_with(client, p))
                    .then(|| cb(client.clone(), (**p).clone()))
            }
            (Handler::BusinessConnectedBot(cb, filter), Some(Update::BusinessConnectedBot(b))) => {
                filter
                    .as_ref()
                    .is_none_or(|f| f.check_with(client, b))
                    .then(|| cb(client.clone(), (**b).clone()))
            }
            (Handler::WidgetQuery(cb, filter), Some(Update::WidgetQuery(q))) => filter
                .as_ref()
                .is_none_or(|f| f.check_with(client, q))
                .then(|| cb(client.clone(), (**q).clone())),
            (Handler::SharedWidgetQuery(cb, filter), Some(Update::SharedWidgetQuery(q))) => filter
                .as_ref()
                .is_none_or(|f| f.check_with(client, q))
                .then(|| cb(client.clone(), (**q).clone())),
            (
                Handler::MessageReactionUpdated(cb, filter),
                Some(Update::MessageReactionUpdated(u)),
            ) => filter
                .as_ref()
                .is_none_or(|f| f.check_with(client, u))
                .then(|| cb(client.clone(), (**u).clone())),
            (
                Handler::MessageReactionCountUpdated(cb, filter),
                Some(Update::MessageReactionCountUpdated(u)),
            ) => filter
                .as_ref()
                .is_none_or(|f| f.check_with(client, u))
                .then(|| cb(client.clone(), (**u).clone())),
            (Handler::ChatJoinResult(cb, filter), Some(Update::ChatJoinResult(r))) => filter
                .as_ref()
                .is_none_or(|f| f.check_with(client, r))
                .then(|| cb(client.clone(), (**r).clone())),
            (
                Handler::UserSubscriptionUpdated(cb, filter),
                Some(Update::UserSubscriptionUpdated(u)),
            ) => filter
                .as_ref()
                .is_none_or(|f| f.check_with(client, u))
                .then(|| cb(client.clone(), (**u).clone())),
            (Handler::ManagedBotUpdated(cb, filter), Some(Update::ManagedBotUpdated(u))) => filter
                .as_ref()
                .is_none_or(|f| f.check_with(client, u))
                .then(|| cb(client.clone(), (**u).clone())),
            (Handler::PendingMessage(cb, filter), Some(Update::PendingMessage(m))) => filter
                .as_ref()
                .is_none_or(|f| f.check_with(client, m))
                .then(|| cb(client.clone(), (**m).clone())),
            (Handler::MessageDraftStopped(cb, filter), Some(Update::MessageDraftStopped(s))) => {
                filter
                    .as_ref()
                    .is_none_or(|f| f.check_with(client, s))
                    .then(|| cb(client.clone(), (**s).clone()))
            }
            (Handler::GuestQuery(cb, filter), Some(Update::GuestQuery(q))) => filter
                .as_ref()
                .is_none_or(|f| f.check_with(client, q))
                .then(|| cb(client.clone(), (**q).clone())),
            (Handler::TonWalletState(cb, filter), Some(Update::TonWalletState(s))) => filter
                .as_ref()
                .is_none_or(|f| f.check_with(client, s))
                .then(|| cb(client.clone(), (**s).clone())),
            (
                Handler::TonWalletGaslessTransfersInfo(cb, filter),
                Some(Update::TonWalletGaslessTransfersInfo(i)),
            ) => filter
                .as_ref()
                .is_none_or(|f| f.check_with(client, i))
                .then(|| cb(client.clone(), (**i).clone())),
            (Handler::TonConnectSession(cb, filter), Some(Update::TonConnectSession(s))) => filter
                .as_ref()
                .is_none_or(|f| f.check_with(client, s))
                .then(|| cb(client.clone(), (**s).clone())),
            (
                Handler::TonConnectPendingDisconnect(cb, filter),
                Some(Update::TonConnectPendingDisconnect(d)),
            ) => filter
                .as_ref()
                .is_none_or(|f| f.check_with(client, d))
                .then(|| cb(client.clone(), d.clone())),
            (Handler::RawUpdate(cb), _) => Some(cb(client.clone(), raw.clone())),
            _ => None,
        }
    }
}

impl Handler {
    /// The address of the callback, which identifies a handler and its
    /// clones.
    fn callback_ptr(&self) -> *const () {
        match self {
            Handler::Message(cb, ..) => Arc::as_ptr(cb).cast(),
            Handler::EditedMessage(cb, ..) => Arc::as_ptr(cb).cast(),
            Handler::DeletedMessages(cb, ..) => Arc::as_ptr(cb).cast(),
            Handler::CallbackQuery(cb, ..) => Arc::as_ptr(cb).cast(),
            Handler::InlineQuery(cb, ..) => Arc::as_ptr(cb).cast(),
            Handler::ChosenInlineResult(cb, ..) => Arc::as_ptr(cb).cast(),
            Handler::ChatMemberUpdated(cb, ..) => Arc::as_ptr(cb).cast(),
            Handler::ChatJoinRequest(cb, ..) => Arc::as_ptr(cb).cast(),
            Handler::Poll(cb, ..) => Arc::as_ptr(cb).cast(),
            Handler::UserStatus(cb, ..) => Arc::as_ptr(cb).cast(),
            Handler::BotBusinessMessage(cb, ..) => Arc::as_ptr(cb).cast(),
            Handler::EditedBotBusinessMessage(cb, ..) => Arc::as_ptr(cb).cast(),
            Handler::DeletedBotBusinessMessages(cb, ..) => Arc::as_ptr(cb).cast(),
            Handler::EphemeralMessage(cb, ..) => Arc::as_ptr(cb).cast(),
            Handler::EditedEphemeralMessage(cb, ..) => Arc::as_ptr(cb).cast(),
            Handler::DeletedEphemeralMessages(cb, ..) => Arc::as_ptr(cb).cast(),
            Handler::BotBusinessConnect(cb, ..) => Arc::as_ptr(cb).cast(),
            Handler::ShippingQuery(cb, ..) => Arc::as_ptr(cb).cast(),
            Handler::PreCheckoutQuery(cb, ..) => Arc::as_ptr(cb).cast(),
            Handler::PurchasedPaidMedia(cb, ..) => Arc::as_ptr(cb).cast(),
            Handler::BusinessConnectedBot(cb, ..) => Arc::as_ptr(cb).cast(),
            Handler::Story(cb, ..) => Arc::as_ptr(cb).cast(),
            Handler::WidgetQuery(cb, ..) => Arc::as_ptr(cb).cast(),
            Handler::SharedWidgetQuery(cb, ..) => Arc::as_ptr(cb).cast(),
            Handler::MessageReactionUpdated(cb, ..) => Arc::as_ptr(cb).cast(),
            Handler::MessageReactionCountUpdated(cb, ..) => Arc::as_ptr(cb).cast(),
            Handler::ChatJoinResult(cb, ..) => Arc::as_ptr(cb).cast(),
            Handler::UserSubscriptionUpdated(cb, ..) => Arc::as_ptr(cb).cast(),
            Handler::ManagedBotUpdated(cb, ..) => Arc::as_ptr(cb).cast(),
            Handler::PendingMessage(cb, ..) => Arc::as_ptr(cb).cast(),
            Handler::MessageDraftStopped(cb, ..) => Arc::as_ptr(cb).cast(),
            Handler::GuestQuery(cb, ..) => Arc::as_ptr(cb).cast(),
            Handler::TonWalletState(cb, ..) => Arc::as_ptr(cb).cast(),
            Handler::TonWalletGaslessTransfersInfo(cb, ..) => Arc::as_ptr(cb).cast(),
            Handler::TonConnectSession(cb, ..) => Arc::as_ptr(cb).cast(),
            Handler::TonConnectPendingDisconnect(cb, ..) => Arc::as_ptr(cb).cast(),
            Handler::RawUpdate(cb, ..) => Arc::as_ptr(cb).cast(),
            Handler::Error(cb, ..) => Arc::as_ptr(cb).cast(),
            Handler::Disconnect(cb, ..) => Arc::as_ptr(cb).cast(),
        }
    }

    /// Whether `other` is this handler or a clone of it: what [`Dispatcher::remove_handler`] looks
    /// for.
    pub fn same(&self, other: &Handler) -> bool {
        std::ptr::eq(self.callback_ptr(), other.callback_ptr())
    }
}

/// Handlers by group, error handlers, and the disconnect handler.
#[derive(Default, Clone)]
pub struct Dispatcher {
    groups: BTreeMap<i32, Vec<Handler>>,
    error_handlers: Vec<ErrorCallback>,
    disconnect: Option<DisconnectCallback>,
}

impl std::fmt::Debug for Dispatcher {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Dispatcher")
            .field("groups", &self.groups)
            .field("error_handlers", &self.error_handlers.len())
            .field("disconnect", &self.disconnect.is_some())
            .finish()
    }
}

impl Dispatcher {
    /// Adds a handler. Error handlers and the disconnect handler belong to no group: `group` is
    /// ignored.
    pub fn add_handler(&mut self, handler: Handler, group: i32) {
        match handler {
            Handler::Error(callback) => self.error_handlers.push(callback),
            Handler::Disconnect(callback) => self.disconnect = Some(callback),
            handler => self.groups.entry(group).or_default().push(handler),
        }
    }

    /// Removes a handler added before, or a clone of it: from `group`, or, for error handlers, from
    /// the error handlers; the disconnect handler is removed whichever it is. `false` when it isn't
    /// there.
    pub fn remove_handler(&mut self, handler: &Handler, group: i32) -> bool {
        match handler {
            Handler::Error(callback) => {
                let position = self
                    .error_handlers
                    .iter()
                    .position(|h| Arc::ptr_eq(h, callback));
                position.map(|i| self.error_handlers.remove(i)).is_some()
            }
            Handler::Disconnect(_) => self.disconnect.take().is_some(),
            handler => {
                let Some(handlers) = self.groups.get_mut(&group) else {
                    return false;
                };
                let position = handlers.iter().position(|h| h.same(handler));
                position.map(|i| handlers.remove(i)).is_some()
            }
        }
    }

    /// Drops the handlers and error handlers; the disconnect handler stays.
    pub fn reset(&mut self) {
        self.groups.clear();
        self.error_handlers.clear();
    }

    /// The disconnect handler, if any.
    pub(crate) fn disconnect_handler(&self) -> Option<DisconnectCallback> {
        self.disconnect.clone()
    }

    /// Removes every handler of a group.
    pub fn remove_group(&mut self, group: i32) {
        self.groups.remove(&group);
    }

    /// Number of handlers in groups.
    pub fn len(&self) -> usize {
        self.groups.values().map(Vec::len).sum()
    }

    /// Whether there is no handler.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The error handlers in order, for parsed updates.
    async fn handle_error(&self, client: &Client, parsed: Option<&Update>, error: SharedError) {
        if let Some(update) = parsed {
            for handler in &self.error_handlers {
                match catch_panic(handler(client.clone(), update.clone(), error.clone())).await {
                    Ok(true) => return,
                    Ok(false) => {}
                    Err(message) => tracing::error!(%message, "an error handler panicked"),
                }
            }
        }
        tracing::error!(error = %error, "unhandled error in a handler");
    }

    /// Offers one update to the handlers. pyromod's conversations take their updates before the
    /// handlers of group 0.
    pub async fn dispatch(&self, client: &Client, raw: &RawUpdate, parsed: Option<&Update>) {
        let no_handlers = Vec::new();
        let groups = self
            .groups
            .range(..0)
            .chain(std::iter::once((
                &0,
                self.groups.get(&0).unwrap_or(&no_handlers),
            )))
            .chain(self.groups.range(1..));
        'groups: for (group, handlers) in groups {
            if *group == 0 && client.take_conversation_update(parsed) {
                continue;
            }
            for handler in handlers {
                // The filter runs here: a panicking filter is a failed handler.
                let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    handler.run(client, raw, parsed)
                }));
                let result = match run {
                    Ok(None) => continue,
                    Ok(Some(future)) => catch_panic(future).await.unwrap_or_else(|message| {
                        Err(HandlerError::Other(Box::new(HandlerPanic(message))))
                    }),
                    Err(payload) => Err(HandlerError::Other(Box::new(HandlerPanic(
                        panic_message(&*payload),
                    )))),
                };
                match result {
                    Ok(()) => continue 'groups,
                    Err(HandlerError::ContinuePropagation) => continue,
                    Err(HandlerError::StopPropagation) => break 'groups,
                    Err(HandlerError::Other(e)) => {
                        self.handle_error(client, parsed, Arc::from(e)).await;
                        continue 'groups;
                    }
                }
            }
        }
    }
}
