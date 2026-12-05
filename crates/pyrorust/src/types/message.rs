//! Messages (pyrofork `types.Message`): the fields of `Message._parse` that
//! need no request, with pyrofork's media and service classification.

use std::collections::HashMap;

use pyrorust_tl::enums;

use crate::parser;
use crate::types::{
    AlternativeVideo, Animation, Audio, BotAllowed, Chat, ChatHasProtectedContentDisableRequested,
    ChatHasProtectedContentToggled, ChatOwnerChanged, ChatOwnerLeft, ChatTheme, ChatType,
    ChatWallpaper, Contact, Dice, Document, DocumentMedia, Downloadable, ExternalReplyInfo,
    ForumTopic, ForumTopicCreated, ForumTopicEdited, Game, GameHighScore, Gift, GiftCode,
    GiftedPremium, Giveaway, GiveawayLaunched, GiveawayResult, Invoice, Location,
    ManagedBotCreated, MediaFile, MessageEntity, MessageReactions, MessageStory, PaidMedia,
    PaidMessagePriceChanged, PaymentRefunded, Photo, Poll, PollOption, ReplyMarkup, RequestedChats,
    RichMessage, Sticker, StoryItem, SuccessfulPayment, TodoList, TodoTask, TodoTasksAdded,
    TodoTasksCompleted, TodoTasksIncompleted, TonConnectRequest, TonWalletTransfer, User, Venue,
    Video, VideoChatEnded, VideoChatMembersInvited, VideoChatScheduled, VideoNote, Voice,
    WebAppData, WebPagePreview, Widget,
};
use crate::utils::{get_channel_id, get_peer_type, peer_id, raw_peer_id, PeerType};

/// The kind of media a message carries (pyrofork `enums.MessageMediaType`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum MessageMediaType {
    /// An audio file (music).
    Audio,
    /// A general file.
    Document,
    /// A photo.
    Photo,
    /// A sticker.
    Sticker,
    /// A video.
    Video,
    /// An animation (GIF or silent video).
    Animation,
    /// A voice note.
    Voice,
    /// A round video note.
    VideoNote,
    /// A shared contact.
    Contact,
    /// A location (static or live).
    Location,
    /// A venue.
    Venue,
    /// A poll.
    Poll,
    /// A link preview (the message has a text, not a caption).
    WebPagePreview,
    /// A dice (or another animated emoji game).
    Dice,
    /// A game.
    Game,
    /// A giveaway.
    Giveaway,
    /// The results of a giveaway.
    GiveawayResult,
    /// A story.
    Story,
    /// An invoice (pyrofork reports none here, a bug: see D42).
    Invoice,
    /// Paid media.
    PaidMedia,
    /// A to-do list.
    Todo,
    /// A widget.
    Widget,
}

/// The kind of a service message (pyrofork `enums.MessageServiceType`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
#[allow(missing_docs)]
pub enum MessageServiceType {
    NewChatMembers,
    LeftChatMembers,
    NewChatTitle,
    NewChatPhoto,
    DeleteChatPhoto,
    GroupChatCreated,
    ChannelChatCreated,
    MigrateToChatId,
    MigrateFromChatId,
    PinnedMessage,
    GameHighScore,
    ChatShared,
    ForumTopicCreated,
    ForumTopicClosed,
    ForumTopicReopened,
    ForumTopicEdited,
    GeneralTopicHidden,
    GeneralTopicUnhidden,
    VideoChatStarted,
    VideoChatEnded,
    VideoChatScheduled,
    VideoChatMembersInvited,
    WebAppData,
    GiftedPremium,
    GiveawayLaunched,
    GiveawayResult,
    BoostApply,
    SuccessfulPayment,
    PaymentRefunded,
    BotAllowed,
    ChatThemeUpdated,
    ChatWallpaperUpdated,
    ContactRegistered,
    GiftCode,
    Gift,
    ScreenshotTaken,
    PaidMessagePriceChanged,
    TodoTasksAdded,
    TodoTasksCompletion,
    PollOptionAdded,
    PollOptionDeleted,
    ChatAddedToCommunity,
    ChatRemovedFromCommunity,
    ManagedBotCreated,
    ChatOwnerLeft,
    ChatOwnerChanged,
    ChatHasProtectedContentToggled,
    ChatHasProtectedContentDisableRequested,
    TonWalletTransfer,
    TonConnectRequest,
    PaidMessagesWaived,
}

impl MessageServiceType {
    /// The service type of an action (the `isinstance(action, ...)` chain of
    /// pyrofork's `Message._parse`); `None` for actions pyrofork does not type.
    /// `has_reply`: the message replies to another (game scores need it).
    pub fn from_action(action: &enums::MessageAction, has_reply: bool) -> Option<Self> {
        use enums::MessageAction as A;
        use MessageServiceType as S;
        Some(match action {
            A::MessageActionChatAddUser(_)
            | A::MessageActionChatJoinedByLink(_)
            | A::MessageActionChatJoinedByRequest
            | A::MessageActionChatJoinedViaCommunity(_) => S::NewChatMembers,
            A::MessageActionChatDeleteUser(_) => S::LeftChatMembers,
            A::MessageActionChatEditTitle(_) => S::NewChatTitle,
            A::MessageActionChatDeletePhoto => S::DeleteChatPhoto,
            A::MessageActionChatMigrateTo(_) => S::MigrateToChatId,
            A::MessageActionChannelMigrateFrom(_) => S::MigrateFromChatId,
            A::MessageActionChatCreate(_) => S::GroupChatCreated,
            A::MessageActionChannelCreate(_) => S::ChannelChatCreated,
            A::MessageActionChatEditPhoto(_) => S::NewChatPhoto,
            A::MessageActionBotAllowed(_) | A::MessageActionBotInvite(_) => S::BotAllowed,
            A::MessageActionRequestedPeer(_) | A::MessageActionRequestedPeerSentMe(_) => {
                S::ChatShared
            }
            A::MessageActionTopicCreate(_) => S::ForumTopicCreated,
            A::MessageActionTopicEdit(a) => {
                // pyrofork tests truthiness: an empty title is no title.
                if a.title.as_deref().is_some_and(|t| !t.is_empty()) {
                    S::ForumTopicEdited
                } else if a.hidden == Some(true) {
                    S::GeneralTopicHidden
                } else if a.closed == Some(true) {
                    S::ForumTopicClosed
                } else if a.hidden.is_some() {
                    S::GeneralTopicUnhidden
                } else {
                    S::ForumTopicReopened
                }
            }
            A::MessageActionGroupCallScheduled(_) => S::VideoChatScheduled,
            A::MessageActionGroupCall(a) => {
                if a.duration.unwrap_or(0) != 0 {
                    S::VideoChatEnded
                } else {
                    S::VideoChatStarted
                }
            }
            A::MessageActionInviteToGroupCall(_) => S::VideoChatMembersInvited,
            A::MessageActionWebViewDataSentMe(_) => S::WebAppData,
            A::MessageActionGiftPremium(_) => S::GiftedPremium,
            A::MessageActionGiveawayLaunch(_) => S::GiveawayLaunched,
            A::MessageActionGiveawayResults(_) => S::GiveawayResult,
            A::MessageActionBoostApply(_) => S::BoostApply,
            A::MessageActionPaymentSent(_) | A::MessageActionPaymentSentMe(_) => {
                S::SuccessfulPayment
            }
            A::MessageActionPaymentRefunded(_) => S::PaymentRefunded,
            A::MessageActionSetChatTheme(_) => S::ChatThemeUpdated,
            A::MessageActionSetChatWallPaper(_) => S::ChatWallpaperUpdated,
            A::MessageActionContactSignUp => S::ContactRegistered,
            A::MessageActionGiftCode(_) => S::GiftCode,
            A::MessageActionStarGift(_) | A::MessageActionStarGiftUnique(_) => S::Gift,
            A::MessageActionScreenshotTaken => S::ScreenshotTaken,
            A::MessageActionNoPaidMessagesTokenUsed => S::PaidMessagesWaived,
            A::MessageActionPaidMessagesPrice(_) => S::PaidMessagePriceChanged,
            A::MessageActionPollAppendAnswer(_) => S::PollOptionAdded,
            A::MessageActionPollDeleteAnswer(_) => S::PollOptionDeleted,
            A::MessageActionChangeCommunity(a) => {
                if a.community_id.unwrap_or(0) != 0 {
                    S::ChatAddedToCommunity
                } else {
                    S::ChatRemovedFromCommunity
                }
            }
            A::MessageActionManagedBotCreated(_) => S::ManagedBotCreated,
            A::MessageActionNewCreatorPending(_) => S::ChatOwnerLeft,
            A::MessageActionChangeCreator(_) => S::ChatOwnerChanged,
            A::MessageActionNoForwardsToggle(_) => S::ChatHasProtectedContentToggled,
            // Like TDLib, only requests to disable the protection.
            A::MessageActionNoForwardsRequest(a) => {
                if a.prev_value && !a.new_value {
                    S::ChatHasProtectedContentDisableRequested
                } else {
                    return None;
                }
            }
            A::MessageActionGramTransfer(_) => S::TonWalletTransfer,
            A::MessageActionWalletTonConnectRequest(_) => S::TonConnectRequest,
            A::MessageActionPinMessage => S::PinnedMessage,
            // pyrofork sets it once the replied game message is read.
            A::MessageActionGameScore(_) if has_reply => S::GameHighScore,
            A::MessageActionTodoCompletions(_) => S::TodoTasksCompletion,
            A::MessageActionTodoAppendTasks(_) => S::TodoTasksAdded,
            _ => return None,
        })
    }

