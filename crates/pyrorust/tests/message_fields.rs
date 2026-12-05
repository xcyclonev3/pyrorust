//! Message fields beyond those of tests/messages.rs, compared with pyrofork's
//! `Message._parse` (tests/vectors/gen_message_field_vectors.py): the simple
//! service payloads of every MessageAction constructor and of targeted
//! cases, and the reply, sender tag, summary language, effect and guest
//! caller fields of messages.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::HashMap;

use pyrorust::types::{
    AlternativeVideo, AnyWebPage, BotAllowed, Chat, ChatJoinType, ChatType, ChatWallpaper,
    Document, ExternalReplyInfo, Giveaway, GiveawayResult, Message, MessageOrigin, MessageSender,
    PollOption, RequestedChats, TextQuote, User, Video, WebPagePreview,
};
use pyrorust::{RawUpdate, Update};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::FakeServer;
use pyrorust_tl::{enums, types, Deserializable};

use common::{responder, started, WorkDir, BOT_ID};
use serde_json::{json, Map, Value};

fn read<T: Deserializable>(hex_data: &str) -> T {
    T::from_bytes(&hex::decode(hex_data).unwrap()).unwrap()
}

fn join_type(t: ChatJoinType) -> &'static str {
    match t {
        ChatJoinType::ByAdd => "BY_ADD",
        ChatJoinType::ByLink => "BY_LINK",
        ChatJoinType::ByRequest => "BY_REQUEST",
        ChatJoinType::ByCommunity => "BY_COMMUNITY",
        other => panic!("unknown join type {other:?}"),
    }
}

fn user(u: &Option<User>) -> Value {
    json!(u.as_ref().map(|u| u.id))
}

fn chat_type(t: ChatType) -> &'static str {
    match t {
        ChatType::Community => "COMMUNITY",
        ChatType::Group => "GROUP",
        ChatType::Channel => "CHANNEL",
        other => panic!("unexpected chat type {other:?}"),
    }
}

fn chat(c: &Chat) -> Value {
    let kind = chat_type(c.kind);
    json!(["chat", c.id, kind, c.title])
}

fn document(d: &Option<Document>) -> Value {
    json!(d
        .as_ref()
        .map(|d| json!([d.info.file_unique_id, d.file_name])))
}

fn poll_option(o: &PollOption) -> Value {
    json!([o.text, o.voter_count, o.data.as_ref().map(hex::encode)])
}

fn bot_allowed(b: &BotAllowed) -> Value {
    json!([
        b.attach_menu,
        b.from_request,
        b.domain,
        b.app.as_ref().map(|a| json!([
            a.id,
            a.short_name,
            a.title,
            a.description,
            a.photo.as_ref().map(|p| p.file_unique_id.clone()),
            document(&a.document),
        ])),
        user(&b.inviter),
    ])
}

fn photo(p: &Option<pyrorust::types::Photo>) -> Value {
    json!(p.as_ref().map(|p| p.file_unique_id.clone()))
}

/// gen_message_field_vectors.py's WebPagePreview: the page field by field,
/// its media by kind, unique id and file name.
fn web_page_preview(p: &WebPagePreview) -> Value {
    let media = |kind: &str, info: &pyrorust::types::DocumentInfo, name: &Option<String>| {
        json!([kind, info.file_unique_id, name])
    };
    let page = match &p.webpage {
        AnyWebPage::WebPage(w) => json!([
            w.id,
            w.url,
            w.display_url,
            w.r#type,
            w.site_name,
            w.title,
            w.description,
            w.audio
                .as_ref()
                .map(|a| media("Audio", &a.info, &a.file_name)),
            document(&w.document),
            photo(&w.photo),
            w.animation
                .as_ref()
                .map(|a| media("Animation", &a.info, &a.file_name)),
            w.video.as_ref().map(video),
            w.embed_url,
            w.embed_type,
            w.embed_width,
            w.embed_height,
            w.duration,
            w.author,
            w.custom_emoji_id,
        ]),
        AnyWebPage::Empty(e) => json!([e.id, e.url]),
    };
    json!([
        page,
        p.force_large_media,
        p.force_small_media,
        p.invert_media,
        p.is_safe,
        p.is_manual
    ])
}

