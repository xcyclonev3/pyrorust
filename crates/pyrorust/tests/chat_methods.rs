//! get_chat, get_chat_preview, restrict_chat_member and set_chat_permissions,
//! compared byte for byte with every request pyrofork makes and with what it
//! returns. The fake server gives
//! pyrofork's answers, in order.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use pyrorust::types::{
    BusinessInfo, BusinessMessage, BusinessSchedule, Chat, ChatPreview, ChatShareTheme, ChatType,
    MessageEntityType, Reaction, ReactionType, StoryItem,
};
use pyrorust::{ClientError, InputChatPermissions, PeerRef};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, Deserializable, Identifiable};
use serde_json::{json, Value};

use common::{raw_user, responder, started, WorkDir};

const GROUP: i64 = -300;
const SUPERGROUP: i64 = -1_000_000_000_400;
const COMMUNITY: i64 = -1_000_000_000_500;
const LINK: &str = "https://t.me/+AbCd_123";
const DATE: i32 = 1_700_000_000;

/// The requests of these methods, answered from the vectors.
const REQUESTS: [u32; 11] = [
    functions::users::GetUsers::CONSTRUCTOR_ID,
    functions::messages::GetStickerSet::CONSTRUCTOR_ID,
    functions::messages::CheckChatInvite::CONSTRUCTOR_ID,
    functions::channels::GetFullChannel::CONSTRUCTOR_ID,
    functions::users::GetFullUser::CONSTRUCTOR_ID,
    functions::messages::GetFullChat::CONSTRUCTOR_ID,
    functions::channels::GetChannels::CONSTRUCTOR_ID,
    functions::channels::GetMessages::CONSTRUCTOR_ID,
    functions::messages::GetMessages::CONSTRUCTOR_ID,
    functions::channels::EditBanned::CONSTRUCTOR_ID,
    functions::messages::EditChatDefaultBannedRights::CONSTRUCTOR_ID,
];

/// pyrofork sends `resolve_peer`'s InputPeer* where the schema wants an
/// InputChannel / InputUser; pyrorust sends those. Same fields, other
/// constructor ids.
fn normalise(body: &[u8]) -> Vec<u8> {
    const SWAPS: [(u32, u32); 3] = [
        (0x27bc_bbfc, 0xf35a_ec28), // inputPeerChannel → inputChannel
        (0xdde8_a54c, 0xf211_58c6), // inputPeerUser → inputUser
        (0x7da0_7ec9, 0xf7c1_b13f), // inputPeerSelf → inputUserSelf
    ];
    let mut out = body.to_vec();
    let at = match u32::from_le_bytes(body[..4].try_into().unwrap()) {
        functions::channels::GetFullChannel::CONSTRUCTOR_ID
        | functions::channels::GetMessages::CONSTRUCTOR_ID
        | functions::channels::EditBanned::CONSTRUCTOR_ID
        | functions::users::GetFullUser::CONSTRUCTOR_ID => 4,
        // A vector of one channel or user.
        functions::channels::GetChannels::CONSTRUCTOR_ID
        | functions::users::GetUsers::CONSTRUCTOR_ID => 12,
        _ => return out,
    };
    for (from, to) in SWAPS {
        if out[at..at + 4] == from.to_le_bytes() {
            out[at..at + 4].copy_from_slice(&to.to_le_bytes());
        }
    }
    out
}

fn kind(k: ChatType) -> &'static str {
    match k {
        ChatType::Private => "PRIVATE",
        ChatType::Bot => "BOT",
        ChatType::Group => "GROUP",
        ChatType::Supergroup => "SUPERGROUP",
        ChatType::Channel => "CHANNEL",
        ChatType::Forum => "FORUM",
        ChatType::Monoforum => "MONOFORUM",
        ChatType::Community => "COMMUNITY",
        _ => panic!("a new chat type"),
    }
}

fn reactions(reactions: &[Reaction]) -> Value {
    json!(reactions
        .iter()
        .map(|x| json!([
            match x.kind {
                ReactionType::Emoji => "EMOJI",
                ReactionType::CustomEmoji => "CUSTOM_EMOJI",
                ReactionType::Paid => "PAID",
                other => panic!("{other:?}"),
            },
            x.emoji,
            x.custom_emoji_id
        ]))
        .collect::<Vec<_>>())
}

