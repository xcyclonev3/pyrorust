//! File transfers.
//!
//! Transfers go through media sessions, one per data center, kept for the next transfers: on the
//! account's data center with its auth key, on another one with a new auth key and the
//! authorization exported to it. Downloads request up to [`DOWNLOAD_PARTS_IN_FLIGHT`] parts ahead
//! and hand them out in order; uploads send up to [`UPLOAD_PARTS_IN_FLIGHT`] parts at a time.
//! A part that fails ends the transfer with its error.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use md5::{Digest, Md5};
use pyrorust_errors::RpcErrorKind;
use pyrorust_mtproto::encryption::AuthKey;
use pyrorust_session::{internal, Internal, InvocationError, RetryPolicy, Session};
use pyrorust_tl::{enums, functions, types, RemoteCall};
use tokio::io::{AsyncReadExt, AsyncSeekExt};
use tokio::task::JoinHandle;

use crate::file_id::{FileId, FileLocation, FileType, PhotoSource};
use crate::types::{Downloadable, MediaFile};
use crate::utils::get_channel_id;
use crate::{Client, ClientError};

/// Parts a download requests ahead.
pub const DOWNLOAD_PARTS_IN_FLIGHT: usize = 4;
/// Parts an upload sends at the same time.
pub const UPLOAD_PARTS_IN_FLIGHT: usize = 4;
/// Size of a downloaded part.
pub const DOWNLOAD_CHUNK: usize = 1024 * 1024;
/// Size of an uploaded part.
pub const UPLOAD_PART: usize = 512 * 1024;
/// Files above this size are uploaded as big files.
const BIG_FILE: u64 = 10 * 1024 * 1024;
/// Flood waits a transfer part waits out (30 s).
const TRANSFER_SLEEP_THRESHOLD: i64 = 30;

/// A transfer progress callback: `(done, total)` in bytes; returning `false` stops the transfer
/// with [`ClientError::TransmissionStopped`]. `total` is 0 when unknown.
pub type Progress = Arc<dyn Fn(u64, u64) -> bool + Send + Sync>;

/// What to upload.
#[derive(Debug, Clone)]
pub enum UploadSource {
    /// Bytes in memory, with the file name to give.
    Bytes {
        /// The content.
        data: Vec<u8>,
        /// File name.
        name: String,
    },
    /// A file on disk (read part by part).
    Path(PathBuf),
}

/// Options of [`Client::get_file`].
#[derive(Clone, Default)]
pub struct DownloadOptions {
    /// The file size, when known: no part past it is requested, and progress reports it as the
    /// total.
    pub file_size: u64,
    /// Stop after this many parts of 1 MiB (0: the whole file).
    pub limit: u32,
    /// Start at this part (of 1 MiB).
    pub offset: u32,
    /// Progress callback.
    pub progress: Option<Progress>,
}

impl std::fmt::Debug for DownloadOptions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DownloadOptions")
            .field("file_size", &self.file_size)
            .field("limit", &self.limit)
            .field("offset", &self.offset)
            .finish_non_exhaustive()
    }
}

/// The directory files are downloaded to when the file name has none.
pub const DEFAULT_DOWNLOAD_DIR: &str = "downloads";

/// Where [`Client::download_media`] writes `media` for the `file_name` argument (`rnd` is the
/// number of generated names):
/// - `file_name` is split into a directory and a name, as `os.path.split`;
///   a missing directory is [`DEFAULT_DOWNLOAD_DIR`]; relative directories
///   are relative to the current directory.
/// - A missing name is the media's file name. Names lose their directories
///   (`/` and `\\`) and NUL characters; `.` and `..` are no name.
/// - Without a name: `<file type>_<UTC date>_<rnd><extension>`, the
///   extension from the MIME type or the file type.
pub fn download_path(
    media: &MediaFile,
    file_type: FileType,
    file_name: &Path,
    rnd: i64,
) -> PathBuf {
    let (directory, name) = match file_name.to_str() {
        Some(s) => {
            let (head, tail) = split_path(s);
            (PathBuf::from(head), tail.to_string())
        }
        // Not UTF-8: the platform's split (a trailing separator is ignored).
        None => (
            file_name
                .parent()
                .map(Path::to_path_buf)
                .unwrap_or_default(),
            file_name
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
        ),
    };
    let name = if name.is_empty() {
        media.file_name.clone().unwrap_or_default()
    } else {
        name
    };
    let mut name = sanitize_file_name(&name);
    let directory = if directory.as_os_str().is_empty() {
        PathBuf::from(DEFAULT_DOWNLOAD_DIR)
    } else {
        directory
    };
    if name.is_empty() {
        let guessed = media
            .mime_type
            .as_deref()
            .and_then(crate::mime::guess_extension);
        let extension = match file_type {
            t if t.is_photo() => ".jpg",
            FileType::Voice => guessed.unwrap_or(".ogg"),
            FileType::Video | FileType::Animation | FileType::VideoNote => {
                guessed.unwrap_or(".mp4")
            }
            FileType::Document => guessed.unwrap_or(".zip"),
            FileType::Sticker => guessed.unwrap_or(".webp"),
            FileType::Audio => guessed.unwrap_or(".mp3"),
            _ => ".unknown",
        };
        let date = media.date.map_or_else(unix_now, i64::from);
        name = format!("{}_{}_{rnd}{extension}", file_type.name(), format_utc(date));
    }
    directory.join(name)
}