    /// Whether pyrofork gives the service message the id of the message it replies to.
    fn keeps_reply_id(self) -> bool {
        matches!(
            self,
            MessageServiceType::PollOptionAdded
                | MessageServiceType::PollOptionDeleted
                | MessageServiceType::TodoTasksCompletion
                | MessageServiceType::TodoTasksAdded
        )
    }
}

/// Where a forwarded message comes from (pyrofork `types.MessageOrigin`).
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum MessageOrigin {
    /// Sent by a user.
    User {
        /// Unix time of the original message.
        date: i32,
        /// The user, when it came with the message.
        sender_user: Option<User>,
    },
    /// Sent by a user who hides their account in forwards.
    HiddenUser {
        /// Unix time of the original message.
        date: i32,
        /// The name shown instead.
        sender_user_name: String,
    },
    /// Sent on behalf of a chat.
    Chat {
        /// Unix time of the original message.
        date: i32,
        /// The chat, when it came with the message.
        sender_chat: Option<Chat>,
        /// The signature of the author.
        author_signature: Option<String>,
    },
    /// A channel post.
    Channel {
        /// Unix time of the original message.
        date: i32,
        /// The channel, when it came with the message.
        chat: Option<Chat>,
        /// The post's id in the channel.
        message_id: i32,
        /// The signature of the author.
        author_signature: Option<String>,
    },
    /// Imported from another app.
    Import {
        /// Unix time of the original message.
        date: i32,
        /// The name of the original sender.
        sender_user_name: Option<String>,
    },
}

impl MessageOrigin {
    /// Parses a forward header (pyrofork `MessageOrigin._parse`).
    pub fn from_raw(
        header: &enums::MessageFwdHeader,
        users: &HashMap<i64, enums::User>,
        chats: &HashMap<i64, enums::Chat>,
    ) -> Option<MessageOrigin> {
        let enums::MessageFwdHeader::MessageFwdHeader(h) = header;
        let date = h.date;
        if let Some(from) = &h.from_id {
            let raw_id = raw_peer_id(from);
            if get_peer_type(peer_id(from)) == Some(PeerType::User) {
                return Some(MessageOrigin::User {
                    date,
                    sender_user: users.get(&raw_id).and_then(User::from_raw),
                });
            }
            let chat = chats.get(&raw_id).and_then(Chat::from_raw);
            return Some(match h.channel_post {
                Some(message_id) if message_id != 0 => MessageOrigin::Channel {
                    date,
                    chat,
                    message_id,
                    author_signature: h.post_author.clone(),
                },
                _ => MessageOrigin::Chat {
                    date,
                    sender_chat: chat,
                    author_signature: h.post_author.clone(),
                },
            });
        }
        if let Some(name) = h.from_name.as_ref().filter(|n| !n.is_empty()) {
            return Some(MessageOrigin::HiddenUser {
                date,
                sender_user_name: name.clone(),
            });
        }
        h.imported.then(|| MessageOrigin::Import {
            date,
            sender_user_name: h.post_author.clone(),
        })
    }
}

/// How a member joined, for the service messages of new members (pyrofork
/// `enums.ChatJoinType`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ChatJoinType {
    /// Added to the chat.
    ByAdd,
    /// Joined with an invite link.
    ByLink,
    /// Accepted by an administrator.
    ByRequest,
    /// Joined from a community.
    ByCommunity,
}

/// A user or a chat (pyrofork's `User | Chat` fields).
#[derive(Debug, Clone, PartialEq)]
pub enum MessageSender {
    /// A user.
    User(Box<User>),
    /// A chat.
    Chat(Box<Chat>),
}

/// The quoted part of a replied message (pyrofork `TextQuote`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextQuote {
    /// The quoted text.
    pub text: Option<String>,
    /// Its entities (none for none).
    pub entities: Option<Vec<MessageEntity>>,
    /// Where it starts in the replied message (UTF-16 units).
    pub position: i32,
    /// It was chosen by the sender.
    pub is_manual: bool,
}

