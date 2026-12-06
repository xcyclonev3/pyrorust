//! Link previews and the other qualities of a video.

use pyrorust_tl::{enums, types};

use super::media::{document_file_name, DocumentInfo};
use crate::file_id::FileType;
use crate::types::{Animation, Audio, Document, Photo, Video};

/// A link preview.
#[derive(Debug, Clone, PartialEq)]
pub struct WebPage {
    /// Its id.
    pub id: String,
    /// The full URL.
    pub url: String,
    /// The URL to show.
    pub display_url: String,
    /// The kind of page ("article", "photo", "video", ...).
    pub r#type: Option<String>,
    /// The website's name.
    pub site_name: Option<String>,
    /// The title.
    pub title: Option<String>,
    /// The description.
    pub description: Option<String>,
    /// A music file of the page.
    pub audio: Option<Audio>,
    /// A file of the page.
    pub document: Option<Document>,
    /// The photo of the page.
    pub photo: Option<Photo>,
    /// An animation of the page.
    pub animation: Option<Animation>,
    /// A video of the page.
    pub video: Option<Video>,
    /// The URL of the embedded player.
    pub embed_url: Option<String>,
    /// Its MIME type.
    pub embed_type: Option<String>,
    /// Its width.
    pub embed_width: Option<i32>,
    /// Its height.
    pub embed_height: Option<i32>,
    /// The duration of the media, in seconds.
    pub duration: Option<i32>,
    /// The author.
    pub author: Option<String>,
    /// The custom emoji of an AI compose tone page.
    pub custom_emoji_id: Option<i64>,
}

impl WebPage {
    /// Parses a raw `WebPage`.
    pub fn from_raw(page: &types::WebPage) -> WebPage {
        use enums::DocumentAttribute as D;
        let (mut audio, mut document, mut animation, mut video) = (None, None, None, None);
        if let Some(enums::Document::Document(doc)) = &page.document {
            let file_name = document_file_name(doc);
            let last = |f: &dyn Fn(&D) -> bool| doc.attributes.iter().rev().find(|a| f(a));
            let video_attribute = doc.attributes.iter().rev().find_map(|a| match a {
                D::DocumentAttributeVideo(v) => Some(v.as_ref()),
                _ => None,
            });
            let audio_attribute = doc.attributes.iter().rev().find_map(|a| match a {
                D::DocumentAttributeAudio(a) => Some(a.as_ref()),
                _ => None,
            });
            // In this order: audio (a voice note too), animation, video, file.
            if let Some(a) = audio_attribute {
                audio = Some(Audio::from_document(doc, a, file_name));
            } else if last(&|a| matches!(a, D::DocumentAttributeAnimated)).is_some() {
                animation = Some(Animation::from_document(doc, video_attribute, file_name));
            } else if let Some(v) = video_attribute {
                video = Some(Video::from_document(doc, v, file_name, None));
            } else {
                document = Some(Document::from_document(doc, file_name));
            }
        }
        WebPage {
            id: page.id.to_string(),
            url: page.url.clone(),
            display_url: page.display_url.clone(),
            r#type: page.r#type.clone(),
            site_name: page.site_name.clone(),
            title: page.title.clone(),
            description: page.description.clone(),
            audio,
            document,
            photo: page.photo.as_ref().and_then(|p| Photo::from_raw(p, None)),
            animation,
            video,
            embed_url: page.embed_url.clone(),
            embed_type: page.embed_type.clone(),
            embed_width: page.embed_width,
            embed_height: page.embed_height,
            duration: page.duration,
            author: page.author.clone(),
            // The last AI compose tone attribute.
            custom_emoji_id: page
                .attributes
                .iter()
                .flatten()
                .fold(None, |id, a| match a {
                    enums::WebPageAttribute::WebPageAttributeAiComposeTone(t) => Some(t.emoji_id),
                    _ => id,
                }),
        }
    }
}

/// A link preview that is not ready.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebPageEmpty {
    /// Its id.
    pub id: String,
    /// The URL.
    pub url: Option<String>,
}

/// The page of a link preview.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum AnyWebPage {
    /// A preview.
    WebPage(Box<WebPage>),
    /// A preview that is not ready.
    Empty(WebPageEmpty),
}

/// The link preview of a message.
#[derive(Debug, Clone, PartialEq)]
pub struct WebPagePreview {
    /// The page.
    pub webpage: AnyWebPage,
    /// Its media is shown large.
    pub force_large_media: bool,
    /// Its media is shown small.
    pub force_small_media: bool,
    /// It is shown above the text.
    pub invert_media: bool,
    /// The page is safe.
    pub is_safe: bool,
    /// The sender chose to show it.
    pub is_manual: bool,
}

impl WebPagePreview {
    /// `None` for a pending or unchanged page.
    pub fn from_raw(media: &types::MessageMediaWebPage, invert_media: bool) -> Option<Self> {
        let webpage = match &media.webpage {
            enums::WebPage::WebPage(p) => AnyWebPage::WebPage(Box::new(WebPage::from_raw(p))),
            enums::WebPage::WebPageEmpty(p) => AnyWebPage::Empty(WebPageEmpty {
                id: p.id.to_string(),
                url: p.url.clone(),
            }),
            _ => return None,
        };
        Some(WebPagePreview {
            webpage,
            force_large_media: media.force_large_media,
            force_small_media: media.force_small_media,
            invert_media,
            is_safe: media.safe,
            is_manual: media.manual,
        })
    }
}

/// Another quality of a video.
#[derive(Debug, Clone, PartialEq)]
pub struct AlternativeVideo {
    /// Ids, type, size, date, thumbnails.
    pub info: DocumentInfo,
    /// Width.
    pub width: i32,
    /// Height.
    pub height: i32,
    /// Its codec.
    pub codec: Option<String>,
    /// Duration in seconds.
    pub duration: f64,
    /// Original file name.
    pub file_name: Option<String>,
    /// It can be streamed.
    pub supports_streaming: bool,
}

impl AlternativeVideo {
    /// The alternative videos of a video message: the documents with a video attribute.
    pub fn from_alt_documents(documents: &[enums::Document]) -> Vec<AlternativeVideo> {
        documents
            .iter()
            .filter_map(|d| match d {
                enums::Document::Document(doc) => {
                    let video = doc.attributes.iter().rev().find_map(|a| match a {
                        enums::DocumentAttribute::DocumentAttributeVideo(v) => Some(v.as_ref()),
                        _ => None,
                    })?;
                    Some(AlternativeVideo {
                        info: DocumentInfo::new(doc, FileType::Video, true),
                        width: video.w,
                        height: video.h,
                        codec: video.video_codec.clone(),
                        duration: video.duration,
                        file_name: document_file_name(doc),
                        supports_streaming: video.supports_streaming,
                    })
                }
                enums::Document::DocumentEmpty(_) => None,
            })
            .collect()
    }
}
