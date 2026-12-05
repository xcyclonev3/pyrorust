//! Media objects of messages (pyrofork `types.Photo`, `Thumbnail`,
//! `Document`, `Video`, `Audio`, `Voice`, `Animation`, `VideoNote`,
//! `Sticker`, `Contact`, `Location`, `Venue`, `Dice`), with file ids
//! encoded exactly as pyrofork does (differential test).

use pyrorust_tl::{enums, types};

use crate::file_id::{FileId, FileLocation, FileType, FileUniqueId, PhotoSource, MAJOR, MINOR};
use crate::types::MaskPosition;

/// A photo size or document thumbnail (pyrofork `types.Thumbnail`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Thumbnail {
    /// File id, to download it.
    pub file_id: String,
    /// Unique, stable id (not usable for downloads).
    pub file_unique_id: String,
    /// Width.
    pub width: i32,
    /// Height.
    pub height: i32,
    /// Size in bytes.
    pub file_size: i64,
}

/// A photo (pyrofork `types.Photo`): its biggest size, the others as thumbnails.
#[derive(Debug, Clone, PartialEq)]
pub struct Photo {
    /// File id of the biggest size.
    pub file_id: String,
    /// Unique id.
    pub file_unique_id: String,
    /// Width.
    pub width: i32,
    /// Height.
    pub height: i32,
    /// Size in bytes.
    pub file_size: i64,
    /// Unix time it was sent.
    pub date: i32,
    /// Self-destruct timer.
    pub ttl_seconds: Option<i32>,
    /// Smaller sizes.
    pub thumbs: Vec<Thumbnail>,
    /// The video of a live photo.
    pub live_video: Option<Video>,
}

/// What every document-based media has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentInfo {
    /// File id.
    pub file_id: String,
    /// Unique id.
    pub file_unique_id: String,
    /// MIME type.
    pub mime_type: String,
    /// Size in bytes.
    pub file_size: i64,
    /// Unix time it was sent.
    pub date: i32,
    /// Thumbnails.
    pub thumbs: Vec<Thumbnail>,
}

/// A general file (pyrofork `types.Document`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    /// Ids, type, size, date, thumbnails.
    pub info: DocumentInfo,
    /// Original file name.
    pub file_name: Option<String>,
}

/// A video (pyrofork `types.Video`).
#[derive(Debug, Clone, PartialEq)]
pub struct Video {
    /// Ids, type, size, date, thumbnails.
    pub info: DocumentInfo,
    /// Width.
    pub width: i32,
    /// Height.
    pub height: i32,
    /// Duration in seconds.
    pub duration: f64,
    /// Original file name.
    pub file_name: Option<String>,
    /// Can be streamed.
    pub supports_streaming: bool,
    /// Self-destruct timer.
    pub ttl_seconds: Option<i32>,
    /// Its cover (boxed: it is rare).
    pub cover: Option<Box<Photo>>,
    /// Where it starts playing, in seconds.
    pub start_timestamp: Option<i32>,
}

/// A round video note (pyrofork `types.VideoNote`).
#[derive(Debug, Clone, PartialEq)]
pub struct VideoNote {
    /// Ids, type, size, date, thumbnails.
    pub info: DocumentInfo,
    /// Diameter.
    pub length: i32,
    /// Duration in seconds.
    pub duration: f64,
}

/// An animation (pyrofork `types.Animation`).
#[derive(Debug, Clone, PartialEq)]
pub struct Animation {
    /// Ids, type, size, date, thumbnails.
    pub info: DocumentInfo,
    /// Width (0 without video attributes).
    pub width: i32,
    /// Height.
    pub height: i32,
    /// Duration in seconds.
    pub duration: f64,
    /// Original file name.
    pub file_name: Option<String>,
}

/// A music file (pyrofork `types.Audio`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Audio {
    /// Ids, type, size, date, thumbnails.
    pub info: DocumentInfo,
    /// Duration in seconds.
    pub duration: i32,
    /// Performer.
    pub performer: Option<String>,
    /// Title.
    pub title: Option<String>,
    /// Original file name.
    pub file_name: Option<String>,
}

