//! Port of pyrofork tests/test_file_id.py: Bot API file ids decode and encode
//! back to the same string.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use pyrorust::file_id::{FileId, FileIdError, FileType, FileUniqueId, FileUniqueType, PhotoSource};

fn check(file_id: &str, expected: FileType) {
    let decoded = FileId::decode(file_id).unwrap_or_else(|e| panic!("{file_id}: {e}"));
    assert_eq!(decoded.file_type, expected, "{file_id}");
    assert_eq!(decoded.encode(), file_id);
}

fn check_unique(file_unique_id: &str, expected: FileUniqueType) {
    let decoded = FileUniqueId::decode(file_unique_id).unwrap();
    assert_eq!(decoded.file_unique_type(), expected, "{file_unique_id}");
    assert_eq!(decoded.encode(), file_unique_id);
}

#[test]
fn audio() {
    check(
        "CQACAgIAAx0CAAGgr9AAAgmQX7b4XPBstC1fFUuJBooHTHFd7HMAAgUAA4GkuUnVOGG5P196yR4E",
        FileType::Audio,
    );
    check_unique("AgADBQADgaS5SQ", FileUniqueType::Document);
    check("AAMCAgADHQIAAaCv0AACCZBftvhc8Gy0LV8VS4kGigdMcV3scwACBQADgaS5SdU4Ybk_X3rJIH3qihAAAwEAB20AA_OeAQABHgQ", FileType::Thumbnail);
    check_unique("AQADIH3qihAAA_OeAQAB", FileUniqueType::Photo);
}

#[test]
fn video() {
    check(
        "BAACAgIAAx0CAAGgr9AAAgmRX7b4Xv9f-4BK5VR_5ppIOF6UIp0AAgYAA4GkuUmhnZz2xC37wR4E",
        FileType::Video,
    );
    check_unique("AgADBgADgaS5SQ", FileUniqueType::Document);
    check("AAMCAgADHQIAAaCv0AACCZFftvhe_1_7gErlVH_mmkg4XpQinQACBgADgaS5SaGdnPbELfvBIH3qihAAAwEAB20AA_WeAQABHgQ", FileType::Thumbnail);
    check_unique("AQADIH3qihAAA_WeAQAB", FileUniqueType::Photo);
}

#[test]
fn document() {
    check(
        "BQACAgIAAx0CAAGgr9AAAgmPX7b4UxbjNoFEO_L0I4s6wrXNJA8AAgQAA4GkuUm9FFvIaOhXWR4E",
        FileType::Document,
    );
    check_unique("AgADBAADgaS5SQ", FileUniqueType::Document);
    check("AAMCAgADHQIAAaCv0AACCY9ftvhTFuM2gUQ78vQjizrCtc0kDwACBAADgaS5Sb0UW8ho6FdZIH3qihAAAwEAB3MAA_GeAQABHgQ", FileType::Thumbnail);
    check_unique("AQADIH3qihAAA_GeAQAB", FileUniqueType::Photo);
}

#[test]
fn animation_voice_video_note() {
    check(
        "CgACAgIAAx0CAAGgr9AAAgmSX7b4Y2g8_QW2XFd49iUmRnHOyG8AAgcAA4GkuUnry9gWDzF_5R4E",
        FileType::Animation,
    );
    check_unique("AgADBwADgaS5SQ", FileUniqueType::Document);
    check(
        "AwACAgIAAx0CAAGgr9AAAgmUX7b4c1KQyHVwzffxC2EnSYWsMAQAAgkAA4GkuUlsZUZ4_I97AR4E",
        FileType::Voice,
    );
    check_unique("AgADCQADgaS5SQ", FileUniqueType::Document);
    check(
        "DQACAgIAAx0CAAGgr9AAAgmVX7b53qrRzCEO13BaLQJaYuFbdlwAAgoAA4GkuUmlqIzDy_PCsx4E",
        FileType::VideoNote,
    );
    check_unique("AgADCgADgaS5SQ", FileUniqueType::Document);
    check("AAMCAgADHQIAAaCv0AACCZVftvneqtHMIQ7XcFotAlpi4Vt2XAACCgADgaS5SaWojMPL88KzIH3qihAAAwEAB20AA_meAQABHgQ", FileType::Thumbnail);
    check_unique("AQADIH3qihAAA_meAQAB", FileUniqueType::Photo);
}

#[test]
fn sticker() {
    check(
        "CAACAgEAAx0CAAGgr9AAAgmWX7b6uFeLlhXEgYrM8pIbGaQKRQ0AAswBAALjeAQAAbeooNv_tb6-HgQ",
        FileType::Sticker,
    );
    check_unique("AgADzAEAAuN4BAAB", FileUniqueType::Document);
    check("AAMCAQADHQIAAaCv0AACCZZftvq4V4uWFcSBiszykhsZpApFDQACzAEAAuN4BAABt6ig2_-1vr5gWNkpAAQBAAdtAAM0BQACHgQ", FileType::Thumbnail);
    check_unique("AQADYFjZKQAENAUAAg", FileUniqueType::Photo);
}

