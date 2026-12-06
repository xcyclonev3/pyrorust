//! Parsing of the high-level types (the core of pyrofork's Message._parse,
//! User._parse and Chat._parse).

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::HashMap;

use pyrorust::types::{
    Audio, ChatType, DocumentInfo, Downloadable, Message, MessageMediaType, Photo,
};
use pyrorust_tl::{enums, types, Deserializable};

use common::{golden, peer_user, raw_message, raw_user};

fn with_media(text: &str, media: enums::MessageMedia) -> enums::Message {
    let enums::Message::Message(mut m) = raw_message(1, peer_user(42), text, false) else {
        unreachable!()
    };
    m.media = Some(media);
    enums::Message::Message(m)
}

fn parse(message: &enums::Message) -> Message {
    let users = HashMap::from([(42, raw_user(42, "Alice", Some("alice"), false))]);
    Message::from_raw(message, &users, &HashMap::new())
}

#[test]
fn empty_text_is_none_as_in_pyrofork() {
    let m = parse(&raw_message(1, peer_user(42), "", false));
    assert_eq!(m.text, None);
    assert_eq!(m.content(), None);
    assert!(!m.empty && m.service.is_none());
}

#[test]
fn media_messages_have_captions_and_web_pages_text() {
    let photo = enums::MessageMedia::from_bytes(&golden("types.messageMediaPhoto unset")).unwrap();
    let m = parse(&with_media("a caption", photo.clone()));
    assert_eq!(m.media, Some(MessageMediaType::Photo));
    assert_eq!((m.text, m.caption.as_deref()), (None, Some("a caption")));
    let m = parse(&with_media("", photo));
    assert_eq!((m.text, m.caption), (None, None));

    let page: enums::MessageMedia = types::MessageMediaWebPage {
        force_large_media: false,
        force_small_media: false,
        manual: false,
        safe: false,
        webpage: types::WebPageEmpty { id: 1, url: None }.into(),
    }
    .into();
    let m = parse(&with_media("see https://example.com", page));
    assert_eq!(m.media, Some(MessageMediaType::WebPagePreview));
    assert_eq!(m.text.as_deref(), Some("see https://example.com"));
    assert_eq!(m.caption, None);
    // A pending preview is no media at all (pyrofork drops it).
    let pending =
        enums::MessageMedia::from_bytes(&golden("types.messageMediaWebPage unset")).unwrap();
    let m = parse(&with_media("later", pending));
    assert_eq!((m.media, m.text.as_deref()), (None, Some("later")));
}

#[test]
fn private_messages_come_from_the_peer() {
    let m = parse(&raw_message(7, peer_user(42), "hi", false));
    let from = m.from_user.unwrap();
    assert_eq!((from.id, from.username.as_deref()), (42, Some("alice")));
    let chat = m.chat.unwrap();
    assert_eq!((chat.id, chat.kind), (42, ChatType::Private));
    assert_eq!(chat.first_name.as_deref(), Some("Alice"));
}

#[test]
fn empty_and_service_messages() {
    let empty: enums::Message = types::MessageEmpty {
        id: 5,
        peer_id: Some(peer_user(42)),
    }
    .into();
    let m = parse(&empty);
    assert!(m.empty);
    assert_eq!((m.id, m.chat.map(|c| c.id)), (5, Some(42)));

    // An action pyrofork does not type (messageActionEmpty): no service type, not empty.
    let service = enums::Message::from_bytes(&golden("types.messageService unset")).unwrap();
    let m = parse(&service);
    assert!(m.service.is_none() && !m.empty);
    assert_eq!(m.text, None);
}

#[test]
fn entities_render_back_to_html_and_markdown() {
    let enums::Message::Message(mut raw) = raw_message(1, peer_user(42), "bold and code", false)
    else {
        unreachable!()
    };
    raw.entities = Some(vec![
        types::MessageEntityBold {
            offset: 0,
            length: 4,
        }
        .into(),
        types::MessageEntityCode {
            offset: 9,
            length: 4,
        }
        .into(),
    ]);
    let m = parse(&enums::Message::Message(raw));
    assert_eq!(
        m.html().as_deref(),
        Some("<b>bold</b> and <code>code</code>")
    );
    assert_eq!(m.markdown().as_deref(), Some("**bold** and `code`"));
}

/// test_layer_roundtrip.py test_message_entity_parses_without_users and the
/// layer 230 entity types.
#[test]
fn entities_of_layer_230_and_mentions_without_users() {
    use pyrorust::types::{MessageEntity, MessageEntityType as ET};
    let mention: enums::MessageEntity = types::MessageEntityMentionName {
        offset: 0,
        length: 1,
        user_id: 7,
    }
    .into();
    let e = MessageEntity::from_raw(&mention);
    assert_eq!((e.kind, e.user_id), (ET::TextMention, Some(7)));
    for (raw, kind) in [
        (
            enums::MessageEntity::from(types::MessageEntityTonAddress {
                offset: 0,
                length: 4,
            }),
            ET::TonAddress,
        ),
        (
            types::MessageEntityDiffInsert {
                offset: 0,
                length: 4,
            }
            .into(),
            ET::DiffInsert,
        ),
        (
            types::MessageEntityDiffDelete {
                offset: 0,
                length: 4,
            }
            .into(),
            ET::DiffDelete,
        ),
        (
            types::MessageEntityDiffReplace {
                offset: 0,
                length: 4,
                old_text: "old".into(),
            }
            .into(),
            ET::DiffReplace,
        ),
    ] {
        let e = MessageEntity::from_raw(&raw);
        assert_eq!((e.kind, e.offset, e.length), (kind, 0, 4));
        // Re-sending rebuilds the very same raw entity.
        assert_eq!(e.to_raw(|_| None), Some(raw));
    }
}

