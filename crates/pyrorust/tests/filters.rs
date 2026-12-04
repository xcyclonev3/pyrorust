//! Port of pyrofork tests/filters/test_command.py, plus filter combinators.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use pyrorust::filters::{self, parse_command, Command, CommandOptions, Filter};
use pyrorust::types::{
    Chat, ChatType, Message, MessageMediaType as M, MessageOrigin, MessageServiceType as S, User,
};

fn opts() -> CommandOptions {
    CommandOptions {
        username: Some("username".into()),
        ..CommandOptions::default()
    }
}

fn cmd(text: &str, commands: &[&str], options: &CommandOptions) -> Option<Vec<String>> {
    parse_command(text, commands, options)
        .map(|Command { name, args }| std::iter::once(name).chain(args).collect())
}

#[test]
fn single_and_multiple() {
    assert!(cmd("/start", &["start"], &opts()).is_some());
    let o = opts();
    assert!(cmd("/start", &["start", "help"], &o).is_some());
    assert!(cmd("/help", &["start", "help"], &o).is_some());
    assert!(cmd("/settings", &["start", "help"], &o).is_none());
}

#[test]
fn prefixes() {
    let o = CommandOptions {
        prefixes: vec![".".into(), "!".into(), "#".into()],
        ..opts()
    };
    for t in [".start", "!start", "#start"] {
        assert!(cmd(t, &["start"], &o).is_some(), "{t}");
    }
    assert!(cmd("/start", &["start"], &o).is_none());
}

#[test]
fn case_sensitivity() {
    let sensitive = CommandOptions {
        case_sensitive: true,
        ..opts()
    };
    assert!(cmd("/start", &["start"], &sensitive).is_some());
    assert!(cmd("/StArT", &["start"], &sensitive).is_none());
    assert!(cmd("/StArT", &["start"], &opts()).is_some());
}

#[test]
fn with_mention() {
    assert!(cmd("/start@username", &["start"], &opts()).is_some());
    assert!(cmd("/start@UserName", &["start"], &opts()).is_some());
    assert!(cmd("/start@another", &["start"], &opts()).is_none());
}

#[test]
fn with_args() {
    let o = opts();
    assert_eq!(cmd("/start", &["start"], &o).unwrap(), ["start"]);
    assert_eq!(cmd("/StArT", &["start"], &o).unwrap(), ["start"]);
    assert_eq!(cmd("/start@username", &["start"], &o).unwrap(), ["start"]);
    assert_eq!(
        cmd("/start a b c", &["start"], &o).unwrap(),
        ["start", "a", "b", "c"]
    );
    assert_eq!(
        cmd("/start@username a b c", &["start"], &o).unwrap(),
        ["start", "a", "b", "c"]
    );
    assert_eq!(
        cmd("/start 'a b' c", &["start"], &o).unwrap(),
        ["start", "a b", "c"]
    );
    assert_eq!(
        cmd("/start     a     b     \"c     d\"", &["start"], &o).unwrap(),
        ["start", "a", "b", "c     d"]
    );
}

fn message(text: Option<&str>, caption: Option<&str>) -> Message {
    Message {
        id: 1,
        text: text.map(str::to_string),
        caption: caption.map(str::to_string),
        ..Message::default()
    }
}

#[test]
fn captions_and_no_text() {
    let f = filters::command(&["start"], opts());
    assert!(f.check(&message(None, Some("/start"))));
    assert!(!f.check(&message(None, None)));
}

#[test]
fn combinators() {
    let m = message(Some("/start"), None);
    assert!((filters::text() & filters::incoming()).check(&m));
    assert!(!(filters::text() & filters::outgoing()).check(&m));
    assert!((filters::outgoing() | filters::text()).check(&m));
    assert!((!filters::media()).check(&m));
}