/// `os.path.split` (POSIX): the head loses its trailing slashes unless it
/// is only slashes.
fn split_path(path: &str) -> (&str, &str) {
    let at = path.rfind('/').map_or(0, |i| i + 1);
    let (head, tail) = path.split_at(at);
    let trimmed = head.trim_end_matches('/');
    (if trimmed.is_empty() { head } else { trimmed }, tail)
}

/// File name sanitising (CWE-22): the last component only, no NUL, not `.` or `..`.
/// Backslashes separate components too.
fn sanitize_file_name(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or_default();
    let base: String = base.chars().filter(|c| *c != '\0').collect();
    if base == "." || base == ".." {
        String::new()
    } else {
        base
    }
}

fn unix_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

/// `%Y-%m-%d_%H-%M-%S` of a unix time, in UTC.
fn format_utc(time: i64) -> String {
    let days = time.div_euclid(86_400);
    let secs = time.rem_euclid(86_400);
    // Howard Hinnant's civil_from_days.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}_{:02}-{:02}-{:02}",
        secs / 3600,
        secs % 3600 / 60,
        secs % 60
    )
}

/// The input location of a file id.
pub fn input_location(file_id: &FileId) -> Result<enums::InputFileLocation, ClientError> {
    match &file_id.location {
        FileLocation::Photo {
            media_id,
            access_hash,
            source,
            ..
        } => {
            if file_id.file_type == FileType::ChatPhoto {
                let PhotoSource::ChatPhoto {
                    big,
                    chat_id,
                    chat_access_hash,
                    ..
                } = source
                else {
                    return Err(ClientError::InvalidArgument(
                        "a chat photo id without its chat",
                    ));
                };
                let peer: enums::InputPeer = if *chat_id > 0 {
                    types::InputPeerUser {
                        user_id: *chat_id,
                        access_hash: *chat_access_hash,
                    }
                    .into()
                } else if *chat_access_hash == 0 {
                    types::InputPeerChat { chat_id: -chat_id }.into()
                } else {
                    types::InputPeerChannel {
                        channel_id: get_channel_id(*chat_id),
                        access_hash: *chat_access_hash,
                    }
                    .into()
                };
                return Ok(types::InputPeerPhotoFileLocation {
                    big: *big,
                    peer,
                    photo_id: *media_id,
                }
                .into());
            }
            let thumb_size = match source {
                PhotoSource::Thumbnail { thumbnail_size, .. } => thumbnail_size.to_string(),
                _ => String::new(),
            };
            if file_id.file_type == FileType::Photo {
                Ok(types::InputPhotoFileLocation {
                    id: *media_id,
                    access_hash: *access_hash,
                    file_reference: file_id.file_reference.clone(),
                    thumb_size,
                }
                .into())
            } else {
                Ok(types::InputDocumentFileLocation {
                    id: *media_id,
                    access_hash: *access_hash,
                    file_reference: file_id.file_reference.clone(),
                    thumb_size,
                }
                .into())
            }
        }
        FileLocation::Document {
            media_id,
            access_hash,
        } => Ok(types::InputDocumentFileLocation {
            id: *media_id,
            access_hash: *access_hash,
            file_reference: file_id.file_reference.clone(),
            thumb_size: String::new(),
        }
        .into()),
        FileLocation::Web { .. } => Err(ClientError::InvalidArgument(
            "web files are not downloaded from Telegram",
        )),
    }
}

