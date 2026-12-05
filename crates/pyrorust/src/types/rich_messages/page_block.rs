//! The blocks of rich messages (pyrofork `types/rich_messages/page_block.py`,
//! `page_block_caption.py`, `page_block_list_item.py`,
//! `page_block_related_article.py` and `page_block_table_cell.py`).

use std::collections::HashMap;

use pyrorust_tl::enums;

use super::rich_text::{collect_text_anchors, is_empty_raw, parse_optional, ParseContext};
use super::{InlineButton, RichText};
use crate::types::media::document_file_name;
use crate::types::{
    Animation, Audio, Chat, Document, DocumentMedia, Location, Photo, Video, Voice,
};

/// The horizontal alignment of a table cell or a row of buttons (pyrofork
/// `enums.PageBlockHorizontalAlignment`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PageBlockHorizontalAlignment {
    /// Left.
    Left,
    /// Centered.
    Center,
    /// Right.
    Right,
}

/// The vertical alignment of a table cell (pyrofork
/// `enums.PageBlockVerticalAlignment`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PageBlockVerticalAlignment {
    /// Top.
    Top,
    /// Middle.
    Middle,
    /// Bottom.
    Bottom,
}

/// The caption of a block (pyrofork `PageBlockCaption`).
#[derive(Debug, Clone, PartialEq)]
pub struct PageBlockCaption {
    /// The caption.
    pub text: RichText,
    /// Its credit.
    pub credit: Option<RichText>,
}

impl PageBlockCaption {
    /// pyrofork `PageBlockCaption._parse`: `None` when both are empty.
    pub(crate) fn parse(
        caption: &enums::PageCaption,
        cx: &ParseContext<'_>,
    ) -> Option<PageBlockCaption> {
        let enums::PageCaption::PageCaption(c) = caption;
        if is_empty_raw(&c.text) && is_empty_raw(&c.credit) {
            return None;
        }
        Some(PageBlockCaption {
            text: RichText::parse(&c.text, cx),
            credit: parse_optional(&c.credit, cx),
        })
    }
}

/// An item of a [`PageBlock::List`] (pyrofork `PageBlockListItem`).
#[derive(Debug, Clone, PartialEq)]
pub struct PageBlockListItem {
    /// Its label: a bullet, or a number or letter with a dot.
    pub label: String,
    /// Its content.
    pub blocks: Vec<PageBlock>,
    /// Whether it has a checkbox.
    pub has_checkbox: bool,
    /// Whether its checkbox is checked.
    pub is_checked: bool,
    /// Its number in an ordered list (0 in other lists).
    pub value: i64,
    /// The numbering of an ordered list: "a", "A", "i", "I" or "1" (empty
    /// in other lists; pyrofork `type`).
    pub kind: String,
}

/// An article of a [`PageBlock::RelatedArticles`] (pyrofork
/// `PageBlockRelatedArticle`).
#[derive(Debug, Clone, PartialEq)]
pub struct PageBlockRelatedArticle {
    /// Its URL.
    pub url: String,
    /// Its title.
    pub title: Option<String>,
    /// Its description.
    pub description: Option<String>,
    /// Its photo.
    pub photo: Option<Photo>,
    /// Its author.
    pub author: Option<String>,
    /// When it was published (unix time).
    pub publish_date: Option<i32>,
}

/// A cell of a [`PageBlock::Table`] (pyrofork `PageBlockTableCell`).
#[derive(Debug, Clone, PartialEq)]
pub struct PageBlockTableCell {
    /// Its text.
    pub text: Option<RichText>,
    /// Whether it is a header cell.
    pub is_header: bool,
    /// How many columns it spans.
    pub colspan: i32,
    /// How many rows it spans.
    pub rowspan: i32,
    /// Its horizontal alignment.
    pub align: PageBlockHorizontalAlignment,
    /// Its vertical alignment.
    pub valign: PageBlockVerticalAlignment,
}