/// Each media filter matches its media type only (pyrofork's `bool(m.<media>)`).
#[test]
fn media_filters() {
    let table: Vec<(Filter, M)> = vec![
        (filters::audio(), M::Audio),
        (filters::document(), M::Document),
        (filters::photo(), M::Photo),
        (filters::sticker(), M::Sticker),
        (filters::animation(), M::Animation),
        (filters::game(), M::Game),
        (filters::giveaway(), M::Giveaway),
        (filters::giveaway_result(), M::GiveawayResult),
        (filters::video(), M::Video),
        (filters::voice(), M::Voice),
        (filters::video_note(), M::VideoNote),
        (filters::contact(), M::Contact),
        (filters::location(), M::Location),
        (filters::venue(), M::Venue),
        (filters::web_page(), M::WebPagePreview),
        (filters::poll(), M::Poll),
        (filters::dice(), M::Dice),
    ];
    for (i, (filter, kind)) in table.iter().enumerate() {
        for (j, (_, other)) in table.iter().enumerate() {
            let m = Message {
                media: Some(*other),
                ..Message::default()
            };
            assert_eq!(
                filter.check(&m),
                i == j || kind == other,
                "{kind:?} vs {other:?}"
            );
        }
        assert!(!filter.check(&Message::default()));
        assert!(filters::media().check(&Message {
            media: Some(*kind),
            ..Message::default()
        }));
    }
}

#[test]
fn service_filters() {
    let table: Vec<(Filter, S)> = vec![
        (filters::new_chat_members(), S::NewChatMembers),
        (filters::left_chat_member(), S::LeftChatMembers),
        (filters::new_chat_title(), S::NewChatTitle),
        (filters::new_chat_photo(), S::NewChatPhoto),
        (filters::delete_chat_photo(), S::DeleteChatPhoto),
        (filters::group_chat_created(), S::GroupChatCreated),
        (filters::channel_chat_created(), S::ChannelChatCreated),
        (filters::migrate_to_chat_id(), S::MigrateToChatId),
        (filters::migrate_from_chat_id(), S::MigrateFromChatId),
        (filters::pinned_message(), S::PinnedMessage),
        (filters::game_high_score(), S::GameHighScore),
        (filters::video_chat_started(), S::VideoChatStarted),
        (filters::video_chat_ended(), S::VideoChatEnded),
        (
            filters::video_chat_members_invited(),
            S::VideoChatMembersInvited,
        ),
        (filters::successful_payment(), S::SuccessfulPayment),
        (filters::forum_topic_closed(), S::ForumTopicClosed),
        (filters::forum_topic_created(), S::ForumTopicCreated),
        (filters::forum_topic_edited(), S::ForumTopicEdited),
        (filters::forum_topic_reopened(), S::ForumTopicReopened),
        (filters::general_forum_topic_hidden(), S::GeneralTopicHidden),
        (
            filters::general_forum_topic_unhidden(),
            S::GeneralTopicUnhidden,
        ),
        (filters::gift_code(), S::GiftCode),
        (filters::star_gift(), S::Gift),
    ];
    for (filter, kind) in &table {
        for (_, other) in &table {
            let m = Message {
                service: Some(*other),
                ..Message::default()
            };
            assert_eq!(filter.check(&m), kind == other, "{kind:?} vs {other:?}");
        }
        assert!(filters::service().check(&Message {
            service: Some(*kind),
            ..Message::default()
        }));
    }
    assert!(!filters::service().check(&Message::default()));
}

fn chat(kind: ChatType) -> Option<Chat> {
    Some(Chat {
        id: -100,
        kind,
        title: Some("t".into()),
        username: None,
        first_name: None,
        last_name: None,
        is_verified: false,
        is_scam: false,
    })
}