async fn invoke_part<R: RemoteCall>(
    session: &Session,
    request: &R,
    sleep_threshold: i64,
) -> Result<R::Return, ClientError> {
    let policy = RetryPolicy {
        sleep_threshold,
        ..session.config().retry.clone()
    };
    Ok(session
        .invoke_with(request, &policy, session.config().request_timeout)
        .await?)
}

impl Client {
    /// The session for file transfers on `dc_id`: started once and kept. A half-started session
    /// (e.g. a cancelled transfer) is stopped and not kept.
    pub async fn media_session(&self, dc_id: i32) -> Result<Session, ClientError> {
        let mut sessions = self.inner.media_sessions.lock().await;
        if let Some(session) = sessions.get(&dc_id) {
            return Ok(session.clone());
        }
        let session = self.start_dc_session(dc_id, true).await?;
        sessions.insert(dc_id, session.clone());
        Ok(session)
    }

    /// The session for requests that must run on `dc_id`: `None` on the account's own data center,
    /// where the client's session is used; elsewhere started once (with the exported authorization)
    /// and kept.
    pub(crate) async fn dc_session(&self, dc_id: i32) -> Result<Option<Session>, ClientError> {
        let home = self.with_storage(|s| s.dc_id())??;
        if dc_id == home {
            return Ok(None);
        }
        let mut sessions = self.inner.dc_sessions.lock().await;
        if let Some(session) = sessions.get(&dc_id) {
            return Ok(Some(session.clone()));
        }
        let session = self.start_dc_session(dc_id, false).await?;
        sessions.insert(dc_id, session.clone());
        Ok(Some(session))
    }

    /// Starts a session on `dc_id`: with the account's key at home, with a
    /// new key and the exported authorization elsewhere.
    async fn start_dc_session(&self, dc_id: i32, media: bool) -> Result<Session, ClientError> {
        let (home, test_mode, home_key) = self.with_storage(|s| -> Result<_, ClientError> {
            Ok((s.dc_id()?, s.test_mode()?, s.auth_key()?))
        })??;
        let config = pyrorust_session::SessionConfig {
            media,
            ..self.session_config(dc_id, test_mode)
        };
        if dc_id == home {
            let key = home_key.ok_or(ClientError::NotConnected)?;
            let (session, _updates) = Session::new(config, AuthKey::from_bytes(key));
            return StopOnDrop::new(session).start(|_| async { Ok(()) }).await;
        }
        let generated = self.generate_key(dc_id, test_mode).await?;
        let (session, _updates) = Session::new(config, generated.auth_key);
        session.set_salt(generated.first_salt);
        let client = self.clone();
        StopOnDrop::new(session)
            .start(move |session| async move { client.import_authorization(&session, dc_id).await })
            .await
    }

    /// Exports the authorization to `dc_id` (3 tries on AUTH_BYTES_INVALID).
    async fn import_authorization(&self, session: &Session, dc_id: i32) -> Result<(), ClientError> {
        let mut last = None;
        for _ in 0..3 {
            let transfer = async {
                let enums::auth::ExportedAuthorization::ExportedAuthorization(exported) = self
                    .invoke(&functions::auth::ExportAuthorization { dc_id })
                    .await?;
                let imported = session
                    .invoke(&functions::auth::ImportAuthorization {
                        id: exported.id,
                        bytes: exported.bytes,
                    })
                    .await;
                Ok::<_, ClientError>(imported)
            };
            let imported = internal(Internal::DcAuthorization, transfer).await?;
            match imported {
                Ok(_) => return Ok(()),
                Err(InvocationError::Rpc(e)) if e.is(RpcErrorKind::AuthBytesInvalid) => {
                    last = Some(ClientError::Invocation(InvocationError::Rpc(e)));
                }
                Err(e) => return Err(e.into()),
            }
        }
        Err(last.unwrap_or(ClientError::UnexpectedAnswer("AUTH_BYTES_INVALID")))
    }

