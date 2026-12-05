//! file ids and file unique ids: refused, or read and written stably.

#![no_main]

use libfuzzer_sys::fuzz_target;
use pyrorust::file_id::{FileId, FileUniqueId};

fuzz_target!(|text: &str| {
    if let Ok(id) = FileId::decode(text) {
        let again = id.encode();
        assert_eq!(FileId::decode(&again).expect("again").encode(), again);
    }
    // pyrofork writes one byte of a web id's URL: those don't read back.
    if let Ok(id @ (FileUniqueId::Photo { .. } | FileUniqueId::Document { .. })) =
        FileUniqueId::decode(text)
    {
        let again = id.encode();
        assert_eq!(FileUniqueId::decode(&again).expect("again").encode(), again);
    }
});
