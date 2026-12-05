//! Profile photos of chats and users (pyrofork
//! `methods/users/get_chat_photos.py`, `get_chat_photos_count.py` and
//! `set_profile_photo.py`).

use pyrorust_tl::{enums, functions, types};

use crate::methods::files::UploadSource;
use crate::methods::messages::RawMessages;
use crate::types::{Animation, Photo};
use crate::utils::input_user;
use crate::{Client, ClientError, PeerRef};

/// A profile photo, or the video of one (what pyrofork's
/// `get_chat_photos` yields).
#[derive(Debug, Clone, PartialEq)]
pub enum ChatPhotoMedia {
    /// A photo.
    Photo(Photo),
    /// The video of the photo before it.
    Animation(Animation),
}

/// What [`Client::set_profile_photo`] sets (pyrofork's keyword arguments).
#[derive(Debug, Clone, Default)]
pub struct SetProfilePhotoOptions {
    /// A photo to upload.
    pub photo: Option<UploadSource>,
    /// A custom emoji as the photo.
    pub emoji: Option<i64>,
    /// The background colors of the emoji (RGB; white when `None`).
    pub emoji_background: Option<Vec<i32>>,
    /// A video to upload (square MPEG-4, up to 10 s).
    pub video: Option<UploadSource>,
}

/// The photo and its video, as pyrofork lists them.
fn with_animation(photo: &enums::Photo) -> Vec<ChatPhotoMedia> {
    let mut out: Vec<ChatPhotoMedia> = Photo::from_raw(photo, None)
        .map(ChatPhotoMedia::Photo)
        .into_iter()
        .collect();
    out.extend(Animation::from_chat_animation(photo).map(ChatPhotoMedia::Animation));
    out
}