/// A message.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Message {
    /// Identifier in its chat.
    pub id: i32,
    /// The chat it belongs to (when known).
    pub chat: Option<Box<Chat>>,
    /// The sender, for messages sent by users.
    pub from_user: Option<User>,
    /// The sender chat, for messages sent on behalf of a chat.
    pub sender_chat: Option<Box<Chat>>,
    /// Unix time it was sent.
    pub date: i32,
    /// Unix time of its last edit.
    pub edit_date: Option<i32>,
    /// The edit is hidden (e.g. a reaction changed it; pyrofork's `react` filter).
    pub edit_hide: bool,
    /// Text, for text messages (never empty).
    pub text: Option<String>,
    /// Caption, for media messages (never empty).
    pub caption: Option<String>,
    /// Entities of the text or caption.
    pub entities: Vec<MessageEntity>,
    /// Sent by the account.
    pub outgoing: bool,
    /// Mentions the account.
    pub mentioned: bool,
    /// Sent silently.
    pub silent: bool,
    /// The id of the message it replies to.
    pub reply_to_message_id: Option<i32>,
    /// The first message of the thread it replies in (not in forums).
    pub reply_to_top_message_id: Option<i32>,
    /// The ephemeral message it replies to (pyrofork
    /// `reply_to_ephemeral_message_id`).
    pub reply_to_ephemeral_message_id: Option<i32>,
    /// The forum topic (thread) it belongs to; 1 for the general topic.
    pub message_thread_id: Option<i32>,
    /// The topic the message belongs to: from the answer of the methods that
    /// read messages, and read once for the messages of a topic from updates
    /// (pyrofork `topic`, D163). Not set for sent or edited messages.
    pub topic: Option<Box<ForumTopic>>,
    /// A message of a forum topic.
    pub is_topic_message: bool,
    /// The message it replies to, when read (`Client::get_messages`, updates).
    pub reply_to_message: Option<Box<Message>>,
    /// The question of an answer [`Message::ask`] returns (pyrofork
    /// `request`).
    pub request: Option<Box<Message>>,
    /// The pinned message of a pin service message, when read.
    pub pinned_message: Option<Box<Message>>,
    /// Media kind, if any.
    pub media: Option<MessageMediaType>,
    /// Service kind, for the service messages pyrofork types (others have none).
    pub service: Option<MessageServiceType>,
    /// An empty (deleted or unknown) message.
    pub empty: bool,
    /// The media is hidden under a spoiler.
    pub has_media_spoiler: bool,
    /// The caption or link preview is shown above the media.
    pub invert_media: bool,
    /// The album it belongs to.
    pub media_group_id: Option<i64>,
    /// The bot it was sent through (inline mode).
    pub via_bot: Option<Box<User>>,
    /// The business connection it came through or was sent through (bots).
    pub business_connection_id: Option<String>,
    /// The business bot that sent it on behalf of the account (pyrofork
    /// `sender_business_bot`), when the bot came along.
    pub sender_business_bot: Option<Box<User>>,
    /// Views (channel posts).
    pub views: Option<i32>,
    /// Forwards (channel posts).
    pub forwards: Option<i32>,
    /// The author's signature (channel posts).
    pub author_signature: Option<String>,
    /// Cannot be forwarded or saved.
    pub has_protected_content: bool,
    /// A scheduled message (from `updateNewScheduledMessage`).
    pub scheduled: bool,
    /// Sent by the scheduler.
    pub from_scheduled: bool,
    /// Where it was forwarded from.
    pub forward_origin: Option<Box<MessageOrigin>>,
    /// Its keyboard.
    pub reply_markup: Option<ReplyMarkup>,
    /// The photo, for photo messages.
    pub photo: Option<Photo>,
    /// The file, for general files.
    pub document: Option<Document>,
    /// The video.
    pub video: Option<Video>,
    /// The music file.
    pub audio: Option<Audio>,
    /// The voice note.
    pub voice: Option<Voice>,
    /// The animation.
    pub animation: Option<Animation>,
    /// The round video note.
    pub video_note: Option<VideoNote>,
    /// The sticker.
    pub sticker: Option<Sticker>,
    /// The shared contact.
    pub contact: Option<Contact>,
    /// The location (none for an empty point).
    pub location: Option<Location>,
    /// The venue.
    pub venue: Option<Venue>,
    /// The dice.
    pub dice: Option<Dice>,
    /// The game (boxed: it is large and rare).
    pub game: Option<Box<Game>>,
    /// The invoice (boxed: it is large and rare).
    pub invoice: Option<Box<Invoice>>,
    /// Service message: a star gift (boxed: it is large and rare).
    pub gift: Option<Box<Gift>>,
    /// Service message: a Premium gift code.
    pub gift_code: Option<Box<GiftCode>>,
    /// Service message: Premium given to the other user.
    pub gifted_premium: Option<Box<GiftedPremium>>,
    /// The paid media (boxed: it is large and rare).
    pub paid_media: Option<Box<PaidMedia>>,
    /// Service message: a successful payment.
    pub successful_payment: Option<Box<SuccessfulPayment>>,
    /// Service message: a refunded payment.
    pub payment_refunded: Option<Box<PaymentRefunded>>,
    /// Service message: the new price of the messages to the chat.
    pub paid_message_price_changed: Option<PaidMessagePriceChanged>,
    /// The reactions to it.
    pub reactions: Option<MessageReactions>,
    /// The poll (boxed: it is large and rare).
    pub poll: Option<Box<Poll>>,
    /// The to-do list.
    pub todo: Option<TodoList>,
    /// The HTML widget (boxed: it is large and rare).
    pub widget: Option<Box<Widget>>,
    /// The story of the message (pyrofork `Message.story`, D136): its poster
    /// and id, and the story itself when the account is a user.
    pub story: Option<Box<MessageStory>>,
    /// Service message: toncoins sent to or from the account's wallet
    /// (boxed: it is rare).
    pub ton_wallet_transfer: Option<Box<TonWalletTransfer>>,
    /// Service message: a request of a TON Connect app (boxed: it is rare).
    pub ton_connect_request: Option<Box<TonConnectRequest>>,
    /// Service message: tasks added to a to-do list.
    pub todo_tasks_added: Option<TodoTasksAdded>,
    /// Service message: the chat's new photo (boxed: it is large and rare).
    pub new_chat_photo: Option<Box<Photo>>,
    /// Service message: tasks marked as done (with
    /// `todo_tasks_incompleted`, when some were marked as not done too).
    pub todo_tasks_completed: Option<TodoTasksCompleted>,
    /// Service message: tasks marked as not done.
    pub todo_tasks_incompleted: Option<TodoTasksIncompleted>,
    /// The rich message; when `is_full` is false, `get_full_rich_message`
    /// reads all of it.
    pub rich_message: Option<Box<RichMessage>>,
    /// The sender's tag in the chat (pyrofork `sender_tag`, the raw `from_rank`).
    pub sender_tag: Option<String>,
    /// The language of the message's summary (pyrofork `summary_language_code`).
    pub summary_language_code: Option<String>,
    /// The id of the message's effect (pyrofork `effect_id`).
    pub effect_id: Option<i64>,
    /// The id of the story the message replies to.
    pub reply_to_story_id: Option<i32>,
    /// That story, read for the messages of updates and the sent messages
    /// (pyrofork `reply_to_story`, D164).
    pub reply_to_story: Option<Box<StoryItem>>,
    /// The poster of that story, a user.
    pub reply_to_story_user_id: Option<i64>,
    /// The poster of that story, a chat (pyrofork's `get_channel_id` of its
    /// id, a basic group's too).
    pub reply_to_story_chat_id: Option<i64>,
    /// The chat of the replied message, when it is another chat (pyrofork:
    /// `get_channel_id` of the peer's raw id, whatever its kind, D155).
    pub reply_to_chat_id: Option<i64>,
    /// The poll option the message replies to (pyrofork
    /// `reply_to_poll_option_data`).
    pub reply_to_poll_option_data: Option<Vec<u8>>,
    /// The user or chat that called the bot in guest mode (pyrofork
    /// `guest_bot_caller`; none when it didn't come along).
    pub guest_bot_caller: Option<Box<MessageSender>>,
    /// Service message: new members (pyrofork `new_chat_members`; added
    /// users that are deleted are left out).
    pub new_chat_members: Option<Vec<User>>,
    /// Service message: how the new members joined.
    pub chat_join_type: Option<ChatJoinType>,
    /// Service message: a member was accepted by an administrator (pyrofork
    /// `ChatJoinedByRequest()`).
    pub chat_joined_by_request: bool,
    /// Service message: a member left or was removed (boxed, as the other
    /// rare payloads: a message stays small).
    pub left_chat_member: Option<Box<User>>,
    /// Service message: the chat's new title.
    pub new_chat_title: Option<String>,
    /// Service message: the chat's photo was deleted.
    pub delete_chat_photo: bool,
    /// Service message: the group became this supergroup.
    pub migrate_to_chat_id: Option<i64>,
    /// Service message: the supergroup was this group.
    pub migrate_from_chat_id: Option<i64>,
    /// Service message: the group was created.
    pub group_chat_created: bool,
    /// Service message: the channel was created.
    pub channel_chat_created: bool,
    /// Service message: boosts the sender applied to the chat.
    pub boosts_applied: Option<i32>,
    /// Service message: the contact signed up (pyrofork `ContactRegistered()`).
    pub contact_registered: bool,
    /// Service message: a screenshot was taken (pyrofork `ScreenshotTaken()`).
    pub screenshot_taken: bool,
    /// Service message: the sender used a token that waives the paid
    /// messages (pyrofork `PaidMessagesWaived()`).
    pub paid_messages_waived: bool,
    /// Service message: the general topic was hidden.
    pub general_topic_hidden: bool,
    /// Service message: the general topic was shown again.
    pub general_topic_unhidden: bool,
    /// Service message: the topic was closed.
    pub forum_topic_closed: bool,
    /// Service message: the topic was reopened.
    pub forum_topic_reopened: bool,
    /// Service message: a video chat started.
    pub video_chat_started: bool,
    /// Service message: the chat was removed from its community.
    pub chat_removed_from_community: bool,
    /// Service message: a topic was created.
    pub forum_topic_created: Option<Box<ForumTopicCreated>>,
    /// Service message: a topic was edited.
    pub forum_topic_edited: Option<Box<ForumTopicEdited>>,
    /// Service message: a video chat was scheduled.
    pub video_chat_scheduled: Option<VideoChatScheduled>,
    /// Service message: a video chat ended.
    pub video_chat_ended: Option<VideoChatEnded>,
    /// Service message: users were invited to a video chat.
    pub video_chat_members_invited: Option<Box<VideoChatMembersInvited>>,
    /// Service message: data sent by a web app.
    pub web_app_data: Option<Box<WebAppData>>,
    /// Service message: the chat's theme changed.
    pub chat_theme_updated: Option<Box<ChatTheme>>,
    /// Service message: the chat's wallpaper changed.
    pub chat_wallpaper_updated: Option<Box<ChatWallpaper>>,
    /// Service message: the user allowed the bot to message them (boxed:
    /// it is large and rare).
    pub bot_allowed: Option<Box<BotAllowed>>,
    /// Service message: a giveaway was launched.
    pub giveaway_launched: Option<GiveawayLaunched>,
    /// Service message: an option was added to the replied poll.
    pub poll_option_added: Option<Box<PollOption>>,
    /// Service message: an option was removed from the replied poll.
    pub poll_option_deleted: Option<Box<PollOption>>,
    /// Service message: the chat was added to this community.
    pub chat_added_to_community: Option<Box<Chat>>,
    /// Service message: the new member joined from this community.
    pub chat_joined_from_community: Option<Box<Chat>>,
    /// Service message: a manager bot created a bot for the user.
    pub managed_bot_created: Option<Box<ManagedBotCreated>>,
    /// Service message: the chat's owner left.
    pub chat_owner_left: Option<Box<ChatOwnerLeft>>,
    /// Service message: the chat's owner changed.
    pub chat_owner_changed: Option<Box<ChatOwnerChanged>>,
    /// Service message: the chat's content protection was turned on or off.
    pub chat_has_protected_content_toggled: Option<ChatHasProtectedContentToggled>,
    /// Service message: a member asked to turn the content protection off.
    pub chat_has_protected_content_disable_requested:
        Option<ChatHasProtectedContentDisableRequested>,
    /// The link preview (pyrofork `web_page_preview`; boxed: it is large).
    pub web_page_preview: Option<Box<WebPagePreview>>,
    /// The other qualities of the video.
    pub alternative_videos: Option<Vec<AlternativeVideo>>,
    /// The giveaway (boxed: it is large and rare).
    pub giveaway: Option<Box<Giveaway>>,
    /// The result of a giveaway: the message with its winners, or the
    /// service message (boxed: it is large and rare).
    pub giveaway_result: Option<Box<GiveawayResult>>,
    /// The quoted part of the replied message (pyrofork `quote`).
    pub quote: Option<Box<TextQuote>>,
    /// The replied message, when it is in another chat or is a forward
    /// (boxed: it is large).
    pub external_reply: Option<Box<ExternalReplyInfo>>,
    /// Service message: chats or users shared with the bot.
    pub chats_shared: Option<Box<RequestedChats>>,
    /// Service message: a game score (pyrofork `GameHighScore._parse_action`:
    /// the sender and the score).
    pub game_high_score: Option<Box<GameHighScore>>,
}

