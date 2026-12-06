//! get_chat_event_log, compared byte for byte with every request pyrofork
//! makes and with the events it yields. The fake server gives
//! pyrofork's answers, in order.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use pyrorust::types::{
    ChatEvent, ChatEventAction, ChatEventFilter, ChatInviteLink, ChatMember, ChatMemberStatus,
    ChatPermissions, ForumTopic, Message, Peer, User,
};
use pyrorust::{GetChatEventLogOptions, PeerRef};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, Deserializable, Identifiable};
use serde_json::{json, Map, Value};

use common::{golden, input_channel, raw_user, responder, started, WorkDir};

const SUPERGROUP: i64 = -1_001_234_567_890;

fn channel(id: i64, access_hash: i64) -> enums::Chat {
    let enums::Chat::Channel(mut c) =
        enums::Chat::from_bytes(&golden("types.channel unset")).unwrap()
    else {
        panic!("not a channel")
    };
    c.id = id;
    c.access_hash = Some(access_hash);
    c.megagroup = true;
    c.title = "Group".into();
    enums::Chat::Channel(c)
}

/// The requests of the method: the event log, and the replied messages.
const REQUESTS: [u32; 2] = [
    functions::channels::GetAdminLog::CONSTRUCTOR_ID,
    functions::channels::GetMessages::CONSTRUCTOR_ID,
];

/// pyrofork puts `resolve_peer`'s inputPeerChannel in the InputChannel and
/// its inputPeerUsers in the admins' InputUsers; pyrorust sends what the
/// schema wants. Same fields, other constructor ids.
fn schema_peers(body: &[u8]) -> Vec<u8> {
    if body[..4] != functions::channels::GetAdminLog::CONSTRUCTOR_ID.to_le_bytes() {
        return input_channel(body);
    }
    const INPUT_PEER_CHANNEL: [u8; 4] = 0x27bc_bbfc_u32.to_le_bytes();
    const INPUT_CHANNEL: [u8; 4] = 0xf35a_ec28_u32.to_le_bytes();
    const INPUT_PEER_USER: [u8; 4] = 0xdde8_a54c_u32.to_le_bytes();
    const INPUT_USER: [u8; 4] = 0xf211_58c6_u32.to_le_bytes();
    const VECTOR: [u8; 4] = 0x1cb5_c415_u32.to_le_bytes();
    let mut out = body.to_vec();
    // Constructor and flags, then the channel.
    if body.get(8..12) == Some(&INPUT_PEER_CHANNEL[..]) {
        out[8..12].copy_from_slice(&INPUT_CHANNEL);
    }
    // The admins: the only vector, after the channel (28 bytes in all).
    if let Some(at) = body[28..].windows(4).position(|w| w == VECTOR) {
        let at = 28 + at;
        let count = u32::from_le_bytes(body[at + 4..at + 8].try_into().unwrap()) as usize;
        for i in 0..count {
            let item = at + 8 + 20 * i;
            if body[item..item + 4] == INPUT_PEER_USER {
                out[item..item + 4].copy_from_slice(&INPUT_USER);
            }
        }
    }
    out
}

fn user(u: &User) -> Value {
    json!([u.id, u.first_name])
}

fn message(m: &Message) -> Value {
    json!([
        m.id,
        m.chat.as_ref().map(|c| c.id),
        m.text,
        m.from_user.as_ref().map(|u| u.id),
        m.reply_to_message.as_ref().and_then(|r| r.text.clone()),
    ])
}

fn member(m: &ChatMember) -> Value {
    let status = match m.status {
        ChatMemberStatus::Owner => "OWNER",
        ChatMemberStatus::Administrator => "ADMINISTRATOR",
        ChatMemberStatus::Member => "MEMBER",
        ChatMemberStatus::Restricted => "RESTRICTED",
        ChatMemberStatus::Left => "LEFT",
        ChatMemberStatus::Banned => "BANNED",
        _ => unreachable!("a variant this test doesn't know"),
    };
    json!([
        status,
        m.user.as_ref().map(|u| u.id),
        m.custom_title,
        m.privileges.as_ref().map(|p| p.can_pin_messages),
        m.permissions.as_ref().map(|p| p.can_send_messages),
    ])
}