#[test]
fn sender_and_flag_filters() {
    let me = User {
        id: 1,
        is_self: true,
        ..User::default()
    };
    let bot = User {
        id: 2,
        is_bot: true,
        ..User::default()
    };
    let from = |u: &User| Message {
        from_user: Some(u.clone()),
        ..Message::default()
    };
    assert!(filters::me().check(&from(&me)));
    assert!(filters::me().check(&Message {
        outgoing: true,
        ..Message::default()
    }));
    assert!(!filters::me().check(&from(&bot)));
    assert!(filters::bot().check(&from(&bot)) && !filters::bot().check(&from(&me)));

    let flag = |f: Filter, m: Message| assert!(f.check(&m) && !f.check(&Message::default()));
    flag(
        filters::react(),
        Message {
            edit_hide: true,
            ..Message::default()
        },
    );
    flag(
        filters::caption(),
        Message {
            caption: Some("c".into()),
            ..Message::default()
        },
    );
    flag(
        filters::media_group(),
        Message {
            media_group_id: Some(5),
            ..Message::default()
        },
    );
    flag(
        filters::media_spoiler(),
        Message {
            has_media_spoiler: true,
            ..Message::default()
        },
    );
    flag(
        filters::mentioned(),
        Message {
            mentioned: true,
            ..Message::default()
        },
    );
    flag(
        filters::via_bot(),
        Message {
            via_bot: Some(bot.clone()),
            ..Message::default()
        },
    );
    flag(
        filters::scheduled(),
        Message {
            scheduled: true,
            ..Message::default()
        },
    );
    flag(
        filters::from_scheduled(),
        Message {
            from_scheduled: true,
            ..Message::default()
        },
    );
    flag(
        filters::forwarded(),
        Message {
            forward_origin: Some(MessageOrigin::HiddenUser {
                date: 1,
                sender_user_name: "x".into(),
            }),
            ..Message::default()
        },
    );
}

#[test]
fn linked_channel_and_created_chats() {
    let post = Message {
        forward_origin: Some(MessageOrigin::Channel {
            date: 1,
            chat: chat(ChatType::Channel),
            message_id: 3,
            author_signature: None,
        }),
        ..Message::default()
    };
    assert!(filters::linked_channel().check(&post));
    let forwarded_by_user = Message {
        from_user: Some(User::default()),
        ..post.clone()
    };
    assert!(!filters::linked_channel().check(&forwarded_by_user));

    let created = |kind| Message {
        service: Some(S::ChannelChatCreated),
        chat: chat(kind),
        ..Message::default()
    };
    assert!(filters::supergroup_chat_created().check(&created(ChatType::Supergroup)));
    assert!(!filters::supergroup_chat_created().check(&created(ChatType::Channel)));
    assert!(filters::channel_chat_created().check(&created(ChatType::Supergroup)));
}

#[test]
fn regex_matches_text_or_caption() {
    let f = filters::regex(r"(?i)^hello\s+(\w+)").unwrap();
    assert!(f.check(&message(Some("Hello world"), None)));
    assert!(f.check(&message(None, Some("hello there"))));
    assert!(!f.check(&message(Some("say hello world"), None)));
    assert!(!f.check(&message(None, None)));
    assert!(filters::regex("(unclosed").is_err());
}

#[test]
fn keyboard_filters() {
    use pyrorust::types::{InlineKeyboardMarkup, ReplyKeyboardMarkup, ReplyMarkup};
    let with = |k| Message {
        reply_markup: Some(k),
        ..Message::default()
    };
    let inline = with(ReplyMarkup::InlineKeyboard(InlineKeyboardMarkup::default()));
    let reply = with(ReplyMarkup::ReplyKeyboard(ReplyKeyboardMarkup::default()));
    let force = with(ReplyMarkup::ForceReply {
        selective: false,
        placeholder: None,
    });
    assert!(filters::inline_keyboard().check(&inline) && !filters::inline_keyboard().check(&reply));
    assert!(filters::reply_keyboard().check(&reply) && !filters::reply_keyboard().check(&inline));
    assert!(!filters::reply_keyboard().check(&force) && !filters::inline_keyboard().check(&force));
}
