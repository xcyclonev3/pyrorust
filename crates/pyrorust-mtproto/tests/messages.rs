//! msg_id, seq_no and the message factory (pyrogram/session/internals).

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use pyrorust_mtproto::message::{is_content_related, MessageFactory, MsgIdGenerator, SeqNo};
use pyrorust_tl::{functions, types, Serializable};

#[test]
fn msg_ids_follow_pyrofork_within_a_second() {
    let mut ids = MsgIdGenerator::new();
    let now = 1_700_000_000i64;
    assert_eq!(ids.generate_at(now), now << 32);
    assert_eq!(ids.generate_at(now), (now << 32) + 4);
    assert_eq!(ids.generate_at(now), (now << 32) + 8);
    assert_eq!(ids.generate_at(now + 1), (now + 1) << 32);
}

#[test]
fn msg_ids_never_go_back_when_the_clock_does() {
    let mut ids = MsgIdGenerator::new();
    let a = ids.generate_at(1_700_000_010);
    let b = ids.generate_at(1_700_000_000);
    assert!(b > a && b % 4 == 0);
}

#[test]
fn msg_ids_apply_the_server_time_offset() {
    let mut ids = MsgIdGenerator::new();
    ids.set_time_offset(30);
    assert_eq!(ids.generate_at(1_000), 1_030 << 32);
    assert_eq!(ids.time_offset(), 30);
}

#[test]
fn seq_no_counts_content_related_messages() {
    let mut seq = SeqNo::default();
    assert_eq!(seq.next(false), 0);
    assert_eq!(seq.next(true), 1);
    assert_eq!(seq.next(true), 3);
    assert_eq!(seq.next(false), 4);
}

#[test]
fn service_messages_are_not_content_related() {
    assert!(!is_content_related(
        &functions::Ping { ping_id: 1 }.to_bytes()
    ));
    assert!(!is_content_related(
        &types::MsgsAck { msg_ids: vec![1] }.to_bytes()
    ));
    assert!(!is_content_related(
        &types::HttpWait {
            max_delay: 0,
            wait_after: 0,
            max_wait: 0
        }
        .to_bytes()
    ));
    assert!(!is_content_related(
        &pyrorust_tl::core::MessageContainer { messages: vec![] }.to_bytes()
    ));
    assert!(is_content_related(
        &functions::help::GetConfig {}.to_bytes()
    ));
    assert!(is_content_related(&[]), "unknown bodies count as content");
}

/// test_msg_factory_numbers_messages_as_before
#[test]
fn the_factory_numbers_messages_like_pyrofork() {
    let mut factory = MessageFactory::new();
    let bodies = [
        functions::Ping { ping_id: 1 }.to_bytes(),
        functions::help::GetConfig {}.to_bytes(),
        types::MsgsAck { msg_ids: vec![1] }.to_bytes(),
        functions::help::GetConfig {}.to_bytes(),
        functions::help::GetNearestDc {}.to_bytes(),
    ];
    let mut last = 0;
    let mut seqs = Vec::new();
    for body in bodies {
        let m = factory.new_message(body.clone());
        assert!(m.msg_id > last && m.msg_id % 4 == 0);
        assert_eq!(m.body, body);
        last = m.msg_id;
        seqs.push(m.seq_no);
    }
    assert_eq!(seqs, [0, 1, 2, 3, 5]);
}