fn link(i: &ChatInviteLink) -> Value {
    json!([
        i.invite_link,
        i.creator.as_ref().map(|u| u.id),
        i.name,
        i.is_revoked,
        i.member_limit
    ])
}

fn permissions(p: &ChatPermissions) -> Value {
    json!([p.can_send_messages, p.can_send_polls])
}

fn topic(t: &ForumTopic) -> Value {
    if t.is_deleted {
        return json!({"deleted": t.id});
    }
    let from_id = match t.from_id.as_ref().unwrap() {
        Peer::User { user_id } => json!(["user", user_id]),
        Peer::Channel { channel_id } => json!(["channel", channel_id]),
        Peer::Chat { chat_id } => json!(["chat", chat_id]),
        _ => unreachable!("a variant this test doesn't know"),
    };
    json!({"id": t.id, "date": t.date, "title": t.title, "icon_color": t.icon_color,
           "top_message": t.top_message, "read_inbox_max_id": t.read_inbox_max_id,
           "read_outbox_max_id": t.read_outbox_max_id, "unread_count": t.unread_count,
           "unread_mentions_count": t.unread_mentions_count,
           "unread_reactions_count": t.unread_reactions_count, "from_id": from_id, "my": t.my,
           "closed": t.closed, "pinned": t.pinned, "short": t.short,
           "icon_emoji_id": t.icon_emoji_id,
           "unread_poll_votes_count": t.unread_poll_votes_count,
           "draft": t.draft.as_ref().and_then(|d| d.text.clone())})
}

/// `MessageDeleted` as pyrofork names it: `MESSAGE_DELETED`.
fn upper_snake(name: &str) -> String {
    let mut out = String::new();
    for (i, c) in name.chars().enumerate() {
        if c.is_uppercase() && i > 0 {
            out.push('_');
        }
        out.push(c.to_ascii_uppercase());
    }
    out
}

