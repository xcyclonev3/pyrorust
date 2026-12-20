//! Client methods by category.

pub mod actions;
pub mod auth;
pub mod bots;
pub mod bound;
pub mod business;
pub mod chat_extras;
pub mod chat_members;
pub mod chat_photos;
pub mod chats;
pub mod communities;
pub mod contacts;
pub mod copy;
pub mod dialogs;
pub mod drafts;
pub mod effects;
pub mod ephemeral_messages;
pub mod files;
pub mod folders;
pub mod forums;
pub mod forward;
pub mod gift_extras;
pub mod gifts;
pub mod history;
pub mod inline_edit;
pub mod input_media;
pub mod invite_links;
pub mod media;
pub mod media_group;
pub mod media_misc;
pub mod message_bound;
pub mod message_click;
pub mod message_edits;
pub mod message_replies;
pub mod messages;
pub mod password;
pub mod payments;
pub mod phone;
pub mod polls;
pub mod posts;
pub mod pyromod;
pub mod rich_messages;
pub mod search;
pub mod sticker_names;
pub mod stickers;
pub mod stories;
pub mod story_posts;
pub mod text_composition;
pub mod threads;
pub mod todo;
pub mod translations;
pub mod users;
pub mod utilities;
pub mod wallet;
pub mod web_page;
pub mod welcome_messages;
pub mod widgets;

/// The flood wait threshold of a read that pages or fetches one thing and has always waited up to a
/// minute; [`ClientConfig::method_sleep_threshold`] replaces it.
pub(crate) const PAGE_SLEEP_THRESHOLD: i64 = 60;

/// The flood wait threshold of a read that has always waited out any flood wait (a negative
/// threshold); [`ClientConfig::method_sleep_threshold`] replaces it.
pub(crate) const ALWAYS_WAIT: i64 = -1;