#[test]
fn photo() {
    for (id, unique) in [
        ("AgACAgIAAx0CAAGgr9AAAgmZX7b7IPLRl8NcV3EJkzHwI1gwT-oAAq2nMRuBpLlJPJY-URZfhTkgfeqKEAADAQADAgADbQADAZ8BAAEeBA", "AQADIH3qihAAAwGfAQAB"),
        ("AgACAgIAAx0CAAGgr9AAAgmZX7b7IPLRl8NcV3EJkzHwI1gwT-oAAq2nMRuBpLlJPJY-URZfhTkgfeqKEAADAQADAgADeAADAp8BAAEeBA", "AQADIH3qihAAAwKfAQAB"),
        ("AgACAgIAAx0CAAGgr9AAAgmZX7b7IPLRl8NcV3EJkzHwI1gwT-oAAq2nMRuBpLlJPJY-URZfhTkgfeqKEAADAQADAgADeQAD_54BAAEeBA", "AQADIH3qihAAA_-eAQAB"),
    ] {
        check(id, FileType::Photo);
        check_unique(unique, FileUniqueType::Photo);
    }
}

#[test]
fn chat_photo() {
    for (id, unique) in [
        (
            "AQADAgADrKcxGylBBQAJIH3qihAAAwIAAylBBQAF7bDHYwABnc983KcAAh4E",
            "AQADIH3qihAAA9ynAAI",
        ),
        (
            "AQADAgADrKcxGylBBQAJIH3qihAAAwMAAylBBQAF7bDHYwABnc983qcAAh4E",
            "AQADIH3qihAAA96nAAI",
        ),
        (
            "AQADAgATIH3qihAAAwIAA3t3-P______AAjhngEAAR4E",
            "AQADIH3qihAAA-GeAQAB",
        ),
        (
            "AQADAgATIH3qihAAAwMAA3t3-P______AAjjngEAAR4E",
            "AQADIH3qihAAA-OeAQAB",
        ),
        (
            "AQADAgATIH3qihAAAwIAA-fFwCoX____MvARg8nvpc3RpwACHgQ",
            "AQADIH3qihAAA9GnAAI",
        ),
        (
            "AQADAgATIH3qihAAAwMAA-fFwCoX____MvARg8nvpc3TpwACHgQ",
            "AQADIH3qihAAA9OnAAI",
        ),
    ] {
        check(id, FileType::ChatPhoto);
        check_unique(unique, FileUniqueType::Photo);
    }
}

#[test]
fn old_file_id() {
    check("BQADBAADQNKSZqjl5DcROGn_eu5JtgAEAgAEAg", FileType::Document);
}

#[test]
fn unknown_file_type() {
    let unknown = "RQACAgIAAx0CAAGgr9AAAgmPX7b4UxbjNoFEO_L0I4s6wrXNJA8AAgQAA4GkuUm9FFvIaOhXWR4E";
    assert!(matches!(
        FileId::decode(unknown),
        Err(FileIdError::UnknownFileType(_))
    ));
}

#[test]
fn unknown_thumbnail_source() {
    let unknown = "AAMCAgADHQIAAaCv0AACCY9ftvhTFuM2gUQ78vQjizrCtc0kDwACBAADgaS5Sb0UW8ho6FdZIH3qihAAA6QBAAIeBA";
    assert!(matches!(
        FileId::decode(unknown),
        Err(FileIdError::UnknownThumbnailSource(_))
    ));
}

/// test_stringify_file_id: the fields pyrofork prints.
#[test]
fn decoded_fields() {
    let id = FileId::decode(
        "BQACAgIAAx0CAAGgr9AAAgmPX7b4UxbjNoFEO_L0I4s6wrXNJA8AAgQAA4GkuUm9FFvIaOhXWR4E",
    )
    .unwrap();
    assert_eq!((id.major, id.minor, id.dc_id), (4, 30, 2));
    assert_eq!(id.media_id(), Some(5312458109417947140));
    assert_eq!(id.access_hash(), 6437869729085068477);
    assert_eq!(
        hex::encode(&id.file_reference),
        "0200a0afd00000098f5fb6f85316e33681443bf2f4238b3ac2b5cd240f"
    );
    let unique = FileUniqueId::decode("AgADBAADgaS5SQ").unwrap();
    assert_eq!(
        unique,
        FileUniqueId::Document {
            media_id: 5312458109417947140
        }
    );
}