/// The event as the generator describes it: the fields that are set.
fn described(e: &ChatEvent) -> Value {
    let action = match &e.action {
        ChatEventAction::Unknown(name) => format!("ChatEventAction.UNKNOWN-types.{name}"),
        // pyrofork's HISTORY_TTL_CHANGED.
        ChatEventAction::HistoryTtlChanged => "HISTORY_TTL_CHANGED".into(),
        other => upper_snake(&format!("{other:?}")),
    };
    let mut out = Map::new();
    out.insert("id".into(), json!(e.id));
    out.insert("date".into(), json!(e.date));
    out.insert("action".into(), json!(action));
    let mut put = |name: &str, value: Option<Value>| {
        if let Some(value) = value {
            out.insert(name.into(), value);
        }
    };
    put("user", e.user.as_ref().map(user));
    put("member_tag_user", e.member_tag_user.as_ref().map(user));
    put(
        "old_linked_chat",
        e.old_linked_chat.as_ref().map(|c| json!([c.id, c.title])),
    );
    put(
        "new_linked_chat",
        e.new_linked_chat.as_ref().map(|c| json!([c.id, c.title])),
    );
    put(
        "old_photo",
        e.old_photo.as_ref().map(|p| json!([p.file_id, p.width])),
    );
    put(
        "new_photo",
        e.new_photo.as_ref().map(|p| json!([p.file_id, p.width])),
    );
    put(
        "old_chat_permissions",
        e.old_chat_permissions.as_ref().map(permissions),
    );
    put(
        "new_chat_permissions",
        e.new_chat_permissions.as_ref().map(permissions),
    );
    for (name, m) in [
        ("deleted_message", &e.deleted_message),
        ("old_message", &e.old_message),
        ("new_message", &e.new_message),
        ("stopped_poll", &e.stopped_poll),
        ("pinned_message", &e.pinned_message),
        ("unpinned_message", &e.unpinned_message),
    ] {
        put(name, m.as_deref().map(message));
    }
    for (name, m) in [
        ("invited_member", &e.invited_member),
        (
            "old_administrator_privileges",
            &e.old_administrator_privileges,
        ),
        (
            "new_administrator_privileges",
            &e.new_administrator_privileges,
        ),
        ("old_member_permissions", &e.old_member_permissions),
        ("new_member_permissions", &e.new_member_permissions),
    ] {
        put(name, m.as_deref().map(member));
    }
    for (name, l) in [
        ("old_invite_link", &e.old_invite_link),
        ("new_invite_link", &e.new_invite_link),
        ("revoked_invite_link", &e.revoked_invite_link),
        ("deleted_invite_link", &e.deleted_invite_link),
    ] {
        put(name, l.as_ref().map(link));
    }
    for (name, t) in [
        ("created_forum_topic", &e.created_forum_topic),
        ("old_forum_topic", &e.old_forum_topic),
        ("new_forum_topic", &e.new_forum_topic),
        ("deleted_forum_topic", &e.deleted_forum_topic),
    ] {
        put(name, t.as_ref().map(topic));
    }
    put(
        "old_description",
        e.old_description.as_ref().map(|v| json!(v)),
    );
    put(
        "new_description",
        e.new_description.as_ref().map(|v| json!(v)),
    );
    put("old_history_ttl", e.old_history_ttl.map(|v| json!(v)));
    put("new_history_ttl", e.new_history_ttl.map(|v| json!(v)));
    put("old_title", e.old_title.as_ref().map(|v| json!(v)));
    put("new_title", e.new_title.as_ref().map(|v| json!(v)));
    put("old_username", e.old_username.as_ref().map(|v| json!(v)));
    put("new_username", e.new_username.as_ref().map(|v| json!(v)));
    put("invites_enabled", e.invites_enabled.map(|v| json!(v)));
    put("history_hidden", e.history_hidden.map(|v| json!(v)));
    put("signatures_enabled", e.signatures_enabled.map(|v| json!(v)));
    put("old_slow_mode", e.old_slow_mode.map(|v| json!(v)));
    put("new_slow_mode", e.new_slow_mode.map(|v| json!(v)));
    put(
        "old_member_tag",
        e.old_member_tag.as_ref().map(|v| json!(v)),
    );
    put(
        "new_member_tag",
        e.new_member_tag.as_ref().map(|v| json!(v)),
    );
    if e.user.is_none() {
        out.insert("user".into(), Value::Null);
    }
    Value::Object(out)
}

fn every_filter() -> ChatEventFilter {
    ChatEventFilter {
        new_restrictions: true,
        new_privileges: true,
        new_members: true,
        chat_info: true,
        chat_settings: true,
        invite_links: true,
        deleted_messages: true,
        edited_messages: true,
        pinned_messages: true,
        leaving_members: true,
        video_chats: true,
        member_tags: true,
    }
}