/// gen_message_field_vectors.py's Video: unique id, file name, cover and
/// start.
fn video(v: &Video) -> Value {
    json!([
        "Video",
        v.info.file_unique_id,
        v.file_name,
        v.cover.as_ref().map(|c| c.file_unique_id.clone()),
        v.start_timestamp
    ])
}

/// pyrofork's name of a media kind (`VideoNote` -> `VIDEO_NOTE`).
fn media_name(kind: impl std::fmt::Debug) -> String {
    let mut out = String::new();
    for (i, c) in format!("{kind:?}").chars().enumerate() {
        if c.is_uppercase() && i > 0 {
            out.push('_');
        }
        out.push(c.to_ascii_uppercase());
    }
    out
}

fn origin(o: &MessageOrigin) -> Value {
    match o {
        MessageOrigin::User { date, sender_user } => {
            json!(["MessageOriginUser", date, user(sender_user)])
        }
        MessageOrigin::HiddenUser {
            date,
            sender_user_name,
        } => json!(["MessageOriginHiddenUser", date, sender_user_name]),
        MessageOrigin::Chat {
            date,
            sender_chat,
            author_signature,
        } => json!([
            "MessageOriginChat",
            date,
            sender_chat.as_ref().map(chat),
            author_signature
        ]),
        MessageOrigin::Channel {
            date,
            chat: c,
            message_id,
            author_signature,
        } => json!([
            "MessageOriginChannel",
            date,
            c.as_ref().map(chat),
            message_id,
            author_signature
        ]),
        MessageOrigin::Import {
            date,
            sender_user_name,
        } => json!(["MessageOriginImport", date, sender_user_name]),
        other => panic!("unknown origin {other:?}"),
    }
}

fn external_reply(e: &ExternalReplyInfo) -> Value {
    let file =
        |kind: &str, info: &pyrorust::types::DocumentInfo| json!([kind, info.file_unique_id]);
    json!([
        e.origin.as_ref().map(origin),
        e.chat.as_ref().map(chat),
        e.message_id,
        e.media.map(media_name),
        e.animation
            .as_ref()
            .map(|a| json!(["Animation", a.info.file_unique_id, a.file_name])),
        e.audio
            .as_ref()
            .map(|a| json!(["Audio", a.info.file_unique_id, a.file_name])),
        document(&e.document),
        e.paid_media
            .as_ref()
            .map(|p| json!([p.stars_amount, p.extended_media.len()])),
        photo(&e.photo),
        e.sticker.as_ref().map(|s| file("Sticker", &s.info)),
        e.story.as_ref().map(|s| json!([s.id, s.caption])),
        e.video.as_ref().map(video),
        e.video_note.as_ref().map(|v| file("VideoNote", &v.info)),
        e.voice.as_ref().map(|v| file("Voice", &v.info)),
        e.has_media_spoiler,
        e.contact
            .as_ref()
            .map(|c| json!([c.phone_number, c.first_name])),
        e.dice.as_ref().map(|d| json!([d.emoji, d.value])),
        e.game.as_ref().map(|g| json!([g.id, g.title])),
        e.giveaway.as_deref().map(giveaway),
        e.giveaway_result.as_deref().map(giveaway_result),
        e.invoice
            .as_ref()
            .map(|i| json!([i.title, i.currency, i.total_amount])),
        e.location
            .as_ref()
            .map(|l| json!([l.longitude, l.latitude])),
        e.poll
            .as_ref()
            .map(|p| json!([p.id.to_string(), p.question])),
        e.venue.as_ref().map(|v| json!([v.title, v.address])),
    ])
}

fn chat_wallpaper(c: &ChatWallpaper) -> Value {
    let w = &c.wallpaper;
    json!([
        [
            w.id,
            w.slug,
            document(&w.document),
            w.is_creator,
            w.is_default,
            w.is_pattern,
            w.is_dark,
            w.settings.as_ref().map(|s| json!([
                s.is_blur,
                s.is_motion,
                s.background_color,
                s.second_background_color,
                s.third_background_color,
                s.fourth_background_color,
                s.intensity,
                s.rotation,
                s.emoticon
            ])),
        ],
        c.is_same,
        c.is_both
    ])
}