    /// Downloads a file part by part: the next parts are requested while the current one is handed
    /// out. The download takes one of the [`ClientConfig::max_concurrent_transmissions`] turns
    /// until it ends or is dropped.
    ///
    /// [`ClientConfig::max_concurrent_transmissions`]: crate::ClientConfig::max_concurrent_transmissions
    pub async fn get_file(
        &self,
        file_id: &FileId,
        options: DownloadOptions,
    ) -> Result<FileDownload, ClientError> {
        let turn = transmission_turn(&self.inner.get_file_turns).await?;
        let location = input_location(file_id)?;
        let session = self.media_session(file_id.dc_id).await?;
        let total = if options.limit == 0 {
            u64::from(u32::MAX >> 1)
        } else {
            u64::from(options.limit)
        };
        let offset_bytes = u64::from(options.offset) * DOWNLOAD_CHUNK as u64;
        Ok(FileDownload {
            session,
            sleep_threshold: self.method_sleep_threshold(TRANSFER_SLEEP_THRESHOLD),
            location,
            file_size: options.file_size,
            total,
            progress: options.progress,
            offset_bytes,
            next_offset: offset_bytes,
            requested: 0,
            current: 0,
            up_to_file_size: options.file_size > 0,
            pending: VecDeque::new(),
            done: false,
            stopped: false,
            turn: Some(turn),
        })
    }

    /// Downloads a whole file into memory.
    pub async fn download_to_memory(
        &self,
        file_id: &FileId,
        options: DownloadOptions,
    ) -> Result<Vec<u8>, ClientError> {
        let mut download = self.get_file(file_id, options).await?;
        let mut out = Vec::new();
        while let Some(chunk) = download.next_chunk().await? {
            out.extend_from_slice(&chunk);
        }
        Ok(out)
    }

    /// Streams a file id, media or message part by part: `limit` parts of 1 MiB (0: all), from part
    /// `offset`. A negative offset counts from the end of the media, which needs its size (a
    /// message or media; a bare file id is `InvalidArgument`); one that stays negative counts from
    /// the start's `abs(offset)`. A message without media is `InvalidArgument`.
    pub async fn stream_media(
        &self,
        media: &(impl Downloadable + ?Sized),
        limit: u32,
        offset: i64,
    ) -> Result<FileDownload, ClientError> {
        let media = media.media_file().ok_or(ClientError::InvalidArgument(
            "This message doesn't contain any downloadable media",
        ))?;
        let file_id = FileId::decode(&media.file_id)
            .map_err(|_| ClientError::InvalidArgument("invalid file id"))?;
        let mut offset = offset;
        if offset < 0 {
            if media.file_size == 0 {
                return Err(ClientError::InvalidArgument(
                    "Negative offsets are not supported for file ids, pass a Message object instead",
                ));
            }
            let chunks = media.file_size.div_ceil(DOWNLOAD_CHUNK as u64);
            offset = offset.saturating_add(i64::try_from(chunks).unwrap_or(i64::MAX));
        }
        self.get_file(
            &file_id,
            DownloadOptions {
                file_size: media.file_size,
                limit,
                offset: u32::try_from(offset.unsigned_abs()).unwrap_or(u32::MAX),
                progress: None,
            },
        )
        .await
    }

