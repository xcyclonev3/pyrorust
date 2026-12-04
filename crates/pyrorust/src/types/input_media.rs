//! Media to send in an album or to put in an edited message (port of pyrofork
//! `pyrogram/types/input_media`: InputMedia, InputMediaPhoto, InputMediaVideo,
//! InputMediaAnimation, InputMediaAudio and InputMediaDocument).
//!
//! Each type has pyrofork's fields and defaults: build one with `new` and set
//! the other fields with struct update syntax,
//! `InputMediaVideo { width: 640, ..InputMediaVideo::new(file) }`.

use crate::methods::media::InputFile;
use crate::parser::ParseMode;
use crate::types::MessageEntity;

/// A photo of an album or an edited message (pyrofork `InputMediaPhoto`).
#[derive(Debug, Clone, PartialEq)]
pub struct InputMediaPhoto {
    /// The photo.
    pub media: InputFile,
    /// Caption: `None` keeps the current caption of an edited message;
    /// pyrofork's default, `""`, removes it.
    pub caption: Option<String>,
    /// Parse mode of the caption (the client's when `None`).
    pub parse_mode: Option<ParseMode>,
    /// Entities of the caption instead of parsing.
    pub caption_entities: Option<Vec<MessageEntity>>,
    /// Hide the photo under a spoiler.
    pub has_spoiler: bool,
    /// A short video sent with the photo, which makes it a live photo.
    pub live_video: Option<InputFile>,
}

impl InputMediaPhoto {
    /// A photo with pyrofork's defaults.
    pub fn new(media: InputFile) -> Self {
        InputMediaPhoto {
            media,
            caption: Some(String::new()),
            parse_mode: None,
            caption_entities: None,
            has_spoiler: false,
            live_video: None,
        }
    }
}

/// A video of an album or an edited message (pyrofork `InputMediaVideo`).
#[derive(Debug, Clone, PartialEq)]
pub struct InputMediaVideo {
    /// The video.
    pub media: InputFile,
    /// A thumbnail to upload (a path or bytes).
    pub thumb: Option<InputFile>,
    /// Caption (see [`InputMediaPhoto::caption`]).
    pub caption: Option<String>,
    /// Parse mode of the caption (the client's when `None`).
    pub parse_mode: Option<ParseMode>,
    /// Entities of the caption instead of parsing.
    pub caption_entities: Option<Vec<MessageEntity>>,
    /// Width.
    pub width: i32,
    /// Height.
    pub height: i32,
    /// Duration in seconds.
    pub duration: f64,
    /// File name of an upload (the path's or the bytes' name by default).
    pub file_name: Option<String>,
    /// Can be streamed (pyrofork's default: yes).
    pub supports_streaming: bool,
    /// Hide the video under a spoiler.
    pub has_spoiler: bool,
}

impl InputMediaVideo {
    /// A video with pyrofork's defaults.
    pub fn new(media: InputFile) -> Self {
        InputMediaVideo {
            media,
            thumb: None,
            caption: Some(String::new()),
            parse_mode: None,
            caption_entities: None,
            width: 0,
            height: 0,
            duration: 0.0,
            file_name: None,
            supports_streaming: true,
            has_spoiler: false,
        }
    }
}

/// An animation (GIF or silent video) of an album or an edited message
/// (pyrofork `InputMediaAnimation`).
#[derive(Debug, Clone, PartialEq)]
pub struct InputMediaAnimation {
    /// The animation.
    pub media: InputFile,
    /// A thumbnail to upload (a path or bytes).
    pub thumb: Option<InputFile>,
    /// Caption (see [`InputMediaPhoto::caption`]).
    pub caption: Option<String>,
    /// Parse mode of the caption (the client's when `None`).
    pub parse_mode: Option<ParseMode>,
    /// Entities of the caption instead of parsing.
    pub caption_entities: Option<Vec<MessageEntity>>,
    /// Width.
    pub width: i32,
    /// Height.
    pub height: i32,
    /// Duration in seconds.
    pub duration: f64,
    /// Hide the animation under a spoiler.
    pub has_spoiler: bool,
}

impl InputMediaAnimation {
    /// An animation with pyrofork's defaults.
    pub fn new(media: InputFile) -> Self {
        InputMediaAnimation {
            media,
            thumb: None,
            caption: Some(String::new()),
            parse_mode: None,
            caption_entities: None,
            width: 0,
            height: 0,
            duration: 0.0,
            has_spoiler: false,
        }
    }
}