fn alternative_video(v: &AlternativeVideo) -> Value {
    let thumbs: Vec<Value> = v
        .info
        .thumbs
        .iter()
        .map(|t| json!([t.file_unique_id, t.width, t.height]))
        .collect();
    json!([
        v.info.file_id,
        v.info.file_unique_id,
        v.width,
        v.height,
        v.codec,
        v.duration,
        v.file_name,
        v.info.mime_type,
        v.info.file_size,
        v.supports_streaming,
        v.info.date,
        (!thumbs.is_empty()).then_some(thumbs),
    ])
}

fn quote(q: &TextQuote) -> Value {
    json!([
        q.text,
        q.entities.as_ref().map(|e| e
            .iter()
            .map(|e| json!([format!("{:?}", e.kind).to_uppercase(), e.offset, e.length]))
            .collect::<Vec<_>>()),
        q.position,
        q.is_manual,
    ])
}

fn shared(r: &RequestedChats) -> Value {
    json!([
        r.button_id,
        r.chats.as_ref().map(|c| c
            .iter()
            .map(|c| json!([
                c.chat_id,
                chat_type(c.chat_type),
                c.name,
                c.username,
                photo(&c.photo)
            ]))
            .collect::<Vec<_>>()),
        r.users.as_ref().map(|u| u
            .iter()
            .map(|u| json!([
                u.user_id,
                u.first_name,
                u.last_name,
                u.username,
                photo(&u.photo)
            ]))
            .collect::<Vec<_>>()),
    ])
}

fn giveaway(g: &Giveaway) -> Value {
    json!([
        g.chats.iter().map(chat).collect::<Vec<_>>(),
        g.quantity,
        g.months,
        g.stars,
        g.expire_date,
        g.new_subscribers,
        g.additional_price,
        g.allowed_countries,
        g.is_winners_hidden,
    ])
}

fn giveaway_result(g: &GiveawayResult) -> Value {
    json!([
        g.chat.as_deref().map(chat),
        g.giveaway_message.as_ref().map(|m| m.id),
        g.quantity,
        g.unclaimed_quantity,
        g.winners
            .as_ref()
            .map(|w| w.iter().map(|u| u.id).collect::<Vec<_>>()),
        g.months,
        g.stars,
        g.expire_date,
        g.new_subscribers,
        g.is_refunded,
        g.is_star_giveaway,
        g.is_winners_hidden,
    ])
}