fn business_message(m: &BusinessMessage) -> Value {
    let r = &m.recipients;
    json!([
        m.shortcut_id,
        m.is_greeting,
        m.is_away,
        m.no_activity_days,
        m.offline_only,
        [
            r.existing_chats,
            r.new_chats,
            r.contacts,
            r.non_contacts,
            r.exclude_selected,
            (!r.users.is_empty()).then(|| r.users.iter().map(|u| u.id).collect::<Vec<_>>())
        ],
        m.schedule.map(|s| match s {
            BusinessSchedule::Always => "ALWAYS",
            BusinessSchedule::OutsideWorkHours => "OUTSIDE_WORK_HOURS",
            BusinessSchedule::Custom => "CUSTOM",
            _ => "UNKNOWN",
        }),
        m.start_date,
        m.end_date
    ])
}

fn business(b: &BusinessInfo) -> Value {
    json!([
        b.address,
        b.location
            .as_ref()
            .map(|l| json!([l.latitude, l.longitude])),
        b.greeting_message.as_ref().map(business_message),
        b.away_message.as_ref().map(business_message),
        b.working_hours.as_ref().map(|h| json!([
            h.timezone,
            h.working_hours
                .iter()
                .map(|o| json!([o.start_minute, o.end_minute]))
                .collect::<Vec<_>>(),
            h.is_open_now
        ]))
    ])
}

fn described(chat: &Chat) -> Value {
    let id = |c: &Option<Box<Chat>>| c.as_ref().map(|c| c.id);
    json!({"chat": {
        "id": chat.id,
        "type": kind(chat.kind),
        "title": chat.title,
        "username": chat.username,
        "first_name": chat.first_name,
        "flags": [
            chat.has_protected_content, chat.is_participants_hidden, chat.is_antispam,
            chat.is_paid_reactions_available, chat.is_gifts_available,
            chat.is_auto_translation_enabled, chat.can_set_sticker_set,
            chat.has_welcome_messages, chat.uses_unofficial_app
        ],
        "bio": chat.bio,
        "description": chat.description,
        "folder_id": chat.folder_id,
        "invite_link": chat.invite_link,
        "pinned_message": chat.pinned_message.as_ref().map(|m| json!([m.id, m.text])),
        "sticker_set_name": chat.sticker_set_name,
        "slow_mode_delay": chat.slow_mode_delay,
        "linked_chat": id(&chat.linked_chat),
        "linked_forum": id(&chat.linked_forum),
        "send_as_chat": id(&chat.send_as_chat),
        "personal_chat": id(&chat.personal_chat),
        "birthday": chat.birthday.map(|b| json!([b.day, b.month, b.year])),
        "max_reaction_count": chat.max_reaction_count,
        "gifts_count": chat.gifts_count,
        "members_count": chat.members_count,
        "join_requests_count": chat.join_requests_count,
        "administrators_count": chat.administrators_count,
        "banned_members_count": chat.banned_members_count,
        "chat_requests_count": chat.chat_requests_count,
        "guard_bot": chat.guard_bot.as_ref().map(|u| u.id),
        "manager_bot": chat.manager_bot.as_ref().map(|u| u.id),
        "permissions": chat.permissions.as_ref().map(|p| json!([
            p.can_send_messages, p.can_send_photos, p.can_pin_messages, p.can_change_info
        ])),
        "available_reactions": chat.available_reactions.as_ref().map(|r| json!([
            r.all_are_enabled,
            r.allow_custom_emoji,
            reactions(&r.reactions)
        ])),
        "bot_verification": chat.bot_verification.as_ref().map(|v| json!([
            v.bot.as_ref().map(|u| u.id),
            v.custom_emoji_id,
            v.description,
            v.description_entities.iter().map(|e| json!([
                match e.kind {
                    MessageEntityType::Bold => "BOLD",
                    other => panic!("{other:?}"),
                },
                e.offset,
                e.length
            ])).collect::<Vec<_>>()
        ])),
        "wallpaper": chat.wallpaper.as_ref().map(|w| json!([
            w.file_name, w.info.file_unique_id, w.info.file_size, w.info.mime_type
        ])),
        "business_info": chat.business_info.as_deref().map(business),
        // pyrofork: none for none.
        "stories": (!chat.stories.is_empty()).then(|| chat
            .stories
            .iter()
            .map(|x| {
                let (kind, id, user, sender) = match x {
                    StoryItem::Story(s) => ("Story", s.id, &s.from_user, &s.sender_chat),
                    StoryItem::Skipped(s) => ("StorySkipped", s.id, &s.from_user, &s.sender_chat),
                    StoryItem::Deleted(s) => ("StoryDeleted", s.id, &s.from_user, &s.sender_chat),
                };
                json!([kind, id, user.as_ref().map(|u| u.id), sender.as_ref().map(|c| c.id)])
            })
            .collect::<Vec<_>>()),
        "share_theme": chat.share_theme.as_deref().map(|t| match t {
            ChatShareTheme::Emoji(e) => json!(["emoji", reactions(&e.emojis), e.background_backdrop_id]),
            ChatShareTheme::UniqueGift(g) => json!([
                "gift",
                g.id,
                g.attributes
                    .iter()
                    .filter_map(|a| a.sticker.as_ref().map(|s| s.set_name.clone()))
                    .collect::<Vec<_>>()
            ]),
            _ => json!(null),
        }),
        // pyrofork: none for none.
        "community_chats": (!chat.community_chats.is_empty()).then(|| chat
            .community_chats
            .iter()
            .map(|c| json!([c.chat.id, c.can_view_history, c.is_hidden]))
            .collect::<Vec<_>>()),
    }})
}