impl PageBlockTableCell {
    /// pyrofork `PageBlockTableCell._parse`.
    fn parse(cell: &enums::PageTableCell, cx: &ParseContext<'_>) -> PageBlockTableCell {
        let enums::PageTableCell::PageTableCell(c) = cell;
        let align = if c.align_center {
            PageBlockHorizontalAlignment::Center
        } else if c.align_right {
            PageBlockHorizontalAlignment::Right
        } else {
            PageBlockHorizontalAlignment::Left
        };
        let valign = if c.valign_middle {
            PageBlockVerticalAlignment::Middle
        } else if c.valign_bottom {
            PageBlockVerticalAlignment::Bottom
        } else {
            PageBlockVerticalAlignment::Top
        };
        PageBlockTableCell {
            text: c.text.as_ref().and_then(|t| parse_optional(t, cx)),
            is_header: c.header,
            colspan: c.colspan.unwrap_or(0).max(1),
            rowspan: c.rowspan.unwrap_or(0).max(1),
            align,
            valign,
        }
    }
}

/// A block of a rich message (pyrofork `PageBlock` and its subclasses, one
/// variant each, named without the `PageBlock` prefix).
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum PageBlock {
    /// The title.
    Title {
        /// The title.
        title: RichText,
    },
    /// The subtitle.
    Subtitle {
        /// The subtitle.
        subtitle: RichText,
    },
    /// The author and publish date.
    AuthorDate {
        /// The author.
        author: RichText,
        /// When it was published (unix time).
        publish_date: Option<i32>,
    },
    /// A header.
    Header {
        /// The header.
        header: RichText,
    },
    /// A subheader.
    Subheader {
        /// The subheader.
        subheader: RichText,
    },
    /// A section heading.
    SectionHeading {
        /// The heading.
        text: RichText,
        /// Its level, 1 to 6.
        size: i32,
    },
    /// A kicker.
    Kicker {
        /// The kicker.
        kicker: RichText,
    },
    /// A paragraph.
    Paragraph {
        /// The text.
        text: RichText,
    },
    /// A preformatted text.
    Preformatted {
        /// The text.
        text: RichText,
        /// Its programming language.
        language: String,
    },
    /// A footer.
    Footer {
        /// The footer.
        footer: RichText,
    },
    /// The reasoning of an AI.
    Thinking {
        /// The text.
        text: RichText,
    },
    /// A divider.
    Divider,
    /// A formula.
    MathematicalExpression {
        /// Its source.
        expression: String,
    },
    /// A point that links can point to.
    Anchor {
        /// Its name.
        name: String,
    },
    /// A list.
    List {
        /// Its items.
        items: Vec<PageBlockListItem>,
    },
    /// A quote.
    BlockQuote {
        /// Its content.
        blocks: Vec<PageBlock>,
        /// Its credit.
        credit: Option<RichText>,
    },
    /// A quote shown collapsed.
    ExpandableBlockQuote {
        /// Its content.
        blocks: Vec<PageBlock>,
        /// Its text, for a quote of one text.
        text: Option<RichText>,
        /// Its credit.
        credit: Option<RichText>,
    },
    /// A pull quote.
    PullQuote {
        /// The text.
        text: RichText,
        /// Its credit.
        credit: Option<RichText>,
    },
    /// An animation.
    Animation {
        /// The animation.
        animation: Option<Box<Animation>>,
        /// Its caption.
        caption: Option<PageBlockCaption>,
        /// Whether it plays by itself.
        need_autoplay: bool,
        /// Whether it is covered by a spoiler.
        has_spoiler: bool,
    },
    /// An audio file.
    Audio {
        /// The audio file, when it came along.
        audio: Option<Box<Audio>>,
        /// Its caption.
        caption: Option<PageBlockCaption>,
    },
    /// A file.
    Document {
        /// The file.
        document: Box<Document>,
        /// Its caption.
        caption: Option<PageBlockCaption>,
    },
    /// A photo.
    Photo {
        /// The photo, when it came along.
        photo: Option<Box<Photo>>,
        /// Its caption.
        caption: Option<PageBlockCaption>,
        /// The URL it opens.
        url: Option<String>,
        /// Whether it is covered by a spoiler.
        has_spoiler: bool,
    },
    /// A video.
    Video {
        /// The video, when it came along.
        video: Option<Box<Video>>,
        /// Its caption.
        caption: Option<PageBlockCaption>,
        /// Whether it plays by itself.
        need_autoplay: bool,
        /// Whether it loops.
        is_looped: bool,
        /// Whether it is covered by a spoiler.
        has_spoiler: bool,
    },
    /// A voice note.
    VoiceNote {
        /// The voice note.
        voice_note: Box<Voice>,
        /// Its caption.
        caption: Option<PageBlockCaption>,
    },
    /// A cover.
    Cover {
        /// The block shown as cover.
        cover: Box<PageBlock>,
    },
    /// An embedded page.
    Embedded {
        /// Its URL.
        url: Option<String>,
        /// Its HTML.
        html: Option<String>,
        /// Its poster.
        poster_photo: Option<Box<Photo>>,
        /// Its width.
        width: Option<i32>,
        /// Its height.
        height: Option<i32>,
        /// Its caption.
        caption: Option<PageBlockCaption>,
        /// Whether it takes the full width.
        is_full_width: bool,
        /// Whether it scrolls.
        allow_scrolling: bool,
    },
    /// An embedded post.
    EmbeddedPost {
        /// Its URL.
        url: String,
        /// Its author.
        author: String,
        /// The author's photo.
        author_photo: Option<Box<Photo>>,
        /// When it was posted (unix time).
        date: Option<i32>,
        /// Its content.
        blocks: Vec<PageBlock>,
        /// Its caption.
        caption: Option<PageBlockCaption>,
    },
    /// A collage.
    Collage {
        /// Its items.
        blocks: Vec<PageBlock>,
        /// Its caption.
        caption: Option<PageBlockCaption>,
    },
    /// A slideshow.
    Slideshow {
        /// Its slides.
        blocks: Vec<PageBlock>,
        /// Its caption.
        caption: Option<PageBlockCaption>,
    },
    /// A link to a chat.
    ChatLink {
        /// The chat.
        chat: Option<Box<Chat>>,
    },
    /// A table.
    Table {
        /// Its caption.
        caption: Option<RichText>,
        /// Its rows of cells.
        cells: Vec<Vec<PageBlockTableCell>>,
        /// Whether it has borders.
        is_bordered: bool,
        /// Whether its rows are striped.
        is_striped: bool,
        /// Whether it is compact.
        is_compact: bool,
    },
    /// A collapsible section.
    Details {
        /// Its header.
        header: RichText,
        /// Its content.
        blocks: Vec<PageBlock>,
        /// Whether it is open.
        is_open: bool,
    },
    /// Related articles.
    RelatedArticles {
        /// The header.
        header: RichText,
        /// The articles.
        articles: Vec<PageBlockRelatedArticle>,
    },
    /// A map.
    Map {
        /// The point shown (none for an empty point).
        location: Option<Location>,
        /// The zoom.
        zoom: i32,
        /// The width.
        width: i32,
        /// The height.
        height: i32,
        /// Its caption.
        caption: Option<PageBlockCaption>,
    },
    /// A row of buttons.
    ButtonRow {
        /// The buttons.
        buttons: Vec<InlineButton>,
        /// Their alignment.
        align: Option<PageBlockHorizontalAlignment>,
    },
    /// A block that can't be shown.
    Unsupported,
}