/// The media kind of a raw media, and whether the message keeps it as media
/// (pyrofork's `media` variable, which decides text vs caption).
pub(super) fn media_type(media: &enums::MessageMedia) -> (Option<MessageMediaType>, bool) {
    use enums::MessageMedia as M;
    use MessageMediaType as T;
    let kind = match media {
        M::MessageMediaPhoto(_) => T::Photo,
        M::MessageMediaGeo(_) | M::MessageMediaGeoLive(_) => T::Location,
        M::MessageMediaContact(_) => T::Contact,
        M::MessageMediaVenue(_) => T::Venue,
        M::MessageMediaGame(_) => T::Game,
        M::MessageMediaGiveaway(_) => T::Giveaway,
        M::MessageMediaGiveawayResults(_) => T::GiveawayResult,
        M::MessageMediaStory(_) => T::Story,
        M::MessageMediaDocument(d) => match &d.document {
            Some(enums::Document::Document(doc)) => document_type(&doc.attributes),
            // A media without its document: no type, but still a media (caption).
            _ => return (None, true),
        },
        M::MessageMediaWebPage(w) => match &w.webpage {
            enums::WebPage::WebPage(_) | enums::WebPage::WebPageEmpty(_) => T::WebPagePreview,
            _ => return (None, false),
        },
        M::MessageMediaPoll(_) => T::Poll,
        M::MessageMediaDice(_) => T::Dice,
        M::MessageMediaInvoice(_) => T::Invoice,
        M::MessageMediaPaidMedia(_) => T::PaidMedia,
        M::MessageMediaToDo(_) => T::Todo,
        M::MessageMediaWidget(_) => T::Widget,
        _ => return (None, false),
    };
    (Some(kind), true)
}

