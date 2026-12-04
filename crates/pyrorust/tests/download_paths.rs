//! Where download_media writes: pyrofork's paths for 462 combinations of
//! file name argument, file type, media file name and MIME type
//! (tests/vectors/gen_download_paths.py), plus the deviations of D53.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::path::{Component, Path, PathBuf};

use pyrorust::file_id::{FileId, FileType};
use pyrorust::{download_path, MediaFile};

fn normal(path: &Path) -> PathBuf {
    path.components()
        .filter(|c| *c != Component::CurDir)
        .collect()
}

#[test]
fn paths_match_pyrofork() {
    let vectors: serde_json::Value =
        serde_json::from_str(include_str!("vectors/pyrofork_download_paths.json")).unwrap();
    let vectors = vectors.as_array().unwrap();
    assert!(vectors.len() > 400);
    for v in vectors {
        let file_id = v["file_id"].as_str().unwrap();
        let mime = v["mime_type"].as_str().unwrap();
        let media = MediaFile {
            file_id: file_id.into(),
            file_name: v["file_name"].as_str().map(String::from),
            file_size: 10,
            mime_type: (!mime.is_empty()).then(|| mime.to_string()),
            date: Some(v["date"].as_i64().unwrap() as i32),
        };
        let file_type = FileId::decode(file_id).unwrap().file_type;
        assert_eq!(file_type.name(), v["file_type"].as_str().unwrap());
        let target = v["target"].as_str().unwrap();
        let got = download_path(&media, file_type, Path::new(target), 1_234_567_890);
        let want = Path::new(v["path"].as_str().unwrap());
        assert_eq!(normal(&got), normal(want), "{v}");
    }
}

fn document(name: Option<&str>, date: Option<i32>) -> MediaFile {
    MediaFile {
        file_id: String::new(),
        file_name: name.map(String::from),
        file_size: 0,
        mime_type: Some("application/pdf".into()),
        date,
    }
}

#[test]
fn backslashes_stay_in_the_directory() {
    // pyrofork keeps the backslashes of a name, then turns them into slashes:
    // "..\\..\\x" would leave the download directory. Here they separate
    // components before the name is cleaned (D53).
    for (name, want) in [
        ("..\\..\\evil.sh", "dir/evil.sh"),
        ("a\\b.txt", "dir/b.txt"),
        ("c:\\x\\..", "dir/document_2023-11-14_22-15-23_7.pdf"),
        ("..\\", "dir/document_2023-11-14_22-15-23_7.pdf"),
    ] {
        let media = document(Some(name), Some(1_700_000_123));
        let got = download_path(&media, FileType::Document, Path::new("dir/"), 7);
        assert_eq!(got, Path::new(want), "{name:?}");
    }
    // The argument's own name is cleaned the same way.
    let got = download_path(
        &document(None, Some(0)),
        FileType::Document,
        Path::new("dir/..\\up.bin"),
        7,
    );
    assert_eq!(got, Path::new("dir/up.bin"));
}

#[test]
fn generated_names_use_utc_dates() {
    for (time, date) in [
        (0, "1970-01-01_00-00-00"),
        (951_782_400, "2000-02-29_00-00-00"),
        (951_868_799, "2000-02-29_23-59-59"),
        (-1, "1969-12-31_23-59-59"),
        (2_147_483_647, "2038-01-19_03-14-07"),
    ] {
        let got = download_path(
            &document(None, Some(time)),
            FileType::Document,
            Path::new(""),
            1,
        );
        assert_eq!(
            got,
            Path::new(&format!("downloads/document_{date}_1.pdf")),
            "{time}"
        );
    }
    // No date: now.
    let got = download_path(&document(None, None), FileType::Photo, Path::new("d/"), 1);
    let name = got.file_name().unwrap().to_str().unwrap();
    assert!(
        name.starts_with("photo_20") && name.ends_with("_1.jpg"),
        "{name}"
    );
}