/// pyrofork `get_ordered_list_type`.
fn ordered_list_type(kind: Option<&str>) -> String {
    match kind {
        Some(k) if k.chars().count() == 1 && "aAiI1".contains(k) => k.to_owned(),
        _ => "1".to_owned(),
    }
}

/// pyrofork `get_ordered_list_label`.
pub(crate) fn ordered_list_label(number: i64, kind: &str) -> String {
    if (kind == "a" || kind == "A") && number > 0 {
        let mut number = number;
        let mut result = Vec::new();
        while number > 0 {
            number -= 1;
            result.push(b'A' + (number % 26) as u8);
            number /= 26;
        }
        result.reverse();
        let result = String::from_utf8(result).unwrap_or_default();
        let result = if kind == "a" {
            result.to_lowercase()
        } else {
            result
        };
        return result + ".";
    }
    if (kind == "i" || kind == "I") && 0 < number && number < 4000 {
        let mut number = number;
        let mut result = String::new();
        for (value, numeral) in [
            (1000, "M"),
            (900, "CM"),
            (500, "D"),
            (400, "CD"),
            (100, "C"),
            (90, "XC"),
            (50, "L"),
            (40, "XL"),
            (10, "X"),
            (9, "IX"),
            (5, "V"),
            (4, "IV"),
            (1, "I"),
        ] {
            while number >= value {
                result += numeral;
                number -= value;
            }
        }
        let result = if kind == "i" {
            result.to_lowercase()
        } else {
            result
        };
        return result + ".";
    }
    format!("{number}.")
}

