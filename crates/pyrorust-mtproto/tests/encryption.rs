//! MTProto 2.0 encryption (port of pyrofork tests/test_mtproto.py) against
//! vectors recorded from pyrofork's crypto/mtproto.py.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::io::Read;

use pyrorust_mtproto::encryption::{self, AuthKey, SecurityError};
use pyrorust_tl::Deserializable;

fn lines() -> Vec<Vec<String>> {
    let gz = include_bytes!("vectors/pyrofork_mtproto.txt.gz");
    let mut text = String::new();
    flate2::read::GzDecoder::new(&gz[..])
        .read_to_string(&mut text)
        .unwrap();
    text.lines()
        .filter(|l| !l.starts_with('#'))
        .map(|l| l.split(' ').map(str::to_string).collect())
        .collect()
}

fn key(hex: &str) -> AuthKey {
    AuthKey::from_bytes(hex::decode(hex).unwrap().try_into().unwrap())
}

fn session(hex: &str) -> i64 {
    i64::from_le_bytes(hex::decode(hex).unwrap().try_into().unwrap())
}

#[test]
fn auth_key_id_is_the_low_64_bits_of_its_sha1() {
    let key = AuthKey::from_bytes([7u8; 256]);
    let sha = pyrorust_crypto::sha1(&[&[7u8; 256]]);
    assert_eq!(key.id(), <[u8; 8]>::try_from(&sha[12..]).unwrap());
    assert!(
        !format!("{key:?}").contains("0707"),
        "Debug must not print the key"
    );
}

#[test]
fn pack_matches_pyrofork() {
    let mut cases = 0;
    for f in lines().iter().filter(|f| f[0] == "pack") {
        let auth_key = key(&f[1]);
        let salt: i64 = f[2].parse().unwrap();
        let session_id = session(&f[3]);
        let msg_id: i64 = f[4].parse().unwrap();
        let seq_no: i32 = f[5].parse().unwrap();
        let body = if f[6] == "-" {
            vec![]
        } else {
            hex::decode(&f[6]).unwrap()
        };
        let padding = hex::decode(&f[7]).unwrap();
        let packet = encryption::pack_with_padding(
            msg_id, seq_no, &body, salt, session_id, &auth_key, &padding,
        );
        assert_eq!(hex::encode(packet), f[8], "case {cases}");
        cases += 1;
    }
    assert_eq!(cases, 54);
}

#[test]
fn pack_with_random_padding_is_read_back_by_the_server_side() {
    let auth_key = AuthKey::from_bytes([3u8; 256]);
    for len in [0usize, 4, 100, 4096, 70000] {
        let body: Vec<u8> = (0..len).map(|i| i as u8).collect();
        let packet = encryption::pack(5, 1, &body, 42, 99, &auth_key).unwrap();
        let m = encryption::server::unpack_client_packet(&packet, &auth_key).unwrap();
        assert_eq!(
            (m.salt, m.session_id, m.msg_id, m.seq_no, m.body),
            (42, 99, 5, 1, body)
        );
    }
}

#[test]
fn unpack_accepts_and_rejects_like_pyrofork() {
    let mut cases = 0;
    for f in lines().iter().filter(|f| f[0] == "unpack") {
        let name = f[1].as_str();
        let auth_key = key(&f[2]);
        let session_id = session(&f[3]);
        let packet = hex::decode(&f[4]).unwrap();
        let result = encryption::unpack(&packet, session_id, &auth_key);
        match (name, f[5].as_str()) {
            // pyrofork accepts a negative length (its padding check sees -length bytes); pyrorust does not.
            ("negative_length", _) => {
                assert_eq!(result, Err(SecurityError::InvalidLength { length: -20 }))
            }
            (_, "ok") => {
                let m = result.unwrap_or_else(|e| panic!("{name}: {e}"));
                assert_eq!(m.msg_id.to_string(), f[6], "{name}");
                assert_eq!(m.seq_no.to_string(), f[7], "{name}");
                assert_eq!(m.body.len().to_string(), f[8], "{name}");
            }
            (_, "security") => assert!(result.is_err(), "{name} must be rejected"),
            // The body is parsed later by the session: here it must fail as TL.
            ("unknown_constructor", _) => {
                let m = result.unwrap();
                assert!(pyrorust_tl::enums::Pong::from_bytes(&m.body).is_err());
            }
            (_, other) => panic!("{name}: unexpected outcome {other}"),
        }
        cases += 1;
    }
    assert_eq!(cases, 5 * 22);
}

#[test]
fn unpack_rejects_short_and_misaligned_packets() {
    let auth_key = AuthKey::from_bytes([1u8; 256]);
    let mut packet = auth_key.id().to_vec();
    packet.extend_from_slice(&[0u8; 16 + 32]);
    assert!(matches!(
        encryption::unpack(&packet, 0, &auth_key),
        Err(SecurityError::TooShort { .. })
    ));
    for len in [0, 7, 8, 23, 24 + 47, 24 + 50] {
        let mut p = auth_key.id().to_vec();
        p.resize(len.max(8), 0);
        assert!(encryption::unpack(&p, 0, &auth_key).is_err(), "len {len}");
    }
}

#[test]
fn plain_messages_for_the_key_exchange() {
    let packet = encryption::pack_plain(0x1234_5678_0000_0004, b"abcd");
    assert_eq!(&packet[..8], &[0u8; 8]);
    assert_eq!(&packet[8..16], &0x1234_5678_0000_0004i64.to_le_bytes());
    assert_eq!(&packet[16..20], &4i32.to_le_bytes());
    assert_eq!(encryption::unpack_plain(&packet).unwrap(), b"abcd");
    assert!(
        encryption::unpack_plain(&packet[..22]).is_err(),
        "length beyond the packet"
    );
    let mut keyed = packet.clone();
    keyed[0] = 1;
    assert_eq!(
        encryption::unpack_plain(&keyed),
        Err(SecurityError::AuthKeyIdMismatch)
    );
}