/// The media kind of a document, from its attributes (pyrofork's order).
fn document_type(attributes: &[enums::DocumentAttribute]) -> MessageMediaType {
    use enums::DocumentAttribute as D;
    let has = |f: fn(&D) -> bool| attributes.iter().any(f);
    if has(|a| matches!(a, D::DocumentAttributeAnimated)) {
        return MessageMediaType::Animation;
    }
    if has(|a| matches!(a, D::DocumentAttributeSticker(_))) {
        return MessageMediaType::Sticker;
    }
    // pyrofork keeps the last attribute of each type.
    let video = attributes.iter().rev().find_map(|a| match a {
        D::DocumentAttributeVideo(v) => Some(v),
        _ => None,
    });
    if let Some(v) = video {
        return if v.round_message {
            MessageMediaType::VideoNote
        } else {
            MessageMediaType::Video
        };
    }
    let audio = attributes.iter().rev().find_map(|a| match a {
        D::DocumentAttributeAudio(a) => Some(a),
        _ => None,
    });
    match audio {
        Some(a) if a.voice => MessageMediaType::Voice,
        Some(_) => MessageMediaType::Audio,
        None => MessageMediaType::Document,
    }
}

/// pyrofork's `has_media_spoiler`: photos, animations and videos only.
pub(super) fn media_spoiler(media: &enums::MessageMedia, kind: Option<MessageMediaType>) -> bool {
    match (media, kind) {
        (enums::MessageMedia::MessageMediaPhoto(p), _) => p.spoiler,
        (
            enums::MessageMedia::MessageMediaDocument(d),
            Some(MessageMediaType::Animation | MessageMediaType::Video),
        ) => d.spoiler,
        _ => false,
    }
}

fn reply_id(reply: &Option<enums::MessageReplyHeader>) -> Option<i32> {
    match reply {
        Some(enums::MessageReplyHeader::MessageReplyHeader(h)) => h.reply_to_msg_id,
        _ => None,
    }
}

impl Message {
    /// Parses a raw message with the users and chats that came with it.
    pub fn from_raw(
        message: &enums::Message,
        users: &HashMap<i64, enums::User>,
        chats: &HashMap<i64, enums::Chat>,
    ) -> Message {
        match message {
            enums::Message::MessageEmpty(m) => Message {
                id: m.id,
                empty: true,
                chat: m
                    .peer_id
                    .as_ref()
                    .and_then(|p| Chat::from_peer(p, users, chats))
                    .map(Box::new),
                ..Message::default()
            },
            enums::Message::MessageService(m) => {
                let service = MessageServiceType::from_action(&m.action, m.reply_to.is_some());
                let mut out = Message {
                    id: m.id,
                    date: m.date,
                    outgoing: m.out,
                    mentioned: m.mentioned,
                    silent: m.silent,
                    // A chat that didn't come along is known by id (pyrofork
                    // `Chat._parse_peer(..., fallback=True)`).
                    chat: Some(Box::new(
                        Chat::from_peer(&m.peer_id, users, chats)
                            .unwrap_or_else(|| Chat::minimal(&m.peer_id)),
                    )),
                    service,
                    reply_to_message_id: service
                        .filter(|s| s.keeps_reply_id())
                        .and_then(|_| reply_id(&m.reply_to)),
                    ..Message::default()
                };
                Self::set_sender(&mut out, m.from_id.as_ref(), &m.peer_id, users, chats);
                // pyrofork: the topic of a service message; the general topic
                // of a forum only without a replied message.
                match &m.reply_to {
                    Some(enums::MessageReplyHeader::MessageReplyHeader(h)) => {
                        if h.forum_topic {
                            out.message_thread_id =
                                h.reply_to_top_id.filter(|t| *t != 0).or(h.reply_to_msg_id);
                            out.is_topic_message = true;
                        }
                    }
                    Some(_) => {}
                    None => {
                        if out.chat.as_ref().is_some_and(|c| c.kind == ChatType::Forum) {
                            out.message_thread_id = Some(1);
                            out.is_topic_message = true;
                        }
                    }
                }
                out.set_service_fields(m, users);
                out.set_service_objects(message, m, users, chats);
                match &m.action {
                    enums::MessageAction::MessageActionChatEditPhoto(a) => {
                        out.new_chat_photo = Photo::from_raw(&a.photo, None).map(Box::new);
                    }
                    enums::MessageAction::MessageActionTodoCompletions(a) => {
                        out.todo_tasks_completed = Some(TodoTasksCompleted {
                            ids: a.completed.clone(),
                        })
                        .filter(|t| !t.ids.is_empty());
                        out.todo_tasks_incompleted = Some(TodoTasksIncompleted {
                            ids: a.incompleted.clone(),
                        })
                        .filter(|t| !t.ids.is_empty());
                    }
                    enums::MessageAction::MessageActionTodoAppendTasks(a) => {
                        let none = HashMap::new();
                        out.todo_tasks_added = Some(TodoTasksAdded {
                            tasks: a
                                .list
                                .iter()
                                .map(|t| TodoTask::from_raw(t, &HashMap::new(), &none))
                                .collect(),
                        });
                    }
                    enums::MessageAction::MessageActionStarGift(_)
                    | enums::MessageAction::MessageActionStarGiftUnique(_) => {
                        out.gift = Gift::from_action(m, users, chats).map(Box::new);
                    }
                    enums::MessageAction::MessageActionGiftCode(a) => {
                        out.gift_code = Some(Box::new(GiftCode::from_raw(a, chats)));
                    }
                    enums::MessageAction::MessageActionGramTransfer(a) => {
                        out.ton_wallet_transfer = Some(Box::new(TonWalletTransfer::from_raw(a)));
                    }
                    enums::MessageAction::MessageActionWalletTonConnectRequest(a) => {
                        out.ton_connect_request =
                            Some(Box::new(TonConnectRequest::from_action(a, Some(m.id))));
                    }
                    enums::MessageAction::MessageActionPaymentSent(a) => {
                        out.successful_payment = Some(Box::new(SuccessfulPayment::from_sent(a)));
                    }
                    enums::MessageAction::MessageActionPaymentSentMe(a) => {
                        out.successful_payment = Some(Box::new(SuccessfulPayment::from_sent_me(a)));
                    }
                    enums::MessageAction::MessageActionPaymentRefunded(a) => {
                        out.payment_refunded = Some(Box::new(PaymentRefunded::from_raw(a, users)));
                    }
                    enums::MessageAction::MessageActionPaidMessagesPrice(a) => {
                        out.paid_message_price_changed = Some(PaidMessagePriceChanged {
                            stars_amount: a.stars,
                        });
                    }
                    // pyrofork reads the sender's id: without a sender, it fails.
                    enums::MessageAction::MessageActionGiftPremium(a) => {
                        out.gifted_premium = out
                            .from_user
                            .as_ref()
                            .map(|u| Box::new(GiftedPremium::from_raw(a, u.id)));
                    }
                    _ => {}
                }
                out
            }
            enums::Message::Message(m) => {
                let (media, has_media) = m.media.as_ref().map_or((None, false), media_type);
                let entities: Vec<MessageEntity> = m
                    .entities
                    .iter()
                    .flatten()
                    .map(MessageEntity::from_raw)
                    .collect();
                // pyrofork: a text unless there is a media other than a link preview.
                let has_caption = has_media && media != Some(MessageMediaType::WebPagePreview);
                let content = Some(m.message.clone()).filter(|t| !t.is_empty());
                let mut out = Message {
                    id: m.id,
                    // A chat that didn't come along is known by id (pyrofork
                    // `Chat._parse_peer(..., fallback=True)`).
                    chat: Some(Box::new(
                        Chat::from_peer(&m.peer_id, users, chats)
                            .unwrap_or_else(|| Chat::minimal(&m.peer_id)),
                    )),
                    date: m.date,
                    edit_date: m.edit_date,
                    edit_hide: m.edit_hide,
                    text: if has_caption { None } else { content.clone() },
                    caption: if has_caption { content } else { None },
                    entities,
                    outgoing: m.out,
                    mentioned: m.mentioned,
                    silent: m.silent,
                    media,
                    has_media_spoiler: m.media.as_ref().is_some_and(|x| media_spoiler(x, media)),
                    invert_media: m.invert_media,
                    media_group_id: m.grouped_id,
                    via_bot: m
                        .via_bot_id
                        .and_then(|id| users.get(&id))
                        .and_then(User::from_raw)
                        .map(Box::new),
                    sender_business_bot: m
                        .via_business_bot_id
                        .and_then(|id| users.get(&id))
                        .and_then(User::from_raw)
                        .map(Box::new),
                    views: m.views,
                    forwards: m.forwards,
                    author_signature: m.post_author.clone(),
                    has_protected_content: m.noforwards,
                    from_scheduled: m.from_scheduled,
                    reply_markup: m.reply_markup.as_ref().map(ReplyMarkup::from_raw),
                    rich_message: m
                        .rich_message
                        .as_ref()
                        .map(|r| Box::new(RichMessage::from_raw(r))),
                    forward_origin: m
                        .fwd_from
                        .as_ref()
                        .and_then(|h| MessageOrigin::from_raw(h, users, chats))
                        .map(Box::new),
                    reactions: m
                        .reactions
                        .as_ref()
                        .map(|r| MessageReactions::from_raw(r, users, chats)),
                    ..Message::default()
                };
                Self::set_sender(&mut out, m.from_id.as_ref(), &m.peer_id, users, chats);
                Self::set_reply(&mut out, &m.reply_to);
                if let Some(enums::MessageReplyHeader::MessageReplyHeader(h)) = &m.reply_to {
                    out.external_reply =
                        ExternalReplyInfo::from_header(h, users, chats).map(Box::new);
                }
                out.sender_tag = m.from_rank.clone();
                out.summary_language_code = m.summary_from_language.clone();
                out.effect_id = m.effect;
                out.guest_bot_caller = m
                    .guestchat_via_from
                    .as_ref()
                    .and_then(|p| match p {
                        enums::Peer::PeerUser(u) => users
                            .get(&u.user_id)
                            .and_then(User::from_raw)
                            .map(|u| MessageSender::User(Box::new(u))),
                        other => Chat::from_peer(other, users, chats)
                            .map(|c| MessageSender::Chat(Box::new(c))),
                    })
                    .map(Box::new);
                if let Some(media) = &m.media {
                    out.set_media_objects(media, users, chats);
                }
                if let Some(enums::MessageMedia::MessageMediaStory(s)) = &m.media {
                    out.story = Some(Box::new(MessageStory::from_raw(s, users, chats)));
                }
                if let Some(enums::MessageMedia::MessageMediaWebPage(w)) = &m.media {
                    out.web_page_preview =
                        WebPagePreview::from_raw(w, m.invert_media).map(Box::new);
                }
                if let Some(enums::MessageMedia::MessageMediaDocument(d)) = &m.media {
                    if out.video.is_some() {
                        let alternatives = AlternativeVideo::from_alt_documents(
                            d.alt_documents.as_deref().unwrap_or_default(),
                        );
                        out.alternative_videos = (!alternatives.is_empty()).then_some(alternatives);
                    }
                }
                if let Some(enums::MessageMedia::MessageMediaToDo(t)) = &m.media {
                    out.todo = Some(TodoList::from_raw(t, users));
                }
                out
            }
        }
    }

