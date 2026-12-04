//! Generated objects (port of the object tests of test_tl_primitives.py and
//! test_vector_results.py).

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use pyrorust_tl::{
    enums, functions, types, Deserializable, DeserializeError, Identifiable, Reader, RemoteCall,
    Serializable, LAYER,
};

#[test]
fn layer_is_234() {
    assert_eq!(LAYER, 234);
    assert_eq!(pyrorust_tl::name_for_id(0x7abe77ec), Some("ping"));
    assert_eq!(pyrorust_tl::name_for_id(0), None);
}

#[test]
fn objects_read_have_all_their_fields() {
    let photo = types::UserProfilePhoto {
        personal: true,
        has_video: false,
        photo_id: 1,
        stripped_thumb: Some(b"t".to_vec()),
        dc_id: 2,
    };
    let written = enums::UserProfilePhoto::from(photo.clone()).to_bytes();
    assert_eq!(
        written,
        photo.to_bytes(),
        "a struct writes its constructor id like its enum"
    );
    let read = enums::UserProfilePhoto::from_bytes(&written).unwrap();
    assert_eq!(
        read,
        enums::UserProfilePhoto::UserProfilePhoto(Box::new(photo.clone()))
    );
    assert_eq!(types::UserProfilePhoto::try_from(read).unwrap(), photo);
    assert_eq!(
        types::UserProfilePhoto::from_bytes(&written).unwrap(),
        photo
    );
}

#[test]
fn objects_without_fields_can_be_read() {
    let written = enums::InputPeer::from(types::InputPeerEmpty {}).to_bytes();
    assert_eq!(written, 0x7f3b18eau32.to_le_bytes());
    assert_eq!(
        enums::InputPeer::from_bytes(&written).unwrap(),
        enums::InputPeer::InputPeerEmpty
    );
}

#[test]
fn unknown_constructors_are_errors() {
    assert_eq!(
        enums::InputPeer::from_bytes(&0xdeadbeefu32.to_le_bytes()),
        Err(DeserializeError::UnexpectedConstructor { id: 0xdeadbeef })
    );
    assert_eq!(
        enums::InputPeer::from_bytes(&[]),
        Err(DeserializeError::UnexpectedEof)
    );
}

#[test]
fn big_answers_roundtrip() {
    // Start from pyrofork's message with no optional field, then fill it in.
    let base = types::Message::from_bytes(&common::golden("types.message", "unset")).unwrap();
    let reactions = types::MessageReactions {
        min: false,
        can_see_list: false,
        reactions_as_tags: false,
        results: vec![],
        recent_reactions: Some(vec![]),
        top_reactors: None,
    };
    let messages: Vec<enums::Message> = (0..300)
        .map(|i| {
            let mut m = base.clone();
            m.id = i;
            m.peer_id = types::PeerUser { user_id: 7 }.into();
            m.date = i;
            m.message = format!("text {i}").repeat(10);
            m.entities = Some(vec![types::MessageEntityBold {
                offset: 0,
                length: 4,
            }
            .into()]);
            m.restriction_reason = Some(vec![]);
            m.reactions = Some(reactions.clone().into());
            m.into()
        })
        .collect();
    let answer: enums::messages::Messages = types::messages::Messages {
        messages,
        topics: vec![],
        chats: vec![],
        users: vec![],
    }
    .into();
    let data = answer.to_bytes();
    let mut reader = Reader::new(&data);
    let back = enums::messages::Messages::deserialize(&mut reader).unwrap();
    assert_eq!(reader.position(), data.len());
    assert_eq!(back.to_bytes(), data);
    assert_eq!(back, answer);
}

#[test]
fn a_lone_four_byte_object_in_a_vector_is_an_object() {
    // pyrofork guessed vector items from their size; typed reading cannot confuse them.
    let filters: enums::messages::DialogFilters = types::messages::DialogFilters {
        tags_enabled: false,
        filters: vec![enums::DialogFilter::DialogFilterDefault],
    }
    .into();
    let back = enums::messages::DialogFilters::from_bytes(&filters.to_bytes()).unwrap();
    assert_eq!(back, filters);
}

#[test]
fn functions_declare_their_results() {
    fn returns<F: RemoteCall<Return = R>, R>(_: &F) {}
    returns::<_, Vec<String>>(&functions::payments::GetOnrampBaseCurrencies {
        provider: "p".into(),
        crypto_currency: "TON".into(),
    });
    returns::<_, Vec<i32>>(&functions::contacts::GetContactIDs { hash: 0 });
    returns::<_, Vec<i64>>(&functions::photos::DeletePhotos { id: vec![] });
    returns::<_, Vec<enums::User>>(&functions::users::GetUsers { id: vec![] });
    let wrapped = functions::InvokeWithLayer {
        layer: LAYER,
        query: functions::InitConnection {
            api_id: 1,
            device_model: "d".into(),
            system_version: "s".into(),
            app_version: "a".into(),
            system_lang_code: "en".into(),
            lang_pack: String::new(),
            lang_code: "en".into(),
            proxy: None,
            params: None,
            query: functions::help::GetConfig {},
        },
    };
    returns::<_, enums::Config>(&wrapped);
    let bytes = wrapped.to_bytes();
    assert_eq!(
        &bytes[..4],
        &functions::InvokeWithLayer::<functions::help::GetConfig>::CONSTRUCTOR_ID.to_le_bytes()
    );
    let back = functions::InvokeWithLayer::<functions::InitConnection<functions::help::GetConfig>>::from_bytes(&bytes).unwrap();
    assert_eq!(back, wrapped);
}
