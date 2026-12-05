//! A received rich message written again to be sent as a new message
//! (pyrofork `types/rich_messages/rich_message_copy.py`): what
//! [`Message::copy`](crate::types::Message::copy) sends for a rich message.

use std::collections::{BTreeSet, HashMap, HashSet};

use pyrorust_tl::{enums, types};

use super::input::input_user;
use crate::{Client, ClientError, PeerRef};

/// pyrofork `RichMessageCopy`: a received rich message with the same
/// blocks, media, mentions and buttons, as TDLib copies it. Blocks of web
/// pages become dividers; texts Telegram finds by itself are sent as plain
/// text; a mentioned user who can't be reached is left as text; links, copy
/// buttons and user profiles stay, login buttons become links and the
/// buttons acting on behalf of the bot that sent them are disabled, unless a
/// bot copies its own message (`keeps_bot_buttons`).
pub(crate) struct RichMessageCopy<'a> {
    pub(crate) rich_message: &'a types::RichMessage,
    pub(crate) keeps_bot_buttons: bool,
}

impl RichMessageCopy<'_> {
    /// pyrofork `RichMessageCopy.write`.
    pub(crate) async fn write(
        &self,
        client: &Client,
    ) -> Result<enums::InputRichMessage, ClientError> {
        // The users the session doesn't know are asked for all at once.
        let mut mentioned = BTreeSet::new();
        mentioned_in_blocks(&self.rich_message.blocks, &mut mentioned);
        let reachable = client.reachable_users(mentioned).await?;
        let mut w = CopyWriter {
            client,
            keeps_bot_buttons: self.keeps_bot_buttons,
            reachable,
            all_photos: self
                .rich_message
                .photos
                .iter()
                .filter_map(|p| match p {
                    enums::Photo::Photo(p) => Some((p.id, p.as_ref())),
                    enums::Photo::PhotoEmpty(_) => None,
                })
                .collect(),
            all_documents: self
                .rich_message
                .documents
                .iter()
                .filter_map(|d| match d {
                    enums::Document::Document(d) => Some((d.id, d.as_ref())),
                    enums::Document::DocumentEmpty(_) => None,
                })
                .collect(),
            photos: Vec::new(),
            documents: Vec::new(),
            users: Vec::new(),
            user_ids: HashMap::new(),
        };
        let blocks = w.blocks(&self.rich_message.blocks).await?;
        Ok(types::InputRichMessage {
            rtl: self.rich_message.rtl,
            noautolink: false,
            blocks,
            photos: Some(w.photos).filter(|p| !p.is_empty()),
            documents: Some(w.documents).filter(|d| !d.is_empty()),
            users: Some(w.users.into_iter().map(|(_, u)| u).collect::<Vec<_>>())
                .filter(|u| !u.is_empty()),
        }
        .into())
    }
}

/// pyrofork `mentioned_user_ids`: the users mentioned in blocks or rich
/// texts, or whose profile their buttons open.
fn mentioned_in_blocks(blocks: &[enums::PageBlock], found: &mut BTreeSet<i64>) {
    for block in blocks {
        mentioned_in_block(block, found);
    }
}

fn mentioned_in_caption(caption: &enums::PageCaption, found: &mut BTreeSet<i64>) {
    let enums::PageCaption::PageCaption(c) = caption;
    mentioned_in_text(&c.text, found);
    mentioned_in_text(&c.credit, found);
}

fn mentioned_in_button(kind: &enums::InlineButtonType, found: &mut BTreeSet<i64>) {
    if let enums::InlineButtonType::InlineButtonTypeUserProfile(t) = kind {
        found.insert(t.user_id);
    }
}