/// The fields as the generator describes them: those set, users by id.
fn describe(m: &Message) -> Value {
    let mut out = Map::new();
    let mut put = |name: &str, value: Value| {
        if !value.is_null() && value != json!(false) {
            out.insert(name.to_string(), value);
        }
    };
    put(
        "new_chat_members",
        json!(m
            .new_chat_members
            .as_ref()
            .map(|u| u.iter().map(|u| u.id).collect::<Vec<_>>())),
    );
    put("chat_join_type", json!(m.chat_join_type.map(join_type)));
    put("chat_joined_by_request", json!(m.chat_joined_by_request));
    put(
        "left_chat_member",
        json!(m.left_chat_member.as_ref().map(|u| u.id)),
    );
    put("new_chat_title", json!(m.new_chat_title));
    put("delete_chat_photo", json!(m.delete_chat_photo));
    put("migrate_to_chat_id", json!(m.migrate_to_chat_id));
    put("migrate_from_chat_id", json!(m.migrate_from_chat_id));
    put("group_chat_created", json!(m.group_chat_created));
    put("channel_chat_created", json!(m.channel_chat_created));
    put("boosts_applied", json!(m.boosts_applied));
    put("contact_registered", json!(m.contact_registered));
    put("screenshot_taken", json!(m.screenshot_taken));
    put("paid_messages_waived", json!(m.paid_messages_waived));
    put("general_topic_hidden", json!(m.general_topic_hidden));
    put("general_topic_unhidden", json!(m.general_topic_unhidden));
    put("forum_topic_closed", json!(m.forum_topic_closed));
    put("forum_topic_reopened", json!(m.forum_topic_reopened));
    put("video_chat_started", json!(m.video_chat_started));
    put(
        "chat_removed_from_community",
        json!(m.chat_removed_from_community),
    );
    put("sender_tag", json!(m.sender_tag));
    put("summary_language_code", json!(m.summary_language_code));
    put("effect_id", json!(m.effect_id));
    put("reply_to_story_id", json!(m.reply_to_story_id));
    put("reply_to_story_user_id", json!(m.reply_to_story_user_id));
    put("reply_to_story_chat_id", json!(m.reply_to_story_chat_id));
    put("reply_to_chat_id", json!(m.reply_to_chat_id));
    put(
        "reply_to_poll_option_data",
        json!(m.reply_to_poll_option_data.as_ref().map(hex::encode)),
    );
    put(
        "guest_bot_caller",
        match m.guest_bot_caller.as_deref() {
            Some(MessageSender::User(u)) => json!(["user", u.id]),
            Some(MessageSender::Chat(c)) => json!(["chat", c.id]),
            None => Value::Null,
        },
    );
    put("reply_to_message_id", json!(m.reply_to_message_id));
    put(
        "forum_topic_created",
        json!(m.forum_topic_created.as_ref().map(|t| json!([
            t.id,
            t.title,
            t.icon_color,
            t.custom_emoji_id
        ]))),
    );
    put(
        "forum_topic_edited",
        json!(m.forum_topic_edited.as_deref().map(|t| json!([
            t.title,
            t.icon_color,
            t.custom_emoji_id,
            t.is_closed,
            t.is_hidden
        ]))),
    );
    put(
        "video_chat_scheduled",
        json!(m.video_chat_scheduled.map(|v| json!([v.start_date]))),
    );
    put(
        "video_chat_ended",
        json!(m.video_chat_ended.map(|v| json!([v.duration]))),
    );
    put(
        "video_chat_members_invited",
        json!(m.video_chat_members_invited.as_ref().map(|v| json!([v
            .users
            .iter()
            .map(|u| u.id)
            .collect::<Vec<_>>()]))),
    );
    put(
        "web_app_data",
        json!(m
            .web_app_data
            .as_ref()
            .map(|w| json!([w.data, w.button_text]))),
    );
    put(
        "chat_theme_updated",
        json!(m.chat_theme_updated.as_deref().map(|t| json!([t.emoticon]))),
    );
    put(
        "bot_allowed",
        json!(m.bot_allowed.as_deref().map(bot_allowed)),
    );
    put(
        "giveaway_launched",
        json!(m.giveaway_launched.map(|g| json!([g.stars]))),
    );
    put(
        "poll_option_added",
        json!(m.poll_option_added.as_deref().map(poll_option)),
    );
    put(
        "poll_option_deleted",
        json!(m.poll_option_deleted.as_deref().map(poll_option)),
    );
    put(
        "chat_added_to_community",
        json!(m.chat_added_to_community.as_deref().map(chat)),
    );
    put(
        "chat_joined_from_community",
        json!(m.chat_joined_from_community.as_deref().map(chat)),
    );
    put(
        "managed_bot_created",
        json!(m
            .managed_bot_created
            .as_deref()
            .map(|b| json!([user(&b.bot), user(&b.manager_bot)]))),
    );
    put(
        "chat_owner_left",
        json!(m
            .chat_owner_left
            .as_ref()
            .map(|o| json!([user(&o.new_owner)]))),
    );
    put(
        "chat_owner_changed",
        json!(m
            .chat_owner_changed
            .as_ref()
            .map(|o| json!([user(&o.new_owner)]))),
    );
    put(
        "chat_has_protected_content_toggled",
        json!(m.chat_has_protected_content_toggled.map(|t| json!([
            t.request_message_id,
            t.old_has_protected_content,
            t.new_has_protected_content
        ]))),
    );
    put(
        "chat_has_protected_content_disable_requested",
        json!(m
            .chat_has_protected_content_disable_requested
            .map(|r| json!([r.is_expired]))),
    );
    put(
        "game_high_score",
        json!(m
            .game_high_score
            .as_deref()
            .map(|g| json!([user(&g.user), g.score, g.position]))),
    );
    put("quote", json!(m.quote.as_deref().map(quote)));
    put("chats_shared", json!(m.chats_shared.as_deref().map(shared)));
    put("giveaway", json!(m.giveaway.as_deref().map(giveaway)));
    put(
        "giveaway_result",
        json!(m.giveaway_result.as_deref().map(giveaway_result)),
    );
    put(
        "web_page_preview",
        json!(m.web_page_preview.as_deref().map(web_page_preview)),
    );
    put("video", json!(m.video.as_ref().map(video)));
    put("message_thread_id", json!(m.message_thread_id));
    put("is_topic_message", json!(m.is_topic_message));
    put(
        "chat_wallpaper_updated",
        json!(m.chat_wallpaper_updated.as_deref().map(chat_wallpaper)),
    );
    put(
        "external_reply",
        json!(m.external_reply.as_deref().map(external_reply)),
    );
    put(
        "alternative_videos",
        json!(m
            .alternative_videos
            .as_ref()
            .map(|v| v.iter().map(alternative_video).collect::<Vec<_>>())),
    );
    Value::Object(out)
}