/// A voice note (pyrofork `types.Voice`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Voice {
    /// Ids, type, size, date (voice notes have no thumbnails).
    pub info: DocumentInfo,
    /// Duration in seconds.
    pub duration: i32,
    /// Waveform.
    pub waveform: Option<Vec<u8>>,
}

/// A sticker (pyrofork `types.Sticker`).
#[derive(Debug, Clone, PartialEq)]
pub struct Sticker {
    /// Ids, type, size, date, thumbnails.
    pub info: DocumentInfo,
    /// Width (512 without size attributes, as pyrofork).
    pub width: i32,
    /// Height.
    pub height: i32,
    /// Lottie animation.
    pub is_animated: bool,
    /// WebM video.
    pub is_video: bool,
    /// The emoji it stands for.
    pub emoji: Option<String>,
    /// The custom emoji id, for custom emoji.
    pub custom_emoji_id: Option<i64>,
    /// Takes the text color, for custom emoji.
    pub needs_repainting: Option<bool>,
    /// Where it is placed, for a mask.
    pub mask_position: Option<MaskPosition>,
    /// Original file name.
    pub file_name: Option<String>,
    /// The id and access hash of its set.
    pub set_id: Option<(i64, i64)>,
    /// The short name of its set, read by the client from `set_id` (none
    /// when it can't be read, or before the client reads it: D165).
    pub set_name: Option<String>,
}

/// A shared contact (pyrofork `types.Contact`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contact {
    /// Phone number.
    pub phone_number: String,
    /// First name.
    pub first_name: String,
    /// Last name.
    pub last_name: Option<String>,
    /// vCard.
    pub vcard: Option<String>,
    /// The Telegram user, if any.
    pub user_id: Option<i64>,
}

/// A point on the map (pyrofork `types.Location`).
#[derive(Debug, Clone, PartialEq)]
pub struct Location {
    /// Longitude.
    pub longitude: f64,
    /// Latitude.
    pub latitude: f64,
    /// Accuracy radius in meters.
    pub horizontal_accuracy: Option<i32>,
    /// For live locations: how long they are updated.
    pub live_period: Option<i32>,
    /// For live locations: direction.
    pub heading: Option<i32>,
    /// For live locations: proximity alert radius.
    pub proximity_alert_radius: Option<i32>,
}

/// A venue (pyrofork `types.Venue`).
#[derive(Debug, Clone, PartialEq)]
pub struct Venue {
    /// Where it is (none for an empty point).
    pub location: Option<Location>,
    /// Name.
    pub title: String,
    /// Address.
    pub address: String,
    /// Foursquare id.
    pub foursquare_id: Option<String>,
    /// Foursquare type.
    pub foursquare_type: String,
}

/// A dice (pyrofork `types.Dice`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dice {
    /// The emoji.
    pub emoji: String,
    /// The value it shows.
    pub value: i32,
}

/// A file to download and what pyrofork's `download_media` reads from its
/// media object: the name, size, MIME type and date.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MediaFile {
    /// File id.
    pub file_id: String,
    /// Original file name, if the media has one.
    pub file_name: Option<String>,
    /// Size in bytes (0 if unknown).
    pub file_size: u64,
    /// MIME type, if the media has one.
    pub mime_type: Option<String>,
    /// Unix time the media was sent, if known.
    pub date: Option<i32>,
}

/// Something with a file to download: a file id, a media object or a
/// message (what pyrofork's `download_media` accepts).
pub trait Downloadable {
    /// The file, or `None` when there is nothing to download.
    fn media_file(&self) -> Option<MediaFile>;
}

impl Downloadable for MediaFile {
    fn media_file(&self) -> Option<MediaFile> {
        Some(self.clone())
    }
}

impl Downloadable for str {
    fn media_file(&self) -> Option<MediaFile> {
        Some(MediaFile {
            file_id: self.to_string(),
            ..MediaFile::default()
        })
    }
}

