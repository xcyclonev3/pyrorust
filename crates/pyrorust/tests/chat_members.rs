//! Chat member updates and join requests: parsed as pyrofork's
//! ChatMemberUpdated._parse / ChatJoinRequest._parse do, and handed to their handlers.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::HashMap;

use pyrorust::types::{
    Chat, ChatInviteLink, ChatJoinRequest, ChatMember, ChatMemberStatus, ChatMemberUpdated,
    ChatPermissions, ChatPrivileges, ChatType, User,
};
use pyrorust::{Handler, RawUpdate, Update};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, Reply};
use pyrorust_tl::{enums, types, Deserializable, Serializable};
use serde_json::{json, Value};

use common::{raw_user, responder, started, WorkDir};

fn decode<T: Deserializable>(hex_str: &Value) -> T {
    T::from_bytes(&hex::decode(hex_str.as_str().unwrap()).unwrap()).unwrap()
}

fn raw_update(case: &Value) -> RawUpdate {
    let users = case["users"]
        .as_array()
        .unwrap()
        .iter()
        .map(|u| {
            let u: enums::User = decode(u);
            let enums::User::User(x) = &u else { panic!() };
            (x.id, u)
        })
        .collect();
    let chats = case["chats"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            let c: enums::Chat = decode(c);
            let id = match &c {
                enums::Chat::Chat(x) => x.id,
                enums::Chat::Channel(x) => x.id,
                other => panic!("{other:?}"),
            };
            (id, c)
        })
        .collect();
    RawUpdate {
        update: decode(&case["update"]),
        users,
        chats,
    }
}

fn user(u: &Option<User>) -> Value {
    match u {
        Some(u) => json!({"id": u.id, "first_name": u.first_name, "username": u.username}),
        None => Value::Null,
    }
}

fn chat(c: &Option<Chat>) -> Value {
    let Some(c) = c else { return Value::Null };
    let kind = match c.kind {
        ChatType::Private => "PRIVATE",
        ChatType::Bot => "BOT",
        ChatType::Group => "GROUP",
        ChatType::Supergroup => "SUPERGROUP",
        ChatType::Channel => "CHANNEL",
        other => panic!("{other:?}"),
    };
    json!({"id": c.id, "type": kind, "title": c.title, "username": c.username,
           "first_name": c.first_name})
}

fn permissions(p: &Option<ChatPermissions>) -> Value {
    let Some(p) = p else { return Value::Null };
    json!({
        "all_perms": p.all_perms, "can_send_messages": p.can_send_messages,
        "can_send_media_messages": p.can_send_media_messages,
        "can_add_web_page_previews": p.can_add_web_page_previews,
        "can_send_polls": p.can_send_polls, "can_change_info": p.can_change_info,
        "can_invite_users": p.can_invite_users, "can_pin_messages": p.can_pin_messages,
        "can_manage_topics": p.can_manage_topics, "can_send_audios": p.can_send_audios,
        "can_send_docs": p.can_send_docs, "can_send_games": p.can_send_games,
        "can_send_gifs": p.can_send_gifs, "can_send_inline": p.can_send_inline,
        "can_send_photos": p.can_send_photos, "can_send_plain": p.can_send_plain,
        "can_send_roundvideos": p.can_send_roundvideos,
        "can_send_stickers": p.can_send_stickers, "can_send_videos": p.can_send_videos,
        "can_send_voices": p.can_send_voices,
        "can_react_to_messages": p.can_react_to_messages, "can_edit_tag": p.can_edit_tag,
        "can_edit_chat_list": p.can_edit_chat_list,
    })
}

