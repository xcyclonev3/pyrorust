//! File transfers against the fake server: port of pyrofork
//! tests/test_transfers.py (media sessions, the pipelined download matching
//! the part by part one, uploads in parallel).

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use md5::{Digest, Md5};
use pyrorust::file_id::{FileId, FileLocation, FileType, MAJOR, MINOR};
use pyrorust::methods::files::{
    DOWNLOAD_CHUNK as CHUNK, DOWNLOAD_PARTS_IN_FLIGHT, UPLOAD_PART as PART, UPLOAD_PARTS_IN_FLIGHT,
};
use pyrorust::types::{Document, DocumentInfo, Message};
use pyrorust::{Client, ClientConfig, ClientError, DownloadOptions, UploadSource};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, types, Deserializable, Identifiable, Serializable};

use common::{config, me, responder, session_file, test_rsa_key, WorkDir, BOT_ID};

/// The files, failures and delays the fake server serves.
#[derive(Default)]
struct Store {
    files: HashMap<i64, Vec<u8>>,
    failures: HashMap<(i64, i64), (i32, &'static str)>,
    delays: HashMap<i64, Duration>,
    upload_delay: Option<Duration>,
    parts: HashMap<i32, (u32, Vec<u8>)>,
    exports: usize,
    slow_starts: bool,
    imports_fail: bool,
}

type Shared = Arc<Mutex<Store>>;

fn serve(store: Shared, starts: Arc<AtomicUsize>) -> pyrorust_session::testing::Responder {
    responder(move |r: &ReceivedRequest| {
        let mut s = store.lock().unwrap();
        match r.constructor_id() {
            0xda9b0d0d if s.slow_starts => {
                // Sessions take 10 s to start.
                starts.fetch_add(1, Ordering::SeqCst);
                Some(vec![Reply::After(
                    Duration::from_secs(10),
                    Box::new(Reply::Result(vec![])),
                )])
            }
            functions::upload::GetFile::CONSTRUCTOR_ID => {
                let q = functions::upload::GetFile::from_bytes(&r.body).unwrap();
                let enums::InputFileLocation::InputDocumentFileLocation(l) = &q.location else {
                    panic!("{:?}", q.location)
                };
                if let Some(&(code, message)) = s.failures.get(&(l.id, q.offset)) {
                    return Some(vec![Reply::Error(code, message.into())]);
                }
                let data = &s.files[&l.id];
                let start = (q.offset as usize).min(data.len());
                let end = (start + q.limit as usize).min(data.len());
                let file: enums::upload::File = types::upload::File {
                    r#type: enums::storage::FileType::FilePartial,
                    mtime: 0,
                    bytes: data[start..end].to_vec(),
                }
                .into();
                let reply = Reply::Result(file.to_bytes());
                Some(vec![match s.delays.get(&q.offset) {
                    Some(d) => Reply::After(*d, Box::new(reply)),
                    None => Reply::After(Duration::from_millis(2), Box::new(reply)),
                }])
            }
            functions::upload::SaveFilePart::CONSTRUCTOR_ID => {
                let q = functions::upload::SaveFilePart::from_bytes(&r.body).unwrap();
                s.parts.insert(q.file_part, (r.constructor_id(), q.bytes));
                let reply = Reply::Result(true.to_bytes());
                Some(vec![match s.upload_delay {
                    Some(d) => Reply::After(d, Box::new(reply)),
                    None => reply,
                }])
            }
            functions::upload::SaveBigFilePart::CONSTRUCTOR_ID => {
                let q = functions::upload::SaveBigFilePart::from_bytes(&r.body).unwrap();
                s.parts.insert(q.file_part, (r.constructor_id(), q.bytes));
                let reply = Reply::Result(true.to_bytes());
                Some(vec![match s.upload_delay {
                    Some(d) => Reply::After(d, Box::new(reply)),
                    None => reply,
                }])
            }
            functions::auth::ExportAuthorization::CONSTRUCTOR_ID => {
                s.exports += 1;
                let e: enums::auth::ExportedAuthorization = types::auth::ExportedAuthorization {
                    id: 1,
                    bytes: b"x".to_vec(),
                }
                .into();
                Some(vec![Reply::Result(e.to_bytes())])
            }
            functions::auth::ImportAuthorization::CONSTRUCTOR_ID if s.imports_fail => {
                Some(vec![Reply::Error(400, "AUTH_BYTES_INVALID".into())])
            }
            functions::auth::ImportAuthorization::CONSTRUCTOR_ID => {
                let a: enums::auth::Authorization = types::auth::Authorization {
                    setup_password_required: false,
                    otherwise_relogin_days: None,
                    tmp_sessions: None,
                    future_auth_token: None,
                    user: me(),
                }
                .into();
                Some(vec![Reply::Result(a.to_bytes())])
            }
            _ => None,
        }
    })
}

async fn client(store: &Shared) -> (Client, FakeServer, WorkDir) {
    client_with(store, 1).await
}

async fn client_with(store: &Shared, transmissions: usize) -> (Client, FakeServer, WorkDir) {
    let (rsa, d) = test_rsa_key();
    let server = FakeServer::start_with_key_exchange(
        TransportKind::Abridged,
        serve(store.clone(), Arc::new(AtomicUsize::new(0))),
        rsa.clone(),
        d,
    )
    .await
    .unwrap();
    let dir = WorkDir::new("transfers");
    session_file(&dir, Some(BOT_ID));
    let client = Client::new(ClientConfig {
        server_keys: vec![rsa],
        max_concurrent_transmissions: transmissions,
        ..config(&server, &dir)
    });
    client.start().await.unwrap();
    (client, server, dir)
}

fn document(media_id: i64, dc_id: i32) -> FileId {
    FileId {
        major: MAJOR,
        minor: MINOR,
        file_type: FileType::Document,
        dc_id,
        file_reference: b"r".to_vec(),
        location: FileLocation::Document {
            media_id,
            access_hash: 1,
        },
    }
}

fn data(size: usize) -> Vec<u8> {
    (0..size).map(|i| (i * 7 % 251) as u8).collect()
}

async fn download(
    client: &Client,
    file: &FileId,
    options: DownloadOptions,
) -> Result<Vec<Vec<u8>>, (Vec<Vec<u8>>, ClientError)> {
    let mut d = client
        .get_file(file, options)
        .await
        .map_err(|e| (vec![], e))?;
    let mut chunks = Vec::new();
    loop {
        match d.next_chunk().await {
            Ok(Some(c)) => chunks.push(c),
            Ok(None) => return Ok(chunks),
            Err(e) => return Err((chunks, e)),
        }
    }
}

/// The offsets of the upload.getFile requests for one file.
fn get_file_offsets(server: &FakeServer, file: i64) -> Vec<i64> {
    server
        .requests()
        .iter()
        .filter(|r| r.constructor_id() == functions::upload::GetFile::CONSTRUCTOR_ID)
        .map(|r| functions::upload::GetFile::from_bytes(&r.body).unwrap())
        .filter(|q| {
            matches!(&q.location, enums::InputFileLocation::InputDocumentFileLocation(l) if l.id == file)
        })
        .map(|q| q.offset)
        .collect()
}

/// test_downloads_reuse_the_media_session: one session (and on another DC one
/// auth key and one export) for every download.
#[tokio::test]
async fn downloads_reuse_the_media_session() {
    for (dc, keys) in [(2, 0), (4, 1)] {
        let store = Shared::default();
        store.lock().unwrap().files.insert(1, data(300_000));
        let (client, server, _dir) = client(&store).await;
        let connections = server.connections();
        for _ in 0..3 {
            let got = download(
                &client,
                &document(1, dc),
                DownloadOptions {
                    file_size: 300_000,
                    ..Default::default()
                },
            )
            .await
            .unwrap();
            assert_eq!(got.concat(), data(300_000));
        }
        // One media session (and, on another DC, the key exchange's connection).
        assert_eq!(
            server.connections(),
            connections + 1 + keys,
            "one media session"
        );
        assert_eq!(server.key_exchanges(), keys);
        assert_eq!(store.lock().unwrap().exports, keys);
        client.stop().await;
    }
}

/// pyrofork test_feature_wallet `test_sessions_on_other_data_centers`: a
/// session whose authorization can't be imported (three tries) is stopped
/// and not kept, so the next transfer starts another.
#[tokio::test]
async fn a_session_that_cant_be_authorized_is_not_kept() {
    let store = Shared::default();
    store.lock().unwrap().files.insert(1, data(1000));
    store.lock().unwrap().imports_fail = true;
    let (client, server, _dir) = client(&store).await;
    let options = || DownloadOptions {
        file_size: 1000,
        ..Default::default()
    };
    let (_, error) = download(&client, &document(1, 5), options())
        .await
        .unwrap_err();
    assert!(
        format!("{error:?}").contains("AUTH_BYTES_INVALID"),
        "{error:?}"
    );
    assert_eq!(store.lock().unwrap().exports, 3);
    store.lock().unwrap().imports_fail = false;
    let got = download(&client, &document(1, 5), options()).await.unwrap();
    assert_eq!(got.concat(), data(1000));
    assert_eq!(store.lock().unwrap().exports, 4);
    assert_eq!(server.key_exchanges(), 2);
    client.stop().await;
}

#[tokio::test]
async fn uploads_reuse_the_media_session() {
    let store = Shared::default();
    let (client, server, _dir) = client(&store).await;
    let connections = server.connections();
    for _ in 0..3 {
        let file = client
            .save_file(
                UploadSource::Bytes {
                    data: data(300_000),
                    name: "a.bin".into(),
                },
                None,
            )
            .await
            .unwrap();
        assert!(matches!(file, enums::InputFile::InputFile(_)));
    }
    assert_eq!(server.connections(), connections + 1);
    client.stop().await;
}

/// test_transfer_cancelled_while_its_session_starts: the half-started session
/// is not kept; the next transfer starts a new one.
#[tokio::test]
async fn a_transfer_cancelled_while_its_session_starts() {
    let store = Shared::default();
    store.lock().unwrap().files.insert(1, data(1000));
    let (client, server, _dir) = client(&store).await;
    store.lock().unwrap().slow_starts = true;
    let c = client.clone();
    let task =
        tokio::spawn(
            async move { download(&c, &document(1, 2), DownloadOptions::default()).await },
        );
    tokio::time::sleep(Duration::from_millis(200)).await;
    task.abort();
    let _ = task.await;
    let before = server.connections();
    store.lock().unwrap().slow_starts = false;
    let got = download(&client, &document(1, 2), DownloadOptions::default())
        .await
        .unwrap();
    assert_eq!(got.concat(), data(1000));
    assert_eq!(server.connections(), before + 1, "a new session");
    client.stop().await;
}

/// pyrofork sequential_download: the parts, progress values and requested offsets.
fn sequential(
    data: &[u8],
    file_size: u64,
    limit: u32,
    offset: u32,
) -> (Vec<Vec<u8>>, Vec<u64>, Vec<i64>) {
    let (mut chunks, mut progress, mut requested) = (vec![], vec![], vec![]);
    let total = if limit == 0 {
        u64::from(u32::MAX >> 1)
    } else {
        u64::from(limit)
    };
    let mut offset_bytes = offset as usize * CHUNK;
    let mut current = 0;
    loop {
        requested.push(offset_bytes as i64);
        let chunk =
            data[offset_bytes.min(data.len())..(offset_bytes + CHUNK).min(data.len())].to_vec();
        let short = chunk.len() < CHUNK;
        chunks.push(chunk);
        current += 1;
        offset_bytes += CHUNK;
        progress.push(if file_size != 0 {
            (offset_bytes as u64).min(file_size)
        } else {
            offset_bytes as u64
        });
        if short || current >= total {
            return (chunks, progress, requested);
        }
    }
}

/// test_download_matches_the_part_by_part_download.
#[tokio::test]
async fn the_download_matches_the_part_by_part_download() {
    let full = data(7 * CHUNK + 123);
    let store = Shared::default();
    let (client, server, _dir) = client(&store).await;
    let mut file_id = 100;
    for size in [
        1000,
        CHUNK - 1,
        CHUNK,
        CHUNK + 1,
        3 * CHUNK,
        5 * CHUNK + 123,
        7 * CHUNK,
    ] {
        for hint in ["exact", "unknown", "smaller", "bigger"] {
            for (limit, offset) in [(0, 0), (1, 0), (3, 0), (0, 2), (2, 1)] {
                let file_size = match hint {
                    "exact" => size,
                    "unknown" => 0,
                    "smaller" => (size / 3).max(1),
                    _ => size + 3 * CHUNK,
                } as u64;
                file_id += 1;
                store
                    .lock()
                    .unwrap()
                    .files
                    .insert(file_id, full[..size].to_vec());
                let (chunks, progress, requests) =
                    sequential(&full[..size], file_size, limit, offset);
                let seen = Arc::new(Mutex::new(Vec::new()));
                let log = seen.clone();
                let got = download(
                    &client,
                    &document(file_id, 2),
                    DownloadOptions {
                        file_size,
                        limit,
                        offset,
                        progress: Some(Arc::new(move |done, total| {
                            assert_eq!(total, file_size);
                            log.lock().unwrap().push(done);
                            true
                        })),
                    },
                )
                .await
                .unwrap();
                let case = format!("size {size} hint {hint} limit {limit} offset {offset}");
                assert!(got == chunks, "{case}: chunks");
                assert_eq!(*seen.lock().unwrap(), progress, "{case}: progress");
                // Parts requested ahead may still be on their way: wait for them to be counted.
                tokio::time::sleep(Duration::from_millis(20)).await;
                let requested = get_file_offsets(&server, file_id);
                assert_eq!(requested[..requests.len()], requests[..], "{case}: offsets");
                if hint == "exact" {
                    assert_eq!(
                        requested, requests,
                        "{case}: a known size asks for no more parts"
                    );
                } else {
                    assert!(
                        requested.len() <= requests.len() + DOWNLOAD_PARTS_IN_FLIGHT,
                        "{case}"
                    );
                }
            }
        }
    }
    let in_flight = server.max_outstanding_of(functions::upload::GetFile::CONSTRUCTOR_ID);
    assert!(in_flight <= DOWNLOAD_PARTS_IN_FLIGHT, "{in_flight}");
    client.stop().await;
}

/// test_download_hands_out_parts_in_order.
#[tokio::test]
async fn parts_are_handed_out_in_order() {
    let full = data(7 * CHUNK + 123);
    let store = Shared::default();
    {
        let mut s = store.lock().unwrap();
        s.files.insert(1, full.clone());
        s.delays = HashMap::from([
            (CHUNK as i64, Duration::from_millis(150)),
            (2 * CHUNK as i64, Duration::from_millis(90)),
            (3 * CHUNK as i64, Duration::from_millis(30)),
        ]);
    }
    let (client, server, _dir) = client(&store).await;
    let got = download(
        &client,
        &document(1, 2),
        DownloadOptions {
            file_size: full.len() as u64,
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert!(got.concat() == full);
    assert_eq!(
        server.max_outstanding_of(functions::upload::GetFile::CONSTRUCTOR_ID),
        DOWNLOAD_PARTS_IN_FLIGHT
    );
    client.stop().await;
}

/// test_download_error_on_a_part: the parts before are handed out, then the
/// error (pyrofork logs FILE_REFERENCE_EXPIRED and stops quietly).
#[tokio::test]
async fn an_error_on_a_part_ends_the_download() {
    let full = data(7 * CHUNK + 123);
    for (code, message) in [(400, "FILE_REFERENCE_EXPIRED"), (420, "FLOOD_WAIT_60")] {
        let store = Shared::default();
        {
            let mut s = store.lock().unwrap();
            s.files.insert(1, full.clone());
            s.failures.insert((1, 2 * CHUNK as i64), (code, message));
        }
        let (client, _server, _dir) = client(&store).await;
        let (chunks, error) = download(
            &client,
            &document(1, 2),
            DownloadOptions {
                file_size: full.len() as u64,
                ..Default::default()
            },
        )
        .await
        .unwrap_err();
        assert!(chunks == vec![full[..CHUNK].to_vec(), full[CHUNK..2 * CHUNK].to_vec()]);
        assert!(
            error.rpc().is_some_and(|e| e.message == message),
            "{error:?}"
        );
        client.stop().await;
    }
}

/// test_download_stopped_early_cancels_the_parts_requested_ahead /
/// test_download_stop_transmission.
#[tokio::test]
async fn downloads_stop_early() {
    let full = data(7 * CHUNK + 123);
    let store = Shared::default();
    {
        let mut s = store.lock().unwrap();
        s.files.insert(1, full.clone());
        s.delays = (1..8)
            .map(|i| ((i * CHUNK) as i64, Duration::from_secs(10)))
            .collect();
    }
    let (client, _server, _dir) = client(&store).await;
    let mut d = client
        .get_file(
            &document(1, 2),
            DownloadOptions {
                file_size: full.len() as u64,
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert!(d.next_chunk().await.unwrap().unwrap() == full[..CHUNK]);
    drop(d); // the parts requested ahead are cancelled
    store.lock().unwrap().delays.clear();
    let stop = download(
        &client,
        &document(1, 2),
        DownloadOptions {
            file_size: full.len() as u64,
            progress: Some(Arc::new(|done, _| done < 2 * CHUNK as u64)),
            ..Default::default()
        },
    )
    .await
    .unwrap_err();
    assert!(matches!(stop.1, ClientError::TransmissionStopped));
    assert_eq!(stop.0.len(), 2);
    client.stop().await;
}

/// test_upload_sends_parts_at_the_same_time.
#[tokio::test]
async fn uploads_send_parts_at_the_same_time() {
    for (size, big) in [
        (1000, false),
        (3 * PART + 7, false),
        (6 * PART, false),
        (21 * PART + 1, true),
    ] {
        let content = data(size);
        let store = Shared::default();
        store.lock().unwrap().upload_delay = Some(Duration::from_millis(10));
        let (client, server, _dir) = client(&store).await;
        let progress = Arc::new(Mutex::new(Vec::new()));
        let log = progress.clone();
        let uploaded = client
            .save_file(
                UploadSource::Bytes {
                    data: content.clone(),
                    name: "f.bin".into(),
                },
                Some(Arc::new(move |done, total| {
                    log.lock().unwrap().push((done, total));
                    true
                })),
            )
            .await
            .unwrap();
        let parts = size.div_ceil(PART);
        {
            let s = store.lock().unwrap();
            let mut numbers: Vec<i32> = s.parts.keys().copied().collect();
            numbers.sort_unstable();
            assert_eq!(numbers, (0..parts as i32).collect::<Vec<_>>());
            let joined: Vec<u8> = (0..parts as i32)
                .flat_map(|i| s.parts[&i].1.clone())
                .collect();
            assert!(joined == content);
            let request = if big {
                functions::upload::SaveBigFilePart::CONSTRUCTOR_ID
            } else {
                functions::upload::SaveFilePart::CONSTRUCTOR_ID
            };
            assert!(s.parts.values().all(|(id, _)| *id == request));
            // Only the upload requests: start-up requests can share a read
            // with each other on some systems (seen on macOS CI).
            assert_eq!(
                server.max_outstanding_of(request),
                parts.min(UPLOAD_PARTS_IN_FLIGHT),
                "size {size}"
            );
            // Each part once.
            let sent = server
                .requests()
                .iter()
                .filter(|r| r.constructor_id() == request)
                .count();
            assert_eq!(sent, parts, "size {size}");
            match uploaded {
                enums::InputFile::InputFileBig(f) => assert!(big && f.parts == parts as i32),
                enums::InputFile::InputFile(f) => {
                    assert!(!big && f.parts == parts as i32 && f.name == "f.bin");
                    let digest: String = Md5::digest(&content)
                        .iter()
                        .map(|b| format!("{b:02x}"))
                        .collect();
                    assert_eq!(f.md5_checksum, digest);
                }
                other => panic!("{other:?}"),
            }
            let expected: Vec<(u64, u64)> = (0..parts)
                .map(|i| (((i + 1) * PART).min(size) as u64, size as u64))
                .collect();
            assert_eq!(*progress.lock().unwrap(), expected);
        }
        client.stop().await;
    }
}

#[tokio::test]
async fn uploads_read_files_from_disk() {
    let store = Shared::default();
    let (client, _server, dir) = client(&store).await;
    let path = dir.0.join("upload.bin");
    std::fs::write(&path, data(PART + 5)).unwrap();
    let uploaded = client
        .save_file(UploadSource::Path(path), None)
        .await
        .unwrap();
    assert!(
        matches!(uploaded, enums::InputFile::InputFile(f) if f.parts == 2 && f.name == "upload.bin")
    );
    assert!(
        client
            .save_file(
                UploadSource::Bytes {
                    data: vec![],
                    name: "e".into()
                },
                None
            )
            .await
            .is_err(),
        "empty files"
    );
    client.stop().await;
}

// ---- download_media: port of tests/test_download_failures.py (main data center;
// CDN downloads are not ported yet)

fn files_in(dir: &std::path::Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[tokio::test]
async fn download_media_writes_the_file() {
    let full = data(7 * CHUNK + 123);
    let store = Shared::default();
    store.lock().unwrap().files.insert(1, full.clone());
    let (client, _server, dir) = client(&store).await;
    let out = dir.0.join("out");
    let reported = Arc::new(Mutex::new(Vec::new()));
    let log = reported.clone();
    let path = client
        .download_media(
            &document(1, 2).encode(),
            out.join("file.bin"),
            DownloadOptions {
                file_size: full.len() as u64,
                progress: Some(Arc::new(move |done, total| {
                    log.lock().unwrap().push((done, total));
                    true
                })),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(path, out.join("file.bin"));
    assert!(std::fs::read(&path).unwrap() == full);
    assert_eq!(files_in(&out), ["file.bin"]);
    let parts = full.len() / CHUNK + 1;
    let expected: Vec<(u64, u64)> = (0..parts)
        .map(|i| (((i + 1) * CHUNK).min(full.len()) as u64, full.len() as u64))
        .collect();
    assert_eq!(*reported.lock().unwrap(), expected);
    client.stop().await;
}

/// test_download_failing_on_a_part_returns_none / test_download_flood_wait_on_a_part_is_raised /
/// test_stop_transmission_in_the_progress_callback_returns_none: no file is left.
#[tokio::test]
async fn failed_or_stopped_downloads_leave_no_file() {
    let full = data(7 * CHUNK + 123);
    type Failure = Option<(i64, i32, &'static str)>;
    let cases: Vec<(Failure, bool)> = vec![
        (Some((0, 400, "FILE_REFERENCE_EXPIRED")), false),
        (
            Some((2 * CHUNK as i64, 400, "FILE_REFERENCE_EXPIRED")),
            false,
        ),
        (Some((2 * CHUNK as i64, 420, "FLOOD_WAIT_60")), false),
        (None, true),
    ];
    for (failure, stop) in cases {
        let store = Shared::default();
        {
            let mut s = store.lock().unwrap();
            s.files.insert(1, full.clone());
            if let Some((offset, code, message)) = failure {
                s.failures.insert((1, offset), (code, message));
            }
        }
        let (client, _server, dir) = client(&store).await;
        let out = dir.0.join("out");
        let result = client
            .download_media(
                &document(1, 2).encode(),
                out.join("file.bin"),
                DownloadOptions {
                    file_size: full.len() as u64,
                    progress: stop.then(|| -> pyrorust::Progress {
                        Arc::new(|done, _| done < 2 * CHUNK as u64)
                    }),
                    ..Default::default()
                },
            )
            .await;
        match (failure, result) {
            (Some((_, _, message)), Err(e)) => {
                assert!(e.rpc().is_some_and(|r| r.message == message), "{e:?}")
            }
            (None, Err(ClientError::TransmissionStopped)) => {}
            (f, other) => panic!("{f:?}: {other:?}"),
        }
        assert!(files_in(&out).is_empty(), "neither the file nor its .temp");
        client.stop().await;
    }
}

/// pyrofork download_media(message / media / file id, "dir/"): the media's
/// own name, else a generated one; a message without media is an error.
#[tokio::test]
async fn download_media_names_files_as_pyrofork() {
    let full = data(CHUNK + 5);
    let store = Shared::default();
    store.lock().unwrap().files.insert(1, full.clone());
    let (client, server, dir) = client(&store).await;
    let out = dir.0.join("out");
    let document = Document {
        info: DocumentInfo {
            file_id: document(1, 2).encode(),
            file_unique_id: String::new(),
            mime_type: "application/pdf".into(),
            file_size: full.len() as i64,
            date: 1_700_000_123,
            thumbs: vec![],
        },
        file_name: Some("../report.pdf".into()),
    };
    let target = format!("{}/", out.display());
    let path = client
        .download_media(&document, &target, DownloadOptions::default())
        .await
        .unwrap();
    assert_eq!(path, out.join("report.pdf"));
    assert!(std::fs::read(&path).unwrap() == full);
    // The media's size bounds the requests: no part past it.
    let offsets = get_file_offsets(&server, 1);
    assert_eq!(offsets, [0, CHUNK as i64]);

    let message = Message {
        document: Some(Box::new(document.clone())),
        ..Message::default()
    };
    let path = client
        .download_media(&message, out.join("named.bin"), DownloadOptions::default())
        .await
        .unwrap();
    assert_eq!(path, out.join("named.bin"));

    // A bare file id: a generated name with the document's default extension.
    let path = client
        .download_media(&document.info.file_id, &target, DownloadOptions::default())
        .await
        .unwrap();
    let name = path.file_name().unwrap().to_str().unwrap();
    assert!(
        name.starts_with("document_") && name.ends_with(".zip"),
        "{name}"
    );
    assert_eq!(path.parent().unwrap(), out);
    assert_eq!(files_in(&out).len(), 3);

    let error = client
        .download_media(&Message::default(), &target, DownloadOptions::default())
        .await
        .unwrap_err();
    assert!(
        matches!(error, ClientError::InvalidArgument(_)),
        "{error:?}"
    );
    client.stop().await;
}

/// pyrofork stream_media(message / file id, limit, offset): parts from
/// `offset` (negative: from the end of the media, as many as its size has;
/// still negative: `abs`), `limit` of them; a negative offset needs the
/// media's size, a message needs media.
#[tokio::test]
async fn stream_media_reads_parts_as_pyrofork() {
    let full = data(3 * CHUNK + 5);
    let store = Shared::default();
    store.lock().unwrap().files.insert(3, full.clone());
    let (client, server, _dir) = client(&store).await;
    let file_id = document(3, 2).encode();
    let message = Message {
        document: Some(Box::new(Document {
            info: DocumentInfo {
                file_id: file_id.clone(),
                file_unique_id: String::new(),
                mime_type: "application/zip".into(),
                file_size: full.len() as i64,
                date: 1_700_000_123,
                thumbs: vec![],
            },
            file_name: None,
        })),
        ..Message::default()
    };
    let chunk = |i: usize| full[i * CHUNK..((i + 1) * CHUNK).min(full.len())].to_vec();
    let cases: [(u32, i64, &[usize]); 5] = [
        (0, -1, &[3]),
        (2, 1, &[1, 2]),
        (0, -6, &[2, 3]),
        (1, -3, &[1]),
        (0, 0, &[0, 1, 2, 3]),
    ];
    for (limit, offset, parts) in cases {
        let before = get_file_offsets(&server, 3).len();
        let mut stream = client.stream_media(&message, limit, offset).await.unwrap();
        let mut got = Vec::new();
        while let Some(c) = stream.next_chunk().await.unwrap() {
            got.push(c);
        }
        let want: Vec<Vec<u8>> = parts.iter().map(|&i| chunk(i)).collect();
        assert!(got == want, "limit {limit}, offset {offset}");
        let offsets: Vec<i64> = parts.iter().map(|&i| (i * CHUNK) as i64).collect();
        assert_eq!(get_file_offsets(&server, 3)[before..], offsets);
    }

    // A file id: no size, so the parts go on until a short one.
    let before = get_file_offsets(&server, 3).len();
    let mut stream = client.stream_media(file_id.as_str(), 1, 2).await.unwrap();
    assert!(stream.next_chunk().await.unwrap().unwrap() == chunk(2));
    assert!(stream.next_chunk().await.unwrap().is_none());
    assert_eq!(get_file_offsets(&server, 3)[before..], [2 * CHUNK as i64]);

    // pyrofork's ValueErrors.
    for (error, message) in [
        (
            client.stream_media(file_id.as_str(), 0, -1).await,
            "Negative offsets are not supported for file ids, pass a Message object instead",
        ),
        (
            client.stream_media(&Message::default(), 0, 0).await,
            "This message doesn't contain any downloadable media",
        ),
    ] {
        let error = error.unwrap_err();
        assert!(
            matches!(error, ClientError::InvalidArgument(m) if m == message),
            "{error:?}"
        );
    }
    client.stop().await;
}

/// pyrofork's `max_concurrent_transmissions` (1 by default): a download waits for the one before
/// it to end or be dropped; with 2, both run.
#[tokio::test]
async fn downloads_take_turns() {
    let store = Shared::default();
    for id in 1..=3 {
        store.lock().unwrap().files.insert(id, data(1000));
    }
    let (client, _server, _dir) = client(&store).await;
    let files: Vec<FileId> = (0..=3).map(|id| document(id, 2)).collect();
    let start = |id: usize| client.get_file(&files[id], DownloadOptions::default());
    let first = start(1).await.unwrap();
    let waiting = tokio::time::timeout(Duration::from_millis(300), start(2)).await;
    assert!(waiting.is_err(), "the second waits for the first");
    drop(first);
    let mut second = tokio::time::timeout(Duration::from_secs(5), start(2))
        .await
        .expect("the first was dropped")
        .unwrap();
    while second.next_chunk().await.unwrap().is_some() {}
    // Ended, the second gives its turn back while it is still around.
    let third = tokio::time::timeout(Duration::from_secs(5), start(3)).await;
    assert!(third.is_ok(), "the second has ended");
    drop((second, third));
    client.stop().await;

    let (client, _server, _dir) = client_with(&store, 2).await;
    let first = client
        .get_file(&document(1, 2), DownloadOptions::default())
        .await
        .unwrap();
    let second = tokio::time::timeout(
        Duration::from_secs(5),
        client.get_file(&document(2, 2), DownloadOptions::default()),
    )
    .await;
    assert!(second.is_ok(), "two at once");
    drop((first, second));
    client.stop().await;
}

/// The same for uploads: the second starts sending once the first is done.
#[tokio::test]
async fn uploads_take_turns() {
    for (transmissions, at_once) in [(1, 1), (2, 2)] {
        let store = Shared::default();
        store.lock().unwrap().upload_delay = Some(Duration::from_millis(400));
        let (client, server, _dir) = client_with(&store, transmissions).await;
        let upload = |name: &str| {
            client.save_file(
                UploadSource::Bytes {
                    data: data(100),
                    name: name.into(),
                },
                None,
            )
        };
        let parts_sent = || {
            server
                .requests()
                .iter()
                .filter(|r| r.constructor_id() == functions::upload::SaveFilePart::CONSTRUCTOR_ID)
                .count()
        };
        let check = async {
            tokio::time::sleep(Duration::from_millis(200)).await;
            parts_sent()
        };
        let (a, b, sent) = tokio::join!(upload("a"), upload("b"), check);
        a.unwrap();
        b.unwrap();
        assert_eq!(sent, at_once, "{transmissions} at a time");
        assert_eq!(parts_sent(), 2);
        client.stop().await;
    }
}