    /// The media objects of pyrofork's `Message._parse` (its
    /// `ExternalReplyInfo._parse` too).
    pub(super) fn set_media_objects(
        &mut self,
        media: &enums::MessageMedia,
        users: &HashMap<i64, enums::User>,
        chats: &HashMap<i64, enums::Chat>,
    ) {
        use enums::MessageMedia as M;
        match media {
            M::MessageMediaGiveaway(g) => {
                self.giveaway = Some(Box::new(Giveaway::from_raw(g, chats)));
            }
            M::MessageMediaGiveawayResults(g) => {
                self.giveaway_result = Some(Box::new(GiveawayResult::from_media(g, users, chats)));
            }
            M::MessageMediaPoll(p) => {
                self.poll = Some(Box::new(Poll::from_raw(
                    &p.poll,
                    &p.results,
                    p.attached_media.as_ref(),
                    users,
                    chats,
                )));
            }
            M::MessageMediaPhoto(p) => {
                self.photo = p
                    .photo
                    .as_ref()
                    .and_then(|ph| Photo::from_raw(ph, p.ttl_seconds));
                if let (Some(photo), Some(enums::Document::Document(video))) =
                    (&mut self.photo, &p.video)
                {
                    photo.live_video = Some(Video::live_from_raw(video, p.ttl_seconds));
                }
            }
            M::MessageMediaGeo(g) => self.location = Location::from_raw(&g.geo, None),
            M::MessageMediaGeoLive(g) => self.location = Location::from_raw(&g.geo, Some(g)),
            M::MessageMediaContact(c) => self.contact = Some(Contact::from_raw(c)),
            M::MessageMediaVenue(v) => self.venue = Some(Venue::from_raw(v)),
            M::MessageMediaGame(g) => self.game = Some(Box::new(Game::from_raw(g))),
            M::MessageMediaInvoice(i) => self.invoice = Some(Box::new(Invoice::from_raw(i))),
            M::MessageMediaPaidMedia(p) => self.paid_media = Some(Box::new(PaidMedia::from_raw(p))),
            M::MessageMediaWidget(w) => self.widget = Widget::from_raw(w).map(Box::new),
            M::MessageMediaDice(d) => {
                self.dice = Some(Dice {
                    emoji: d.emoticon.clone(),
                    value: d.value,
                })
            }
            M::MessageMediaDocument(d) => {
                if let Some(enums::Document::Document(doc)) = &d.document {
                    match DocumentMedia::from_raw(doc, d.ttl_seconds) {
                        DocumentMedia::Animation(a) => self.animation = Some(a),
                        DocumentMedia::Sticker(s) => self.sticker = Some(s),
                        DocumentMedia::Video(v) => self.video = Some(v.with_cover(d)),
                        DocumentMedia::VideoNote(v) => self.video_note = Some(v),
                        DocumentMedia::Voice(v) => self.voice = Some(v),
                        DocumentMedia::Audio(a) => self.audio = Some(a),
                        DocumentMedia::Document(x) => self.document = Some(x),
                    }
                }
            }
            _ => {}
        }
    }

