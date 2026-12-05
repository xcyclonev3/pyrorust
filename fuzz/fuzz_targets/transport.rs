//! Bytes from the network, in pieces, through every transport's decoder:
//! packets or errors, never a panic or a packet larger than the limit.

#![no_main]

use libfuzzer_sys::fuzz_target;
use pyrorust_mtproto::transport::{TransportKind, MAX_PACKET_SIZE};

const KINDS: [TransportKind; 5] = [
    TransportKind::Abridged,
    TransportKind::Intermediate,
    TransportKind::Full,
    TransportKind::ObfuscatedAbridged,
    TransportKind::ObfuscatedIntermediate,
];

fuzz_target!(|data: &[u8]| {
    let Some((&first, rest)) = data.split_first() else {
        return;
    };
    let kind = KINDS[usize::from(first) % KINDS.len()];
    // The size of each read, from the second byte.
    let step = usize::from(first / 5).max(1);
    let mut codec = kind.codec_with_nonce(Some([7u8; 64])).expect("codec");
    let mut buf = Vec::new();
    for chunk in rest.chunks(step) {
        buf.extend_from_slice(chunk);
        loop {
            match codec.decoder.decode(&mut buf) {
                Ok(Some(packet)) => assert!(packet.len() <= MAX_PACKET_SIZE),
                Ok(None) => break,
                Err(_) => return,
            }
        }
    }
    // What one side frames, the other side reads back whole.
    if rest.len().is_multiple_of(4) && !rest.is_empty() && first % 5 < 3 {
        let mut server = kind.codec_with_nonce(None).expect("codec");
        let mut client = kind.codec_with_nonce(None).expect("codec");
        let mut wire = Vec::new();
        server.encoder.encode(rest, &mut wire).expect("encode");
        let packet = client.decoder.decode(&mut wire).expect("decode");
        assert_eq!(packet.as_deref(), Some(rest));
        assert!(wire.is_empty());
    }
});
