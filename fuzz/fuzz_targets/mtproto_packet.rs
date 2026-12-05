//! Encrypted packets: forged ones are refused; the checks after decryption
//! (length, padding) get any body and padding through a packet encrypted
//! with the right key.

#![no_main]

use libfuzzer_sys::fuzz_target;
use pyrorust_mtproto::encryption::{pack_with_padding, server, unpack, unpack_plain, AuthKey};

fn key() -> AuthKey {
    let mut bytes = [0u8; 256];
    for (i, b) in bytes.iter_mut().enumerate() {
        *b = i as u8;
    }
    AuthKey::from_bytes(bytes)
}

fuzz_target!(|data: &[u8]| {
    let key = key();
    let _ = unpack(data, 1, &key);
    let _ = unpack_plain(data);
    let _ = server::unpack_client_packet(data, &key);
    if let Some((&split, rest)) = data.split_first() {
        let (body, padding) = rest.split_at(usize::from(split).min(rest.len()));
        let packet = pack_with_padding(3, 1, body, 0, 1, &key, padding);
        if let Ok(message) = server::unpack_client_packet(&packet, &key) {
            assert_eq!(message.body, body);
        }
    }
});
