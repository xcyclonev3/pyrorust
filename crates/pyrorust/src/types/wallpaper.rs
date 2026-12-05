//! Chat wallpapers (pyrofork `ChatWallpaper`, `Wallpaper` and
//! `WallpaperSettings`, D161).

use pyrorust_tl::{enums, types};

use super::media::document_file_name;
use crate::types::Document;

/// The settings of a wallpaper (pyrofork `WallpaperSettings`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WallpaperSettings {
    /// It is blurred.
    pub is_blur: bool,
    /// It moves with the device.
    pub is_motion: bool,
    /// The background color (RGB24).
    pub background_color: Option<i32>,
    /// The second background color of a gradient.
    pub second_background_color: Option<i32>,
    /// The third background color of a gradient.
    pub third_background_color: Option<i32>,
    /// The fourth background color of a gradient.
    pub fourth_background_color: Option<i32>,
    /// The intensity of the pattern.
    pub intensity: Option<i32>,
    /// The rotation of the gradient, in degrees.
    pub rotation: Option<i32>,
    /// The emoji of the wallpaper.
    pub emoticon: Option<String>,
}

impl WallpaperSettings {
    /// pyrofork `WallpaperSettings._parse`.
    pub fn from_raw(settings: &enums::WallPaperSettings) -> WallpaperSettings {
        let enums::WallPaperSettings::WallPaperSettings(s) = settings;
        WallpaperSettings {
            is_blur: s.blur,
            is_motion: s.motion,
            background_color: s.background_color,
            second_background_color: s.second_background_color,
            third_background_color: s.third_background_color,
            fourth_background_color: s.fourth_background_color,
            intensity: s.intensity,
            rotation: s.rotation,
            emoticon: s.emoticon.clone(),
        }
    }
}

/// A wallpaper (pyrofork `Wallpaper`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wallpaper {
    /// Its id.
    pub id: i64,
    /// Its name in links; none for a wallpaper without a file (D161).
    pub slug: Option<String>,
    /// Its file.
    pub document: Option<Document>,
    /// The current user made it.
    pub is_creator: bool,
    /// It is the default wallpaper.
    pub is_default: bool,
    /// It is a pattern.
    pub is_pattern: bool,
    /// It is dark.
    pub is_dark: bool,
    /// Its settings.
    pub settings: Option<WallpaperSettings>,
}

impl Wallpaper {
    /// pyrofork `Wallpaper._parse`; a wallpaper without a file (pyrofork
    /// fails on it) has no slug and no document (D161).
    pub fn from_raw(wallpaper: &enums::WallPaper) -> Wallpaper {
        match wallpaper {
            enums::WallPaper::WallPaper(w) => Wallpaper {
                id: w.id,
                slug: Some(w.slug.clone()),
                document: match &w.document {
                    enums::Document::Document(doc) => {
                        Some(Document::from_document(doc, document_file_name(doc)))
                    }
                    enums::Document::DocumentEmpty(_) => None,
                },
                is_creator: w.creator,
                is_default: w.default,
                is_pattern: w.pattern,
                is_dark: w.dark,
                settings: w.settings.as_ref().map(WallpaperSettings::from_raw),
            },
            enums::WallPaper::WallPaperNoFile(w) => Wallpaper {
                id: w.id,
                slug: None,
                document: None,
                is_creator: false,
                is_default: w.default,
                is_pattern: false,
                is_dark: w.dark,
                settings: w.settings.as_ref().map(WallpaperSettings::from_raw),
            },
        }
    }
}

/// The chat's wallpaper changed (pyrofork `ChatWallpaper`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatWallpaper {
    /// The wallpaper.
    pub wallpaper: Wallpaper,
    /// It is the wallpaper the other user already set.
    pub is_same: bool,
    /// It was set for both users.
    pub is_both: bool,
}

impl ChatWallpaper {
    /// pyrofork `ChatWallpaper._parse`, with the flags it means to read (it
    /// asks the action for `is_same` and `is_both`, which it hasn't: D161).
    pub fn from_raw(action: &types::MessageActionSetChatWallPaper) -> ChatWallpaper {
        ChatWallpaper {
            wallpaper: Wallpaper::from_raw(&action.wallpaper),
            is_same: action.same,
            is_both: action.for_both,
        }
    }
}