    /// Downloads a file id, media or message to the path [`download_path`] gives for `file_name`:
    /// `"downloads/"` (or `""`) puts it in `downloads/` under its own or a generated name, a name
    /// ending in `/` is a directory, a name without a directory goes to `downloads/` too. The file
    /// is written to `<path>.temp` and renamed once complete; a failed or stopped download leaves
    /// neither. Missing directories are created. The media's size is used unless
    /// `options.file_size` is set.
    pub async fn download_media(
        &self,
        media: &(impl Downloadable + ?Sized),
        file_name: impl AsRef<Path>,
        mut options: DownloadOptions,
    ) -> Result<PathBuf, ClientError> {
        use tokio::io::AsyncWriteExt;
        let media = media.media_file().ok_or(ClientError::InvalidArgument(
            "this message doesn't contain any downloadable media",
        ))?;
        let file_id = FileId::decode(&media.file_id)
            .map_err(|_| ClientError::InvalidArgument("invalid file id"))?;
        if options.file_size == 0 {
            options.file_size = media.file_size;
        }
        let rnd = crate::client::random_id() & i64::MAX;
        let path = download_path(&media, file_id.file_type, file_name.as_ref(), rnd);
        if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
            tokio::fs::create_dir_all(dir)
                .await
                .map_err(|e| ClientError::Io(e.to_string()))?;
        }
        let mut temp = path.clone().into_os_string();
        temp.push(".temp");
        let temp = PathBuf::from(temp);
        let written = async {
            let mut download = self.get_file(&file_id, options).await?;
            let mut file = tokio::fs::File::create(&temp)
                .await
                .map_err(|e| ClientError::Io(e.to_string()))?;
            while let Some(chunk) = download.next_chunk().await? {
                file.write_all(&chunk)
                    .await
                    .map_err(|e| ClientError::Io(e.to_string()))?;
            }
            file.flush()
                .await
                .map_err(|e| ClientError::Io(e.to_string()))?;
            Ok::<(), ClientError>(())
        }
        .await;
        match written {
            Ok(()) => {
                tokio::fs::rename(&temp, &path)
                    .await
                    .map_err(|e| ClientError::Io(e.to_string()))?;
                Ok(path)
            }
            Err(e) => {
                let _ = tokio::fs::remove_file(&temp).await;
                Err(e)
            }
        }
    }

    /// Uploads a file: parts of 512 KiB, up to [`UPLOAD_PARTS_IN_FLIGHT`] at a time; files above 10
    /// MiB as big files. The progress is reported as parts are read, in order. The upload waits for
    /// one of the [`ClientConfig::max_concurrent_transmissions`] turns.
    ///
    /// [`ClientConfig::max_concurrent_transmissions`]: crate::ClientConfig::max_concurrent_transmissions
    pub async fn save_file(
        &self,
        source: UploadSource,
        progress: Option<Progress>,
    ) -> Result<enums::InputFile, ClientError> {
        let _turn = transmission_turn(&self.inner.save_file_turns).await?;
        let (mut reader, name, size): (Box<dyn PartReader>, String, u64) = match source {
            UploadSource::Bytes { data, name } => {
                let size = data.len() as u64;
                (Box::new(MemoryReader { data, at: 0 }), name, size)
            }
            UploadSource::Path(path) => {
                let file = tokio::fs::File::open(&path)
                    .await
                    .map_err(|e| ClientError::Io(e.to_string()))?;
                let size = file
                    .metadata()
                    .await
                    .map_err(|e| ClientError::Io(e.to_string()))?
                    .len();
                let name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "file".into());
                (Box::new(FileReader { file }), name, size)
            }
        };
        if size == 0 {
            return Err(ClientError::InvalidArgument("file size equals to 0 B"));
        }
        let premium = self.me().is_some_and(|m| m.is_premium);
        let limit_mib: u64 = if premium { 4000 } else { 2000 };
        if size > limit_mib * 1024 * 1024 {
            return Err(ClientError::InvalidArgument(if premium {
                "can't upload files bigger than 4000 MiB"
            } else {
                "can't upload files bigger than 2000 MiB"
            }));
        }
        let parts = size.div_ceil(UPLOAD_PART as u64);
        let total_parts =
            i32::try_from(parts).map_err(|_| ClientError::InvalidArgument("too many parts"))?;
        let is_big = size > BIG_FILE;
        let file_id = crate::client::random_id();
        let mut md5 = (!is_big).then(Md5::new);
        let home = self.with_storage(|s| s.dc_id())??;
        let session = self.media_session(home).await?;

        let sleep_threshold = self.method_sleep_threshold(TRANSFER_SLEEP_THRESHOLD);
        let mut in_flight: VecDeque<JoinHandle<Result<bool, ClientError>>> = VecDeque::new();
        let result = async {
            for part in 0..total_parts {
                let chunk = reader.read_part(UPLOAD_PART).await?;
                if let Some(md5) = md5.as_mut() {
                    md5.update(&chunk);
                }
                if in_flight.len() >= UPLOAD_PARTS_IN_FLIGHT {
                    if let Some(task) = in_flight.pop_front() {
                        join(task).await?;
                    }
                }
                let session = session.clone();
                in_flight.push_back(tokio::spawn(async move {
                    if is_big {
                        let request = functions::upload::SaveBigFilePart {
                            file_id,
                            file_part: part,
                            file_total_parts: total_parts,
                            bytes: chunk,
                        };
                        invoke_part(&session, &request, sleep_threshold).await
                    } else {
                        let request = functions::upload::SaveFilePart {
                            file_id,
                            file_part: part,
                            bytes: chunk,
                        };
                        invoke_part(&session, &request, sleep_threshold).await
                    }
                }));
                let done = ((u64::try_from(part).unwrap_or(0) + 1) * UPLOAD_PART as u64).min(size);
                if let Some(progress) = &progress {
                    if !progress(done, size) {
                        return Err(ClientError::TransmissionStopped);
                    }
                }
            }
            while let Some(task) = in_flight.pop_front() {
                join(task).await?;
            }
            Ok(())
        }
        .await;
        for task in in_flight.drain(..) {
            task.abort();
        }
        result?;
        Ok(if is_big {
            types::InputFileBig {
                id: file_id,
                parts: total_parts,
                name,
            }
            .into()
        } else {
            let digest = md5.map(|m| m.finalize()).unwrap_or_default();
            let md5_checksum = digest.iter().map(|b| format!("{b:02x}")).collect();
            types::InputFile {
                id: file_id,
                parts: total_parts,
                name,
                md5_checksum,
            }
            .into()
        })
    }
}