/// pyrofork `collect_anchors` for blocks: their anchors in the order
/// pyrofork walks the raw objects (the first one of a name wins).
pub(crate) fn collect_block_anchors(
    blocks: &[enums::PageBlock],
    anchors: &mut HashMap<String, bool>,
) {
    for block in blocks {
        collect_anchors(block, anchors);
    }
}

fn collect_caption_anchors(caption: &enums::PageCaption, anchors: &mut HashMap<String, bool>) {
    let enums::PageCaption::PageCaption(c) = caption;
    collect_text_anchors(&c.text, anchors);
    collect_text_anchors(&c.credit, anchors);
}

fn collect_anchors(block: &enums::PageBlock, anchors: &mut HashMap<String, bool>) {
    use enums::PageBlock as B;
    let text = |t: &enums::RichText, a: &mut HashMap<String, bool>| collect_text_anchors(t, a);
    match block {
        B::PageBlockAnchor(b) => {
            anchors.entry(b.name.clone()).or_insert(false);
        }
        B::PageBlockTitle(b) => text(&b.text, anchors),
        B::PageBlockSubtitle(b) => text(&b.text, anchors),
        B::PageBlockAuthorDate(b) => text(&b.author, anchors),
        B::PageBlockHeader(b) => text(&b.text, anchors),
        B::PageBlockSubheader(b) => text(&b.text, anchors),
        B::PageBlockParagraph(b) => text(&b.text, anchors),
        B::PageBlockPreformatted(b) => text(&b.text, anchors),
        B::PageBlockFooter(b) => text(&b.text, anchors),
        B::PageBlockKicker(b) => text(&b.text, anchors),
        B::PageBlockThinking(b) => text(&b.text, anchors),
        B::PageBlockHeading1(b) => text(&b.text, anchors),
        B::PageBlockHeading2(b) => text(&b.text, anchors),
        B::PageBlockHeading3(b) => text(&b.text, anchors),
        B::PageBlockHeading4(b) => text(&b.text, anchors),
        B::PageBlockHeading5(b) => text(&b.text, anchors),
        B::PageBlockHeading6(b) => text(&b.text, anchors),
        B::PageBlockList(b) => {
            for item in &b.items {
                match item {
                    enums::PageListItem::PageListItemText(i) => text(&i.text, anchors),
                    enums::PageListItem::PageListItemBlocks(i) => {
                        collect_block_anchors(&i.blocks, anchors)
                    }
                }
            }
        }
        B::PageBlockOrderedList(b) => {
            for item in &b.items {
                match item {
                    enums::PageListOrderedItem::PageListOrderedItemText(i) => {
                        text(&i.text, anchors)
                    }
                    enums::PageListOrderedItem::PageListOrderedItemBlocks(i) => {
                        collect_block_anchors(&i.blocks, anchors)
                    }
                }
            }
        }
        B::PageBlockBlockquote(b) => {
            text(&b.text, anchors);
            text(&b.caption, anchors);
        }
        B::PageBlockBlockquoteBlocks(b) => {
            collect_block_anchors(&b.blocks, anchors);
            text(&b.caption, anchors);
        }
        B::PageBlockPullquote(b) => {
            text(&b.text, anchors);
            text(&b.caption, anchors);
        }
        B::PageBlockPhoto(b) => collect_caption_anchors(&b.caption, anchors),
        B::PageBlockVideo(b) => collect_caption_anchors(&b.caption, anchors),
        B::PageBlockAudio(b) => collect_caption_anchors(&b.caption, anchors),
        B::PageBlockDocument(b) => collect_caption_anchors(&b.caption, anchors),
        B::PageBlockEmbed(b) => collect_caption_anchors(&b.caption, anchors),
        B::PageBlockMap(b) => collect_caption_anchors(&b.caption, anchors),
        B::InputPageBlockMap(b) => collect_caption_anchors(&b.caption, anchors),
        B::PageBlockCover(b) => collect_anchors(&b.cover, anchors),
        B::PageBlockEmbedPost(b) => {
            collect_block_anchors(&b.blocks, anchors);
            collect_caption_anchors(&b.caption, anchors);
        }
        B::PageBlockCollage(b) => {
            collect_block_anchors(&b.items, anchors);
            collect_caption_anchors(&b.caption, anchors);
        }
        B::PageBlockSlideshow(b) => {
            collect_block_anchors(&b.items, anchors);
            collect_caption_anchors(&b.caption, anchors);
        }
        B::PageBlockTable(b) => {
            text(&b.title, anchors);
            for enums::PageTableRow::PageTableRow(row) in &b.rows {
                for enums::PageTableCell::PageTableCell(cell) in &row.cells {
                    if let Some(t) = &cell.text {
                        text(t, anchors);
                    }
                }
            }
        }
        B::PageBlockDetails(b) => {
            collect_block_anchors(&b.blocks, anchors);
            text(&b.title, anchors);
        }
        B::PageBlockRelatedArticles(b) => text(&b.title, anchors),
        B::PageBlockButtonRow(b) => {
            for enums::PageButton::PageButton(button) in &b.buttons {
                text(&button.text, anchors);
            }
        }
        B::PageBlockUnsupported | B::PageBlockDivider | B::PageBlockMath(_) => {}
        B::PageBlockChannel(_) => {}
    }
}

