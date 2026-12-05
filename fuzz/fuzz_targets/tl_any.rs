//! Any TL object of the schema, and the MTProto core objects: refused or
//! read, and what is read is written so that reading it again gives the
//! same bytes.

#![no_main]

use libfuzzer_sys::fuzz_target;
use pyrorust_tl::core::{GzipPacked, MessageContainer, RpcResult};
use pyrorust_tl::{roundtrip_any, Deserializable, Serializable};

fuzz_target!(|data: &[u8]| {
    if let Ok((written, read)) = roundtrip_any(data) {
        assert!(read <= data.len());
        let (again, n) = roundtrip_any(&written).expect("written bytes read again");
        assert_eq!((again.as_slice(), n), (written.as_slice(), written.len()));
    }
    if let Ok(container) = MessageContainer::from_bytes(data) {
        let bytes = container.to_bytes();
        assert_eq!(
            MessageContainer::from_bytes(&bytes)
                .expect("again")
                .to_bytes(),
            bytes
        );
    }
    let _ = RpcResult::from_bytes(data);
    if let Ok(gzip) = GzipPacked::from_bytes(data) {
        let _ = gzip.decompress();
    }
});
