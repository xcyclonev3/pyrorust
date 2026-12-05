//! Keyboards: port of the keyboard cases of pyrofork tests/test_layer_roundtrip.py.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use pyrorust::types::{
    ButtonStyle as BS, InlineButtonAction as A, InlineKeyboardButton, InlineKeyboardMarkup,
    KeyboardButton, KeyboardButtonKind as K, LoginUrl, PollType, ReplyKeyboardMarkup, ReplyMarkup,
    RequestPeerTypeChannel, RequestPeerTypeChat, RequestPeerTypeManagedBot, RequestPeerTypeUser,
    RequestedFields,
};
use pyrorust::PeerRef;
use pyrorust_tl::{enums, types, Deserializable, Serializable};

/// As read from the network.
fn roundtrip(markup: enums::ReplyMarkup) -> enums::ReplyMarkup {
    enums::ReplyMarkup::from_bytes(&markup.to_bytes()).unwrap()
}

fn resolver(peer: &PeerRef) -> Option<enums::InputUser> {
    match peer {
        PeerRef::Me => Some(enums::InputUser::InputUserSelf),
        PeerRef::Id(id) => Some(
            types::InputUser {
                user_id: *id,
                access_hash: 0,
            }
            .into(),
        ),
        PeerRef::Name(_) => None,
    }
}

fn write(markup: &ReplyMarkup) -> enums::ReplyMarkup {
    roundtrip(markup.to_raw(&resolver).unwrap())
}

fn inline_buttons(raw: &enums::ReplyMarkup) -> Vec<types::KeyboardInlineButton> {
    let enums::ReplyMarkup::ReplyInlineMarkup(m) = raw else {
        panic!("{raw:?}")
    };
    m.rows
        .iter()
        .flat_map(
            |enums::KeyboardInlineButtonRow::KeyboardInlineButtonRow(r)| {
                r.buttons
                    .iter()
                    .map(|enums::KeyboardInlineButton::KeyboardInlineButton(b)| (**b).clone())
            },
        )
        .collect()
}

fn inline(markup: ReplyMarkup) -> InlineKeyboardMarkup {
    let ReplyMarkup::InlineKeyboard(k) = markup else {
        panic!("{markup:?}")
    };
    k
}

fn reply(markup: ReplyMarkup) -> ReplyKeyboardMarkup {
    let ReplyMarkup::ReplyKeyboard(k) = markup else {
        panic!("{markup:?}")
    };
    k
}

#[test]
fn inline_keyboard_roundtrip() {
    let markup = ReplyMarkup::InlineKeyboard(InlineKeyboardMarkup {
        inline_keyboard: vec![vec![
            InlineKeyboardButton::callback("cb", "x"),
            InlineKeyboardButton::url("url", "https://telegram.org"),
        ]],
        force_reply: false,
    });
    let parsed = inline(ReplyMarkup::from_raw(&write(&markup)));
    let row = &parsed.inline_keyboard[0];
    assert_eq!(row[0].text, "cb");
    assert_eq!(row[0].callback_data(), Some(&b"x"[..]));
    assert_eq!(row[1].action, A::Url("https://telegram.org".into()));
    assert_eq!(ReplyMarkup::InlineKeyboard(parsed), markup);
}

