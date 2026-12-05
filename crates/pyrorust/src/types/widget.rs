//! HTML widgets (pyrofork `types/messages_and_media/widget.py`).

use std::io::Read;

use pyrorust_tl::types;

/// The biggest HTML of a widget, decompressed (pyrofork
/// `MAX_WIDGET_HTML_SIZE`).
pub const MAX_WIDGET_HTML_SIZE: usize = 1 << 20;

/// The HTML of a widget, sent compressed with gzip or zlib, as TDLib reads
/// it: `None` if it isn't valid UTF-8, is cut short or decompresses to more
/// than [`MAX_WIDGET_HTML_SIZE`] bytes (pyrofork `decompress_widget_html`).
/// Bytes after a gzip stream are left alone, as Python's zlib does.
pub fn decompress_widget_html(payload: &[u8]) -> Option<String> {
    let html = if payload.starts_with(&[0x1f, 0x8b]) {
        // The decoder checks the CRC and length that end the stream.
        let mut html = Vec::new();
        flate2::read::GzDecoder::new(payload)
            .take(MAX_WIDGET_HTML_SIZE as u64 + 1)
            .read_to_end(&mut html)
            .ok()?;
        html
    } else {
        inflate_zlib(payload)?
    };
    if html.len() > MAX_WIDGET_HTML_SIZE {
        return None;
    }
    String::from_utf8(html).ok()
}

/// A zlib stream, up to one byte more than [`MAX_WIDGET_HTML_SIZE`]; `None`
/// if it is invalid or doesn't end.
fn inflate_zlib(payload: &[u8]) -> Option<Vec<u8>> {
    let limit = MAX_WIDGET_HTML_SIZE + 1;
    let mut decoder = flate2::Decompress::new(true);
    let mut html = Vec::new();
    loop {
        if html.len() == html.capacity() {
            html.reserve(html.capacity().max(1024).min(limit - html.len()));
        }
        let (read, written) = (decoder.total_in(), decoder.total_out());
        let input = payload.get(usize::try_from(read).ok()?..)?;
        let status = decoder
            .decompress_vec(input, &mut html, flate2::FlushDecompress::None)
            .ok()?;
        // Too big is told by the length.
        if status == flate2::Status::StreamEnd || html.len() >= limit {
            return Some(html);
        }
        if decoder.total_in() == read && decoder.total_out() == written {
            // Cut short.
            return None;
        }
    }
}

/// An HTML widget (pyrofork `Widget`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Widget {
    /// Its HTML.
    pub html: String,
    /// The id of a shared widget.
    pub id: Option<i64>,
    /// Its width (`None`: Telegram's default).
    pub width: Option<i32>,
    /// Its height (`None`: Telegram's default).
    pub height: Option<i32>,
    /// The data every user sees.
    pub public_data: Option<String>,
    /// The data of this chat.
    pub chat_data: Option<String>,
    /// Whether it can send queries to the bot.
    pub can_send_queries: Option<bool>,
    /// Whether it is a copy.
    pub is_copy: Option<bool>,
}

impl Widget {
    /// pyrofork `Widget._parse`: `None` (with a warning) when its HTML can't
    /// be read.
    pub fn from_raw(widget: &types::MessageMediaWidget) -> Option<Widget> {
        let Some(html) = decompress_widget_html(&widget.payload) else {
            tracing::warn!("A widget with an invalid HTML payload is left out");
            return None;
        };
        Some(Widget {
            html,
            id: widget.widget_id,
            width: Some(widget.width).filter(|w| *w > 0),
            height: Some(widget.height).filter(|h| *h > 0),
            public_data: widget.public_data.clone(),
            chat_data: widget.chat_data.clone(),
            can_send_queries: widget.can_query.then_some(true),
            is_copy: widget.is_copy.then_some(true),
        })
    }
}