async fn join<T>(task: JoinHandle<Result<T, ClientError>>) -> Result<T, ClientError> {
    task.await
        .map_err(|_| ClientError::UnexpectedAnswer("a transfer task failed"))?
}

/// A session being started: stopped if the start fails or is cancelled.
struct StopOnDrop(Option<Session>);

impl StopOnDrop {
    fn new(session: Session) -> Self {
        StopOnDrop(Some(session))
    }

    /// Starts the session, then runs `then` on it; keeps it only if both succeed.
    async fn start<F, Fut>(mut self, then: F) -> Result<Session, ClientError>
    where
        F: FnOnce(Session) -> Fut,
        Fut: std::future::Future<Output = Result<(), ClientError>>,
    {
        let session = self.0.clone().ok_or(ClientError::NotConnected)?;
        let started = async {
            session.start().await?;
            then(session.clone()).await
        }
        .await;
        match started {
            Ok(()) => {
                self.0 = None;
                Ok(session)
            }
            Err(e) => Err(e),
        }
    }
}

impl Drop for StopOnDrop {
    fn drop(&mut self) {
        if let Some(session) = self.0.take() {
            // Dropped half-started (failed or cancelled): close its connection.
            if let Ok(runtime) = tokio::runtime::Handle::try_current() {
                runtime.spawn(async move { session.stop().await });
            }
        }
    }
}

/// Reads an upload part by part.
trait PartReader: Send {
    fn read_part(
        &mut self,
        size: usize,
    ) -> std::pin::Pin<
        Box<dyn std::future::Future<Output = Result<Vec<u8>, ClientError>> + Send + '_>,
    >;
}

struct MemoryReader {
    data: Vec<u8>,
    at: usize,
}

impl PartReader for MemoryReader {
    fn read_part(
        &mut self,
        size: usize,
    ) -> std::pin::Pin<
        Box<dyn std::future::Future<Output = Result<Vec<u8>, ClientError>> + Send + '_>,
    > {
        let end = (self.at + size).min(self.data.len());
        let part = self.data[self.at..end].to_vec();
        self.at = end;
        Box::pin(async move { Ok(part) })
    }
}

struct FileReader {
    file: tokio::fs::File,
}

impl PartReader for FileReader {
    fn read_part(
        &mut self,
        size: usize,
    ) -> std::pin::Pin<
        Box<dyn std::future::Future<Output = Result<Vec<u8>, ClientError>> + Send + '_>,
    > {
        Box::pin(async move {
            let mut part = vec![0u8; size];
            let mut filled = 0;
            while filled < size {
                let n = self
                    .file
                    .read(&mut part[filled..])
                    .await
                    .map_err(|e| ClientError::Io(e.to_string()))?;
                if n == 0 {
                    break;
                }
                filled += n;
            }
            part.truncate(filled);
            let _ = self.file.stream_position().await;
            Ok(part)
        })
    }
}

/// A download in progress ([`Client::get_file`]): call
/// [`FileDownload::next_chunk`] until it returns `None`. Dropping it cancels
/// the parts requested ahead.
pub struct FileDownload {
    session: Session,
    /// The flood wait threshold of each part.
    sleep_threshold: i64,
    location: enums::InputFileLocation,
    file_size: u64,
    total: u64,
    progress: Option<Progress>,
    /// Offset of the next part handed out.
    offset_bytes: u64,
    /// Offset of the next part to request.
    next_offset: u64,
    requested: u64,
    current: u64,
    up_to_file_size: bool,
    pending: VecDeque<JoinHandle<Result<enums::upload::File, ClientError>>>,
    done: bool,
    /// The progress callback asked to stop after the last chunk handed out.
    stopped: bool,
    /// The download's turn, given back when it ends.
    turn: Option<tokio::sync::OwnedSemaphorePermit>,
}

