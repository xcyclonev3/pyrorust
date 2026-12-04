//! Transport framing against pyrofork's TCP transports (abridged, intermediate,
//! full, obfuscated abridged/intermediate), plus hostile-input checks.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::io::Read;

use pyrorust_mtproto::transport::{TransportError, TransportKind, MAX_PACKET_SIZE};

fn vectors() -> Vec<Vec<String>> {
    let gz = include_bytes!("vectors/pyrofork_transport.txt.gz");
    let mut text = String::new();
    flate2::read::GzDecoder::new(&gz[..])
        .read_to_string(&mut text)
        .unwrap();
    text.lines()
        .map(|l| l.split(' ').map(str::to_string).collect())
        .collect()
}

fn kind(name: &str) -> TransportKind {
    match name {
        "abridged" => TransportKind::Abridged,
        "intermediate" => TransportKind::Intermediate,
        "full" => TransportKind::Full,
        "abridged_o" => TransportKind::ObfuscatedAbridged,
        "intermediate_o" => TransportKind::ObfuscatedIntermediate,
        other => panic!("{other}"),
    }
}

fn hex(s: &str) -> Vec<u8> {
    if s == "-" {
        vec![]
    } else {
        hex::decode(s).unwrap()
    }
}

#[test]
fn framing_matches_pyrofork_byte_for_byte() {
    let all = vectors();
    let mut checked = 0;
    for name in [
        "abridged",
        "intermediate",
        "full",
        "abridged_o",
        "intermediate_o",
    ] {
        let lines: Vec<&Vec<String>> = all.iter().filter(|l| l[0] == name).collect();
        let nonce = hex(&lines.iter().find(|l| l[1] == "nonce").unwrap()[2]);
        let nonce: Option<[u8; 64]> = (!nonce.is_empty()).then(|| nonce.try_into().unwrap());
        let mut codec = kind(name).codec_with_nonce(nonce).unwrap();
        assert_eq!(
            codec.init,
            hex(&lines.iter().find(|l| l[1] == "init").unwrap()[2]),
            "{name} init"
        );
        for l in lines.iter().filter(|l| l[1] == "send") {
            let mut out = Vec::new();
            codec.encoder.encode(&hex(&l[2]), &mut out).unwrap();
            assert_eq!(out, hex(&l[3]), "{name} send");
            checked += 1;
        }
        for l in lines.iter().filter(|l| l[1] == "recv") {
            let wire = hex(&l[3]);
            // Deliver the bytes one at a time: decoding must wait for whole packets.
            let mut buf = Vec::new();
            let mut got = None;
            for (i, byte) in wire.iter().enumerate() {
                buf.push(*byte);
                if let Some(packet) = codec.decoder.decode(&mut buf).unwrap() {
                    assert_eq!(i, wire.len() - 1, "{name}: packet before its last byte");
                    got = Some(packet);
                }
            }
            assert_eq!(got, Some(hex(&l[2])), "{name} recv");
            assert!(buf.is_empty());
            checked += 1;
        }
    }
    assert_eq!(checked, 5 * 2 * 7);
}

#[test]
fn several_packets_in_one_read_come_out_in_order() {
    for kind in [
        TransportKind::Abridged,
        TransportKind::Intermediate,
        TransportKind::Full,
    ] {
        let mut codec = kind.codec_with_nonce(None).unwrap();
        let mut server = kind.codec_with_nonce(None).unwrap();
        let mut wire = Vec::new();
        for n in [1usize, 127, 3] {
            server
                .encoder
                .encode(&vec![n as u8; n * 4], &mut wire)
                .unwrap();
        }
        let mut got = Vec::new();
        while let Some(p) = codec.decoder.decode(&mut wire).unwrap() {
            got.push(p.len());
        }
        assert_eq!(got, [4, 508, 12], "{kind:?}");
    }
}

#[test]
fn hostile_lengths_are_rejected_before_allocating() {
    let mut intermediate = TransportKind::Intermediate.codec_with_nonce(None).unwrap();
    let mut buf = (-5i32).to_le_bytes().to_vec();
    assert!(matches!(
        intermediate.decoder.decode(&mut buf),
        Err(TransportError::InvalidLength { .. })
    ));

    let mut buf = ((MAX_PACKET_SIZE + 4) as i32).to_le_bytes().to_vec();
    let mut intermediate = TransportKind::Intermediate.codec_with_nonce(None).unwrap();
    assert!(matches!(
        intermediate.decoder.decode(&mut buf),
        Err(TransportError::TooLarge { .. })
    ));

    let mut abridged = TransportKind::Abridged.codec_with_nonce(None).unwrap();
    let mut buf = vec![0x7f, 0xff, 0xff, 0xff];
    assert!(matches!(
        abridged.decoder.decode(&mut buf),
        Err(TransportError::TooLarge { .. })
    ));

    let mut full = TransportKind::Full.codec_with_nonce(None).unwrap();
    let mut buf = 8u32.to_le_bytes().to_vec();
    buf.extend_from_slice(&[0; 8]);
    assert!(matches!(
        full.decoder.decode(&mut buf),
        Err(TransportError::InvalidLength { .. })
    ));
}

#[test]
fn full_transport_rejects_a_bad_checksum() {
    let mut server = TransportKind::Full.codec_with_nonce(None).unwrap();
    let mut wire = Vec::new();
    server.encoder.encode(&[1, 2, 3, 4], &mut wire).unwrap();
    let last = wire.len() - 1;
    wire[last] ^= 1;
    let mut client = TransportKind::Full.codec_with_nonce(None).unwrap();
    assert_eq!(
        client.decoder.decode(&mut wire),
        Err(TransportError::BadChecksum)
    );
}

#[test]
fn payloads_must_be_4_byte_aligned() {
    let mut codec = TransportKind::Abridged.codec_with_nonce(None).unwrap();
    assert_eq!(
        codec.encoder.encode(&[1, 2, 3], &mut Vec::new()),
        Err(TransportError::Unaligned { len: 3 })
    );
}

#[test]
fn random_obfuscation_nonces_avoid_reserved_prefixes() {
    for _ in 0..200 {
        let codec = TransportKind::ObfuscatedIntermediate.codec().unwrap();
        // The header is encrypted from byte 56 on; check the plaintext prefix rules on the nonce.
        let nonce = codec.nonce.unwrap();
        assert_ne!(nonce[0], 0xef);
        let first = u32::from_le_bytes(nonce[..4].try_into().unwrap());
        assert!(![
            0x44414548, 0x54534f50, 0x20544547, 0x4954504f, 0xdddddddd, 0xeeeeeeee, 0x02010316
        ]
        .contains(&first));
        assert_ne!(&nonce[4..8], &[0, 0, 0, 0]);
        assert_eq!(codec.init.len(), 64);
        assert_eq!(&codec.init[..56], &nonce[..56]);
    }
}
