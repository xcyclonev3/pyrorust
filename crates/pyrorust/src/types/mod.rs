//! High-level types (port of pyrofork `pyrogram/types`, the core subset).

mod auth;
mod bot_command;
mod bot_info;
mod bot_updates;
mod business;
mod business_info;
mod callback_query;
mod chat;
mod chat_action;
mod chat_event;
mod chat_full;
mod chat_member;
mod client_platform;
pub(crate) mod community;
mod dialog;
mod effects;
mod ephemeral_message;
mod external_reply;
mod folder;
mod forum_topic;
mod game;
mod gift;
mod gift_extras;
mod giveaway;
mod group_call_member;
mod inline_query;
mod inline_query_result;
mod input_media;
mod input_phone_contact;
mod invoice;
mod keyboards;
mod media;
mod message;
mod message_entity;
mod messages_filter;
mod paid_media;
mod payment_queries;
mod pending_message;
mod poll;
pub(crate) mod pyromod;
mod reaction;
mod read_participant;
mod report;
pub(crate) mod rich_messages;
mod service_payloads;
mod stars;
mod sticker_set;
mod story;
mod text_composition;
mod todo;
mod translation;
mod user;
mod user_settings;
mod wallet;
mod wallpaper;
mod web_page;
mod welcome_message;
mod widget;
mod widget_query;

