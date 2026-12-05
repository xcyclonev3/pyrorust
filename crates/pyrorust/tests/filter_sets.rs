//! pyrofork's set filters (`user`, `chat`, `topic`: ids, usernames, "me",
//! changed while in use) and its regex on inline and pre-checkout queries
//! (D179), against pyrofork's answers
//! (tests/vectors/gen_filter_set_vectors.py).

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use pyrorust::filters::{self, Filter, PeerKey, PeerSet};
use pyrorust::types::{
    Chat, ChatType, InlineQuery, Message, PreCheckoutQuery, Story, StoryItem, User, Username,
};
use serde_json::{json, Value};

fn vectors() -> Value {
    serde_json::from_str(include_str!("vectors/pyrofork_filter_sets.json")).unwrap()
}

fn user(v: &Value) -> Option<User> {
    if v.is_null() {
        return None;
    }
    Some(User {
        id: v["id"].as_i64().unwrap(),
        username: v["username"].as_str().map(Into::into),
        is_self: v["is_self"].as_bool().unwrap_or(false),
        usernames: v["usernames"]
            .as_array()
            .map(|a| a.iter().map(|n| n.as_str().unwrap().to_string()).collect())
            .unwrap_or_default(),
        ..User::default()
    })
}

fn chat(v: &Value) -> Option<Box<Chat>> {
    if v.is_null() {
        return None;
    }
    Some(Box::new(Chat {
        username: v["username"].as_str().map(Into::into),
        usernames: v["usernames"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|n| Username {
                        username: n.as_str().unwrap().to_string(),
                        editable: false,
                        active: false,
                        deletable: false,
                        expired: false,
                    })
                    .collect()
            })
            .unwrap_or_default(),
        ..Chat::new(v["id"].as_i64().unwrap(), ChatType::Supergroup)
    }))
}

fn messages(v: &Value) -> Vec<Message> {
    v["messages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| Message {
            id: 1,
            from_user: user(&d["from_user"]),
            chat: chat(&d["chat"]),
            outgoing: d["outgoing"].as_bool().unwrap_or(false),
            is_topic_message: d["is_topic_message"].as_bool().unwrap_or(false),
            message_thread_id: d["message_thread_id"].as_i64().map(|t| t as i32),
            ..Message::default()
        })
        .collect()
}

/// pyrofork's filter items: ints and strings.
fn keys(items: &Value) -> Vec<PeerKey> {
    items
        .as_array()
        .unwrap()
        .iter()
        .map(|i| match i.as_i64() {
            Some(id) => PeerKey::from(id),
            None => PeerKey::from(i.as_str().unwrap()),
        })
        .collect()
}

fn answers<T>(filter: &Filter<T>, updates: &[T]) -> Value {
    json!(updates.iter().map(|u| filter.check(u)).collect::<Vec<_>>())
}

#[test]
fn message_sets_match_pyrofork() {
    let v = vectors();
    let ms = messages(&v);
    for case in v["user"].as_array().unwrap() {
        let f = filters::user(keys(&case[0]));
        assert_eq!(answers(&f, &ms), case[1], "user {}", case[0]);
    }
    for case in v["chat"].as_array().unwrap() {
        let f = filters::chat(keys(&case[0]));
        assert_eq!(answers(&f, &ms), case[1], "chat {}", case[0]);
    }
    for case in v["topic"].as_array().unwrap() {
        let ids: Vec<i32> = case[0]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| i.as_i64().unwrap() as i32)
            .collect();
        assert_eq!(
            answers(&filters::topic(ids), &ms),
            case[1],
            "topic {}",
            case[0]
        );
    }
}