impl Client {
    /// The profile photos of a chat or user, newest first (pyrofork
    /// `get_chat_photos`), with each photo's video after it.
    ///
    /// A channel or supergroup: its current photo, then (users only) the
    /// photos of its "new photo" service messages, `limit` of them; the
    /// current photo is left out when it is the first of those. As
    /// pyrofork's, `limit` 0 gives one item there. A user: pages of up to 100 photos, until
    /// `limit` items (0: all). Something else is `InvalidArgument`
    /// (pyrofork sends its InputPeer).
    pub async fn get_chat_photos(
        &self,
        chat: impl Into<PeerRef>,
        limit: usize,
    ) -> Result<Vec<ChatPhotoMedia>, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        if let enums::InputPeer::InputPeerChannel(c) = &peer {
            let channel: enums::InputChannel = types::InputChannel {
                channel_id: c.channel_id,
                access_hash: c.access_hash,
            }
            .into();
            let enums::messages::ChatFull::ChatFull(full) = self
                .invoke(&functions::channels::GetFullChannel { channel })
                .await?;
            let current = match &full.full_chat {
                enums::ChatFull::ChannelFull(f) => with_animation(&f.chat_photo),
                enums::ChatFull::CommunityFull(f) => with_animation(&f.chat_photo),
                enums::ChatFull::ChatFull(f) => f
                    .chat_photo
                    .as_ref()
                    .map(with_animation)
                    .unwrap_or_default(),
            };
            let mut extra = Vec::new();
            if !self.me().is_some_and(|m| m.is_bot) {
                let answer = self
                    .invoke(&functions::messages::Search {
                        peer,
                        q: String::new(),
                        from_id: None,
                        saved_peer_id: None,
                        saved_reaction: None,
                        top_msg_id: None,
                        filter: enums::MessagesFilter::InputMessagesFilterChatPhotos,
                        min_date: 0,
                        max_date: 0,
                        offset_id: 0,
                        add_offset: 0,
                        limit: i32::try_from(limit).unwrap_or(i32::MAX),
                        max_id: 0,
                        min_id: 0,
                        hash: 0,
                    })
                    .await?;
                let messages = self
                    .parse_messages(RawMessages::from(answer), 1, -1)
                    .await?;
                extra = messages
                    .into_iter()
                    .filter_map(|m| m.new_chat_photo.map(|p| ChatPhotoMedia::Photo(*p)))
                    .collect();
            }
            let photos = match (current.first(), extra.first()) {
                (Some(ChatPhotoMedia::Photo(now)), Some(ChatPhotoMedia::Photo(first)))
                    if now.file_id != first.file_id =>
                {
                    current.into_iter().chain(extra).collect()
                }
                (_, Some(_)) => extra,
                (_, None) => current,
            };
            return Ok(photos.into_iter().take(limit.max(1)).collect());
        }
        let user_id = input_user(&peer).ok_or(ClientError::InvalidArgument(
            "the chat id must belong to a user or a channel",
        ))?;
        let total = if limit == 0 { 1 << 31 } else { limit };
        let page = i32::try_from(total.min(100)).unwrap_or(100);
        let mut out = Vec::new();
        let mut offset = 0;
        loop {
            let answer = self
                .invoke(&functions::photos::GetUserPhotos {
                    user_id: user_id.clone(),
                    offset,
                    max_id: 0,
                    limit: page,
                })
                .await?;
            let raw = match &answer {
                enums::photos::Photos::Photos(p) => &p.photos,
                enums::photos::Photos::PhotosSlice(p) => &p.photos,
            };
            let photos: Vec<ChatPhotoMedia> = raw.iter().flat_map(with_animation).collect();
            if photos.is_empty() {
                return Ok(out);
            }
            // pyrofork moves on by the items it read, videos included.
            offset += i32::try_from(photos.len()).unwrap_or(i32::MAX);
            for photo in photos {
                out.push(photo);
                if out.len() >= total {
                    return Ok(out);
                }
            }
        }
    }

    /// How many profile photos a chat or user has (pyrofork
    /// `get_chat_photos_count`): a channel's "new photo" service messages,
    /// or a user's photos. Something else is `InvalidArgument` (pyrofork
    /// sends its InputPeer).
    pub async fn get_chat_photos_count(
        &self,
        chat: impl Into<PeerRef>,
    ) -> Result<i32, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        if matches!(peer, enums::InputPeer::InputPeerChannel(_)) {
            let counters = self
                .invoke(&functions::messages::GetSearchCounters {
                    peer,
                    saved_peer_id: None,
                    top_msg_id: None,
                    filters: vec![enums::MessagesFilter::InputMessagesFilterChatPhotos],
                })
                .await?;
            let enums::messages::SearchCounter::SearchCounter(c) = counters
                .first()
                .ok_or(ClientError::UnexpectedAnswer("no search counter"))?;
            return Ok(c.count);
        }
        let user_id = input_user(&peer).ok_or(ClientError::InvalidArgument(
            "the chat id must belong to a user or a channel",
        ))?;
        let answer = self
            .invoke(&functions::photos::GetUserPhotos {
                user_id,
                offset: 0,
                max_id: 0,
                limit: 1,
            })
            .await?;
        Ok(match answer {
            enums::photos::Photos::Photos(p) => i32::try_from(p.photos.len()).unwrap_or(i32::MAX),
            enums::photos::Photos::PhotosSlice(p) => p.count,
        })
    }

    /// Sets the user's profile photo: an uploaded photo or video, or a
    /// custom emoji on a background (pyrofork `set_profile_photo`).
    pub async fn set_profile_photo(&self, o: SetProfilePhotoOptions) -> Result<bool, ClientError> {
        let video_emoji_markup = o.emoji.filter(|e| *e != 0).map(|emoji_id| {
            types::VideoSizeEmojiMarkup {
                emoji_id,
                background_colors: o
                    .emoji_background
                    .clone()
                    .unwrap_or_else(|| vec![0xFF_FFFF]),
            }
            .into()
        });
        let file = match o.photo {
            Some(photo) => Some(self.save_file(photo, None).await?),
            None => None,
        };
        let video = match o.video {
            Some(video) => Some(self.save_file(video, None).await?),
            None => None,
        };
        self.invoke(&functions::photos::UploadProfilePhoto {
            fallback: false,
            bot: None,
            file,
            video,
            video_start_ts: None,
            video_emoji_markup,
        })
        .await?;
        Ok(true)
    }
}