pub use auth::{
    ActiveSession, ActiveSessions, AuthorizationResult, FirebasePnvIntent, LoginToken,
    NextCodeType, OauthLinkInfo, QrCodeLogin, SentCode, SentCodeType, TermsOfService,
};
pub use bot_command::{BotCommand, BotCommandScope};
pub use bot_info::{
    BotAccessSettings, BotInfo, ChatJoinResultType, CollectibleItemInfo, LoginUrlInfo, MenuButton,
    PreparedInlineMessage, SentWebAppMessage, WebAppInfo,
};
pub use bot_updates::{ChatJoinResult, GuestQuery, ManagedBotUpdated, UserSubscriptionUpdated};
pub use business::{AcceptedGiftTypes, BotBusinessConnection, BusinessBotRights};
pub use business_info::{
    BusinessInfo, BusinessMessage, BusinessRecipients, BusinessSchedule, BusinessWeeklyOpen,
    BusinessWorkingHours,
};
pub use callback_query::{pack_inline_message_id, unpack_inline_message_id, CallbackQuery};
pub use chat::{
    Birthday, Chat, ChatColor, ChatPhoto, ChatPreview, ChatShareThemeBackdrop, ChatType,
    ProfileColor, ReplyColor, Restriction, Username,
};
pub use chat_action::ChatAction;
pub use chat_event::{ChatEvent, ChatEventAction, ChatEventFilter};
pub use chat_full::{
    BotVerification, ChatReactions, ChatShareTheme, ChatShareThemeEmoji, CommunityChat,
};
pub use chat_member::{
    ChatAdminWithInviteLinks, ChatInviteLink, ChatJoinRequest, ChatJoiner, ChatMember,
    ChatMemberStatus, ChatMemberUpdated, ChatMembersFilter, ChatPermissions, InviteLinkImporter,
};
pub use client_platform::ClientPlatform;
pub use community::{CommunityChatRequest, CommunityMemberChats};
pub use dialog::{Dialog, DraftMessage};
pub use effects::{AvailableEffect, StakeDiceState};
pub use ephemeral_message::EphemeralMessage;
pub use external_reply::ExternalReplyInfo;
pub use folder::{ExportedFolderLink, Folder, FolderColor, FolderUpdate};
pub use forum_topic::{ForumTopic, ForumTopicCreated, ForumTopicEdited, Peer};
pub use game::{Game, GameHighScore};
pub use gift::{Gift, GiftAttribute, GiftAttributeRarityType, GiftAttributeType};
pub use gift_extras::{
    premium_month_count, CheckedGiftCode, CraftGiftResult, CraftGiftResultType, GiftCode,
    GiftForResaleOrder, GiftedPremium, UpgradedGiftAttributeId,
};
pub use giveaway::{Giveaway, GiveawayResult};
pub use group_call_member::GroupCallMember;
pub use inline_query::{ChosenInlineResult, InlineQuery};
pub use inline_query_result::{
    InlineQueryResult, InlineQueryResultAnimation, InlineQueryResultArticle,
    InlineQueryResultAudio, InlineQueryResultCachedFile, InlineQueryResultCachedPhoto,
    InlineQueryResultContact, InlineQueryResultDocument, InlineQueryResultLocation,
    InlineQueryResultPhoto, InlineQueryResultVenue, InlineQueryResultVideo, InlineQueryResultVoice,
    InputContactMessageContent, InputInvoiceMessageContent, InputLocationMessageContent,
    InputMessageContent, InputRichMessageContent, InputTextMessageContent,
    InputVenueMessageContent,
};
pub use input_media::{
    InputMedia, InputMediaAnimation, InputMediaAudio, InputMediaDocument, InputMediaPhoto,
    InputMediaVideo,
};
pub use input_phone_contact::InputPhoneContact;
pub use invoice::{ExtendedMedia, InputInvoice, Invoice, LabeledPrice, PaymentForm};
pub use keyboards::{
    ButtonStyle, ChatPrivileges, InlineButtonAction, InlineKeyboardButton, InlineKeyboardMarkup,
    KeyboardButton, KeyboardButtonKind, LoginUrl, PollType, ReplyKeyboardMarkup, ReplyMarkup,
    RequestPeerTypeChannel, RequestPeerTypeChat, RequestPeerTypeManagedBot, RequestPeerTypeUser,
    RequestedFields,
};
pub(crate) use media::document_file_name;
pub use media::{
    Animation, Audio, Contact, Dice, Document, DocumentInfo, DocumentMedia, Downloadable, Location,
    MediaFile, Photo, Sticker, Thumbnail, Venue, Video, VideoNote, Voice,
};
pub use message::{
    ChatJoinType, Message, MessageMediaType, MessageOrigin, MessageSender, MessageServiceType,
    TextQuote,
};
pub use message_entity::{MessageEntity, MessageEntityType};
pub use messages_filter::MessagesFilter;
pub use paid_media::{
    ExtendedMediaPreview, PaidMedia, PaidMessagePriceChanged, PaymentInfo, PaymentRefunded,
    ShippingAddress, SuccessfulPayment,
};
pub use payment_queries::{
    BusinessConnectedBot, PreCheckoutQuery, PurchasedPaidMedia, ShippingOption, ShippingQuery,
};
pub use pending_message::{MessageDraftStopped, PendingMessage};
pub use poll::{
    InputPollOption, Poll, PollMedia, PollOption, PollVoteStatistics, StatisticalGraph,
};
pub use pyromod::{ClickAlert, Identifier, Listenable, Listener, ListenerInfo, ListenerType};
pub use reaction::{
    MessageReactionCountUpdated, MessageReactionUpdated, MessageReactions, MessageReactor,
    Reaction, ReactionEmoji, ReactionType,
};
pub use read_participant::ReadParticipant;
pub use report::{ReportOption, ReportResult, ReportResultType};
pub(crate) use rich_messages::RichMessageCopy;
pub use rich_messages::{
    InlineButton, InputPageBlock, InputPageBlockListItem, InputRichMessage, InputRichMessageMedia,
    PageBlock, PageBlockCaption, PageBlockHorizontalAlignment, PageBlockListItem,
    PageBlockRelatedArticle, PageBlockTableCell, PageBlockVerticalAlignment, RichMedia,
    RichMessage, RichMessageSource, RichText,
};
pub use service_payloads::{
    BotAllowed, BotApp, ChatHasProtectedContentDisableRequested, ChatHasProtectedContentToggled,
    ChatOwnerChanged, ChatOwnerLeft, ChatTheme, GiveawayLaunched, ManagedBotCreated, RequestedChat,
    RequestedChats, RequestedUser, VideoChatEnded, VideoChatMembersInvited, VideoChatScheduled,
    WebAppData,
};
pub use stars::{
    ChatBoost, ChatBoostSource, CurrencyExchangeRate, InputStarsTransaction, StarsAmount,
    StarsStatus, StarsTransaction,
};
pub use sticker_set::{MaskPoint, MaskPosition, StickerFormat, StickerSet};
pub use story::{
    ExportedStoryLink, InputMediaArea, InputMediaAreaChannelPost, MediaArea, MediaAreaChannelPost,
    MediaAreaCoordinates, MessageStory, StoriesPrivacyRules, Story, StoryDeleted,
    StoryForwardHeader, StoryItem, StoryPrivacy, StorySkipped, StoryViews,
};
pub use text_composition::{
    FixedText, TextCompositionStyle, TextCompositionStyleExample, TextCompositionStyleRef,
};
pub use todo::{
    ChecklistTask, InputTodoTask, TodoList, TodoTask, TodoTasksAdded, TodoTasksCompleted,
    TodoTasksIncompleted,
};
pub use translation::{FormattedText, TranscribedAudio, TranslatedText};
pub use user::{User, UserStatus};
pub use user_settings::{EmojiStatus, WebBrowserSettings, WebDomainException};
pub use wallet::{
    OnRampPaymentAvailability, OnRampPaymentLimits, OnRampPaymentMethod, OnRampPaymentQuote,
    OnRampPaymentSession, OnRampProvider, TonCenterStreamingApiUrl, TonConnectChallenge,
    TonConnectManifest, TonConnectPendingDisconnect, TonConnectRequest, TonConnectRequests,
    TonConnectSession, TonConnectSessionState, TonNft, TonNftAttribute, TonWalletBackupHolderDc,
    TonWalletCard, TonWalletCardSticker, TonWalletGaslessTransfersInfo, TonWalletOwnershipProof,
    TonWalletOwnershipProofChallenge, TonWalletSecretPhraseParts, TonWalletState,
    TonWalletTransaction, TonWalletTransactionType, TonWalletTransfer, TonWalletTransferResult,
    UserTonWalletAddress, WalletBotBalance, WebDocument,
};
pub use wallpaper::{ChatWallpaper, Wallpaper, WallpaperSettings};
pub use web_page::{AlternativeVideo, AnyWebPage, WebPage, WebPageEmpty, WebPagePreview};
pub use welcome_message::WelcomeMessage;
pub use widget::{decompress_widget_html, Widget, MAX_WIDGET_HTML_SIZE};
pub use widget_query::{
    SharedWidgetQuery, WidgetQuery, WidgetQueryType, WidgetQueryTypeData,
    WidgetQueryTypeSentTransaction, WidgetQueryTypeSignData, WidgetQueryWallet,
};