/// One of the client's turns to transmit (pyrofork's `save_file_semaphore` and
/// `get_file_semaphore`).
async fn transmission_turn(
    turns: &std::sync::Arc<tokio::sync::Semaphore>,
) -> Result<tokio::sync::OwnedSemaphorePermit, ClientError> {
    // INFALLIBLE in practice: the client never closes its semaphores.
    turns
        .clone()
        .acquire_owned()
        .await
        .map_err(|_| ClientError::InvalidArgument("the client is gone"))
}

impl std::fmt::Debug for FileDownload {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FileDownload")
            .field("offset_bytes", &self.offset_bytes)
            .field("current", &self.current)
            .finish_non_exhaustive()
    }
}

impl Drop for FileDownload {
    fn drop(&mut self) {
        for task in self.pending.drain(..) {
            task.abort();
        }
    }
}

impl FileDownload {
    fn request(&mut self, offset: u64) {
        let session = self.session.clone();
        let sleep_threshold = self.sleep_threshold;
        let request = functions::upload::GetFile {
            precise: false,
            cdn_supported: false,
            location: self.location.clone(),
            offset: i64::try_from(offset).unwrap_or(i64::MAX),
            limit: DOWNLOAD_CHUNK as i32,
        };
        self.pending.push_back(tokio::spawn(async move {
            invoke_part(&session, &request, sleep_threshold).await
        }));
        self.requested += 1;
    }

    fn request_next_parts(&mut self) {
        while self.pending.len() < DOWNLOAD_PARTS_IN_FLIGHT
            && self.requested < self.total
            && (!self.up_to_file_size || self.next_offset <= self.file_size)
        {
            let offset = self.next_offset;
            self.request(offset);
            self.next_offset += DOWNLOAD_CHUNK as u64;
        }
    }

    /// The next part, or `None` at the end of the file (or of `limit`). When the progress callback
    /// returns `false`, the chunk it was called for is still returned and the next call fails with
    /// [`ClientError::TransmissionStopped`].
    pub async fn next_chunk(&mut self) -> Result<Option<Vec<u8>>, ClientError> {
        if self.stopped {
            self.stopped = false;
            self.done = true;
            return Err(ClientError::TransmissionStopped);
        }
        if self.done {
            return Ok(None);
        }
        let result = self.next_inner().await;
        if !matches!(result, Ok(Some(_))) {
            self.done = true;
            for task in self.pending.drain(..) {
                task.abort();
            }
        }
        if self.done || self.stopped {
            // The next download can start.
            self.turn = None;
        }
        result
    }

    async fn next_inner(&mut self) -> Result<Option<Vec<u8>>, ClientError> {
        if self.requested == 0 {
            // The first part alone: the following ones once it says the file goes on.
            let offset = self.next_offset;
            self.request(offset);
            self.next_offset += DOWNLOAD_CHUNK as u64;
        }
        if self.pending.is_empty() {
            // The file is bigger than file_size said: go on past it.
            self.up_to_file_size = false;
            self.request_next_parts();
        }
        let Some(task) = self.pending.pop_front() else {
            return Ok(None);
        };
        let part = join(task).await?;
        let chunk = match part {
            enums::upload::File::File(f) => f.bytes,
            enums::upload::File::FileCdnRedirect(_) => {
                return Err(ClientError::UnexpectedAnswer(
                    "CDN downloads are not supported yet",
                ))
            }
        };
        if chunk.len() == DOWNLOAD_CHUNK {
            self.request_next_parts();
        }
        self.current += 1;
        self.offset_bytes += DOWNLOAD_CHUNK as u64;
        if let Some(progress) = &self.progress {
            let done = if self.file_size != 0 {
                self.offset_bytes.min(self.file_size)
            } else {
                self.offset_bytes
            };
            if !progress(done, self.file_size) {
                // The chunk is handed out, the next call stops.
                self.stopped = true;
                for task in self.pending.drain(..) {
                    task.abort();
                }
                return Ok(Some(chunk));
            }
        }
        if chunk.len() < DOWNLOAD_CHUNK || self.current >= self.total {
            self.done = true;
            for task in self.pending.drain(..) {
                task.abort();
            }
        }
        Ok(Some(chunk))
    }
}
