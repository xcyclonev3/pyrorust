//! Rich messages: as received, and to send.

mod copy;
mod input;
mod page_block;
mod plain;
mod rich_text;

use std::collections::HashMap;

use pyrorust_tl::{enums, types};

pub(crate) use copy::RichMessageCopy;
pub(crate) use input::{input_user, upload_input_media};
pub use input::{
    InputPageBlock, InputPageBlockListItem, InputRichMessage, InputRichMessageMedia, RichMedia,
    RichMessageSource,
};
pub use page_block::{
    PageBlock, PageBlockCaption, PageBlockHorizontalAlignment, PageBlockListItem,
    PageBlockRelatedArticle, PageBlockTableCell, PageBlockVerticalAlignment,
};
pub use rich_text::{InlineButton, RichText};

/// A message with rich formatting: headings, lists, tables, quotes, media, formulas, buttons and
/// more.
#[derive(Debug, Clone, PartialEq)]
pub struct RichMessage {
    /// Its content.
    pub blocks: Vec<PageBlock>,
    /// Whether it is shown from right to left.
    pub is_rtl: bool,
    /// Whether it is complete; when not, `get_full_rich_message` reads it
    /// all.
    pub is_full: bool,
    /// The rich message as received, sent again when the message is copied.
    pub(crate) raw: Option<Box<types::RichMessage>>,
}

impl RichMessage {
    /// Its plain text as received: every plain piece of text in the order of the raw objects, the pieces of one concatenated
    /// text joined directly and every other neighbour on its own line (a code in a paragraph stays in one piece). `None` for a
    /// rich message that was not received (built locally, no raw form).
    pub fn plain_text(&self) -> Option<String> {
        self.raw.as_ref().map(|r| plain::blocks(&r.blocks))
    }

    /// A rich message without blocks.
    pub(crate) fn empty() -> RichMessage {
        RichMessage {
            blocks: Vec::new(),
            is_rtl: false,
            is_full: true,
            raw: None,
        }
    }

    /// Parses a raw `RichMessage`.
    pub fn from_raw(rich_message: &enums::RichMessage) -> RichMessage {
        let enums::RichMessage::RichMessage(r) = rich_message;
        // Links to "#name" open the anchor or the reference with that name;
        // "#" brings back to the top.
        let mut anchors = HashMap::from([(String::new(), false)]);
        page_block::collect_block_anchors(&r.blocks, &mut anchors);
        let cx = rich_text::ParseContext {
            photos: r
                .photos
                .iter()
                .filter_map(|p| match p {
                    enums::Photo::Photo(photo) => Some((photo.id, p)),
                    enums::Photo::PhotoEmpty(_) => None,
                })
                .collect(),
            documents: r
                .documents
                .iter()
                .filter_map(|d| match d {
                    enums::Document::Document(doc) => Some((doc.id, doc.as_ref())),
                    enums::Document::DocumentEmpty(_) => None,
                })
                .collect(),
            anchors,
        };
        RichMessage {
            blocks: PageBlock::parse_all(&r.blocks, &cx),
            is_rtl: r.rtl,
            is_full: !r.part,
            raw: Some(r.clone()),
        }
    }
}