impl Downloadable for String {
    fn media_file(&self) -> Option<MediaFile> {
        self.as_str().media_file()
    }
}

impl Downloadable for Thumbnail {
    fn media_file(&self) -> Option<MediaFile> {
        Some(MediaFile {
            file_id: self.file_id.clone(),
            file_size: u64::try_from(self.file_size).unwrap_or(0),
            ..MediaFile::default()
        })
    }
}

impl Downloadable for Photo {
    fn media_file(&self) -> Option<MediaFile> {
        Some(MediaFile {
            file_id: self.file_id.clone(),
            file_size: u64::try_from(self.file_size).unwrap_or(0),
            date: Some(self.date),
            ..MediaFile::default()
        })
    }
}

impl DocumentInfo {
    fn media_file(&self, file_name: Option<&String>) -> MediaFile {
        MediaFile {
            file_id: self.file_id.clone(),
            file_name: file_name.cloned(),
            file_size: u64::try_from(self.file_size).unwrap_or(0),
            mime_type: Some(self.mime_type.clone()),
            date: Some(self.date),
        }
    }
}

impl Downloadable for Document {
    fn media_file(&self) -> Option<MediaFile> {
        Some(self.info.media_file(self.file_name.as_ref()))
    }
}

impl Downloadable for Video {
    fn media_file(&self) -> Option<MediaFile> {
        Some(self.info.media_file(self.file_name.as_ref()))
    }
}

impl Downloadable for Audio {
    fn media_file(&self) -> Option<MediaFile> {
        Some(self.info.media_file(self.file_name.as_ref()))
    }
}

impl Downloadable for Animation {
    fn media_file(&self) -> Option<MediaFile> {
        Some(self.info.media_file(self.file_name.as_ref()))
    }
}

impl Downloadable for Sticker {
    fn media_file(&self) -> Option<MediaFile> {
        Some(self.info.media_file(self.file_name.as_ref()))
    }
}

impl Downloadable for Voice {
    fn media_file(&self) -> Option<MediaFile> {
        Some(self.info.media_file(None))
    }
}

impl Downloadable for VideoNote {
    fn media_file(&self) -> Option<MediaFile> {
        Some(self.info.media_file(None))
    }
}

fn document_file_id(doc: &types::Document, file_type: FileType) -> String {
    FileId {
        major: MAJOR,
        minor: MINOR,
        file_type,
        dc_id: doc.dc_id,
        file_reference: doc.file_reference.clone(),
        location: FileLocation::Document {
            media_id: doc.id,
            access_hash: doc.access_hash,
        },
    }
    .encode()
}

fn unique_id(media_id: i64) -> String {
    FileUniqueId::Document { media_id }.encode()
}

/// The first letter of a size type (`"m"`, `"y"`, ...).
fn size_letter(kind: &str) -> char {
    kind.chars().next().unwrap_or('\0')
}