impl PageBlock {
    /// pyrofork `PageBlock._parse_blocks`.
    pub(crate) fn parse_all(blocks: &[enums::PageBlock], cx: &ParseContext<'_>) -> Vec<PageBlock> {
        blocks.iter().map(|b| Self::parse(b, cx)).collect()
    }

    /// pyrofork `PageBlock._parse`.
    pub(crate) fn parse(block: &enums::PageBlock, cx: &ParseContext<'_>) -> PageBlock {
        use enums::PageBlock as B;
        let text = |t: &enums::RichText| RichText::parse(t, cx);
        let caption = |c: &enums::PageCaption| PageBlockCaption::parse(c, cx);
        let credit = |t: &enums::RichText| parse_optional(t, cx);
        let blocks = |b: &[enums::PageBlock]| Self::parse_all(b, cx);
        let photo = |id: i64| {
            (id != 0)
                .then(|| cx.photos.get(&id))
                .flatten()
                .and_then(|p| Photo::from_raw(p, None))
                .map(Box::new)
        };
        let document = |id: i64| {
            cx.documents
                .get(&id)
                .map(|d| DocumentMedia::from_rich_document(d))
        };
        let date = |t: i32| (t != 0).then_some(t);
        let heading = |t: &enums::RichText, size| PageBlock::SectionHeading {
            text: text(t),
            size,
        };
        match block {
            B::PageBlockTitle(b) => PageBlock::Title {
                title: text(&b.text),
            },
            B::PageBlockSubtitle(b) => PageBlock::Subtitle {
                subtitle: text(&b.text),
            },
            B::PageBlockHeader(b) => PageBlock::Header {
                header: text(&b.text),
            },
            B::PageBlockSubheader(b) => PageBlock::Subheader {
                subheader: text(&b.text),
            },
            B::PageBlockKicker(b) => PageBlock::Kicker {
                kicker: text(&b.text),
            },
            B::PageBlockParagraph(b) => PageBlock::Paragraph {
                text: text(&b.text),
            },
            B::PageBlockFooter(b) => PageBlock::Footer {
                footer: text(&b.text),
            },
            B::PageBlockThinking(b) => PageBlock::Thinking {
                text: text(&b.text),
            },
            B::PageBlockHeading1(b) => heading(&b.text, 1),
            B::PageBlockHeading2(b) => heading(&b.text, 2),
            B::PageBlockHeading3(b) => heading(&b.text, 3),
            B::PageBlockHeading4(b) => heading(&b.text, 4),
            B::PageBlockHeading5(b) => heading(&b.text, 5),
            B::PageBlockHeading6(b) => heading(&b.text, 6),
            B::PageBlockAuthorDate(b) => PageBlock::AuthorDate {
                author: text(&b.author),
                publish_date: date(b.published_date),
            },
            B::PageBlockPreformatted(b) => PageBlock::Preformatted {
                text: text(&b.text),
                language: b.language.clone(),
            },
            B::PageBlockDivider => PageBlock::Divider,
            B::PageBlockMath(b) => PageBlock::MathematicalExpression {
                expression: b.source.clone(),
            },
            B::PageBlockAnchor(b) => PageBlock::Anchor {
                name: b.name.clone(),
            },
            B::PageBlockList(b) => PageBlock::List {
                items: b
                    .items
                    .iter()
                    .map(|item| {
                        let (checkbox, checked, content) = match item {
                            enums::PageListItem::PageListItemText(i) => (
                                i.checkbox,
                                i.checked,
                                vec![PageBlock::Paragraph {
                                    text: text(&i.text),
                                }],
                            ),
                            enums::PageListItem::PageListItemBlocks(i) => {
                                (i.checkbox, i.checked, blocks(&i.blocks))
                            }
                        };
                        PageBlockListItem {
                            label: "•".to_owned(),
                            blocks: non_empty(content),
                            has_checkbox: checkbox,
                            is_checked: checkbox && checked,
                            value: 0,
                            kind: String::new(),
                        }
                    })
                    .collect(),
            },
            B::PageBlockOrderedList(b) => {
                let mut next_value = i64::from(b.start.unwrap_or(1));
                let base_type = ordered_list_type(b.r#type.as_deref());
                let mut items = Vec::with_capacity(b.items.len());
                for item in &b.items {
                    use enums::PageListOrderedItem as I;
                    let (checkbox, checked, num, value, kind, content) = match item {
                        I::PageListOrderedItemText(i) => (
                            i.checkbox,
                            i.checked,
                            &i.num,
                            i.value,
                            &i.r#type,
                            vec![PageBlock::Paragraph {
                                text: text(&i.text),
                            }],
                        ),
                        I::PageListOrderedItemBlocks(i) => (
                            i.checkbox,
                            i.checked,
                            &i.num,
                            i.value,
                            &i.r#type,
                            blocks(&i.blocks),
                        ),
                    };
                    let value = value.map_or(next_value, i64::from);
                    let kind = match kind.as_deref() {
                        Some(k) if !k.is_empty() => ordered_list_type(Some(k)),
                        _ => base_type.clone(),
                    };
                    // As TDLib: the number followed by one dot.
                    let label = match num.as_deref() {
                        Some(n) if !n.is_empty() => {
                            if n.ends_with('.') {
                                n.to_owned()
                            } else {
                                format!("{n}.")
                            }
                        }
                        _ => ordered_list_label(value, &kind),
                    };
                    items.push(PageBlockListItem {
                        label,
                        blocks: non_empty(content),
                        has_checkbox: checkbox,
                        is_checked: checkbox && checked,
                        value,
                        kind,
                    });
                    next_value = value + if b.reversed { -1 } else { 1 };
                }
                PageBlock::List { items }
            }
            B::PageBlockBlockquote(b) => {
                let quote = text(&b.text);
                if b.collapsed {
                    PageBlock::ExpandableBlockQuote {
                        blocks: vec![PageBlock::Paragraph {
                            text: quote.clone(),
                        }],
                        text: Some(quote),
                        credit: credit(&b.caption),
                    }
                } else {
                    PageBlock::BlockQuote {
                        blocks: vec![PageBlock::Paragraph { text: quote }],
                        credit: credit(&b.caption),
                    }
                }
            }
            B::PageBlockBlockquoteBlocks(b) if b.collapsed => PageBlock::ExpandableBlockQuote {
                blocks: blocks(&b.blocks),
                text: None,
                credit: credit(&b.caption),
            },
            B::PageBlockBlockquoteBlocks(b) => PageBlock::BlockQuote {
                blocks: blocks(&b.blocks),
                credit: credit(&b.caption),
            },
            B::PageBlockPullquote(b) => PageBlock::PullQuote {
                text: text(&b.text),
                credit: credit(&b.caption),
            },
            B::PageBlockPhoto(b) => PageBlock::Photo {
                photo: photo(b.photo_id),
                caption: caption(&b.caption),
                url: b.url.clone(),
                has_spoiler: b.spoiler,
            },
            B::PageBlockVideo(b) => match document(b.video_id) {
                Some(DocumentMedia::Animation(a)) => PageBlock::Animation {
                    animation: Some(Box::new(a)),
                    caption: caption(&b.caption),
                    need_autoplay: b.autoplay,
                    has_spoiler: b.spoiler,
                },
                media => PageBlock::Video {
                    video: match media {
                        Some(DocumentMedia::Video(v)) => Some(Box::new(v)),
                        _ => None,
                    },
                    caption: caption(&b.caption),
                    need_autoplay: b.autoplay,
                    is_looped: b.r#loop,
                    has_spoiler: b.spoiler,
                },
            },
            B::PageBlockAudio(b) => match document(b.audio_id) {
                Some(DocumentMedia::Voice(v)) => PageBlock::VoiceNote {
                    voice_note: Box::new(v),
                    caption: caption(&b.caption),
                },
                media => PageBlock::Audio {
                    audio: match media {
                        Some(DocumentMedia::Audio(a)) => Some(Box::new(a)),
                        _ => None,
                    },
                    caption: caption(&b.caption),
                },
            },
            B::PageBlockDocument(b) => match cx.documents.get(&b.document_id) {
                Some(d) => PageBlock::Document {
                    document: Box::new(Document::from_document(d, document_file_name(d))),
                    caption: caption(&b.caption),
                },
                None => PageBlock::Unsupported,
            },
            B::PageBlockCover(b) => PageBlock::Cover {
                cover: Box::new(Self::parse(&b.cover, cx)),
            },
            B::PageBlockEmbed(b) => PageBlock::Embedded {
                url: b.url.clone(),
                html: b.html.clone(),
                poster_photo: b.poster_photo_id.and_then(photo),
                width: b.w,
                height: b.h,
                caption: caption(&b.caption),
                is_full_width: b.full_width,
                allow_scrolling: b.allow_scrolling,
            },
            B::PageBlockEmbedPost(b) => PageBlock::EmbeddedPost {
                url: b.url.clone(),
                author: b.author.clone(),
                author_photo: photo(b.author_photo_id),
                date: date(b.date),
                blocks: blocks(&b.blocks),
                caption: caption(&b.caption),
            },
            B::PageBlockCollage(b) => PageBlock::Collage {
                blocks: blocks(&b.items),
                caption: caption(&b.caption),
            },
            B::PageBlockSlideshow(b) => PageBlock::Slideshow {
                blocks: blocks(&b.items),
                caption: caption(&b.caption),
            },
            B::PageBlockChannel(b) => PageBlock::ChatLink {
                chat: Chat::from_raw(&b.channel).map(Box::new),
            },
            B::PageBlockTable(b) => PageBlock::Table {
                caption: credit(&b.title),
                cells: b
                    .rows
                    .iter()
                    .map(|enums::PageTableRow::PageTableRow(row)| {
                        row.cells
                            .iter()
                            .map(|c| PageBlockTableCell::parse(c, cx))
                            .collect()
                    })
                    .collect(),
                is_bordered: b.bordered,
                is_striped: b.striped,
                is_compact: b.compact,
            },
            B::PageBlockDetails(b) => PageBlock::Details {
                header: text(&b.title),
                blocks: blocks(&b.blocks),
                is_open: b.open,
            },
            B::PageBlockRelatedArticles(b) => PageBlock::RelatedArticles {
                header: text(&b.title),
                articles: b
                    .articles
                    .iter()
                    .map(|enums::PageRelatedArticle::PageRelatedArticle(a)| {
                        PageBlockRelatedArticle {
                            url: a.url.clone(),
                            title: a.title.clone(),
                            description: a.description.clone(),
                            photo: a.photo_id.and_then(photo).map(|p| *p),
                            author: a.author.clone(),
                            publish_date: a.published_date.and_then(date),
                        }
                    })
                    .collect(),
            },
            B::PageBlockMap(b) => PageBlock::Map {
                location: Location::from_raw(&b.geo, None),
                zoom: b.zoom,
                width: b.w,
                height: b.h,
                caption: caption(&b.caption),
            },
            B::PageBlockButtonRow(b) => PageBlock::ButtonRow {
                buttons: b
                    .buttons
                    .iter()
                    .map(|enums::PageButton::PageButton(button)| {
                        InlineButton::parse(&button.text, &button.r#type, button.style.as_ref(), cx)
                    })
                    .collect(),
                align: if b.align_left {
                    Some(PageBlockHorizontalAlignment::Left)
                } else if b.align_center {
                    Some(PageBlockHorizontalAlignment::Center)
                } else if b.align_right {
                    Some(PageBlockHorizontalAlignment::Right)
                } else {
                    None
                },
            },
            // Input-only blocks never come from Telegram (pyrofork: unknown).
            B::PageBlockUnsupported | B::InputPageBlockMap(_) => PageBlock::Unsupported,
        }
    }
}

/// An item without blocks gets an empty paragraph (pyrofork's `or [...]`).
fn non_empty(blocks: Vec<PageBlock>) -> Vec<PageBlock> {
    if blocks.is_empty() {
        vec![PageBlock::Paragraph {
            text: RichText::Plain(String::new()),
        }]
    } else {
        blocks
    }
}
