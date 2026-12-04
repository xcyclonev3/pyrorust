//! Port of pyrofork tests/test_errors.py, plus a differential check of every
//! class name against pyrofork's generated `pyrogram.errors` (tests/pyrofork_errors.tsv).

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use pyrorust_errors::{ErrorCategory, RpcError, RpcErrorKind};

#[test]
fn errors_sharing_an_id_keep_their_own_kind() {
    let cases = [
        (
            400,
            "PEER_ID_INVALID",
            RpcErrorKind::PeerIdInvalid,
            ErrorCategory::BadRequest,
        ),
        (
            406,
            "PEER_ID_INVALID",
            RpcErrorKind::PeerIdInvalid406,
            ErrorCategory::NotAcceptable,
        ),
        (
            404,
            "PEER_ID_INVALID",
            RpcErrorKind::PeerIdInvalid404,
            ErrorCategory::NotFound,
        ),
        (
            406,
            "TOPIC_CLOSED",
            RpcErrorKind::TopicClosed406,
            ErrorCategory::NotAcceptable,
        ),
        (
            403,
            "VOICE_MESSAGES_FORBIDDEN",
            RpcErrorKind::VoiceMessagesForbidden403,
            ErrorCategory::Forbidden,
        ),
        (
            500,
            "MSG_WAIT_FAILED",
            RpcErrorKind::MsgWaitFailed500,
            ErrorCategory::InternalServerError,
        ),
        (
            400,
            "JOIN_GUARD_TIMEOUT",
            RpcErrorKind::JoinGuardTimeout,
            ErrorCategory::BadRequest,
        ),
        (
            400,
            "INVITE_REQUEST_DECLINED",
            RpcErrorKind::InviteRequestDeclined,
            ErrorCategory::BadRequest,
        ),
    ];
    for (code, message, kind, category) in cases {
        let error = RpcError::new(code, message);
        assert_eq!(error.kind, Some(kind), "{code} {message}");
        assert_eq!(error.category(), category);
    }
}

#[test]
fn exported_names_follow_the_pypi_import_order() {
    // Ids under two codes keep the plain name for the code pyrofork exports.
    assert_eq!(
        RpcError::new(400, "CHANNEL_PRIVATE").kind,
        Some(RpcErrorKind::ChannelPrivate)
    );
    assert_eq!(
        RpcError::new(406, "CHANNEL_PRIVATE").kind,
        Some(RpcErrorKind::ChannelPrivate406)
    );
    assert_eq!(
        RpcError::new(403, "USER_RESTRICTED").kind,
        Some(RpcErrorKind::UserRestricted)
    );
    assert_eq!(
        RpcError::new(406, "USER_RESTRICTED").kind,
        Some(RpcErrorKind::UserRestricted406)
    );
}

#[test]
fn layer_230_errors_and_values() {
    let cases = [
        (
            "COMMUNITY_REQUEST_CREATED",
            RpcErrorKind::CommunityRequestCreated,
            None,
        ),
        (
            "COMMUNITY_PEERS_TOO_MUCH",
            RpcErrorKind::CommunityPeersTooMuch,
            None,
        ),
        (
            "STARGIFT_CRAFT_TOO_EARLY_3600",
            RpcErrorKind::StargiftCraftTooEarly,
            Some(3600),
        ),
        (
            "STARGIFT_CRAFT_UNAVAILABLE",
            RpcErrorKind::StargiftCraftUnavailable,
            None,
        ),
        (
            "STARGIFT_ALREADY_CRAFTED",
            RpcErrorKind::StargiftAlreadyCrafted,
            None,
        ),
        (
            "TONES_SAVED_TOO_MANY",
            RpcErrorKind::TonesSavedTooMany,
            None,
        ),
        (
            "AICOMPOSE_TONE_SLUG_INVALID",
            RpcErrorKind::AicomposeToneSlugInvalid,
            None,
        ),
    ];
    for (message, kind, value) in cases {
        let error = RpcError::new(400, message);
        assert_eq!(error.kind, Some(kind));
        assert_eq!(error.category(), ErrorCategory::BadRequest);
        assert_eq!(error.value, value);
    }
}

#[test]
fn flood_wait_carries_its_value() {
    let error = RpcError::new(420, "FLOOD_WAIT_17");
    assert_eq!(error.id, "FLOOD_WAIT_X");
    assert_eq!(error.kind, Some(RpcErrorKind::FloodWait));
    assert_eq!(error.value, Some(17));
    assert_eq!(error.category(), ErrorCategory::Flood);
    assert_eq!(
        error.description(),
        Some("A wait of 17 seconds is required".to_string())
    );
    let migrate = RpcError::new(303, "PHONE_MIGRATE_4");
    assert_eq!(migrate.kind, Some(RpcErrorKind::PhoneMigrate));
    assert_eq!(migrate.value, Some(4));
    let two_fa = RpcError::new(420, "2FA_CONFIRM_WAIT_60");
    assert_eq!(two_fa.kind, Some(RpcErrorKind::TwoFaConfirmWait));
    assert_eq!(two_fa.value, Some(60));
}

#[test]
fn unknown_errors_keep_the_raw_message() {
    let unknown_id = RpcError::new(400, "SOMETHING_NEW_42");
    assert_eq!(unknown_id.kind, None);
    assert_eq!(unknown_id.category(), ErrorCategory::BadRequest);
    assert_eq!(unknown_id.message, "SOMETHING_NEW_42");
    let unknown_code = RpcError::new(-503, "Timeout");
    assert!(unknown_code.signed);
    assert_eq!(unknown_code.code, 503);
    let weird = RpcError::new(999, "WHATEVER");
    assert_eq!(weird.category(), ErrorCategory::Unknown);
}

#[test]
fn display_names_the_error_and_its_cause() {
    let error = RpcError::new(400, "PEER_ID_INVALID").caused_by("messages.SendMessage");
    let text = error.to_string();
    assert!(text.contains("[400 PEER_ID_INVALID]"), "{text}");
    assert!(text.contains("messages.SendMessage"), "{text}");
    assert!(text.contains("The peer id being used is invalid"), "{text}");
}

#[test]
fn every_kind_matches_pyrofork() {
    let table = include_str!("pyrofork_errors.tsv");
    let mut checked = 0;
    for line in table.lines().filter(|l| !l.starts_with('#')) {
        let f: Vec<&str> = line.split('\t').collect();
        let (code, id, class, exported) = (f[0].parse::<i32>().unwrap(), f[1], f[2], f[3] == "1");
        if id == "_" {
            continue;
        }
        let expected = if exported {
            class.to_string()
        } else {
            format!("{class}{code}")
        };
        let kind = RpcErrorKind::from_code_and_id(code, id)
            .unwrap_or_else(|| panic!("missing {code} {id}"));
        assert_eq!(kind.name(), expected, "{code} {id}");
        assert_eq!(kind.code(), code);
        assert_eq!(kind.id(), id);
        checked += 1;
    }
    assert_eq!(checked, RpcErrorKind::ALL.len());
    assert!(checked > 700, "{checked}");
}