/// pyrofork's expected fields, with what pyrorust does on purpose: the
/// flags of a bot invite are false, not None, and a chat theme has its emoji
/// (D156).
fn expected(case: &Value) -> Value {
    let mut fields = case["fields"].clone();
    if let Some(Value::Array(b)) = fields.get_mut("bot_allowed") {
        for flag in &mut b[..2] {
            if flag.is_null() {
                *flag = json!(false);
            }
        }
    }
    if let Some(theme) = fields.get_mut("chat_theme_updated") {
        *theme = json!([case["theme_emoticon"]]);
    }
    if let Some(Value::Array(w)) = fields.get_mut("chat_wallpaper_updated") {
        // pyrofork reads `is_same` and `is_both`, which the action hasn't:
        // here its `same` and `for_both` (D161).
        let action: enums::Message = read(case["raw"].as_str().unwrap());
        let enums::Message::MessageService(m) = action else {
            panic!("not a service message")
        };
        let enums::MessageAction::MessageActionSetChatWallPaper(a) = m.action else {
            panic!("not a wallpaper")
        };
        w[1] = json!(a.same);
        w[2] = json!(a.for_both);
    }
    if let Some(Value::Array(e)) = fields.get_mut("external_reply") {
        // A bool here: pyrofork's None is false.
        if e[14].is_null() {
            e[14] = json!(false);
        }
        if let Some(Value::Array(paid)) = e.get_mut(7) {
            paid[1] = json!(paid[1].as_array().map_or(0, Vec::len));
        }
    }
    fields
}

/// Where pyrorust differs on purpose (D155, D157, D158).
fn expected_difference(case: &str, fields: &Value) -> Option<Value> {
    let mut fields = fields.clone();
    match case {
        // pyrofork's None for a channel or winner that didn't come along: left out.
        "giveaway of an unknown channel" => {
            fields["giveaway"][0] = json!([]);
            return Some(fields);
        }
        "giveaway results" => {
            fields["giveaway_result"][4] = json!([7]);
            return Some(fields);
        }
        // pyrofork passes the users as `hide_winners` (D160).
        "external reply giveaway results" => {
            fields["external_reply"][19] = json!([
                ["chat", -1_000_000_000_400_i64, "CHANNEL", "Chan"],
                null,
                1,
                0,
                [7],
                null,
                null,
                9,
                false,
                false,
                false,
                false
            ]);
            return Some(fields);
        }
        _ => {}
    }
    // pyrofork fails on a story: it parses the media as a story item (D160).
    let story = |story: Value| {
        let mut reply = vec![Value::Null; 24];
        reply[0] = json!(["MessageOriginUser", 3, 7]);
        reply[1] = json!(["chat", -1_000_000_000_400_i64, "CHANNEL", "Chan"]);
        reply[2] = json!(5);
        reply[3] = json!("STORY");
        reply[10] = story;
        reply[14] = json!(false);
        json!({
            "external_reply": reply,
            "reply_to_chat_id": -1_000_000_000_400_i64,
            "reply_to_message_id": 5
        })
    };
    match case {
        // pyrofork's [None]: a user that isn't there is left out.
        "joined by link without sender" => {
            Some(json!({"chat_join_type": "BY_LINK", "new_chat_members": []}))
        }
        // pyrofork's Str(None): the text "None" (D157).
        "quote without offset and text" => {
            Some(json!({"quote": [null, null, 0, true], "reply_to_message_id": 4}))
        }
        "external reply story" => Some(story(Value::Null)),
        // pyrofork fails on a wallpaper without its file or document (D161).
        "wallpaper without document" => Some(json!({"chat_wallpaper_updated": [
            [7, "s3", null, false, false, false, false, null],
            false,
            false
        ]})),
        "wallpaper without file" => Some(json!({"chat_wallpaper_updated": [
            [8, null, null, false, true, false, true,
             [true, true, 1, 2, 3, 4, 50, 90, "🌲"]],
            false,
            false
        ]})),
        "external reply story with item" => Some(story(json!([3, "c"]))),
        _ => None,
    }
}