#[test]
fn a_set_changed_while_in_use() {
    let v = vectors();
    let ms = messages(&v);
    let set = PeerSet::new([8]);
    let f = filters::user_in(&set);
    let mut steps = vec![f.check(&ms[2])];
    assert!(set.add("bob"));
    steps.push(f.check(&ms[2]));
    assert!(set.remove("@Bob"));
    steps.push(f.check(&ms[2]));
    set.add(9);
    steps.push(f.check(&ms[2]));
    set.clear();
    steps.push(f.check(&ms[1]));
    assert_eq!(json!(steps), v["changes"]);
    assert!(set.is_empty());
    set.add("self");
    assert!(set.contains("me") && set.len() == 1);
    let topics = filters::TopicSet::new([3]);
    let in_topic = filters::topic_in(&topics);
    assert!(in_topic.check(&ms[8]));
    topics.remove(3);
    assert!(!in_topic.check(&ms[8]));
}

#[test]
fn queries_match_pyrofork() {
    let v = vectors();
    let inline: Vec<InlineQuery> = v["inline_queries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|q| InlineQuery {
            query: q[0].as_str().unwrap().into(),
            from_user: User {
                id: q[1].as_i64().unwrap(),
                username: q[2].as_str().map(Into::into),
                ..User::default()
            },
            id: 1,
            offset: String::new(),
            chat_type: None,
            location: None,
        })
        .collect();
    for case in v["inline_regex"].as_array().unwrap() {
        let f = filters::inline_query::regex(case[0].as_str().unwrap()).unwrap();
        assert_eq!(answers(&f, &inline), case[1], "regex {}", case[0]);
    }
    for case in v["inline_user"].as_array().unwrap() {
        let f = filters::inline_query::user(keys(&case[0]));
        assert_eq!(answers(&f, &inline), case[1], "user {}", case[0]);
    }
    let checkouts: Vec<PreCheckoutQuery> = v["payloads"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| PreCheckoutQuery {
            payload: p.as_str().unwrap().as_bytes().to_vec(),
            ..PreCheckoutQuery::default()
        })
        .collect();
    for case in v["checkout_regex"].as_array().unwrap() {
        let f = filters::pre_checkout::regex(case[0].as_str().unwrap()).unwrap();
        // pyrofork's AttributeError (no payload, no `matches`) is no match.
        let want: Vec<bool> = case[1]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a.as_bool().unwrap_or(false))
            .collect();
        assert_eq!(answers(&f, &checkouts), json!(want), "regex {}", case[0]);
    }
}

#[test]
fn stories_and_callback_queries() {
    let bob = User {
        id: 9,
        username: Some("Bob".into()),
        ..User::default()
    };
    let channel = Chat {
        username: Some("Chan".into()),
        ..Chat::new(-100_500, ChatType::Channel)
    };
    let by_bob = StoryItem::Story(Box::new(Story {
        from_user: Some(bob.clone()),
        ..Story::default()
    }));
    let by_channel = StoryItem::Story(Box::new(Story {
        sender_chat: Some(channel),
        ..Story::default()
    }));
    let user = filters::story::user(["@bob"]);
    assert!(user.check(&by_bob) && !user.check(&by_channel));
    let story_chat = filters::story::chat(["chan", "bob"]);
    assert!(story_chat.check(&by_bob) && story_chat.check(&by_channel));
    let only_channel = filters::story::chat([-100_500_i64]);
    assert!(!only_channel.check(&by_bob) && only_channel.check(&by_channel));

    let query = pyrorust::types::CallbackQuery {
        from_user: Some(bob),
        ..pyrorust::types::CallbackQuery::default()
    };
    assert!(filters::callback::user(["BOB"]).check(&query));
    assert!(!filters::callback::chat(["bob"]).check(&query));
    let in_channel = pyrorust::types::CallbackQuery {
        message: Some(Box::new(Message {
            chat: chat(&json!({"id": -100_600, "usernames": ["Other", "Chan"]})),
            ..Message::default()
        })),
        ..query
    };
    assert!(filters::callback::chat(["chan"]).check(&in_channel));
    assert!(filters::callback::chat([-100_600_i64]).check(&in_channel));
    assert!(!filters::callback::chat(["nope"]).check(&in_channel));
}