fn privileges(p: &Option<ChatPrivileges>) -> Value {
    let Some(p) = p else { return Value::Null };
    json!({
        "can_manage_chat": p.can_manage_chat, "can_delete_messages": p.can_delete_messages,
        "can_manage_video_chats": p.can_manage_video_chats,
        "can_restrict_members": p.can_restrict_members,
        "can_promote_members": p.can_promote_members, "can_change_info": p.can_change_info,
        "can_post_messages": p.can_post_messages, "can_edit_messages": p.can_edit_messages,
        "can_invite_users": p.can_invite_users, "can_pin_messages": p.can_pin_messages,
        "can_manage_topics": p.can_manage_topics, "can_post_stories": p.can_post_stories,
        "can_edit_stories": p.can_edit_stories, "can_delete_stories": p.can_delete_stories,
        "is_anonymous": p.is_anonymous,
        "can_manage_direct_messages": p.can_manage_direct_messages,
        "can_manage_tags": p.can_manage_tags,
        "can_send_welcome_messages": p.can_send_welcome_messages,
        "can_edit_chat_list": p.can_edit_chat_list,
    })
}

fn member(m: &Option<ChatMember>) -> Value {
    let Some(m) = m else { return Value::Null };
    let status = match m.status {
        ChatMemberStatus::Owner => "OWNER",
        ChatMemberStatus::Administrator => "ADMINISTRATOR",
        ChatMemberStatus::Member => "MEMBER",
        ChatMemberStatus::Restricted => "RESTRICTED",
        ChatMemberStatus::Left => "LEFT",
        ChatMemberStatus::Banned => "BANNED",
        _ => unreachable!("a variant this test doesn't know"),
    };
    json!({
        "status": status, "user": user(&m.user), "chat": chat(&m.chat),
        "custom_title": m.custom_title, "until_date": m.until_date,
        "joined_date": m.joined_date, "invited_by": user(&m.invited_by),
        "promoted_by": user(&m.promoted_by), "restricted_by": user(&m.restricted_by),
        "is_member": m.is_member, "can_be_edited": m.can_be_edited,
        "permissions": permissions(&m.permissions), "privileges": privileges(&m.privileges),
        "subscription_until_date": m.subscription_until_date,
    })
}

fn link(i: &Option<ChatInviteLink>) -> Value {
    let Some(i) = i else { return Value::Null };
    json!({
        "invite_link": i.invite_link, "date": i.date, "is_primary": i.is_primary,
        "is_revoked": i.is_revoked, "creator": user(&i.creator), "name": i.name,
        "creates_join_request": i.creates_join_request, "start_date": i.start_date,
        "expire_date": i.expire_date, "member_limit": i.member_limit,
        "member_count": i.member_count,
        "pending_join_request_count": i.pending_join_request_count,
        "subscription_expired": i.subscription_expired,
        "subscription_period": i.subscription_period,
        "subscription_price": i.subscription_price,
    })
}

#[test]
fn updates_parse_like_pyrofork() {
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("vectors/pyrofork_chat_members.json")).unwrap();
    for case in &cases {
        let name = case["case"].as_str().unwrap();
        let got = match Update::parse(&raw_update(case)).unwrap() {
            Update::ChatMemberUpdated(u) => json!({
                "kind": "member_updated", "chat": chat(&Some(u.chat.clone())),
                "from_user": user(&Some(u.from_user.clone())), "date": u.date,
                "old_chat_member": member(&u.old_chat_member),
                "new_chat_member": member(&u.new_chat_member),
                "invite_link": link(&u.invite_link), "via_join_request": u.via_join_request,
                "via_chat_folder_invite_link": u.via_chat_folder_invite_link,
            }),
            Update::ChatJoinRequest(r) => json!({
                "kind": "join_request", "chat": chat(&Some(r.chat.clone())),
                "from_user": user(&Some(r.from_user.clone())), "date": r.date, "bio": r.bio,
                "invite_link": link(&r.invite_link), "query_id": r.query_id,
            }),
            other => panic!("{name}: {other:?}"),
        };
        let mut want = case.clone();
        for key in ["case", "update", "users", "chats"] {
            want.as_object_mut().unwrap().remove(key);
        }
        assert_eq!(got, want, "{name}");
    }
    assert_eq!(cases.len(), 23);
}

