//! Sticker sets and mask positions (pyrofork
//! `types/messages_and_media/stickerset.py`, `mask_position.py` and
//! `enums/mask_point.py`).

use pyrorust_tl::{enums, types};

/// A sticker set (pyrofork `StickerSet`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StickerSet {
    /// The set's id.
    pub id: i64,
    /// The set's title.
    pub title: String,
    /// The set's short name, as in its t.me/addstickers link.
    pub short_name: String,
    /// How many stickers it has.
    pub count: i32,
    /// Whether it is a set of masks.
    pub masks: bool,
    /// Whether it is a set of custom emoji.
    pub emojis: bool,
}

impl StickerSet {
    /// pyrofork `StickerSet._parse`.
    pub fn from_raw(set: &enums::StickerSet) -> StickerSet {
        let enums::StickerSet::StickerSet(s) = set;
        StickerSet {
            id: s.id,
            title: s.title.clone(),
            short_name: s.short_name.clone(),
            count: s.count,
            masks: s.masks,
            emojis: s.emojis,
        }
    }
}

/// The part of the face a mask is placed on (pyrofork `enums.MaskPoint`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MaskPoint {
    /// The forehead.
    Forehead = 0,
    /// The eyes.
    Eyes = 1,
    /// The mouth.
    Mouth = 2,
    /// The chin.
    Chin = 3,
}

impl MaskPoint {
    /// The point of Telegram's number; `None` for one this version doesn't
    /// know.
    pub fn from_raw(n: i32) -> Option<MaskPoint> {
        Some(match n {
            0 => MaskPoint::Forehead,
            1 => MaskPoint::Eyes,
            2 => MaskPoint::Mouth,
            3 => MaskPoint::Chin,
            _ => return None,
        })
    }
}

/// Where a mask is placed (pyrofork `MaskPosition`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MaskPosition {
    /// The part of the face it is placed relative to.
    pub point: MaskPoint,
    /// The shift right, in widths of the mask scaled to the face.
    pub x_shift: f64,
    /// The shift down, in heights of the mask scaled to the face.
    pub y_shift: f64,
    /// The scale (2.0: double size).
    pub scale: f64,
}

impl MaskPosition {
    /// pyrofork `MaskPosition._parse`: `None` for a point this version
    /// doesn't know.
    pub fn from_raw(coords: &enums::MaskCoords) -> Option<MaskPosition> {
        let enums::MaskCoords::MaskCoords(c) = coords;
        Some(MaskPosition {
            point: MaskPoint::from_raw(c.n)?,
            x_shift: c.x,
            y_shift: c.y,
            scale: c.zoom,
        })
    }

    /// The position as Telegram takes it (pyrofork `MaskPosition.write`).
    pub fn to_raw(&self) -> enums::MaskCoords {
        types::MaskCoords {
            n: self.point as i32,
            x: self.x_shift,
            y: self.y_shift,
            zoom: self.scale,
        }
        .into()
    }
}

/// What kind of sticker a file is (pyrofork `enums.StickerFormat`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StickerFormat {
    /// A static sticker: a WEBP or PNG image.
    Static,
    /// An animated sticker: a TGS animation.
    Animated,
    /// A video sticker: a WEBM video.
    Video,
}

impl StickerFormat {
    /// The format a MIME type tells: a TGS animation or a WEBM video, else a
    /// static image (pyrofork `sticker_inputs.STICKER_FORMATS`).
    pub fn from_mime_type(mime_type: Option<&str>) -> StickerFormat {
        match mime_type {
            Some("application/x-tgsticker") => StickerFormat::Animated,
            Some("video/webm") => StickerFormat::Video,
            _ => StickerFormat::Static,
        }
    }
}
