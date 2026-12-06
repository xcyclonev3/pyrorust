//! The plain text of a received rich message: every `textPlain` in the order of the raw objects. The pieces of one `textConcat`
//! are joined without a separator, every other neighbour by a newline, and empty pieces are left out, so a code written in one
//! paragraph stays in one piece and never sticks to the word of the next block.

use pyrorust_tl::enums;

use super::rich_text::inner;

/// Non-empty pieces joined by newlines.
fn lines(pieces: impl IntoIterator<Item = String>) -> String {
    pieces
        .into_iter()
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

pub(crate) fn text(t: &enums::RichText) -> String {
    use enums::RichText as R;
    match t {
        R::TextPlain(t) => t.text.clone(),
        R::TextConcat(t) => t.texts.iter().map(text).collect(),
        R::TextDiff(t) => lines([text(&t.text), text(&t.old_text)]),
        other => inner(other).map(text).unwrap_or_default(),
    }
}

fn caption(c: &enums::PageCaption) -> String {
    let enums::PageCaption::PageCaption(c) = c;
    lines([text(&c.text), text(&c.credit)])
}

pub(crate) fn blocks(items: &[enums::PageBlock]) -> String {
    lines(items.iter().map(block))
}

fn block(b: &enums::PageBlock) -> String {
    use enums::PageBlock as B;
    match b {
        B::PageBlockTitle(b) => text(&b.text),
        B::PageBlockSubtitle(b) => text(&b.text),
        B::PageBlockAuthorDate(b) => text(&b.author),
        B::PageBlockHeader(b) => text(&b.text),
        B::PageBlockSubheader(b) => text(&b.text),
        B::PageBlockParagraph(b) => text(&b.text),
        B::PageBlockPreformatted(b) => text(&b.text),
        B::PageBlockFooter(b) => text(&b.text),
        B::PageBlockKicker(b) => text(&b.text),
        B::PageBlockThinking(b) => text(&b.text),
        B::PageBlockHeading1(b) => text(&b.text),
        B::PageBlockHeading2(b) => text(&b.text),
        B::PageBlockHeading3(b) => text(&b.text),
        B::PageBlockHeading4(b) => text(&b.text),
        B::PageBlockHeading5(b) => text(&b.text),
        B::PageBlockHeading6(b) => text(&b.text),
        B::PageBlockList(b) => lines(b.items.iter().map(|item| match item {
            enums::PageListItem::PageListItemText(i) => text(&i.text),
            enums::PageListItem::PageListItemBlocks(i) => blocks(&i.blocks),
        })),
        B::PageBlockOrderedList(b) => lines(b.items.iter().map(|item| match item {
            enums::PageListOrderedItem::PageListOrderedItemText(i) => text(&i.text),
            enums::PageListOrderedItem::PageListOrderedItemBlocks(i) => blocks(&i.blocks),
        })),
        B::PageBlockBlockquote(b) => lines([text(&b.text), text(&b.caption)]),
        B::PageBlockPullquote(b) => lines([text(&b.text), text(&b.caption)]),
        B::PageBlockBlockquoteBlocks(b) => lines([blocks(&b.blocks), text(&b.caption)]),
        B::PageBlockPhoto(b) => caption(&b.caption),
        B::PageBlockVideo(b) => caption(&b.caption),
        B::PageBlockAudio(b) => caption(&b.caption),
        B::PageBlockDocument(b) => caption(&b.caption),
        B::PageBlockEmbed(b) => caption(&b.caption),
        B::PageBlockMap(b) => caption(&b.caption),
        B::InputPageBlockMap(b) => caption(&b.caption),
        B::PageBlockCover(b) => block(&b.cover),
        B::PageBlockEmbedPost(b) => lines([blocks(&b.blocks), caption(&b.caption)]),
        B::PageBlockCollage(b) => lines([blocks(&b.items), caption(&b.caption)]),
        B::PageBlockSlideshow(b) => lines([blocks(&b.items), caption(&b.caption)]),
        B::PageBlockTable(b) => lines([
            text(&b.title),
            lines(b.rows.iter().map(|enums::PageTableRow::PageTableRow(row)| {
                lines(
                    row.cells
                        .iter()
                        .map(|enums::PageTableCell::PageTableCell(cell)| {
                            cell.text.as_ref().map(text).unwrap_or_default()
                        }),
                )
            })),
        ]),
        B::PageBlockDetails(b) => lines([blocks(&b.blocks), text(&b.title)]),
        B::PageBlockRelatedArticles(b) => text(&b.title),
        B::PageBlockButtonRow(b) => lines(
            b.buttons
                .iter()
                .map(|enums::PageButton::PageButton(button)| text(&button.text)),
        ),
        B::PageBlockUnsupported
        | B::PageBlockDivider
        | B::PageBlockAnchor(_)
        | B::PageBlockMath(_)
        | B::PageBlockChannel(_) => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pyrorust_tl::types;

    fn plain(s: &str) -> enums::RichText {
        enums::RichText::TextPlain(Box::new(types::TextPlain { text: s.into() }))
    }

    #[test]
    fn a_concat_stays_one_piece_and_blocks_are_lines() {
        let code = enums::RichText::TextFixed(Box::new(types::TextFixed {
            text: plain("FLEN:eyJhIjogMX0"),
        }));
        let paragraph = enums::PageBlock::PageBlockParagraph(Box::new(types::PageBlockParagraph {
            text: enums::RichText::TextConcat(Box::new(types::TextConcat {
                texts: vec![plain("Kode: "), code, plain("")],
            })),
        }));
        let empty = enums::PageBlock::PageBlockDivider;
        let footer = enums::PageBlock::PageBlockFooter(Box::new(types::PageBlockFooter {
            text: plain("iklan"),
        }));
        assert_eq!(
            blocks(&[paragraph, empty, footer]),
            "Kode: FLEN:eyJhIjogMX0\niklan"
        );
    }
}