fn vectors() -> Value {
    serde_json::from_str(include_str!("vectors/pyrofork_message_fields.json")).unwrap()
}

fn users(vectors: &Value) -> HashMap<i64, enums::User> {
    vectors["users"]
        .as_array()
        .unwrap()
        .iter()
        .map(|u| {
            let user: enums::User = read(u.as_str().unwrap());
            let id = match &user {
                enums::User::User(u) => u.id,
                enums::User::UserEmpty(u) => u.id,
            };
            (id, user)
        })
        .collect()
}

/// pyrofork's manager bot of a message the bot receives is `client.me`: the
/// client fills it in (the parser has no client).
#[tokio::test]
async fn the_manager_bot_of_a_received_message_is_the_client() {
    let vectors = vectors();
    let server = FakeServer::start(TransportKind::Abridged, responder(|_| None))
        .await
        .unwrap();
    let dir = WorkDir::new("managed-bot-created");
    let client = started(&server, &dir).await;
    for (case, manager) in [("managed bot received", BOT_ID), ("managed bot sent", 7)] {
        let raw = vectors["cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["case"] == case)
            .unwrap();
        let update = RawUpdate {
            update: types::UpdateNewMessage {
                message: read(raw["raw"].as_str().unwrap()),
                pts: 1,
                pts_count: 1,
            }
            .into(),
            users: users(&vectors),
            chats: HashMap::new(),
        };
        let Some(Update::NewMessage(m)) = client.parse_update(&update).await else {
            panic!("no message")
        };
        let created = m.managed_bot_created.unwrap();
        assert_eq!(created.bot.map(|b| b.id), Some(7), "{case}");
        assert_eq!(created.manager_bot.map(|b| b.id), Some(manager), "{case}");
    }
    client.stop().await;
}

#[test]
fn message_fields_parse_like_pyrofork() {
    let vectors = vectors();
    let users = users(&vectors);
    let chats: HashMap<i64, enums::Chat> = vectors["chats"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            let chat: enums::Chat = read(c.as_str().unwrap());
            let id = match &chat {
                enums::Chat::Channel(c) => c.id,
                enums::Chat::Community(c) => c.id,
                _ => panic!("not a channel or community"),
            };
            (id, chat)
        })
        .collect();
    let cases = vectors["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 300);
    let mut compared = 0;
    for case in cases {
        let name = case["case"].as_str().unwrap();
        let want = if case.get("error").is_some() {
            // pyrofork fails on it: what pyrorust does instead, if this test
            // checks it (else tests/messages.rs does).
            match expected_difference(name, &Value::Null) {
                Some(want) => want,
                None => continue,
            }
        } else {
            expected_difference(name, &expected(case)).unwrap_or_else(|| expected(case))
        };
        let raw: enums::Message = read(case["raw"].as_str().unwrap());
        let got = describe(&Message::from_raw(&raw, &users, &chats));
        assert_eq!(got, want, "{name}");
        compared += 1;
    }
    assert!(compared > 200, "{compared}");
}

/// The rare payloads are boxed: a big Message overflows the stack of the
/// deep futures that carry it in debug builds (D156).
#[test]
fn a_message_stays_small() {
    let size = std::mem::size_of::<Message>();
    assert!(size <= 4000, "Message is {size} bytes");
}

/// pyrofork `RequestedUser.full_name`: the names that are set, or none.
#[test]
fn requested_users_have_full_names() {
    let user = |first: Option<&str>, last: Option<&str>| pyrorust::types::RequestedUser {
        user_id: 7,
        first_name: first.map(str::to_string),
        last_name: last.map(str::to_string),
        username: None,
        photo: None,
    };
    assert_eq!(
        user(Some("A"), Some("B")).full_name().as_deref(),
        Some("A B")
    );
    assert_eq!(user(None, Some("B")).full_name().as_deref(), Some("B"));
    assert_eq!(user(Some(""), Some("B")).full_name().as_deref(), Some("B"));
    assert_eq!(user(Some("A"), None).full_name().as_deref(), Some("A"));
    assert_eq!(user(None, None).full_name(), None);
}

/// pyrofork reads the giveaway's message of a result (get_messages of the
/// channel, with its replies), None when it can't.
#[tokio::test]
async fn giveaway_results_read_their_giveaway() {
    use pyrorust_session::testing::Reply;
    use pyrorust_tl::{functions, Identifiable, Serializable};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;

    let vectors = vectors();
    let case = |name: &str| {
        vectors["cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["case"] == name)
            .unwrap()
            .clone()
    };
    let channel: enums::Chat = read(vectors["chats"][0].as_str().unwrap());
    let fails = Arc::new(AtomicBool::new(false));
    let failing = fails.clone();
    let answer_channel = channel.clone();
    let server = FakeServer::start(
        TransportKind::Abridged,
        responder(move |r| {
            (r.constructor_id() == functions::channels::GetMessages::CONSTRUCTOR_ID).then(|| {
                let get = <functions::channels::GetMessages as Deserializable>::from_bytes(&r.body)
                    .unwrap();
                assert_eq!(get.id, vec![types::InputMessageID { id: 9 }.into()]);
                if failing.load(Ordering::SeqCst) {
                    return vec![Reply::Error(400, "CHANNEL_PRIVATE".into())];
                }
                let answer: enums::messages::Messages = types::messages::ChannelMessages {
                    inexact: false,
                    pts: 1,
                    count: 1,
                    offset_id_offset: None,
                    messages: vec![common::raw_message(
                        9,
                        types::PeerChannel { channel_id: 400 }.into(),
                        "launch",
                        false,
                    )],
                    topics: vec![],
                    chats: vec![answer_channel.clone()],
                    users: vec![],
                }
                .into();
                vec![Reply::Result(answer.to_bytes())]
            })
        }),
    )
    .await
    .unwrap();
    let dir = WorkDir::new("giveaway-result");
    let client = started(&server, &dir).await;
    client
        .fetch_peers(&[], std::slice::from_ref(&channel))
        .unwrap();
    for (name, failing, want) in [
        ("giveaway results", false, Some(9)),
        ("giveaway results", true, None),
        ("external reply giveaway results", false, Some(9)),
        ("external reply giveaway results", true, None),
    ] {
        let raw = case(name);
        fails.store(failing, Ordering::SeqCst);
        let update = RawUpdate {
            update: types::UpdateNewMessage {
                message: read(raw["raw"].as_str().unwrap()),
                pts: 1,
                pts_count: 1,
            }
            .into(),
            users: users(&vectors),
            chats: [(400, channel.clone())].into_iter().collect(),
        };
        let Some(Update::NewMessage(m)) = client.parse_update(&update).await else {
            panic!("no message")
        };
        let result = match m.external_reply {
            Some(reply) => reply.giveaway_result,
            None => m.giveaway_result,
        };
        let launch = result.unwrap().giveaway_message;
        assert_eq!(launch.as_ref().map(|l| l.id), want);
        if let Some(launch) = launch {
            assert_eq!(launch.chat.map(|c| c.id), Some(-1_000_000_000_400));
            assert_eq!(launch.text.as_deref(), Some("launch"));
        }
    }
    client.stop().await;
}

/// pyrofork: `countries_iso2 if len(countries_iso2) > 0 else None` (pyrogram
/// never writes an empty list, Telegram may).
#[test]
fn an_empty_country_list_is_none() {
    let giveaway = |countries: Option<Vec<String>>| {
        Giveaway::from_raw(
            &types::MessageMediaGiveaway {
                only_new_subscribers: false,
                winners_are_visible: false,
                channels: vec![],
                countries_iso2: countries,
                prize_description: None,
                quantity: 1,
                months: None,
                stars: None,
                until_date: 5,
            },
            &HashMap::new(),
        )
        .allowed_countries
    };
    assert_eq!(giveaway(Some(vec![])), None);
    assert_eq!(
        giveaway(Some(vec!["ID".into()])),
        Some(vec!["ID".to_string()])
    );
}