#[test]
fn chat_photo_ids_say_what_they_encode() {
    let id = FileId::decode("AQADAgATIH3qihAAAwIAA3t3-P______AAjhngEAAR4E").unwrap();
    match id.photo_source() {
        Some(PhotoSource::ChatPhoto { big, chat_id, .. }) => {
            assert!(!big);
            assert!(*chat_id < 0);
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn garbage_is_an_error_not_a_panic() {
    for bad in [
        "",
        "A",
        "AAAA",
        "!!!",
        "BQAC",
        &"A".repeat(300),
        "BQADBAADQNKSZqjl5DcROGn_eu5JtgAEAgAEAg_____",
    ] {
        let _ = FileId::decode(bad);
        let _ = FileUniqueId::decode(bad);
    }
}

/// 120 random ids encoded by pyrofork (documents with/without file references,
/// photos with every thumbnail source) decode and encode back identically.
#[test]
fn random_ids_from_pyrofork_roundtrip() {
    let mut n = 0;
    for line in include_str!("vectors/pyrofork_file_ids.txt")
        .lines()
        .filter(|l| !l.starts_with('#'))
    {
        let (id, unique) = line.split_once(' ').unwrap();
        let decoded = FileId::decode(id).unwrap();
        assert_eq!(decoded.encode(), id);
        let decoded_unique = FileUniqueId::decode(unique).unwrap();
        assert_eq!(decoded_unique.encode(), unique);
        match (&decoded_unique, decoded.photo_source()) {
            (FileUniqueId::Document { media_id }, None) => {
                assert_eq!(Some(*media_id), decoded.media_id())
            }
            (FileUniqueId::Photo { .. }, Some(_)) => {}
            other => panic!("{other:?}"),
        }
        n += 1;
    }
    assert_eq!(n, 120);
}

#[test]
fn zero_runs_longer_than_255_are_encoded_in_pieces() {
    use pyrorust::file_id::{rle_decode, rle_encode};
    for n in [254usize, 255, 256, 510, 511, 1000] {
        let mut data = vec![7u8];
        data.extend(vec![0u8; n]);
        data.push(9);
        let encoded = rle_encode(&data);
        assert!(encoded.len() < 16, "{n}: {encoded:?}");
        assert_eq!(rle_decode(&encoded), data, "{n}");
    }
    // pyrofork's encoding where it has one (runs up to 255).
    assert_eq!(rle_encode(&[1, 0, 0, 0, 2, 0]), [1, 0, 3, 2, 0, 1]);
    // A photo id with a file reference of 300 zeros (pyrofork can't encode
    // it) is read back as written.
    let mut id = FileId::decode(
        "AgACAgIAAx0CAAGgr9AAAgmZX7b7IPLRl8NcV3EJkzHwI1gwT-oAAq2nMRuBpLlJPJY-URZfhTkgfeqKEAADAQADAgADbQADAZ8BAAEeBA",
    )
    .unwrap();
    id.file_reference = vec![0; 300];
    let again = FileId::decode(&id.encode()).unwrap();
    assert_eq!(again, id);
}

/// Base64 reads as pyrofork reads it (`base64.urlsafe_b64decode` with the padding it adds):
/// standard base64 too, other characters skipped, stopping at a group's padding. The results are
/// Python's.
#[test]
fn base64_reads_as_pyrofork() {
    let cases: [(&str, Option<&str>); 14] = [
        ("AAQZ", Some("000419")),
        ("a+b/", Some("6be6ff")),
        ("a-b_", Some("6be6ff")),
        ("YW Jj", Some("616263")),
        ("YWJj\n", Some("616263")),
        ("YQ", Some("61")),
        ("YQ=", Some("61")),
        ("Y", None),
        ("YWJjZA==ZZZZ", Some("61626364")),
        ("Y=Q", None),
        ("****", Some("")),
        ("Y.W.J.j", Some("616263")),
        ("aGk=aGk", Some("6869")),
        ("\u{e9}", None),
    ];
    for (text, want) in cases {
        let got = pyrorust::file_id::b64_decode(text).ok().map(hex::encode);
        assert_eq!(got.as_deref(), want, "{text:?}");
    }
}

/// pyrofork reads a file id written in standard base64 (`+`, `/`) as the url-safe one.
#[test]
fn standard_base64_file_ids_read_as_url_safe_ones() {
    let mut n = 0;
    for line in include_str!("vectors/pyrofork_file_ids.txt")
        .lines()
        .filter(|l| !l.starts_with('#'))
    {
        let (id, unique) = line.split_once(' ').unwrap();
        let standard = |s: &str| s.replace('-', "+").replace('_', "/");
        if standard(id) != id {
            n += 1;
        }
        assert_eq!(FileId::decode(&standard(id)), FileId::decode(id));
        assert_eq!(
            FileUniqueId::decode(&standard(unique)),
            FileUniqueId::decode(unique)
        );
    }
    assert!(n > 50, "{n}");
}

/// A web unique id holds one byte of its URL, as pyrofork writes it; pyrofork reads it back as an
/// empty URL (ids and results from pyrofork).
#[test]
fn web_unique_ids_read_as_pyrofork() {
    let web = FileUniqueId::Web {
        url: "https://example.com/a.jpg".into(),
    };
    assert_eq!(web.encode(), "AAQZ");
    for id in ["AAQZ", "AAU", "AAT-", "AAQ", "AAQA_w"] {
        let read = FileUniqueId::decode(id).unwrap();
        assert_eq!(read, FileUniqueId::Web { url: String::new() }, "{id}");
        assert_eq!(read.encode(), "AAU", "{id}");
    }
    assert!(FileUniqueId::decode("AAAAAA").is_err());
}