#[tokio::test]
async fn event_logs_match_pyrofork() {
    let queue: Arc<Mutex<VecDeque<String>>> = Arc::default();
    let answers = queue.clone();
    let serve = responder(move |r: &ReceivedRequest| {
        let id = r.constructor_id();
        if !REQUESTS.contains(&id) {
            return None;
        }
        Some(vec![match answers.lock().unwrap().pop_front() {
            Some(answer) => Reply::Result(hex::decode(answer).unwrap()),
            // A request pyrofork doesn't make fails instead of waiting.
            None => Reply::Error(400, format!("UNEXPECTED_{id:08x}")),
        }])
    });
    let server = FakeServer::start(TransportKind::Abridged, serve)
        .await
        .unwrap();
    let dir = WorkDir::new("chat-event-golden");
    let client = started(&server, &dir).await;
    client
        .fetch_peers(
            &[raw_user(7, "A", None, false), raw_user(9, "B", None, false)],
            &[channel(1_234_567_890, 99)],
        )
        .unwrap();
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_chat_event.json")).unwrap();
    let cases = vectors["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 10);
    for case in cases {
        let name = case["case"].as_str().unwrap();
        *queue.lock().unwrap() = case["answers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a.as_str().unwrap().to_string())
            .collect();
        let before = server.requests().len();
        let options = match name {
            "every action" | "over a hundred" => GetChatEventLogOptions::default(),
            "some filters" => GetChatEventLogOptions {
                filters: Some(ChatEventFilter {
                    chat_info: true,
                    new_restrictions: true,
                    pinned_messages: true,
                    leaving_members: true,
                    invite_links: true,
                    ..ChatEventFilter::default()
                }),
                ..GetChatEventLogOptions::default()
            },
            "replied message" => GetChatEventLogOptions {
                limit: 1,
                ..GetChatEventLogOptions::default()
            },
            "pages" => GetChatEventLogOptions {
                query: "q".into(),
                offset_id: 77,
                limit: 150,
                filters: Some(ChatEventFilter {
                    new_members: true,
                    member_tags: true,
                    ..ChatEventFilter::default()
                }),
                user_ids: Some(vec![PeerRef::from(7_i64), PeerRef::from(9_i64)]),
            },
            "limit" | "missing users" => GetChatEventLogOptions {
                limit: 2,
                ..GetChatEventLogOptions::default()
            },
            "negative limit" => GetChatEventLogOptions {
                limit: -1,
                ..GetChatEventLogOptions::default()
            },
            "every filter" => GetChatEventLogOptions {
                filters: Some(every_filter()),
                user_ids: Some(Vec::new()),
                ..GetChatEventLogOptions::default()
            },
            "no filter" => GetChatEventLogOptions {
                filters: Some(ChatEventFilter::default()),
                ..GetChatEventLogOptions::default()
            },
            other => panic!("unknown case {other}"),
        };
        let events = client
            .get_chat_event_log(SUPERGROUP, options)
            .await
            .unwrap();
        let got: Vec<Value> = events.iter().map(described).collect();
        assert_eq!(&Value::from(got), &case["events"], "{name}");
        let requests: Vec<String> = server.requests()[before..]
            .iter()
            .filter(|r| REQUESTS.contains(&r.constructor_id()))
            .map(|r| hex::encode(&r.body))
            .collect();
        let expected: Vec<String> = case["requests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| hex::encode(schema_peers(&hex::decode(r.as_str().unwrap()).unwrap())))
            .collect();
        assert_eq!(requests, expected, "{name}");
        assert!(queue.lock().unwrap().is_empty(), "{name}: answers left");
    }
}

#[tokio::test]
async fn basic_groups_and_users_have_no_event_log() {
    let server = FakeServer::start(TransportKind::Abridged, responder(|_| None))
        .await
        .unwrap();
    let dir = WorkDir::new("chat-event-errors");
    let client = started(&server, &dir).await;
    client
        .fetch_peers(
            &[raw_user(7, "A", None, false)],
            &[channel(1_234_567_890, 99)],
        )
        .unwrap();
    for chat in [-45_i64, 7] {
        let e = client
            .get_chat_event_log(chat, GetChatEventLogOptions::default())
            .await
            .unwrap_err();
        assert!(
            matches!(e, pyrorust::ClientError::InvalidArgument(_)),
            "{chat}: {e:?}"
        );
    }
    // A channel among the users whose events to read.
    let e = client
        .get_chat_event_log(
            SUPERGROUP,
            GetChatEventLogOptions {
                user_ids: Some(vec![PeerRef::from(SUPERGROUP)]),
                ..GetChatEventLogOptions::default()
            },
        )
        .await
        .unwrap_err();
    assert!(
        matches!(e, pyrorust::ClientError::InvalidArgument(_)),
        "{e:?}"
    );
}