fn mentioned_in_text(text: &enums::RichText, found: &mut BTreeSet<i64>) {
    use enums::RichText as T;
    match text {
        T::TextMentionName(t) => {
            found.insert(t.user_id);
            mentioned_in_text(&t.text, found);
        }
        T::TextConcat(t) => t.texts.iter().for_each(|t| mentioned_in_text(t, found)),
        T::TextButton(t) => {
            mentioned_in_text(&t.text, found);
            mentioned_in_button(&t.r#type, found);
        }
        T::TextDiff(t) => {
            mentioned_in_text(&t.text, found);
            mentioned_in_text(&t.old_text, found);
        }
        T::TextBold(t) => mentioned_in_text(&t.text, found),
        T::TextItalic(t) => mentioned_in_text(&t.text, found),
        T::TextUnderline(t) => mentioned_in_text(&t.text, found),
        T::TextStrike(t) => mentioned_in_text(&t.text, found),
        T::TextFixed(t) => mentioned_in_text(&t.text, found),
        T::TextUrl(t) => mentioned_in_text(&t.text, found),
        T::TextEmail(t) => mentioned_in_text(&t.text, found),
        T::TextSubscript(t) => mentioned_in_text(&t.text, found),
        T::TextSuperscript(t) => mentioned_in_text(&t.text, found),
        T::TextMarked(t) => mentioned_in_text(&t.text, found),
        T::TextPhone(t) => mentioned_in_text(&t.text, found),
        T::TextAnchor(t) => mentioned_in_text(&t.text, found),
        T::TextSpoiler(t) => mentioned_in_text(&t.text, found),
        T::TextMention(t) => mentioned_in_text(&t.text, found),
        T::TextHashtag(t) => mentioned_in_text(&t.text, found),
        T::TextBotCommand(t) => mentioned_in_text(&t.text, found),
        T::TextCashtag(t) => mentioned_in_text(&t.text, found),
        T::TextAutoUrl(t) => mentioned_in_text(&t.text, found),
        T::TextAutoEmail(t) => mentioned_in_text(&t.text, found),
        T::TextAutoPhone(t) => mentioned_in_text(&t.text, found),
        T::TextBankCard(t) => mentioned_in_text(&t.text, found),
        T::TextDate(t) => mentioned_in_text(&t.text, found),
        T::TextTonAddress(t) => mentioned_in_text(&t.text, found),
        T::TextEmpty
        | T::TextPlain(_)
        | T::TextImage(_)
        | T::TextMath(_)
        | T::TextCustomEmoji(_) => {}
    }
}

fn mentioned_in_block(block: &enums::PageBlock, found: &mut BTreeSet<i64>) {
    use enums::PageBlock as B;
    let text = |t: &enums::RichText, found: &mut BTreeSet<i64>| mentioned_in_text(t, found);
    match block {
        B::PageBlockTitle(b) => text(&b.text, found),
        B::PageBlockSubtitle(b) => text(&b.text, found),
        B::PageBlockAuthorDate(b) => text(&b.author, found),
        B::PageBlockHeader(b) => text(&b.text, found),
        B::PageBlockSubheader(b) => text(&b.text, found),
        B::PageBlockParagraph(b) => text(&b.text, found),
        B::PageBlockPreformatted(b) => text(&b.text, found),
        B::PageBlockFooter(b) => text(&b.text, found),
        B::PageBlockKicker(b) => text(&b.text, found),
        B::PageBlockThinking(b) => text(&b.text, found),
        B::PageBlockHeading1(b) => text(&b.text, found),
        B::PageBlockHeading2(b) => text(&b.text, found),
        B::PageBlockHeading3(b) => text(&b.text, found),
        B::PageBlockHeading4(b) => text(&b.text, found),
        B::PageBlockHeading5(b) => text(&b.text, found),
        B::PageBlockHeading6(b) => text(&b.text, found),
        B::PageBlockList(b) => {
            for item in &b.items {
                match item {
                    enums::PageListItem::PageListItemText(i) => text(&i.text, found),
                    enums::PageListItem::PageListItemBlocks(i) => {
                        mentioned_in_blocks(&i.blocks, found)
                    }
                }
            }
        }
        B::PageBlockOrderedList(b) => {
            for item in &b.items {
                match item {
                    enums::PageListOrderedItem::PageListOrderedItemText(i) => text(&i.text, found),
                    enums::PageListOrderedItem::PageListOrderedItemBlocks(i) => {
                        mentioned_in_blocks(&i.blocks, found)
                    }
                }
            }
        }
        B::PageBlockBlockquote(b) => {
            text(&b.text, found);
            text(&b.caption, found);
        }
        B::PageBlockPullquote(b) => {
            text(&b.text, found);
            text(&b.caption, found);
        }
        B::PageBlockBlockquoteBlocks(b) => {
            mentioned_in_blocks(&b.blocks, found);
            text(&b.caption, found);
        }
        B::PageBlockPhoto(b) => mentioned_in_caption(&b.caption, found),
        B::PageBlockVideo(b) => mentioned_in_caption(&b.caption, found),
        B::PageBlockAudio(b) => mentioned_in_caption(&b.caption, found),
        B::PageBlockDocument(b) => mentioned_in_caption(&b.caption, found),
        B::PageBlockEmbed(b) => mentioned_in_caption(&b.caption, found),
        B::PageBlockEmbedPost(b) => {
            mentioned_in_blocks(&b.blocks, found);
            mentioned_in_caption(&b.caption, found);
        }
        B::PageBlockCover(b) => mentioned_in_block(&b.cover, found),
        B::PageBlockCollage(b) => {
            mentioned_in_blocks(&b.items, found);
            mentioned_in_caption(&b.caption, found);
        }
        B::PageBlockSlideshow(b) => {
            mentioned_in_blocks(&b.items, found);
            mentioned_in_caption(&b.caption, found);
        }
        B::PageBlockTable(b) => {
            text(&b.title, found);
            for enums::PageTableRow::PageTableRow(row) in &b.rows {
                for enums::PageTableCell::PageTableCell(cell) in &row.cells {
                    if let Some(t) = &cell.text {
                        text(t, found);
                    }
                }
            }
        }
        B::PageBlockDetails(b) => {
            mentioned_in_blocks(&b.blocks, found);
            text(&b.title, found);
        }
        B::PageBlockRelatedArticles(b) => text(&b.title, found),
        B::PageBlockMap(b) => mentioned_in_caption(&b.caption, found),
        B::InputPageBlockMap(b) => mentioned_in_caption(&b.caption, found),
        B::PageBlockButtonRow(b) => {
            for enums::PageButton::PageButton(button) in &b.buttons {
                text(&button.text, found);
                mentioned_in_button(&button.r#type, found);
            }
        }
        B::PageBlockUnsupported
        | B::PageBlockDivider
        | B::PageBlockAnchor(_)
        | B::PageBlockChannel(_)
        | B::PageBlockMath(_) => {}
    }
}

/// pyrofork `RichMessageCopyWriter`.
struct CopyWriter<'a> {
    client: &'a Client,
    keeps_bot_buttons: bool,
    reachable: HashSet<i64>,
    all_photos: HashMap<i64, &'a types::Photo>,
    all_documents: HashMap<i64, &'a types::Document>,
    photos: Vec<enums::InputPhoto>,
    documents: Vec<enums::InputDocument>,
    /// The mentioned users sent along, in the order first mentioned.
    users: Vec<(i64, enums::InputUser)>,
    user_ids: HashMap<i64, Option<enums::InputUser>>,
}

impl CopyWriter<'_> {
    fn add_photo(&mut self, photo_id: i64) -> bool {
        let Some(photo) = self.all_photos.get(&photo_id) else {
            return false;
        };
        let known = self.photos.iter().any(|p| match p {
            enums::InputPhoto::InputPhoto(p) => p.id == photo_id,
            enums::InputPhoto::InputPhotoEmpty => false,
        });
        if !known {
            self.photos.push(
                types::InputPhoto {
                    id: photo.id,
                    access_hash: photo.access_hash,
                    file_reference: photo.file_reference.clone(),
                }
                .into(),
            );
        }
        true
    }

    fn add_document(&mut self, document_id: i64) -> bool {
        let Some(document) = self.all_documents.get(&document_id) else {
            return false;
        };
        let known = self.documents.iter().any(|d| match d {
            enums::InputDocument::InputDocument(d) => d.id == document_id,
            enums::InputDocument::InputDocumentEmpty => false,
        });
        if !known {
            self.documents.push(
                types::InputDocument {
                    id: document.id,
                    access_hash: document.access_hash,
                    file_reference: document.file_reference.clone(),
                }
                .into(),
            );
        }
        true
    }

    /// The user, or `None` if this account can't reach it.
    async fn input_user(&mut self, user_id: i64) -> Option<enums::InputUser> {
        if let Some(user) = self.user_ids.get(&user_id) {
            return user.clone();
        }
        let mut user = None;
        if self.reachable.contains(&user_id) {
            if let Ok(peer) = self.client.resolve_peer(PeerRef::Id(user_id)).await {
                user = input_user(peer).ok();
            }
        }
        self.user_ids.insert(user_id, user.clone());
        user
    }

    async fn text(&mut self, text: &enums::RichText) -> Result<enums::RichText, ClientError> {
        use enums::RichText as T;
        macro_rules! inner {
            ($t:expr) => {
                Box::pin(self.text($t)).await?
            };
        }
        macro_rules! formatted {
            ($kind:ident, $t:expr) => {
                types::$kind {
                    text: inner!(&$t.text),
                }
                .into()
            };
        }
        Ok(match text {
            // Found by Telegram again: only their text is sent.
            T::TextMention(t) => inner!(&t.text),
            T::TextHashtag(t) => inner!(&t.text),
            T::TextCashtag(t) => inner!(&t.text),
            T::TextBotCommand(t) => inner!(&t.text),
            T::TextAutoUrl(t) => inner!(&t.text),
            T::TextAutoEmail(t) => inner!(&t.text),
            T::TextAutoPhone(t) => inner!(&t.text),
            T::TextBankCard(t) => inner!(&t.text),
            T::TextTonAddress(t) => inner!(&t.text),
            T::TextConcat(t) => {
                let mut texts = Vec::with_capacity(t.texts.len());
                for t in &t.texts {
                    texts.push(inner!(t));
                }
                types::TextConcat { texts }.into()
            }
            T::TextUrl(t) => types::TextUrl {
                text: inner!(&t.text),
                url: t.url.clone(),
                webpage_id: 0,
            }
            .into(),
            T::TextImage(t) => {
                if self.add_document(t.document_id) {
                    text.clone()
                } else {
                    T::TextEmpty
                }
            }
            T::TextMentionName(t) => {
                let text = inner!(&t.text);
                let Some(user) = self.input_user(t.user_id).await else {
                    return Ok(text);
                };
                if !self.users.iter().any(|(id, _)| *id == t.user_id) {
                    self.users.push((t.user_id, user));
                }
                types::TextMentionName {
                    text,
                    user_id: t.user_id,
                }
                .into()
            }
            T::TextButton(t) => types::TextButton {
                text: inner!(&t.text),
                r#type: self.button_type(&t.r#type).await,
                style: t.style.clone(),
            }
            .into(),
            T::TextDiff(t) => types::TextDiff {
                text: inner!(&t.text),
                old_text: inner!(&t.old_text),
            }
            .into(),
            T::TextDate(t) => types::TextDate {
                text: inner!(&t.text),
                ..(**t).clone()
            }
            .into(),
            T::TextAnchor(t) => types::TextAnchor {
                text: inner!(&t.text),
                name: t.name.clone(),
            }
            .into(),
            T::TextEmail(t) => types::TextEmail {
                text: inner!(&t.text),
                email: t.email.clone(),
            }
            .into(),
            T::TextPhone(t) => types::TextPhone {
                text: inner!(&t.text),
                phone: t.phone.clone(),
            }
            .into(),
            T::TextBold(t) => formatted!(TextBold, t),
            T::TextItalic(t) => formatted!(TextItalic, t),
            T::TextUnderline(t) => formatted!(TextUnderline, t),
            T::TextStrike(t) => formatted!(TextStrike, t),
            T::TextFixed(t) => formatted!(TextFixed, t),
            T::TextSubscript(t) => formatted!(TextSubscript, t),
            T::TextSuperscript(t) => formatted!(TextSuperscript, t),
            T::TextMarked(t) => formatted!(TextMarked, t),
            T::TextSpoiler(t) => formatted!(TextSpoiler, t),
            // Plain texts, custom emojis and formulas, sent as they came.
            T::TextEmpty | T::TextPlain(_) | T::TextCustomEmoji(_) | T::TextMath(_) => text.clone(),
        })
    }

    async fn button_type(&mut self, kind: &enums::InlineButtonType) -> enums::InlineButtonType {
        use enums::InlineButtonType as K;
        match kind {
            K::InlineButtonTypeUrlAuth(t) => {
                if !self.keeps_bot_buttons {
                    return types::InlineButtonTypeUrl { url: t.url.clone() }.into();
                }
                // Without a bot, Telegram uses the one sending it.
                types::InputInlineButtonTypeUrlAuth {
                    request_write_access: false,
                    fwd_text: t.fwd_text.clone(),
                    url: t.url.clone(),
                    bot: None,
                }
                .into()
            }
            K::InlineButtonTypeUserProfile(t) => match self.input_user(t.user_id).await {
                None => types::InlineButtonTypeUrl {
                    url: format!("tg://user?id={}", t.user_id),
                }
                .into(),
                Some(user_id) => types::InputInlineButtonTypeUserProfile { user_id }.into(),
            },
            K::InlineButtonTypeCallback(_)
            | K::InlineButtonTypeGame
            | K::InlineButtonTypeBuy
            | K::InlineButtonTypeSwitchInline(_)
            | K::InlineButtonTypeWebView(_)
                if !self.keeps_bot_buttons =>
            {
                K::InlineButtonTypeDisabled
            }
            other => other.clone(),
        }
    }

    async fn caption(
        &mut self,
        caption: &enums::PageCaption,
    ) -> Result<enums::PageCaption, ClientError> {
        let enums::PageCaption::PageCaption(c) = caption;
        Ok(types::PageCaption {
            text: self.text(&c.text).await?,
            credit: self.text(&c.credit).await?,
        }
        .into())
    }

    async fn blocks(
        &mut self,
        blocks: &[enums::PageBlock],
    ) -> Result<Vec<enums::PageBlock>, ClientError> {
        let mut out = Vec::with_capacity(blocks.len());
        for block in blocks {
            out.push(Box::pin(self.block(block)).await?);
        }
        Ok(out)
    }

    async fn block(&mut self, block: &enums::PageBlock) -> Result<enums::PageBlock, ClientError> {
        use enums::PageBlock as B;
        macro_rules! with_text {
            ($kind:ident, $b:expr) => {
                types::$kind {
                    text: self.text(&$b.text).await?,
                }
                .into()
            };
        }
        Ok(match block {
            // Blocks of web pages, which rich messages can't have.
            B::PageBlockUnsupported
            | B::PageBlockEmbed(_)
            | B::PageBlockEmbedPost(_)
            | B::PageBlockChannel(_)
            | B::PageBlockRelatedArticles(_) => B::PageBlockDivider,
            B::PageBlockTitle(b) => with_text!(PageBlockTitle, b),
            B::PageBlockSubtitle(b) => with_text!(PageBlockSubtitle, b),
            B::PageBlockHeader(b) => with_text!(PageBlockHeader, b),
            B::PageBlockSubheader(b) => with_text!(PageBlockSubheader, b),
            B::PageBlockParagraph(b) => with_text!(PageBlockParagraph, b),
            B::PageBlockFooter(b) => with_text!(PageBlockFooter, b),
            B::PageBlockKicker(b) => with_text!(PageBlockKicker, b),
            B::PageBlockThinking(b) => with_text!(PageBlockThinking, b),
            B::PageBlockHeading1(b) => with_text!(PageBlockHeading1, b),
            B::PageBlockHeading2(b) => with_text!(PageBlockHeading2, b),
            B::PageBlockHeading3(b) => with_text!(PageBlockHeading3, b),
            B::PageBlockHeading4(b) => with_text!(PageBlockHeading4, b),
            B::PageBlockHeading5(b) => with_text!(PageBlockHeading5, b),
            B::PageBlockHeading6(b) => with_text!(PageBlockHeading6, b),
            B::PageBlockAuthorDate(b) => types::PageBlockAuthorDate {
                author: self.text(&b.author).await?,
                published_date: b.published_date,
            }
            .into(),
            B::PageBlockPreformatted(b) => types::PageBlockPreformatted {
                text: self.text(&b.text).await?,
                language: b.language.clone(),
            }
            .into(),
            B::PageBlockBlockquote(b) => types::PageBlockBlockquote {
                collapsed: b.collapsed,
                text: self.text(&b.text).await?,
                caption: self.text(&b.caption).await?,
            }
            .into(),
            B::PageBlockPullquote(b) => types::PageBlockPullquote {
                text: self.text(&b.text).await?,
                caption: self.text(&b.caption).await?,
            }
            .into(),
            B::PageBlockBlockquoteBlocks(b) => types::PageBlockBlockquoteBlocks {
                collapsed: b.collapsed,
                blocks: self.blocks(&b.blocks).await?,
                caption: self.text(&b.caption).await?,
            }
            .into(),
            B::PageBlockList(b) => {
                let mut items = Vec::with_capacity(b.items.len());
                for item in &b.items {
                    items.push(match item {
                        enums::PageListItem::PageListItemText(i) => types::PageListItemText {
                            checkbox: i.checkbox,
                            checked: i.checked,
                            text: self.text(&i.text).await?,
                        }
                        .into(),
                        enums::PageListItem::PageListItemBlocks(i) => types::PageListItemBlocks {
                            checkbox: i.checkbox,
                            checked: i.checked,
                            blocks: self.blocks(&i.blocks).await?,
                        }
                        .into(),
                    });
                }
                types::PageBlockList { items }.into()
            }
            B::PageBlockOrderedList(b) => {
                use enums::PageListOrderedItem as I;
                let mut items = Vec::with_capacity(b.items.len());
                for item in &b.items {
                    items.push(match item {
                        I::PageListOrderedItemText(i) => types::PageListOrderedItemText {
                            text: self.text(&i.text).await?,
                            ..(**i).clone()
                        }
                        .into(),
                        I::PageListOrderedItemBlocks(i) => types::PageListOrderedItemBlocks {
                            blocks: self.blocks(&i.blocks).await?,
                            ..(**i).clone()
                        }
                        .into(),
                    });
                }
                types::PageBlockOrderedList {
                    reversed: b.reversed,
                    items,
                    start: b.start,
                    r#type: b.r#type.clone(),
                }
                .into()
            }
            B::PageBlockPhoto(b) => {
                if !self.add_photo(b.photo_id) {
                    return Ok(B::PageBlockDivider);
                }
                types::PageBlockPhoto {
                    spoiler: b.spoiler,
                    photo_id: b.photo_id,
                    caption: self.caption(&b.caption).await?,
                    url: None,
                    webpage_id: None,
                }
                .into()
            }
            B::PageBlockVideo(b) => {
                if !self.add_document(b.video_id) {
                    return Ok(B::PageBlockDivider);
                }
                types::PageBlockVideo {
                    caption: self.caption(&b.caption).await?,
                    ..(**b).clone()
                }
                .into()
            }
            B::PageBlockAudio(b) => {
                if !self.add_document(b.audio_id) {
                    return Ok(B::PageBlockDivider);
                }
                types::PageBlockAudio {
                    audio_id: b.audio_id,
                    caption: self.caption(&b.caption).await?,
                }
                .into()
            }
            B::PageBlockDocument(b) => {
                if !self.add_document(b.document_id) {
                    return Ok(B::PageBlockDivider);
                }
                types::PageBlockDocument {
                    document_id: b.document_id,
                    caption: self.caption(&b.caption).await?,
                }
                .into()
            }
            B::PageBlockCover(b) => types::PageBlockCover {
                cover: Box::pin(self.block(&b.cover)).await?,
            }
            .into(),
            B::PageBlockCollage(b) => types::PageBlockCollage {
                items: self.blocks(&b.items).await?,
                caption: self.caption(&b.caption).await?,
            }
            .into(),
            B::PageBlockSlideshow(b) => types::PageBlockSlideshow {
                items: self.blocks(&b.items).await?,
                caption: self.caption(&b.caption).await?,
            }
            .into(),
            B::PageBlockTable(b) => {
                let mut rows = Vec::with_capacity(b.rows.len());
                for enums::PageTableRow::PageTableRow(row) in &b.rows {
                    let mut cells = Vec::with_capacity(row.cells.len());
                    for enums::PageTableCell::PageTableCell(cell) in &row.cells {
                        let text = match &cell.text {
                            Some(t) => Some(self.text(t).await?),
                            None => None,
                        };
                        cells.push(
                            types::PageTableCell {
                                text,
                                ..(**cell).clone()
                            }
                            .into(),
                        );
                    }
                    rows.push(types::PageTableRow { cells }.into());
                }
                types::PageBlockTable {
                    bordered: b.bordered,
                    striped: b.striped,
                    compact: b.compact,
                    title: self.text(&b.title).await?,
                    rows,
                }
                .into()
            }
            B::PageBlockDetails(b) => types::PageBlockDetails {
                open: b.open,
                blocks: self.blocks(&b.blocks).await?,
                title: self.text(&b.title).await?,
            }
            .into(),
            B::PageBlockMap(b) => {
                let geo = match &b.geo {
                    enums::GeoPoint::GeoPoint(g) => types::InputGeoPoint {
                        lat: g.lat,
                        long: g.long,
                        accuracy_radius: g.accuracy_radius,
                    }
                    .into(),
                    enums::GeoPoint::GeoPointEmpty => enums::InputGeoPoint::InputGeoPointEmpty,
                };
                types::InputPageBlockMap {
                    geo,
                    zoom: b.zoom,
                    w: b.w,
                    h: b.h,
                    caption: self.caption(&b.caption).await?,
                }
                .into()
            }
            B::PageBlockButtonRow(b) => {
                let mut buttons = Vec::with_capacity(b.buttons.len());
                for enums::PageButton::PageButton(button) in &b.buttons {
                    buttons.push(
                        types::PageButton {
                            text: self.text(&button.text).await?,
                            r#type: self.button_type(&button.r#type).await,
                            style: button.style.clone(),
                        }
                        .into(),
                    );
                }
                types::PageBlockButtonRow {
                    align_left: b.align_left,
                    align_center: b.align_center,
                    align_right: b.align_right,
                    buttons,
                }
                .into()
            }
            // Dividers, anchors, formulas and maps to send, sent as they came.
            B::PageBlockDivider
            | B::PageBlockAnchor(_)
            | B::PageBlockMath(_)
            | B::InputPageBlockMap(_) => block.clone(),
        })
    }
}