/// Where pyrofork fails (a chat or a stopping user that didn't come along),
/// pyrorust gives one with only its id.
#[test]
fn missing_peers_fall_back_to_their_ids() {
    let parse = |update: enums::Update| {
        Update::parse(&RawUpdate {
            update,
            users: HashMap::new(),
            chats: HashMap::new(),
        })
        .unwrap()
    };
    let Update::ChatMemberUpdated(u) = parse(
        types::UpdateChannelParticipant {
            via_chatlist: false,
            channel_id: 400,
            date: 1,
            actor_id: 8,
            user_id: 7,
            prev_participant: None,
            new_participant: Some(
                types::ChannelParticipantLeft {
                    peer: types::PeerChat { chat_id: 300 }.into(),
                }
                .into(),
            ),
            invite: None,
            qts: 1,
        }
        .into(),
    ) else {
        panic!()
    };
    assert_eq!(
        (u.chat.id, u.chat.kind),
        (-1_000_000_000_400, ChatType::Supergroup)
    );
    let left = u.new_chat_member.unwrap().chat.unwrap();
    assert_eq!((left.id, left.kind), (-300, ChatType::Group));
    assert_eq!(u.from_user.id, 8);

    let Update::ChatMemberUpdated(u) = parse(
        types::UpdateBotStopped {
            user_id: 7,
            date: 1,
            stopped: false,
            qts: 1,
        }
        .into(),
    ) else {
        panic!()
    };
    assert_eq!((u.chat.id, u.chat.kind), (7, ChatType::Private));
    assert_eq!(u.old_chat_member.unwrap().status, ChatMemberStatus::Banned);
    assert_eq!(u.new_chat_member.unwrap().status, ChatMemberStatus::Member);

    let Update::ChatJoinRequest(r) = parse(
        types::UpdateBotChatInviteRequester {
            peer: types::PeerChat { chat_id: 300 }.into(),
            date: 1,
            user_id: 7,
            about: String::new(),
            invite: enums::ExportedChatInvite::ChatInvitePublicJoinRequests,
            qts: 1,
            query_id: None,
        }
        .into(),
    ) else {
        panic!()
    };
    assert_eq!((r.chat.id, r.chat.kind), (-300, ChatType::Group));
}

#[tokio::test]
async fn handlers_get_their_updates() {
    let server = FakeServer::start(TransportKind::Abridged, responder(|_| None))
        .await
        .unwrap();
    let dir = WorkDir::new("chat-member-handlers");
    let client = started(&server, &dir).await;
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    let members = tx.clone();
    client.add_handler(
        Handler::chat_member_updated(
            move |_client, u: ChatMemberUpdated| {
                let tx = members.clone();
                async move {
                    let status = u.new_chat_member.map(|m| m.status);
                    let _ = tx.send(format!("member {} {status:?}", u.chat.id));
                    Ok(())
                }
            },
            None,
        ),
        0,
    );
    client.add_handler(
        Handler::chat_join_request(
            move |_client, r: ChatJoinRequest| {
                let tx = tx.clone();
                async move {
                    let _ = tx.send(format!("join {} {}", r.chat.id, r.from_user.id));
                    Ok(())
                }
            },
            None,
        ),
        0,
    );
    let updates: enums::Updates = types::Updates {
        updates: vec![
            types::UpdateBotStopped {
                user_id: 7,
                date: common::DATE,
                stopped: true,
                qts: 1,
            }
            .into(),
            types::UpdateBotChatInviteRequester {
                peer: types::PeerChat { chat_id: 300 }.into(),
                date: common::DATE,
                user_id: 7,
                about: "hi".into(),
                invite: enums::ExportedChatInvite::ChatInvitePublicJoinRequests,
                qts: 2,
                query_id: None,
            }
            .into(),
        ],
        users: vec![raw_user(7, "A", None, false)],
        chats: vec![],
        date: common::DATE,
        seq: 0,
    }
    .into();
    assert!(server.push(Reply::Body(updates.to_bytes())));
    let mut got = vec![common::next(&mut rx).await, common::next(&mut rx).await];
    got.sort();
    assert_eq!(got, ["join -300 7", "member 7 Some(Banned)"]);
    client.stop().await;
}