    /// The simple service payloads of pyrofork's `Message._parse`.
    fn set_service_fields(
        &mut self,
        m: &pyrorust_tl::types::MessageService,
        users: &HashMap<i64, enums::User>,
    ) {
        use enums::MessageAction as A;
        match &m.action {
            A::MessageActionChatAddUser(a) => {
                self.new_chat_members = Some(
                    a.users
                        .iter()
                        .filter_map(|id| User::from_id(users, *id))
                        .collect(),
                );
                self.chat_join_type = Some(ChatJoinType::ByAdd);
            }
            A::MessageActionChatJoinedByLink(_) => {
                // pyrofork: [the sender], [None] without one (left out here).
                self.new_chat_members = Some(
                    m.from_id
                        .as_ref()
                        .and_then(|p| User::from_id(users, raw_peer_id(p)))
                        .into_iter()
                        .collect(),
                );
                self.chat_join_type = Some(ChatJoinType::ByLink);
            }
            A::MessageActionChatJoinedByRequest => {
                self.chat_joined_by_request = true;
                self.chat_join_type = Some(ChatJoinType::ByRequest);
            }
            A::MessageActionChatJoinedViaCommunity(_) => {
                self.new_chat_members = self.from_user.clone().map(|u| vec![u]);
                self.chat_join_type = Some(ChatJoinType::ByCommunity);
            }
            A::MessageActionChatDeleteUser(a) => {
                self.left_chat_member = User::from_id(users, a.user_id).map(Box::new);
            }
            A::MessageActionChatEditTitle(a) => self.new_chat_title = Some(a.title.clone()),
            A::MessageActionChatDeletePhoto => self.delete_chat_photo = true,
            A::MessageActionChatMigrateTo(a) => {
                self.migrate_to_chat_id = (a.channel_id != 0).then(|| get_channel_id(a.channel_id));
            }
            A::MessageActionChannelMigrateFrom(a) => {
                self.migrate_from_chat_id = (a.chat_id != 0).then_some(a.chat_id.wrapping_neg());
            }
            A::MessageActionChatCreate(_) => self.group_chat_created = true,
            A::MessageActionChannelCreate(_) => self.channel_chat_created = true,
            A::MessageActionBoostApply(a) => self.boosts_applied = Some(a.boosts),
            A::MessageActionContactSignUp => self.contact_registered = true,
            A::MessageActionScreenshotTaken => self.screenshot_taken = true,
            A::MessageActionNoPaidMessagesTokenUsed => self.paid_messages_waived = true,
            // pyrofork tests truthiness: an empty title is no title.
            A::MessageActionTopicEdit(a) if a.title.as_deref().is_none_or(str::is_empty) => {
                if a.hidden == Some(true) {
                    self.general_topic_hidden = true;
                } else if a.closed == Some(true) {
                    self.forum_topic_closed = true;
                } else if a.hidden.is_some() {
                    self.general_topic_unhidden = true;
                } else {
                    self.forum_topic_reopened = true;
                }
            }
            A::MessageActionGroupCall(a) if a.duration.is_none_or(|d| d == 0) => {
                self.video_chat_started = true;
            }
            A::MessageActionChangeCommunity(a) if a.community_id.is_none_or(|c| c == 0) => {
                self.chat_removed_from_community = true;
            }
            _ => {}
        }
    }

    /// The service payloads of pyrofork's `Message._parse` that are objects.
    fn set_service_objects(
        &mut self,
        message: &enums::Message,
        m: &pyrorust_tl::types::MessageService,
        users: &HashMap<i64, enums::User>,
        chats: &HashMap<i64, enums::Chat>,
    ) {
        use enums::MessageAction as A;
        match &m.action {
            A::MessageActionTopicCreate(_) => {
                self.forum_topic_created = Some(Box::new(ForumTopicCreated::from_raw(message)));
            }
            A::MessageActionTopicEdit(a) if a.title.as_ref().is_some_and(|t| !t.is_empty()) => {
                self.forum_topic_edited = Some(Box::new(ForumTopicEdited::from_raw(a)));
            }
            A::MessageActionGroupCallScheduled(a) => {
                self.video_chat_scheduled = Some(VideoChatScheduled {
                    start_date: a.schedule_date,
                });
            }
            A::MessageActionGroupCall(a) => {
                self.video_chat_ended = a
                    .duration
                    .filter(|d| *d != 0)
                    .map(|duration| VideoChatEnded { duration });
            }
            A::MessageActionInviteToGroupCall(a) => {
                self.video_chat_members_invited = Some(Box::new(VideoChatMembersInvited {
                    users: a
                        .users
                        .iter()
                        .filter_map(|id| User::from_id(users, *id))
                        .collect(),
                }));
            }
            A::MessageActionWebViewDataSentMe(a) => {
                self.web_app_data = Some(Box::new(WebAppData {
                    data: a.data.clone(),
                    button_text: a.text.clone(),
                }));
            }
            A::MessageActionSetChatWallPaper(a) => {
                self.chat_wallpaper_updated = Some(Box::new(ChatWallpaper::from_raw(a)));
            }
            A::MessageActionSetChatTheme(a) => {
                self.chat_theme_updated = Some(Box::new(ChatTheme {
                    emoticon: match &a.theme {
                        enums::ChatTheme::ChatTheme(t) => Some(t.emoticon.clone()),
                        enums::ChatTheme::ChatThemeUniqueGift(_) => None,
                    },
                }));
            }
            A::MessageActionBotAllowed(a) => {
                self.bot_allowed = Some(Box::new(BotAllowed::from_raw(a)));
            }
            A::MessageActionBotInvite(a) => {
                self.bot_allowed = Some(Box::new(BotAllowed {
                    attach_menu: false,
                    from_request: false,
                    domain: None,
                    app: None,
                    inviter: User::from_id(users, a.inviter_id),
                }));
            }
            A::MessageActionRequestedPeer(a) => {
                self.chats_shared =
                    Some(Box::new(RequestedChats::from_peers(a.button_id, &a.peers)));
            }
            A::MessageActionRequestedPeerSentMe(a) => {
                self.chats_shared = Some(Box::new(RequestedChats::from_requested(
                    a.button_id,
                    &a.peers,
                )));
            }
            A::MessageActionGiveawayResults(a) => {
                self.giveaway_result = Some(Box::new(GiveawayResult::from_action(a)));
            }
            A::MessageActionGiveawayLaunch(a) => {
                self.giveaway_launched = Some(GiveawayLaunched { stars: a.stars });
            }
            A::MessageActionPollAppendAnswer(a) => {
                self.poll_option_added =
                    Some(Box::new(PollOption::from_raw(&a.answer, users, chats, 0)));
            }
            A::MessageActionPollDeleteAnswer(a) => {
                self.poll_option_deleted =
                    Some(Box::new(PollOption::from_raw(&a.answer, users, chats, 0)));
            }
            A::MessageActionChangeCommunity(a) => {
                self.chat_added_to_community = a
                    .community_id
                    .and_then(|id| community_chat(id, chats))
                    .map(Box::new);
            }
            A::MessageActionChatJoinedViaCommunity(a) => {
                self.chat_joined_from_community =
                    community_chat(a.community_id, chats).map(Box::new);
            }
            A::MessageActionManagedBotCreated(a) => {
                // As TDLib: the chat's bot for the user's messages; for those
                // the bot receives, the client fills in itself.
                let manager_bot = if m.out {
                    User::from_id(users, raw_peer_id(&m.peer_id))
                } else {
                    None
                };
                self.managed_bot_created =
                    Some(Box::new(ManagedBotCreated::from_raw(a, users, manager_bot)));
            }
            A::MessageActionNewCreatorPending(a) => {
                self.chat_owner_left = Some(Box::new(ChatOwnerLeft {
                    new_owner: (a.new_creator_id != 0)
                        .then(|| users.get(&a.new_creator_id).and_then(User::from_raw))
                        .flatten(),
                }));
            }
            A::MessageActionChangeCreator(a) => {
                self.chat_owner_changed = Some(Box::new(ChatOwnerChanged {
                    new_owner: users.get(&a.new_creator_id).and_then(User::from_raw),
                }));
            }
            A::MessageActionNoForwardsToggle(a) => {
                // The service message replies to the request, if there was one.
                let request_message_id = match &m.reply_to {
                    Some(enums::MessageReplyHeader::MessageReplyHeader(h))
                        if h.reply_to_peer_id.is_none() =>
                    {
                        h.reply_to_msg_id
                    }
                    _ => None,
                };
                self.chat_has_protected_content_toggled = Some(ChatHasProtectedContentToggled {
                    request_message_id,
                    old_has_protected_content: a.prev_value,
                    new_has_protected_content: a.new_value,
                });
            }
            A::MessageActionNoForwardsRequest(a) => {
                self.chat_has_protected_content_disable_requested =
                    ChatHasProtectedContentDisableRequested::from_raw(a);
            }
            A::MessageActionGameScore(a) => {
                let sender = m.from_id.as_ref().unwrap_or(&m.peer_id);
                self.game_high_score = Some(Box::new(GameHighScore {
                    user: User::from_id(users, raw_peer_id(sender)),
                    score: a.score,
                    position: None,
                }));
            }
            _ => {}
        }
    }