/// A music file of an album or an edited message (pyrofork `InputMediaAudio`).
#[derive(Debug, Clone, PartialEq)]
pub struct InputMediaAudio {
    /// The audio.
    pub media: InputFile,
    /// A thumbnail (album cover) to upload (a path or bytes).
    pub thumb: Option<InputFile>,
    /// Caption (see [`InputMediaPhoto::caption`]).
    pub caption: Option<String>,
    /// Parse mode of the caption (the client's when `None`).
    pub parse_mode: Option<ParseMode>,
    /// Entities of the caption instead of parsing.
    pub caption_entities: Option<Vec<MessageEntity>>,
    /// Duration in seconds.
    pub duration: i32,
    /// Performer (pyrofork's default: empty).
    pub performer: String,
    /// Title (pyrofork's default: empty).
    pub title: String,
    /// File name of an upload (the path's or the bytes' name by default).
    pub file_name: Option<String>,
}

impl InputMediaAudio {
    /// An audio with pyrofork's defaults.
    pub fn new(media: InputFile) -> Self {
        InputMediaAudio {
            media,
            thumb: None,
            caption: Some(String::new()),
            parse_mode: None,
            caption_entities: None,
            duration: 0,
            performer: String::new(),
            title: String::new(),
            file_name: None,
        }
    }
}

/// A general file of an album or an edited message (pyrofork
/// `InputMediaDocument`).
#[derive(Debug, Clone, PartialEq)]
pub struct InputMediaDocument {
    /// The file.
    pub media: InputFile,
    /// A thumbnail to upload (a path or bytes).
    pub thumb: Option<InputFile>,
    /// Caption (see [`InputMediaPhoto::caption`]).
    pub caption: Option<String>,
    /// Parse mode of the caption (the client's when `None`).
    pub parse_mode: Option<ParseMode>,
    /// Entities of the caption instead of parsing.
    pub caption_entities: Option<Vec<MessageEntity>>,
    /// File name of an upload (the path's or the bytes' name by default).
    pub file_name: Option<String>,
}

impl InputMediaDocument {
    /// A document with pyrofork's defaults.
    pub fn new(media: InputFile) -> Self {
        InputMediaDocument {
            media,
            thumb: None,
            caption: Some(String::new()),
            parse_mode: None,
            caption_entities: None,
            file_name: None,
        }
    }
}

/// Any media of an album or an edited message (pyrofork `InputMedia`).
#[derive(Debug, Clone, PartialEq)]
pub enum InputMedia {
    /// A photo.
    Photo(InputMediaPhoto),
    /// A video.
    Video(InputMediaVideo),
    /// An animation.
    Animation(InputMediaAnimation),
    /// A music file.
    Audio(InputMediaAudio),
    /// A general file.
    Document(InputMediaDocument),
}

impl InputMedia {
    /// The file.
    pub fn media(&self) -> &InputFile {
        match self {
            InputMedia::Photo(m) => &m.media,
            InputMedia::Video(m) => &m.media,
            InputMedia::Animation(m) => &m.media,
            InputMedia::Audio(m) => &m.media,
            InputMedia::Document(m) => &m.media,
        }
    }

    /// The caption, its parse mode and its entities.
    pub fn caption(&self) -> (Option<&str>, Option<ParseMode>, Option<&[MessageEntity]>) {
        let (c, p, e) = match self {
            InputMedia::Photo(m) => (&m.caption, m.parse_mode, &m.caption_entities),
            InputMedia::Video(m) => (&m.caption, m.parse_mode, &m.caption_entities),
            InputMedia::Animation(m) => (&m.caption, m.parse_mode, &m.caption_entities),
            InputMedia::Audio(m) => (&m.caption, m.parse_mode, &m.caption_entities),
            InputMedia::Document(m) => (&m.caption, m.parse_mode, &m.caption_entities),
        };
        (c.as_deref(), p, e.as_deref())
    }
}

macro_rules! from_kind {
    ($($variant:ident($ty:ident)),*) => {$(
        impl From<$ty> for InputMedia {
            fn from(m: $ty) -> Self {
                InputMedia::$variant(m)
            }
        }
    )*};
}

from_kind!(
    Photo(InputMediaPhoto),
    Video(InputMediaVideo),
    Animation(InputMediaAnimation),
    Audio(InputMediaAudio),
    Document(InputMediaDocument)
);