/// pyrofork `Thumbnail._parse` of a photo (all sizes but the biggest) or a document.
fn thumbnails(
    sizes: &[enums::PhotoSize],
    file_type: FileType,
    dc_id: i32,
    media_id: i64,
    access_hash: i64,
    file_reference: &[u8],
    drop_biggest: bool,
) -> Vec<Thumbnail> {
    let mut thumbs: Vec<&types::PhotoSize> = sizes
        .iter()
        .filter_map(|s| match s {
            enums::PhotoSize::PhotoSize(p) => Some(p.as_ref()),
            _ => None,
        })
        .collect();
    if drop_biggest {
        thumbs.sort_by_key(|p| p.size);
        thumbs.pop();
    }
    thumbs
        .into_iter()
        .map(|t| Thumbnail {
            file_id: FileId {
                major: MAJOR,
                minor: MINOR,
                file_type,
                dc_id,
                file_reference: file_reference.to_vec(),
                location: FileLocation::Photo {
                    media_id,
                    access_hash,
                    volume_id: 0,
                    source: PhotoSource::Thumbnail {
                        thumbnail_file_type: file_type as i32,
                        thumbnail_size: size_letter(&t.r#type),
                        local_id: 0,
                    },
                },
            }
            .encode(),
            file_unique_id: unique_id(media_id),
            width: t.w,
            height: t.h,
            file_size: i64::from(t.size),
        })
        .collect()
}

impl Photo {
    /// pyrofork `Photo._parse`: `None` for an empty photo or one with only previews.
    pub fn from_raw(photo: &enums::Photo, ttl_seconds: Option<i32>) -> Option<Photo> {
        let enums::Photo::Photo(p) = photo else {
            return None;
        };
        // Progressive sizes count with their biggest step.
        let mut sizes: Vec<(String, i32, i32, i32)> = p
            .sizes
            .iter()
            .filter_map(|s| match s {
                enums::PhotoSize::PhotoSize(x) => Some((x.r#type.clone(), x.w, x.h, x.size)),
                enums::PhotoSize::PhotoSizeProgressive(x) => Some((
                    x.r#type.clone(),
                    x.w,
                    x.h,
                    x.sizes.iter().copied().max().unwrap_or(0),
                )),
                _ => None,
            })
            .collect();
        sizes.sort_by_key(|s| s.3);
        let (kind, w, h, size) = sizes.pop()?;
        Some(Photo {
            file_id: FileId {
                major: MAJOR,
                minor: MINOR,
                file_type: FileType::Photo,
                dc_id: p.dc_id,
                file_reference: p.file_reference.clone(),
                location: FileLocation::Photo {
                    media_id: p.id,
                    access_hash: p.access_hash,
                    volume_id: 0,
                    source: PhotoSource::Thumbnail {
                        thumbnail_file_type: FileType::Photo as i32,
                        thumbnail_size: size_letter(&kind),
                        local_id: 0,
                    },
                },
            }
            .encode(),
            file_unique_id: unique_id(p.id),
            width: w,
            height: h,
            file_size: i64::from(size),
            date: p.date,
            ttl_seconds,
            thumbs: thumbnails(
                &p.sizes,
                FileType::Photo,
                p.dc_id,
                p.id,
                p.access_hash,
                &p.file_reference,
                true,
            ),
            live_video: None,
        })
    }
}

impl Video {
    /// pyrofork `Photo._parse_live_video`: the video of a live photo, a
    /// video even without its video attribute (as TDLib takes it).
    pub fn live_from_raw(doc: &types::Document, ttl_seconds: Option<i32>) -> Video {
        use enums::DocumentAttribute as D;
        let video = doc.attributes.iter().rev().find_map(|a| match a {
            D::DocumentAttributeVideo(v) => Some(v.as_ref()),
            _ => None,
        });
        let file_name = doc.attributes.iter().rev().find_map(|a| match a {
            D::DocumentAttributeFilename(f) => Some(f.file_name.clone()),
            _ => None,
        });
        Video {
            info: DocumentInfo::new(doc, FileType::Video, true),
            width: video.map_or(0, |v| v.w),
            height: video.map_or(0, |v| v.h),
            duration: video.map_or(0.0, |v| v.duration),
            file_name,
            supports_streaming: video.is_some_and(|v| v.supports_streaming),
            ttl_seconds,
            cover: None,
            start_timestamp: None,
        }
    }
}

impl DocumentInfo {
    pub(crate) fn new(
        doc: &types::Document,
        file_type: FileType,
        with_thumbs: bool,
    ) -> DocumentInfo {
        DocumentInfo {
            file_id: document_file_id(doc, file_type),
            file_unique_id: unique_id(doc.id),
            mime_type: doc.mime_type.clone(),
            file_size: doc.size,
            date: doc.date,
            thumbs: if with_thumbs {
                thumbnails(
                    doc.thumbs.as_deref().unwrap_or_default(),
                    FileType::Thumbnail,
                    doc.dc_id,
                    doc.id,
                    doc.access_hash,
                    &doc.file_reference,
                    false,
                )
            } else {
                Vec::new()
            },
        }
    }
}

/// The media object of a document, by pyrofork's attribute rules.
#[derive(Debug, Clone, PartialEq)]
pub enum DocumentMedia {
    /// An animation.
    Animation(Animation),
    /// A sticker.
    Sticker(Sticker),
    /// A video.
    Video(Video),
    /// A video note.
    VideoNote(VideoNote),
    /// A voice note.
    Voice(Voice),
    /// A music file.
    Audio(Audio),
    /// A general file.
    Document(Document),
}

impl Sticker {
    /// pyrofork `Sticker._parse` of a document: its sticker attribute, else
    /// its custom emoji attribute (whose `text_color` is
    /// `needs_repainting`, and the document id `custom_emoji_id`; a
    /// sticker's mask coordinates are its `mask_position`); `None`
    /// with neither (pyrofork: KeyError).
    pub fn from_document(doc: &types::Document) -> Option<Sticker> {
        use enums::DocumentAttribute as D;
        let sticker = doc.attributes.iter().rev().find_map(|a| match a {
            D::DocumentAttributeSticker(s) => Some((
                s.alt.clone(),
                &s.stickerset,
                None,
                s.mask_coords.as_ref().and_then(MaskPosition::from_raw),
            )),
            _ => None,
        });
        let emoji = || {
            doc.attributes.iter().rev().find_map(|a| match a {
                D::DocumentAttributeCustomEmoji(e) => {
                    Some((e.alt.clone(), &e.stickerset, Some(e.text_color), None))
                }
                _ => None,
            })
        };
        let (alt, set, repaint, mask_position) = sticker.or_else(emoji)?;
        let video = doc.attributes.iter().rev().find_map(|a| match a {
            D::DocumentAttributeVideo(v) => Some((v.w, v.h)),
            _ => None,
        });
        let image = doc.attributes.iter().rev().find_map(|a| match a {
            D::DocumentAttributeImageSize(s) => Some((s.w, s.h)),
            _ => None,
        });
        let (width, height) = image.or(video).unwrap_or((512, 512));
        let set_id = match set {
            enums::InputStickerSet::InputStickerSetID(s) => Some((s.id, s.access_hash)),
            _ => None,
        };
        Some(Sticker {
            info: DocumentInfo::new(doc, FileType::Sticker, true),
            width,
            height,
            is_animated: doc.mime_type == "application/x-tgsticker",
            is_video: doc.mime_type == "video/webm",
            emoji: Some(alt).filter(|a| !a.is_empty()),
            custom_emoji_id: repaint.map(|_| doc.id),
            needs_repainting: repaint,
            mask_position,
            file_name: document_file_name(doc),
            set_id,
            set_name: None,
        })
    }
}

impl DocumentMedia {
    /// pyrofork's document branch of `Message._parse`.
    pub fn from_raw(doc: &types::Document, ttl_seconds: Option<i32>) -> DocumentMedia {
        use enums::DocumentAttribute as D;
        let last = |f: &dyn Fn(&D) -> bool| doc.attributes.iter().rev().find(|a| f(a));
        let file_name = doc.attributes.iter().rev().find_map(|a| match a {
            D::DocumentAttributeFilename(f) => Some(f.file_name.clone()),
            _ => None,
        });
        let video = doc.attributes.iter().rev().find_map(|a| match a {
            D::DocumentAttributeVideo(v) => Some(v.as_ref()),
            _ => None,
        });
        if last(&|a| matches!(a, D::DocumentAttributeAnimated)).is_some() {
            return DocumentMedia::Animation(Animation::from_document(doc, video, file_name));
        }
        // pyrofork types a document as a sticker by its sticker attribute, and
        // then reads that attribute (custom emoji attributes come second).
        if last(&|a| matches!(a, D::DocumentAttributeSticker(_))).is_some() {
            if let Some(sticker) = Sticker::from_document(doc) {
                return DocumentMedia::Sticker(sticker);
            }
        }
        if let Some(v) = video {
            return if v.round_message {
                DocumentMedia::VideoNote(VideoNote {
                    info: DocumentInfo::new(doc, FileType::VideoNote, true),
                    length: v.w,
                    duration: v.duration,
                })
            } else {
                DocumentMedia::Video(Video::from_document(doc, v, file_name, ttl_seconds))
            };
        }
        let audio = doc.attributes.iter().rev().find_map(|a| match a {
            D::DocumentAttributeAudio(a) => Some(a.as_ref()),
            _ => None,
        });
        match audio {
            Some(a) if a.voice => DocumentMedia::Voice(Voice::from_document(doc, a)),
            Some(a) => DocumentMedia::Audio(Audio::from_document(doc, a, file_name)),
            None => DocumentMedia::Document(Document::from_document(doc, file_name)),
        }
    }

    /// pyrofork `parse_rich_message_document`: the media of a rich message
    /// (no stickers or video notes: a round video is a video).
    pub(crate) fn from_rich_document(doc: &types::Document) -> DocumentMedia {
        use enums::DocumentAttribute as D;
        let file_name = document_file_name(doc);
        let video = doc.attributes.iter().rev().find_map(|a| match a {
            D::DocumentAttributeVideo(v) => Some(v.as_ref()),
            _ => None,
        });
        if doc
            .attributes
            .iter()
            .any(|a| matches!(a, D::DocumentAttributeAnimated))
        {
            return DocumentMedia::Animation(Animation::from_document(doc, video, file_name));
        }
        if let Some(v) = video {
            return DocumentMedia::Video(Video::from_document(doc, v, file_name, None));
        }
        let audio = doc.attributes.iter().rev().find_map(|a| match a {
            D::DocumentAttributeAudio(a) => Some(a.as_ref()),
            _ => None,
        });
        match audio {
            Some(a) if a.voice => DocumentMedia::Voice(Voice::from_document(doc, a)),
            Some(a) => DocumentMedia::Audio(Audio::from_document(doc, a, file_name)),
            None => DocumentMedia::Document(Document::from_document(doc, file_name)),
        }
    }
}

/// The file name of a document (pyrofork reads its last filename attribute).
pub(crate) fn document_file_name(doc: &types::Document) -> Option<String> {
    doc.attributes.iter().rev().find_map(|a| match a {
        enums::DocumentAttribute::DocumentAttributeFilename(f) => Some(f.file_name.clone()),
        _ => None,
    })
}

impl Animation {
    /// pyrofork `Animation._parse_chat_animation`: the biggest video of a
    /// profile photo, `None` without one. The file name has a random
    /// number, as pyrofork's.
    pub fn from_chat_animation(photo: &enums::Photo) -> Option<Animation> {
        let enums::Photo::Photo(p) = photo else {
            return None;
        };
        let mut sizes: Vec<&types::VideoSize> = p
            .video_sizes
            .iter()
            .flatten()
            .filter_map(|v| match v {
                enums::VideoSize::VideoSize(v) => Some(v.as_ref()),
                _ => None,
            })
            .collect();
        sizes.sort_by_key(|v| v.size);
        let video = sizes.pop()?;
        Some(Animation {
            info: DocumentInfo {
                file_id: FileId {
                    major: MAJOR,
                    minor: MINOR,
                    file_type: FileType::Photo,
                    dc_id: p.dc_id,
                    file_reference: p.file_reference.clone(),
                    location: FileLocation::Photo {
                        media_id: p.id,
                        access_hash: p.access_hash,
                        volume_id: 0,
                        source: PhotoSource::Thumbnail {
                            thumbnail_file_type: FileType::Photo as i32,
                            thumbnail_size: size_letter(&video.r#type),
                            local_id: 0,
                        },
                    },
                }
                .encode(),
                file_unique_id: unique_id(p.id),
                mime_type: "video/mp4".into(),
                file_size: i64::from(video.size),
                date: p.date,
                thumbs: Vec::new(),
            },
            width: video.w,
            height: video.h,
            duration: 0.0,
            file_name: Some(format!(
                "chat_video_{}_{}.mp4",
                p.date,
                crate::client::random_id()
            )),
        })
    }

    /// pyrofork `Animation._parse`.
    pub(crate) fn from_document(
        doc: &types::Document,
        video: Option<&types::DocumentAttributeVideo>,
        file_name: Option<String>,
    ) -> Animation {
        Animation {
            info: DocumentInfo::new(doc, FileType::Animation, true),
            width: video.map_or(0, |v| v.w),
            height: video.map_or(0, |v| v.h),
            duration: video.map_or(0.0, |v| v.duration),
            file_name,
        }
    }
}

impl Video {
    /// pyrofork `Video._parse`.
    pub(crate) fn from_document(
        doc: &types::Document,
        v: &types::DocumentAttributeVideo,
        file_name: Option<String>,
        ttl_seconds: Option<i32>,
    ) -> Video {
        Video {
            info: DocumentInfo::new(doc, FileType::Video, true),
            width: v.w,
            height: v.h,
            duration: v.duration,
            file_name,
            supports_streaming: v.supports_streaming,
            ttl_seconds,
            cover: None,
            start_timestamp: None,
        }
    }

    /// The cover and start of a message's video (pyrofork `Video._parse`'s
    /// `cover` and `start_timestamp`).
    pub(crate) fn with_cover(mut self, media: &types::MessageMediaDocument) -> Video {
        self.cover = media
            .video_cover
            .as_ref()
            .and_then(|p| Photo::from_raw(p, None))
            .map(Box::new);
        self.start_timestamp = media.video_timestamp;
        self
    }
}

impl Voice {
    /// pyrofork `Voice._parse`.
    pub(crate) fn from_document(doc: &types::Document, a: &types::DocumentAttributeAudio) -> Voice {
        Voice {
            info: DocumentInfo::new(doc, FileType::Voice, false),
            duration: a.duration,
            waveform: a.waveform.clone(),
        }
    }
}

impl Audio {
    /// pyrofork `Audio._parse`.
    pub(crate) fn from_document(
        doc: &types::Document,
        a: &types::DocumentAttributeAudio,
        file_name: Option<String>,
    ) -> Audio {
        Audio {
            info: DocumentInfo::new(doc, FileType::Audio, true),
            duration: a.duration,
            performer: a.performer.clone(),
            title: a.title.clone(),
            file_name,
        }
    }
}

impl Document {
    /// pyrofork `Document._parse`.
    pub(crate) fn from_document(doc: &types::Document, file_name: Option<String>) -> Document {
        Document {
            info: DocumentInfo::new(doc, FileType::Document, true),
            file_name,
        }
    }
}

impl Location {
    /// pyrofork `Location._parse`: `None` for an empty point.
    pub fn from_raw(
        geo: &enums::GeoPoint,
        live: Option<&types::MessageMediaGeoLive>,
    ) -> Option<Location> {
        let enums::GeoPoint::GeoPoint(g) = geo else {
            return None;
        };
        Some(Location {
            longitude: g.long,
            latitude: g.lat,
            horizontal_accuracy: g.accuracy_radius,
            live_period: live.map(|l| l.period),
            heading: live.and_then(|l| l.heading),
            proximity_alert_radius: live.and_then(|l| l.proximity_notification_radius),
        })
    }
}

impl Contact {
    /// pyrofork `Contact._parse`.
    pub fn from_raw(c: &types::MessageMediaContact) -> Contact {
        Contact {
            phone_number: c.phone_number.clone(),
            first_name: c.first_name.clone(),
            last_name: Some(c.last_name.clone()).filter(|s| !s.is_empty()),
            vcard: Some(c.vcard.clone()).filter(|s| !s.is_empty()),
            user_id: Some(c.user_id).filter(|id| *id != 0),
        }
    }
}

impl Venue {
    /// pyrofork `Venue._parse`.
    pub fn from_raw(v: &types::MessageMediaVenue) -> Venue {
        Venue {
            location: Location::from_raw(&v.geo, None),
            title: v.title.clone(),
            address: v.address.clone(),
            foursquare_id: Some(v.venue_id.clone()).filter(|s| !s.is_empty()),
            foursquare_type: v.venue_type.clone(),
        }
    }
}