/// test_inline_keyboard_writes_layer_230_buttons.
#[test]
fn inline_keyboard_writes_layer_230_buttons() {
    let b = InlineKeyboardButton::new;
    let markup = ReplyMarkup::InlineKeyboard(InlineKeyboardMarkup {
        inline_keyboard: vec![
            vec![
                b(
                    "cb",
                    A::Callback {
                        data: vec![0xff],
                        requires_password: true,
                    },
                ),
                b("switch", A::SwitchInlineQuery("q".into())),
                b("here", A::SwitchInlineQueryCurrentChat("q2".into())),
            ],
            vec![
                b("game", A::Game),
                b("app", A::WebApp("https://example.org/app".into())),
                b("copy", A::CopyText("secret".into())),
            ],
            vec![
                b("profile", A::UserProfile(42)),
                b(
                    "login",
                    A::LoginUrl(LoginUrl {
                        url: "https://example.org/login".into(),
                        forward_text: Some("fwd".into()),
                        request_write_access: true,
                        ..LoginUrl::default()
                    }),
                ),
                b("pay", A::Buy),
            ],
        ],
        force_reply: false,
    });
    let buttons = inline_buttons(&write(&markup));
    let texts: Vec<&str> = buttons.iter().map(|b| b.text.as_str()).collect();
    assert_eq!(
        texts,
        ["cb", "switch", "here", "game", "app", "copy", "profile", "login", "pay"]
    );
    use enums::InlineButtonType as T;
    match &buttons[0].r#type {
        T::InlineButtonTypeCallback(t) => assert!(t.data == [0xff] && t.requires_password),
        other => panic!("{other:?}"),
    }
    match (&buttons[1].r#type, &buttons[2].r#type) {
        (T::InlineButtonTypeSwitchInline(a), T::InlineButtonTypeSwitchInline(b)) => {
            assert!(a.query == "q" && !a.same_peer);
            assert!(b.query == "q2" && b.same_peer);
        }
        other => panic!("{other:?}"),
    }
    assert!(matches!(buttons[3].r#type, T::InlineButtonTypeGame));
    assert!(
        matches!(&buttons[4].r#type, T::InlineButtonTypeWebView(w) if w.url == "https://example.org/app")
    );
    assert!(matches!(&buttons[5].r#type, T::InlineButtonTypeCopy(c) if c.copy_text == "secret"));
    match &buttons[6].r#type {
        T::InputInlineButtonTypeUserProfile(p) => {
            assert!(matches!(&p.user_id, enums::InputUser::InputUser(u) if u.user_id == 42))
        }
        other => panic!("{other:?}"),
    }
    match &buttons[7].r#type {
        T::InputInlineButtonTypeUrlAuth(l) => {
            assert_eq!(
                (l.url.as_str(), l.fwd_text.as_deref()),
                ("https://example.org/login", Some("fwd"))
            );
            assert!(l.request_write_access);
            // pyrofork sends an InputPeerSelf here, which the schema does not allow (D47).
            assert_eq!(l.bot, Some(enums::InputUser::InputUserSelf));
        }
        other => panic!("{other:?}"),
    }
    assert!(matches!(buttons[8].r#type, T::InlineButtonTypeBuy));
}

/// test_inline_keyboard_reads_layer_230_buttons.
#[test]
fn inline_keyboard_reads_layer_230_buttons() {
    let button = |text: &str, kind: enums::InlineButtonType| -> enums::KeyboardInlineButton {
        types::KeyboardInlineButton {
            style: None,
            text: text.into(),
            r#type: kind,
        }
        .into()
    };
    let row = |buttons| -> enums::KeyboardInlineButtonRow {
        types::KeyboardInlineButtonRow { buttons }.into()
    };
    let server: enums::ReplyMarkup = types::ReplyInlineMarkup {
        force_reply: false,
        rows: vec![
            row(vec![
                button(
                    "cb",
                    types::InlineButtonTypeCallback {
                        requires_password: true,
                        data: vec![0xff],
                    }
                    .into(),
                ),
                button(
                    "profile",
                    types::InlineButtonTypeUserProfile { user_id: 42 }.into(),
                ),
                button(
                    "login",
                    types::InlineButtonTypeUrlAuth {
                        fwd_text: Some("f".into()),
                        url: "https://example.org".into(),
                        button_id: 7,
                    }
                    .into(),
                ),
            ]),
            row(vec![
                button(
                    "switch",
                    types::InlineButtonTypeSwitchInline {
                        same_peer: true,
                        query: "q".into(),
                        peer_types: None,
                    }
                    .into(),
                ),
                button(
                    "app",
                    types::InlineButtonTypeWebView {
                        url: "https://example.org/app".into(),
                    }
                    .into(),
                ),
                button(
                    "copy",
                    types::InlineButtonTypeCopy {
                        copy_text: "secret".into(),
                    }
                    .into(),
                ),
            ]),
            row(vec![
                button("game", enums::InlineButtonType::InlineButtonTypeGame),
                button("pay", enums::InlineButtonType::InlineButtonTypeBuy),
                button("off", enums::InlineButtonType::InlineButtonTypeDisabled),
            ]),
        ],
    }
    .into();
    let parsed = inline(ReplyMarkup::from_raw(&roundtrip(server)));
    let actions: Vec<A> = parsed
        .inline_keyboard
        .iter()
        .flatten()
        .map(|b| b.action.clone())
        .collect();
    assert_eq!(
        actions,
        [
            A::Callback {
                data: vec![0xff],
                requires_password: true
            },
            A::UserProfile(42),
            A::LoginUrl(LoginUrl {
                url: "https://example.org".into(),
                forward_text: Some("f".into()),
                button_id: Some(7),
                ..LoginUrl::default()
            }),
            A::SwitchInlineQueryCurrentChat("q".into()),
            A::WebApp("https://example.org/app".into()),
            A::CopyText("secret".into()),
            A::Game,
            A::Buy,
            A::Disabled,
        ]
    );
}

/// test_inline_button_style_icon_and_disabled_roundtrip.
#[test]
fn inline_button_style_icon_and_disabled_roundtrip() {
    let styled = |mut b: InlineKeyboardButton, style, icon| {
        b.style = style;
        b.icon_custom_emoji_id = icon;
        b
    };
    let markup = ReplyMarkup::InlineKeyboard(InlineKeyboardMarkup {
        inline_keyboard: vec![vec![
            styled(
                InlineKeyboardButton::callback("ok", "x"),
                Some(BS::Success),
                Some(55),
            ),
            styled(
                InlineKeyboardButton::new("off", A::Disabled),
                Some(BS::Danger),
                None,
            ),
            InlineKeyboardButton::url("plain", "https://telegram.org"),
            styled(
                InlineKeyboardButton::new("pay", A::Buy),
                Some(BS::Primary),
                None,
            ),
        ]],
        force_reply: false,
    });
    let raw = write(&markup);
    let buttons = inline_buttons(&raw);
    let style = |b: &types::KeyboardInlineButton| {
        b.style
            .as_ref()
            .map(|enums::KeyboardButtonStyle::KeyboardButtonStyle(s)| {
                (s.bg_primary, s.bg_danger, s.bg_success, s.icon)
            })
    };
    assert_eq!(style(&buttons[0]), Some((false, false, true, Some(55))));
    assert_eq!(style(&buttons[1]), Some((false, true, false, None)));
    assert_eq!(style(&buttons[2]), None);
    assert_eq!(style(&buttons[3]), Some((true, false, false, None)));
    // Read back and written again (e.g. Message.copy): the same bytes.
    let parsed = ReplyMarkup::from_raw(&raw);
    assert_eq!(parsed, markup);
    assert_eq!(write(&parsed).to_bytes(), raw.to_bytes());
}

/// test_inline_switch_inline_reads_other_chat_query.
#[test]
fn switch_inline_reads_other_chat_query() {
    let server: enums::ReplyMarkup = types::ReplyInlineMarkup {
        force_reply: false,
        rows: vec![types::KeyboardInlineButtonRow {
            buttons: vec![types::KeyboardInlineButton {
                style: None,
                text: "share".into(),
                r#type: types::InlineButtonTypeSwitchInline {
                    same_peer: false,
                    query: "q".into(),
                    peer_types: None,
                }
                .into(),
            }
            .into()],
        }
        .into()],
    }
    .into();
    let parsed = inline(ReplyMarkup::from_raw(&roundtrip(server)));
    assert_eq!(
        parsed.inline_keyboard[0][0].action,
        A::SwitchInlineQuery("q".into())
    );
}

/// test_reply_keyboard_layer_230_button_types.
#[test]
fn reply_keyboard_layer_230_button_types() {
    let user = RequestPeerTypeUser {
        button_id: 1,
        is_bot: Some(false),
        is_premium: None,
        max: 1,
        requested: RequestedFields::default(),
    };
    let group = RequestPeerTypeChat {
        button_id: 2,
        is_creator: false,
        is_bot_participant: false,
        is_username: None,
        is_forum: Some(true),
        max: 1,
        requested: RequestedFields::default(),
        user_privileges: None,
        bot_privileges: None,
    };
    let channel = RequestPeerTypeChannel {
        button_id: 3,
        is_creator: false,
        is_username: None,
        max: 2,
        requested: RequestedFields::default(),
        user_privileges: None,
        bot_privileges: None,
    };
    let markup = ReplyMarkup::ReplyKeyboard(ReplyKeyboardMarkup {
        keyboard: vec![
            vec![
                "plain".into(),
                KeyboardButton::new("geo", K::RequestLocation),
            ],
            vec![KeyboardButton::new(
                "app",
                K::WebApp("https://example.org/app".into()),
            )],
            vec![
                KeyboardButton::new("user", K::RequestUser(user)),
                KeyboardButton::new("group", K::RequestChat(group)),
                KeyboardButton::new("channel", K::RequestChannel(channel.clone())),
            ],
        ],
        is_persistent: true,
        placeholder: Some("pick".into()),
        ..ReplyKeyboardMarkup::default()
    });
    let raw = write(&markup);
    let enums::ReplyMarkup::ReplyKeyboardMarkup(r) = &raw else {
        panic!("{raw:?}")
    };
    assert!(r.persistent && r.placeholder.as_deref() == Some("pick"));
    let kinds: Vec<&enums::ButtonType> = r
        .rows
        .iter()
        .flat_map(|enums::KeyboardButtonRow::KeyboardButtonRow(row)| row.buttons.iter())
        .map(|enums::KeyboardButton::KeyboardButton(b)| &b.r#type)
        .collect();
    use enums::ButtonType as T;
    assert!(matches!(kinds[0], T::ButtonTypeDefault));
    assert!(matches!(kinds[1], T::ButtonTypeRequestGeoLocation));
    assert!(matches!(kinds[2], T::ButtonTypeSimpleWebView(_)));
    let (
        T::InputButtonTypeRequestPeer(u),
        T::InputButtonTypeRequestPeer(g),
        T::InputButtonTypeRequestPeer(c),
    ) = (kinds[3], kinds[4], kinds[5])
    else {
        panic!("{kinds:?}")
    };
    assert!(
        u.button_id == 1 && matches!(u.peer_type, enums::RequestPeerType::RequestPeerTypeUser(_))
    );
    assert!(
        matches!(&g.peer_type, enums::RequestPeerType::RequestPeerTypeChat(p) if p.forum == Some(true))
    );
    assert!(c.button_id == 3 && c.max_quantity == 2);
    assert!(matches!(
        c.peer_type,
        enums::RequestPeerType::RequestPeerTypeBroadcast(_)
    ));
    assert!(u.name_requested && u.username_requested && u.photo_requested);

    // What the server sends back for request_peer buttons is buttonTypeRequestPeer.
    let server: enums::ReplyMarkup = types::ReplyKeyboardMarkup {
        resize: false,
        single_use: false,
        selective: false,
        persistent: false,
        force_reply: false,
        rows: vec![
            r.rows[0].clone(),
            r.rows[1].clone(),
            types::KeyboardButtonRow {
                buttons: vec![
                    types::KeyboardButton {
                        style: None,
                        text: "user".into(),
                        r#type: types::ButtonTypeRequestPeer {
                            button_id: 1,
                            peer_type: types::RequestPeerTypeUser {
                                bot: Some(false),
                                premium: None,
                            }
                            .into(),
                            max_quantity: 1,
                        }
                        .into(),
                    }
                    .into(),
                    types::KeyboardButton {
                        style: None,
                        text: "channel".into(),
                        r#type: types::ButtonTypeRequestPeer {
                            button_id: 3,
                            peer_type: types::RequestPeerTypeBroadcast {
                                creator: false,
                                has_username: None,
                                user_admin_rights: None,
                                bot_admin_rights: None,
                            }
                            .into(),
                            max_quantity: 2,
                        }
                        .into(),
                    }
                    .into(),
                ],
            }
            .into(),
        ],
        placeholder: Some("pick".into()),
    }
    .into();
    let parsed = reply(ReplyMarkup::from_raw(&roundtrip(server)));
    assert_eq!(parsed.keyboard[0][0], KeyboardButton::from("plain"));
    assert_eq!(parsed.keyboard[0][1].kind, K::RequestLocation);
    assert_eq!(
        parsed.keyboard[1][0].kind,
        K::WebApp("https://example.org/app".into())
    );
    assert!(matches!(&parsed.keyboard[2][0].kind, K::RequestUser(u) if u.is_bot == Some(false)));
    assert_eq!(parsed.keyboard[2][1].kind, K::RequestChannel(channel));
}

/// test_reply_request_poll_button.
#[test]
fn reply_request_poll_button() {
    for (kind, quiz) in [
        (None, None),
        (Some(PollType::Quiz), Some(true)),
        (Some(PollType::Regular), Some(false)),
    ] {
        let markup = ReplyMarkup::ReplyKeyboard(ReplyKeyboardMarkup {
            keyboard: vec![vec![KeyboardButton::new("poll", K::RequestPoll(kind))]],
            ..ReplyKeyboardMarkup::default()
        });
        let raw = write(&markup);
        let enums::ReplyMarkup::ReplyKeyboardMarkup(r) = &raw else {
            panic!()
        };
        let enums::KeyboardButtonRow::KeyboardButtonRow(row) = &r.rows[0];
        let enums::KeyboardButton::KeyboardButton(b) = &row.buttons[0];
        assert!(matches!(&b.r#type, enums::ButtonType::ButtonTypeRequestPoll(p) if p.quiz == quiz));
        assert_eq!(ReplyMarkup::from_raw(&raw), markup);
    }
}

/// test_reply_request_managed_bot_button.
#[test]
fn reply_request_managed_bot_button() {
    let request = RequestPeerTypeManagedBot {
        button_id: 9,
        suggested_name: Some("Helper".into()),
        suggested_username: Some("helper_bot".into()),
    };
    let markup = ReplyMarkup::ReplyKeyboard(ReplyKeyboardMarkup {
        keyboard: vec![vec![KeyboardButton::new(
            "new bot",
            K::RequestManagedBot(request.clone()),
        )]],
        ..ReplyKeyboardMarkup::default()
    });
    let raw = write(&markup);
    let enums::ReplyMarkup::ReplyKeyboardMarkup(r) = &raw else {
        panic!()
    };
    let enums::KeyboardButtonRow::KeyboardButtonRow(row) = &r.rows[0];
    let enums::KeyboardButton::KeyboardButton(b) = &row.buttons[0];
    match &b.r#type {
        enums::ButtonType::InputButtonTypeRequestPeer(p) => {
            assert!(p.button_id == 9 && p.max_quantity == 1);
            assert!(
                matches!(&p.peer_type, enums::RequestPeerType::RequestPeerTypeCreateBot(c)
                if c.bot_managed && c.suggested_username.as_deref() == Some("helper_bot"))
            );
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(
        reply(ReplyMarkup::from_raw(&raw)).keyboard[0][0].kind,
        K::RequestManagedBot(request)
    );
}

/// test_reply_keyboard_reads_styles_chats_and_unknown_buttons (unknown
/// button types cannot exist after deserialisation: the schema is closed).
#[test]
fn reply_keyboard_reads_styles_and_chats() {
    let server: enums::ReplyMarkup = types::ReplyKeyboardMarkup {
        resize: false,
        single_use: false,
        selective: false,
        persistent: false,
        force_reply: false,
        rows: vec![types::KeyboardButtonRow {
            buttons: vec![
                types::KeyboardButton {
                    style: Some(
                        types::KeyboardButtonStyle {
                            bg_primary: false,
                            bg_danger: true,
                            bg_success: false,
                            icon: None,
                        }
                        .into(),
                    ),
                    text: "red".into(),
                    r#type: enums::ButtonType::ButtonTypeDefault,
                }
                .into(),
                types::KeyboardButton {
                    style: None,
                    text: "group".into(),
                    r#type: types::ButtonTypeRequestPeer {
                        button_id: 2,
                        peer_type: types::RequestPeerTypeChat {
                            creator: true,
                            bot_participant: false,
                            has_username: None,
                            forum: Some(true),
                            user_admin_rights: None,
                            bot_admin_rights: None,
                        }
                        .into(),
                        max_quantity: 1,
                    }
                    .into(),
                }
                .into(),
            ],
        }
        .into()],
        placeholder: None,
    }
    .into();
    let parsed = reply(ReplyMarkup::from_raw(&roundtrip(server)));
    let (red, group) = (&parsed.keyboard[0][0], &parsed.keyboard[0][1]);
    assert_eq!(
        (red.text.as_str(), red.style, &red.kind),
        ("red", Some(BS::Danger), &K::Text)
    );
    assert!(matches!(&group.kind, K::RequestChat(c) if c.is_forum == Some(true) && c.is_creator));
}

#[test]
fn remove_and_force_reply() {
    for markup in [
        ReplyMarkup::ReplyKeyboardRemove { selective: true },
        ReplyMarkup::ForceReply {
            selective: false,
            placeholder: Some("say".into()),
        },
    ] {
        assert_eq!(ReplyMarkup::from_raw(&write(&markup)), markup);
    }
    // pyrofork: a force reply is always single use.
    let raw = write(&ReplyMarkup::ForceReply {
        selective: false,
        placeholder: None,
    });
    assert!(matches!(raw, enums::ReplyMarkup::ReplyKeyboardForceReply(f) if f.single_use));
}

/// pyrofork test_feature_fields `test_keyboards_forcing_a_reply`: both
/// keyboards carry `force_reply` through the wire, and false is not set.
#[test]
fn keyboards_forcing_a_reply() {
    for force_reply in [true, false] {
        let inline_markup = ReplyMarkup::InlineKeyboard(InlineKeyboardMarkup {
            inline_keyboard: vec![vec![InlineKeyboardButton::new(
                "a",
                A::Callback {
                    data: b"a".to_vec(),
                    requires_password: false,
                },
            )]],
            force_reply,
        });
        let reply_markup = ReplyMarkup::ReplyKeyboard(ReplyKeyboardMarkup {
            keyboard: vec![vec![KeyboardButton::from("a")]],
            force_reply,
            ..ReplyKeyboardMarkup::default()
        });
        let raw = write(&inline_markup);
        assert!(
            matches!(&raw, enums::ReplyMarkup::ReplyInlineMarkup(m) if m.force_reply == force_reply)
        );
        assert_eq!(inline(ReplyMarkup::from_raw(&raw)).force_reply, force_reply);
        let raw = write(&reply_markup);
        assert!(
            matches!(&raw, enums::ReplyMarkup::ReplyKeyboardMarkup(m) if m.force_reply == force_reply)
        );
        assert_eq!(reply(ReplyMarkup::from_raw(&raw)).force_reply, force_reply);
    }
}

#[test]
fn buttons_of_unknown_users_fail_to_write() {
    let markup = ReplyMarkup::InlineKeyboard(InlineKeyboardMarkup {
        inline_keyboard: vec![vec![InlineKeyboardButton::new(
            "login",
            A::LoginUrl(LoginUrl {
                url: "u".into(),
                bot_username: Some("other_bot".into()),
                ..LoginUrl::default()
            }),
        )]],
        force_reply: false,
    });
    assert_eq!(markup.peers(), vec![PeerRef::Name("other_bot".into())]);
    assert!(markup.to_raw(&resolver).is_err());
}