fn preview(p: &ChatPreview) -> Value {
    let kind = match p.kind {
        ChatType::Group => "group",
        ChatType::Channel => "channel",
        ChatType::Supergroup => "supergroup",
        other => panic!("{other:?}"),
    };
    json!({"preview": [
        p.title, kind, p.members_count, p.photo.is_some(),
        p.members.iter().map(|u| u.id).collect::<Vec<_>>()
    ]})
}

fn answer_chats(case: &Value) -> Vec<enums::Chat> {
    let raw = hex::decode(case["answers"][0].as_str().unwrap()).unwrap();
    let enums::messages::ChatFull::ChatFull(r) =
        enums::messages::ChatFull::from_bytes(&raw).unwrap();
    r.chats
}

#[tokio::test]
async fn requests_match_pyrofork() {
    let queue: Arc<Mutex<VecDeque<Vec<u8>>>> = Arc::default();
    let answers = queue.clone();
    let serve = responder(move |r: &ReceivedRequest| {
        let id = r.constructor_id();
        let mut answers = answers.lock().unwrap();
        // The client's own users.getUsers at start (get_me) is the fake
        // server's: only a case's answers are queued.
        if !REQUESTS.contains(&id)
            || (id == functions::users::GetUsers::CONSTRUCTOR_ID && answers.is_empty())
        {
            return None;
        }
        Some(vec![match answers.pop_front() {
            Some(answer) => Reply::Result(answer),
            // A request pyrofork doesn't make fails instead of waiting.
            None => Reply::Error(400, format!("UNEXPECTED_{id:08x}")),
        }])
    });
    let server = FakeServer::start(TransportKind::Abridged, serve)
        .await
        .unwrap();
    let dir = WorkDir::new("chat-methods-golden");
    let client = started(&server, &dir).await;
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("vectors/pyrofork_chat_methods.json")).unwrap();
    let case = |name: &str| cases.iter().find(|c| c["case"] == name).unwrap();
    // resolve_peer's peers in the generator: users (access hash 7 * id), the
    // supergroup, as its full chat brings it.
    let mut chats = answer_chats(case("supergroup"));
    // The community, which fetch_peers doesn't cache, as a channel with its
    // access hash: its inputPeerChannel (500, 10).
    let community = chats
        .iter()
        .find_map(|c| match c {
            enums::Chat::Channel(c) => Some(c.clone()),
            _ => None,
        })
        .map(|mut c| {
            c.id = 500;
            c.access_hash = Some(10);
            enums::Chat::Channel(c)
        })
        .unwrap();
    chats.push(community);
    client
        .fetch_peers(
            &[
                raw_user(7, "Alice", None, false),
                raw_user(8, "Bob", None, true),
            ],
            &chats,
        )
        .unwrap();
    let chat = |r: Result<Chat, ClientError>| described(&r.unwrap());
    let perms = InputChatPermissions::default;
    for case in &cases {
        let name = case["case"].as_str().unwrap();
        *queue.lock().unwrap() = case["answers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| hex::decode(a.as_str().unwrap()).unwrap())
            .collect();
        let before = server.requests().len();
        let got = match name {
            "supergroup"
            | "supergroup bare"
            | "wallpaper without file"
            | "share theme without emoji" => chat(client.get_chat(SUPERGROUP).await),
            "group" | "group no reactions" => chat(client.get_chat(GROUP).await),
            "user" => chat(client.get_chat(7).await),
            "me" => chat(client.get_chat(PeerRef::Me).await),
            "user pinned zero" | "business away" | "business always" | "share theme default" => {
                chat(client.get_chat(8).await)
            }
            "community" | "community without chats" => {
                // pyrofork's fetch_peers (and pyrorust's) caches no
                // communities, so neither resolves one by id; the generator's
                // resolve_peer does. The full community is parsed alone.
                let raw = hex::decode(case["answers"][0].as_str().unwrap()).unwrap();
                queue.lock().unwrap().clear();
                let got = described(&Chat::from_chat_full(
                    &enums::messages::ChatFull::from_bytes(&raw).unwrap(),
                ));
                assert_eq!(got["chat"], case["chat"], "{name}");
                assert_eq!(got["chat"]["id"], COMMUNITY);
                continue;
            }
            "link member" => chat(client.get_chat(LINK).await),
            "link preview" => preview(&client.get_chat_preview(LINK).await.unwrap()),
            "restrict all" | "restrict none" => chat(
                client
                    .restrict_chat_member(
                        SUPERGROUP,
                        7,
                        InputChatPermissions {
                            all_perms: Some(name == "restrict all"),
                            ..perms()
                        },
                        0,
                    )
                    .await,
            ),
            "restrict messages" => chat(
                client
                    .restrict_chat_member(
                        SUPERGROUP,
                        7,
                        InputChatPermissions {
                            can_send_messages: Some(true),
                            ..perms()
                        },
                        0,
                    )
                    .await,
            ),
            "restrict media" => chat(
                client
                    .restrict_chat_member(
                        SUPERGROUP,
                        7,
                        InputChatPermissions {
                            can_send_media_messages: Some(false),
                            can_pin_messages: Some(true),
                            can_edit_tag: Some(false),
                            ..perms()
                        },
                        DATE + 3600,
                    )
                    .await,
            ),
            "restrict open chat" => chat(
                client
                    .restrict_chat_member(
                        SUPERGROUP,
                        7,
                        InputChatPermissions {
                            can_invite_users: Some(false),
                            ..perms()
                        },
                        0,
                    )
                    .await,
            ),
            "permissions all" => chat(
                client
                    .set_chat_permissions(
                        SUPERGROUP,
                        InputChatPermissions {
                            all_perms: Some(false),
                            can_edit_chat_list: Some(false),
                            ..perms()
                        },
                    )
                    .await,
            ),
            "permissions all chat list" => chat(
                client
                    .set_chat_permissions(
                        SUPERGROUP,
                        InputChatPermissions {
                            all_perms: Some(true),
                            ..perms()
                        },
                    )
                    .await,
            ),
            "permissions keep" => chat(
                client
                    .set_chat_permissions(
                        SUPERGROUP,
                        InputChatPermissions {
                            can_change_info: Some(false),
                            ..perms()
                        },
                    )
                    .await,
            ),
            "permissions group" => chat(
                client
                    .set_chat_permissions(
                        GROUP,
                        InputChatPermissions {
                            can_send_messages: Some(false),
                            can_send_media_messages: Some(true),
                            can_edit_chat_list: Some(true),
                            ..perms()
                        },
                    )
                    .await,
            ),
            "permissions community" => chat(
                client
                    .set_chat_permissions(
                        COMMUNITY,
                        InputChatPermissions {
                            can_edit_chat_list: Some(false),
                            ..perms()
                        },
                    )
                    .await,
            ),
            other => panic!("no Rust call for {other}"),
        };
        let mut want = case.clone();
        for key in ["case", "requests", "answers"] {
            want.as_object_mut().unwrap().remove(key);
        }
        assert_eq!(got, want, "{name}");
        let sent: Vec<String> = server.requests()[before..]
            .iter()
            .filter(|r| REQUESTS.contains(&r.constructor_id()))
            .map(|r| hex::encode(&r.body))
            .collect();
        let expected: Vec<String> = case["requests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| hex::encode(normalise(&hex::decode(r.as_str().unwrap()).unwrap())))
            .collect();
        assert_eq!(sent, expected, "{name}");
        assert!(queue.lock().unwrap().is_empty(), "{name}: answers left");
    }
    assert_eq!(cases.len(), 26);

    // get_chat with a link to a chat the account isn't in points to
    // get_chat_preview (pyrofork returns the preview).
    let preview = case("link preview");
    *queue.lock().unwrap() = [hex::decode(preview["answers"][0].as_str().unwrap()).unwrap()].into();
    assert!(matches!(
        client.get_chat(LINK).await,
        Err(ClientError::InvalidArgument(_))
    ));
    client.stop().await;
}