/// pyrofork User._parse_status: online / offline dates, hidden statuses, bots.
#[test]
fn user_statuses() {
    use pyrorust::types::{User, UserStatus};
    let with = |status: Option<enums::UserStatus>, bot: bool| {
        let enums::User::User(mut u) = raw_user(42, "A", None, bot) else {
            unreachable!()
        };
        u.status = status;
        User::from_raw(&enums::User::User(u)).unwrap()
    };
    let online = with(Some(types::UserStatusOnline { expires: 100 }.into()), false);
    assert_eq!(
        (
            online.status,
            online.next_offline_date,
            online.last_online_date
        ),
        (Some(UserStatus::Online), Some(100), None)
    );
    let offline = with(
        Some(types::UserStatusOffline { was_online: 50 }.into()),
        false,
    );
    assert_eq!(
        (
            offline.status,
            offline.last_online_date,
            offline.next_offline_date
        ),
        (Some(UserStatus::Offline), Some(50), None)
    );
    let recently = with(
        Some(types::UserStatusRecently { by_me: false }.into()),
        false,
    );
    assert_eq!(recently.status, Some(UserStatus::Recently));
    assert_eq!(
        with(None, false).status,
        Some(UserStatus::LongAgo),
        "no status: long ago"
    );
    assert_eq!(
        with(Some(types::UserStatusOnline { expires: 1 }.into()), true).status,
        None,
        "bots have none"
    );
    let update = types::UpdateUserStatus {
        user_id: 9,
        status: types::UserStatusOffline { was_online: 7 }.into(),
    };
    let u = User::from_status_update(&update);
    assert_eq!(
        (u.id, u.status, u.last_online_date),
        (9, Some(UserStatus::Offline), Some(7))
    );
}

#[test]
fn media_files_follow_pyrofork_order() {
    let info = |id: &str| DocumentInfo {
        file_id: id.into(),
        file_unique_id: String::new(),
        mime_type: "audio/mpeg".into(),
        file_size: 5,
        date: 9,
        thumbs: vec![],
    };
    let photo = Photo {
        file_id: "photo".into(),
        file_unique_id: String::new(),
        width: 1,
        height: 1,
        file_size: 3,
        date: 4,
        ttl_seconds: None,
        thumbs: vec![],
        live_video: None,
    };
    let audio = Audio {
        info: info("audio"),
        duration: 1,
        performer: None,
        title: None,
        file_name: Some("a.mp3".into()),
    };
    // pyrofork looks at audio, document, photo, sticker, animation, video,
    // voice, video_note in this order.
    let m = Message {
        photo: Some(Box::new(photo.clone())),
        audio: Some(Box::new(audio)),
        ..Message::default()
    };
    let file = m.media_file().unwrap();
    assert_eq!(file.file_id, "audio");
    assert_eq!(file.file_name.as_deref(), Some("a.mp3"));
    let m = Message {
        photo: Some(Box::new(photo)),
        ..Message::default()
    };
    let file = m.media_file().unwrap();
    assert_eq!(
        (
            file.file_id.as_str(),
            file.file_size,
            file.date,
            file.mime_type
        ),
        ("photo", 3, Some(4), None)
    );
    assert_eq!(Message::default().media_file(), None);
    // File ids are media files too.
    assert_eq!("x".media_file().unwrap().file_id, "x");
}

#[test]
fn media_files_of_messages() {
    let photo = enums::MessageMedia::from_bytes(&golden("types.messageMediaPhoto unset")).unwrap();
    // A photo without its Photo: no file.
    assert_eq!(parse(&with_media("", photo)).media_file(), None);
    let enums::Document::Document(mut doc) =
        enums::Document::from_bytes(&golden("types.document unset")).unwrap()
    else {
        panic!("not a document")
    };
    doc.size = 77;
    doc.attributes = vec![types::DocumentAttributeAudio {
        voice: true,
        duration: 2,
        title: None,
        performer: None,
        waveform: None,
    }
    .into()];
    let media: enums::MessageMedia = types::MessageMediaDocument {
        nopremium: false,
        spoiler: false,
        video: false,
        round: false,
        voice: true,
        document: Some(enums::Document::Document(doc)),
        alt_documents: None,
        video_cover: None,
        video_timestamp: None,
        ttl_seconds: None,
    }
    .into();
    let m = parse(&with_media("", media));
    let voice = m.voice.as_ref().unwrap();
    let file = m.media_file().unwrap();
    assert_eq!(
        (file.file_id.as_str(), file.file_size, file.file_name),
        (voice.info.file_id.as_str(), 77, None)
    );
    assert_eq!(
        file.mime_type.as_deref(),
        Some(voice.info.mime_type.as_str())
    );
    assert_eq!(file.date, Some(voice.info.date));
    // The file id decodes as a voice note.
    let decoded = pyrorust::file_id::FileId::decode(&voice.info.file_id).unwrap();
    assert_eq!(decoded.file_type, pyrorust::file_id::FileType::Voice);
}