    /// pyrofork's reply / topic fields of a message.
    fn set_reply(out: &mut Message, reply: &Option<enums::MessageReplyHeader>) {
        if let Some(enums::MessageReplyHeader::MessageReplyStoryHeader(h)) = reply {
            out.reply_to_story_id = Some(h.story_id);
            match &h.peer {
                enums::Peer::PeerUser(p) => out.reply_to_story_user_id = Some(p.user_id),
                // pyrofork: get_channel_id of the raw id, a basic group's too.
                other => out.reply_to_story_chat_id = Some(get_channel_id(raw_peer_id(other))),
            }
        }
        if let Some(enums::MessageReplyHeader::MessageReplyHeader(h)) = reply {
            out.reply_to_poll_option_data = h.poll_option.clone();
            if h.quote {
                let entities: Vec<MessageEntity> = h
                    .quote_entities
                    .iter()
                    .flatten()
                    .map(MessageEntity::from_raw)
                    .collect();
                out.quote = Some(Box::new(TextQuote {
                    text: h.quote_text.clone().filter(|t| !t.is_empty()),
                    entities: (!entities.is_empty()).then_some(entities),
                    position: h.quote_offset.unwrap_or(0),
                    is_manual: true,
                }));
            }
            if let Some(peer) = &h.reply_to_peer_id {
                // pyrofork: get_channel_id of the raw id, whatever the peer's kind.
                let id = get_channel_id(raw_peer_id(peer));
                if out.chat.as_ref().map(|c| c.id) != Some(id) {
                    out.reply_to_chat_id = Some(id);
                }
            }
            if h.forum_topic {
                // Right in a topic, the "reply" is the topic's first message: not a reply.
                let thread = match h.reply_to_top_id {
                    Some(top) => {
                        out.reply_to_message_id = h.reply_to_msg_id;
                        Some(top)
                    }
                    None => h.reply_to_msg_id,
                };
                out.message_thread_id = thread;
                out.is_topic_message = true;
            } else {
                out.reply_to_message_id = h.reply_to_msg_id;
                out.reply_to_top_message_id = h.reply_to_top_id;
            }
            if h.reply_to_ephemeral {
                // The replied message is an ephemeral one, not a message of the chat.
                out.reply_to_ephemeral_message_id = out.reply_to_message_id.take();
            }
        }
        if out.message_thread_id.is_none()
            && out.chat.as_ref().is_some_and(|c| c.kind == ChatType::Forum)
        {
            out.message_thread_id = Some(1);
            out.is_topic_message = true;
        }
    }

    fn set_sender(
        out: &mut Message,
        from: Option<&enums::Peer>,
        peer: &enums::Peer,
        users: &HashMap<i64, enums::User>,
        chats: &HashMap<i64, enums::Chat>,
    ) {
        // Private chats have no from_id: the sender is the peer (pyrofork does the same).
        let sender = from.unwrap_or(peer);
        match sender {
            // A sender who didn't come along is known by id (pyrofork
            // `User._parse_id`).
            enums::Peer::PeerUser(p) => out.from_user = User::from_id(users, p.user_id),
            // pyrofork: channel posts have no sender chat (the chat is the sender).
            _ if out
                .chat
                .as_ref()
                .is_some_and(|c| c.kind == ChatType::Channel) => {}
            other => {
                out.sender_chat = Some(Box::new(
                    Chat::from_peer(other, users, chats).unwrap_or_else(|| Chat::minimal(other)),
                ))
            }
        }
    }

    /// The text or caption.
    pub fn content(&self) -> Option<&str> {
        self.text.as_deref().or(self.caption.as_deref())
    }

    /// The text or caption as HTML (pyrofork `message.text.html`).
    pub fn html(&self) -> Option<String> {
        self.content()
            .map(|t| parser::html::unparse(t, &self.entities))
    }

    /// The text or caption as Markdown (pyrofork `message.text.markdown`).
    pub fn markdown(&self) -> Option<String> {
        self.content()
            .map(|t| parser::markdown::unparse(t, &self.entities))
    }
}

impl Downloadable for Message {
    /// The message's media, in pyrofork's order: audio, document, photo,
    /// sticker, animation, video, voice, video note.
    fn media_file(&self) -> Option<MediaFile> {
        let found: [Option<&dyn Downloadable>; 9] = [
            self.audio.as_ref().map(|m| m as &dyn Downloadable),
            self.document.as_ref().map(|m| m as &dyn Downloadable),
            self.photo.as_ref().map(|m| m as &dyn Downloadable),
            self.sticker.as_ref().map(|m| m as &dyn Downloadable),
            self.animation.as_ref().map(|m| m as &dyn Downloadable),
            self.video.as_ref().map(|m| m as &dyn Downloadable),
            self.voice.as_ref().map(|m| m as &dyn Downloadable),
            self.video_note.as_ref().map(|m| m as &dyn Downloadable),
            self.new_chat_photo
                .as_deref()
                .map(|m| m as &dyn Downloadable),
        ];
        found.into_iter().flatten().find_map(|m| m.media_file())
    }
}

/// pyrofork `Chat._parse_community`: the community of `chats`, or one with
/// only its id.
fn community_chat(id: i64, chats: &HashMap<i64, enums::Chat>) -> Option<Chat> {
    if id == 0 {
        return None;
    }
    match chats.get(&id) {
        Some(c @ (enums::Chat::Community(_) | enums::Chat::CommunityForbidden(_))) => {
            Chat::from_raw(c)
        }
        _ => Some(Chat::new(get_channel_id(id), ChatType::Community)),
    }
}
