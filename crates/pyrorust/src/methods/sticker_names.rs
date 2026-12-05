//! The names of the sets of stickers (pyrofork
//! `Sticker._get_sticker_set_name`, D165): read with `messages.getStickerSet`
//! where pyrofork parses a sticker, and kept by the client.

use pyrorust_tl::{enums, functions, types};

use crate::client::{lock, Client};
use crate::types::{ExternalReplyInfo, Gift, Message, Poll, PollMedia, PollOption, Sticker};

impl Client {
    /// The short name of the sticker set of this id and access hash: kept,
    /// else read (none when it can't be read: pyrofork's for an invalid
    /// set; other errors too, logged, D165).
    pub(crate) async fn sticker_set_name(&self, set: (i64, i64)) -> Option<String> {
        if let Some(name) = lock(&self.inner.sticker_set_names).get(&set) {
            return Some(name.clone());
        }
        let (id, access_hash) = set;
        let answer = self
            .invoke(&functions::messages::GetStickerSet {
                stickerset: types::InputStickerSetID { id, access_hash }.into(),
                hash: 0,
            })
            .await;
        match answer {
            Ok(enums::messages::StickerSet::StickerSet(r)) => {
                let enums::StickerSet::StickerSet(s) = r.set;
                lock(&self.inner.sticker_set_names).insert(set, s.short_name.clone());
                Some(s.short_name)
            }
            Ok(enums::messages::StickerSet::StickerSetNotModified) => None,
            Err(error) => {
                tracing::debug!(%error, id, "the sticker set's name can't be read");
                None
            }
        }
    }

    /// Keeps the name of a set read elsewhere (pyrofork
    /// `get_forum_topic_icon_stickers` fills `Sticker.cache`).
    pub(crate) fn keep_sticker_set_name(&self, set: &enums::StickerSet) {
        let enums::StickerSet::StickerSet(s) = set;
        lock(&self.inner.sticker_set_names).insert((s.id, s.access_hash), s.short_name.clone());
    }

    /// Reads the name of the sticker's set, if it has one.
    pub(crate) async fn name_sticker(&self, sticker: &mut Sticker) {
        if let Some(set) = sticker.set_id {
            sticker.set_name = self.sticker_set_name(set).await;
        }
    }

    pub(crate) async fn name_stickers(&self, stickers: &mut [Sticker]) {
        for sticker in stickers {
            self.name_sticker(sticker).await;
        }
    }

    async fn name_poll_media(&self, media: Option<&mut PollMedia>) {
        if let Some(PollMedia::Sticker(sticker)) = media {
            self.name_sticker(sticker).await;
        }
    }

    async fn name_poll_option(&self, option: &mut PollOption) {
        self.name_poll_media(option.media.as_mut()).await;
    }

    /// pyrofork `Poll._parse`: the options' media, then the poll's, then the
    /// explanation's.
    pub(crate) async fn name_poll(&self, poll: &mut Poll) {
        for option in &mut poll.options {
            self.name_poll_option(option).await;
        }
        self.name_poll_media(poll.media.as_mut()).await;
        self.name_poll_media(poll.explanation_media.as_mut()).await;
    }

    /// pyrofork `Gift._parse`: the gift's sticker, or its attributes' in
    /// order.
    pub(crate) async fn name_gift(&self, gift: &mut Gift) {
        if let Some(sticker) = &mut gift.sticker {
            self.name_sticker(sticker).await;
        }
        for attribute in &mut gift.attributes {
            if let Some(sticker) = &mut attribute.sticker {
                self.name_sticker(sticker).await;
            }
        }
    }

    pub(crate) async fn name_gifts(&self, gifts: &mut [Gift]) {
        for gift in gifts {
            self.name_gift(gift).await;
        }
    }

    /// The stickers of a message's media, as pyrofork's `Message._parse`
    /// reads them (its sticker, its poll's, a service message's gift or
    /// poll option), without the replied message of another chat.
    pub(crate) async fn name_message_media(&self, message: &mut Message) {
        if let Some(sticker) = &mut message.sticker {
            self.name_sticker(sticker).await;
        }
        if let Some(poll) = &mut message.poll {
            self.name_poll(poll).await;
        }
        if let Some(gift) = &mut message.gift {
            self.name_gift(gift).await;
        }
        for option in [
            &mut message.poll_option_added,
            &mut message.poll_option_deleted,
        ]
        .into_iter()
        .flatten()
        {
            self.name_poll_option(option).await;
        }
    }

    /// The stickers of the replied message of another chat (pyrofork
    /// `ExternalReplyInfo._parse`).
    pub(crate) async fn name_external_reply(&self, message: &mut Message) {
        let Some(info) = &mut message.external_reply else {
            return;
        };
        let ExternalReplyInfo { sticker, poll, .. } = &mut **info;
        if let Some(sticker) = sticker {
            self.name_sticker(sticker).await;
        }
        if let Some(poll) = poll {
            self.name_poll(poll).await;
        }
    }

    /// Both, for a message parsed without the client's other reads.
    pub(crate) async fn name_message_stickers(&self, message: &mut Message) {
        self.name_message_media(message).await;
        self.name_external_reply(message).await;
    }
}
