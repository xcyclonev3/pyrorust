//! Posting stories (pyrofork `methods/users`: send_story, edit_story,
//! forward_story).

use pyrorust_tl::{enums, functions, types};

use crate::file_id::FileType;
use crate::methods::files::DownloadOptions;
use crate::methods::input_media::SendMediaGroupOptions;
use crate::methods::media::{
    input_media_from_file_id, AnimationAttributes, AudioAttributes, InputFile, SendMediaOptions,
    StickerAttributes, VideoAttributes, VideoNoteAttributes, VoiceAttributes,
};
use crate::methods::stories::Owner;
use crate::mime::guess_mime_type;
use crate::parser::ParseMode;
use crate::types::{
    ExportedStoryLink, InputMedia, InputMediaArea, MediaAreaCoordinates, Message, MessageEntity,
    StoriesPrivacyRules, Story, StoryItem,
};
use crate::utils::{input_channel, input_user};
use crate::{Client, ClientError, PeerRef};

/// Options of [`Client::send_story`] (pyrofork's keyword arguments).
#[derive(Debug, Clone, Default)]
pub struct SendStoryOptions {
    /// Who can see it (everyone when `None`).
    pub privacy: Option<StoriesPrivacyRules>,
    /// Users allowed to see it too.
    pub allowed_users: Vec<PeerRef>,
    /// Users not allowed to see it.
    pub denied_users: Vec<PeerRef>,
    /// Its photo (it wins over the video).
    pub photo: Option<InputFile>,
    /// Its video.
    pub video: Option<InputFile>,
    /// The name of a video in memory, for its MIME type.
    pub file_name: Option<String>,
    /// Pin it to the profile.
    pub pinned: bool,
    /// Protect it from forwarding and saving.
    pub protect_content: bool,
    /// Its caption.
    pub caption: Option<String>,
    /// Parse mode of the caption (the client's when `None`).
    pub parse_mode: Option<ParseMode>,
    /// Entities of the caption instead of parsing.
    pub caption_entities: Option<Vec<MessageEntity>>,
    /// How long it is shown, in seconds.
    pub period: Option<i32>,
    /// Repost the story of this chat (its media isn't sent then).
    pub forward_from_chat: Option<PeerRef>,
    /// The story to repost.
    pub forward_from_story_id: Option<i32>,
    /// Its areas.
    pub media_areas: Option<Vec<InputMediaArea>>,
    /// The file id of its music.
    pub music: Option<String>,
}

/// Options of [`Client::edit_story`]: what is `None` is kept.
#[derive(Debug, Clone, Default)]
pub struct EditStoryOptions {
    /// Who can see it.
    pub privacy: Option<StoriesPrivacyRules>,
    /// Users allowed to see it too.
    pub allowed_users: Vec<PeerRef>,
    /// Users not allowed to see it.
    pub denied_users: Vec<PeerRef>,
    /// A new animation (it wins over the photo and the video).
    pub animation: Option<InputFile>,
    /// A new photo (it wins over the video).
    pub photo: Option<InputFile>,
    /// A new video.
    pub video: Option<InputFile>,
    /// A new caption (an empty one is kept).
    pub caption: Option<String>,
    /// Parse mode of the caption (the client's when `None`).
    pub parse_mode: Option<ParseMode>,
    /// Entities of the caption instead of parsing.
    pub caption_entities: Option<Vec<MessageEntity>>,
    /// New areas.
    pub media_areas: Option<Vec<InputMediaArea>>,
    /// The file id of new music.
    pub music: Option<String>,
}

/// Options of [`Client::forward_story`].
#[derive(Debug, Clone, Default)]
pub struct ForwardStoryOptions {
    /// Who can see it (everyone when `None`).
    pub privacy: Option<StoriesPrivacyRules>,
    /// Users allowed to see it too.
    pub allowed_users: Vec<PeerRef>,
    /// Users not allowed to see it.
    pub denied_users: Vec<PeerRef>,
    /// Pin it to the profile.
    pub pinned: bool,
    /// Protect it from forwarding and saving.
    pub protect_content: bool,
    /// Its caption.
    pub caption: Option<String>,
    /// Parse mode of the caption (the client's when `None`).
    pub parse_mode: Option<ParseMode>,
    /// Entities of the caption instead of parsing.
    pub caption_entities: Option<Vec<MessageEntity>>,
    /// How long it is shown, in seconds.
    pub period: Option<i32>,
}

/// The media kinds of a story.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Photo,
    Video,
    Animation,
}

impl MediaAreaCoordinates {
    /// pyrofork `MediaAreaCoordinates.write`: 0 is the official Android
    /// app's value.
    pub(crate) fn to_raw(self) -> enums::MediaAreaCoordinates {
        let or = |v: f64, default: f64| if v == 0.0 { default } else { v };
        types::MediaAreaCoordinates {
            x: or(self.x, 51.596797943115),
            y: or(self.y, 51.580257415771),
            w: or(self.width, 69.867012023926),
            h: or(self.height, 75.783416748047),
            rotation: self.rotation,
            radius: None,
        }
        .into()
    }
}

impl Client {
    /// The media of a story: uploaded (a video with no size, streamable, as
    /// pyrofork), an external URL or a file id of `kind`.
    async fn story_media(
        &self,
        file: &InputFile,
        kind: Kind,
        file_name: Option<&str>,
    ) -> Result<enums::InputMedia, ClientError> {
        Ok(match (file, kind) {
            (InputFile::Url(url), Kind::Photo) => types::InputMediaPhotoExternal {
                spoiler: false,
                url: url.clone(),
                ttl_seconds: None,
            }
            .into(),
            (InputFile::Url(url), _) => types::InputMediaDocumentExternal {
                spoiler: false,
                url: url.clone(),
                ttl_seconds: None,
                video_cover: None,
                video_timestamp: None,
            }
            .into(),
            (InputFile::FileId(id), kind) => input_media_from_file_id(
                id,
                Some(match kind {
                    Kind::Photo => FileType::Photo,
                    Kind::Video => FileType::Video,
                    Kind::Animation => FileType::Animation,
                }),
                false,
                None,
            )?,
            (upload, Kind::Photo) => types::InputMediaUploadedPhoto {
                spoiler: false,
                live_photo: false,
                file: self.save_file(upload_source(upload)?, None).await?,
                stickers: None,
                ttl_seconds: None,
                video: None,
            }
            .into(),
            (upload, kind) => {
                let name = match (upload, file_name) {
                    (InputFile::Bytes { .. }, Some(name)) => Some(name.to_string()),
                    _ => upload.file_name(),
                };
                let mut attributes = vec![types::DocumentAttributeVideo {
                    round_message: false,
                    supports_streaming: true,
                    nosound: false,
                    duration: 0.0,
                    w: 0,
                    h: 0,
                    preload_prefix_size: None,
                    video_start_ts: None,
                    video_codec: None,
                }
                .into()];
                if kind == Kind::Animation {
                    attributes.push(enums::DocumentAttribute::DocumentAttributeAnimated);
                }
                types::InputMediaUploadedDocument {
                    nosound_video: false,
                    force_file: false,
                    spoiler: false,
                    file: self.save_file(upload_source(upload)?, None).await?,
                    thumb: None,
                    mime_type: name
                        .as_deref()
                        .and_then(guess_mime_type)
                        .unwrap_or("video/mp4")
                        .to_string(),
                    attributes,
                    stickers: None,
                    video_cover: None,
                    video_timestamp: None,
                    ttl_seconds: None,
                }
                .into()
            }
        })
    }

    /// The users of a privacy rule, as InputUsers (pyrofork sends their
    /// InputPeers, D47).
    async fn story_users(&self, users: &[PeerRef]) -> Result<Vec<enums::InputUser>, ClientError> {
        let mut out = Vec::with_capacity(users.len());
        for user in users {
            let peer = self.resolve_peer(user.clone()).await?;
            out.push(input_user(&peer).ok_or(ClientError::InvalidArgument(
                "allowed and denied users must be users",
            ))?);
        }
        Ok(out)
    }

    /// The privacy rules of users added to `rules`, as pyrofork.
    async fn add_story_users(
        &self,
        rules: &mut Vec<enums::InputPrivacyRule>,
        allowed: &[PeerRef],
        denied: &[PeerRef],
    ) -> Result<(), ClientError> {
        if !allowed.is_empty() {
            let users = self.story_users(allowed).await?;
            rules.push(types::InputPrivacyValueAllowUsers { users }.into());
        }
        if !denied.is_empty() {
            let users = self.story_users(denied).await?;
            rules.push(types::InputPrivacyValueDisallowUsers { users }.into());
        }
        Ok(())
    }

    /// pyrofork `InputMediaArea.write` of each area; none for an empty list,
    /// as pyrofork.
    async fn story_areas(
        &self,
        areas: Option<&[InputMediaArea]>,
    ) -> Result<Option<Vec<enums::MediaArea>>, ClientError> {
        let Some(areas) = areas.filter(|a| !a.is_empty()) else {
            return Ok(None);
        };
        let mut out = Vec::with_capacity(areas.len());
        for area in areas {
            match area {
                InputMediaArea::ChannelPost(post) => {
                    let peer = self.resolve_peer(post.chat.clone()).await?;
                    out.push(
                        types::InputMediaAreaChannelPost {
                            coordinates: post.coordinates.to_raw(),
                            channel: input_channel(&peer).ok_or(ClientError::InvalidArgument(
                                "the area's chat must be a channel",
                            ))?,
                            msg_id: post.message_id,
                        }
                        .into(),
                    );
                }
            }
        }
        Ok(Some(out))
    }

    /// The InputDocument of a music file id.
    fn story_music(music: Option<&str>) -> Result<Option<enums::InputDocument>, ClientError> {
        let Some(music) = music else {
            return Ok(None);
        };
        match input_media_from_file_id(music, Some(FileType::Audio), false, None)? {
            enums::InputMedia::InputMediaDocument(d) => Ok(Some(d.id.clone())),
            _ => Err(ClientError::InvalidArgument(
                "the music must be an audio file id",
            )),
        }
    }

    /// The story of the answer's first updateStory (pyrofork reads the
    /// answer's first update).
    async fn posted_story(&self, answer: enums::Updates) -> Result<StoryItem, ClientError> {
        let updates = match answer {
            enums::Updates::Updates(u) => u.updates,
            enums::Updates::UpdatesCombined(u) => u.updates,
            enums::Updates::UpdateShort(u) => vec![u.update],
            _ => Vec::new(),
        };
        for update in &updates {
            if let enums::Update::UpdateStory(u) = update {
                return self.parse_story(&u.story, Owner::of_peer(&u.peer)).await;
            }
        }
        Err(ClientError::UnexpectedAnswer("no story in the answer"))
    }

    /// The caption and its entities, as pyrofork's `parse_text_entities`:
    /// given entities keep the caption as it is, even none.
    fn story_caption(
        &self,
        caption: Option<&str>,
        parse_mode: Option<ParseMode>,
        entities: Option<&[MessageEntity]>,
    ) -> Result<(Option<String>, Option<Vec<enums::MessageEntity>>), ClientError> {
        let (text, entities) =
            self.parse_caption(caption.unwrap_or_default(), parse_mode, entities)?;
        let given = entities.is_some() && caption.is_none();
        Ok(((!given).then_some(text), entities))
    }

    /// Posts a story to a chat, the account's without one (pyrofork
    /// `send_story`): a photo, a video or a repost of another story.
    pub async fn send_story(
        &self,
        chat: Option<PeerRef>,
        options: SendStoryOptions,
    ) -> Result<StoryItem, ClientError> {
        let peer = self.resolve_peer(chat.unwrap_or(PeerRef::Me)).await?;
        let music = Self::story_music(options.music.as_deref())?;
        let mut privacy_rules = vec![options
            .privacy
            .unwrap_or(StoriesPrivacyRules::Public)
            .to_raw()];
        let media = match (&options.photo, &options.video) {
            (Some(photo), _) => Some(self.story_media(photo, Kind::Photo, None).await?),
            (None, Some(video)) => Some(
                self.story_media(video, Kind::Video, options.file_name.as_deref())
                    .await?,
            ),
            (None, None) if options.forward_from_chat.is_none() => {
                return Err(ClientError::InvalidArgument(
                    "pass one of photo, video or forward_from_chat",
                ))
            }
            (None, None) => None,
        };
        let (caption, entities) = self.story_caption(
            options.caption.as_deref(),
            options.parse_mode,
            options.caption_entities.as_deref(),
        )?;
        self.add_story_users(
            &mut privacy_rules,
            &options.allowed_users,
            &options.denied_users,
        )
        .await?;
        let forward = match options.forward_from_chat.clone() {
            Some(chat) => Some(self.resolve_peer(chat).await?),
            None => None,
        };
        let (media, fwd_from_story) = match (&forward, media) {
            (Some(_), _) => match options.forward_from_story_id {
                Some(id) => (enums::InputMedia::InputMediaEmpty, Some(id)),
                None => {
                    return Err(ClientError::InvalidArgument(
                        "pass forward_from_story_id to repost a story",
                    ))
                }
            },
            (None, Some(media)) => (media, None),
            (None, None) => unreachable!("checked above"),
        };
        let answer = self
            .invoke(&functions::stories::SendStory {
                pinned: options.pinned,
                noforwards: options.protect_content,
                fwd_modified: forward.is_some() && options.caption.is_some(),
                peer,
                media,
                media_areas: self.story_areas(options.media_areas.as_deref()).await?,
                caption,
                entities,
                privacy_rules,
                random_id: crate::client::random_id(),
                period: options.period,
                fwd_from_id: forward,
                fwd_from_story,
                albums: None,
                music,
            })
            .await?;
        self.posted_story(answer).await
    }

    /// Edits a story of a chat, the account's without one (pyrofork
    /// `edit_story`). Users allowed or denied without a privacy are the
    /// only rules sent (pyrofork fails, D135).
    pub async fn edit_story(
        &self,
        story_id: i32,
        chat: Option<PeerRef>,
        options: EditStoryOptions,
    ) -> Result<StoryItem, ClientError> {
        let peer = self.resolve_peer(chat.unwrap_or(PeerRef::Me)).await?;
        let music = Self::story_music(options.music.as_deref())?;
        let mut privacy_rules = options.privacy.map(|p| vec![p.to_raw()]);
        let media = match (&options.animation, &options.photo, &options.video) {
            (Some(file), _, _) => Some(self.story_media(file, Kind::Animation, None).await?),
            (None, Some(file), _) => Some(self.story_media(file, Kind::Photo, None).await?),
            (None, None, Some(file)) => Some(self.story_media(file, Kind::Video, None).await?),
            (None, None, None) => None,
        };
        let (caption, entities) = match options.caption.as_deref().filter(|c| !c.is_empty()) {
            Some(caption) => self.story_caption(
                Some(caption),
                options.parse_mode,
                options.caption_entities.as_deref(),
            )?,
            None => (None, None),
        };
        if !options.allowed_users.is_empty() || !options.denied_users.is_empty() {
            self.add_story_users(
                privacy_rules.get_or_insert_with(Vec::new),
                &options.allowed_users,
                &options.denied_users,
            )
            .await?;
        }
        let answer = self
            .invoke(&functions::stories::EditStory {
                peer,
                id: story_id,
                media,
                media_areas: self.story_areas(options.media_areas.as_deref()).await?,
                caption,
                entities,
                privacy_rules,
                music,
            })
            .await?;
        self.posted_story(answer).await
    }

    /// Reposts a story to a chat, the account's without one (pyrofork
    /// `forward_story`).
    pub async fn forward_story(
        &self,
        from_chat: impl Into<PeerRef>,
        from_story_id: i32,
        chat: Option<PeerRef>,
        options: ForwardStoryOptions,
    ) -> Result<StoryItem, ClientError> {
        self.send_story(
            chat,
            SendStoryOptions {
                privacy: options.privacy,
                allowed_users: options.allowed_users,
                denied_users: options.denied_users,
                pinned: options.pinned,
                protect_content: options.protect_content,
                caption: options.caption,
                parse_mode: options.parse_mode,
                caption_entities: options.caption_entities,
                period: options.period,
                forward_from_chat: Some(from_chat.into()),
                forward_from_story_id: Some(from_story_id),
                ..SendStoryOptions::default()
            },
        )
        .await
    }
}

fn upload_source(file: &InputFile) -> Result<crate::methods::files::UploadSource, ClientError> {
    file.upload()
        .ok_or(ClientError::InvalidArgument("not a file to upload"))
}

/// pyrofork `download_media` of a story: its photo, animation or video.
impl crate::types::Downloadable for Story {
    fn media_file(&self) -> Option<crate::types::MediaFile> {
        use crate::types::Downloadable;
        let found: [Option<&dyn Downloadable>; 3] = [
            self.photo.as_ref().map(|m| m as &dyn Downloadable),
            self.animation.as_ref().map(|m| m as &dyn Downloadable),
            self.video.as_ref().map(|m| m as &dyn Downloadable),
        ];
        found.into_iter().flatten().find_map(|m| m.media_file())
    }
}

/// pyrofork `Story`'s bound methods (D137): replies go to the poster (the
/// user, else the channel) as replies to the story unless `options` replies
/// to another one; edits and deletion are of the channel's story, else the
/// account's, as pyrofork.
impl Story {
    /// The chat replies, links and reposts are of: the poster.
    fn poster(&self) -> Result<PeerRef, ClientError> {
        self.from_user
            .as_ref()
            .map(|u| u.id)
            .or(self.sender_chat.as_ref().map(|c| c.id))
            .map(PeerRef::Id)
            .ok_or(ClientError::InvalidArgument("the story has no poster"))
    }

    /// The chat of edits and deletion: the channel, else the account.
    fn own_chat(&self) -> Option<PeerRef> {
        self.sender_chat.as_ref().map(|c| PeerRef::Id(c.id))
    }

    /// Replies with a text (pyrofork `Story.reply_text`, alias `reply`).
    pub async fn reply_text(
        &self,
        client: &Client,
        text: &str,
        mut options: crate::SendOptions,
    ) -> Result<Message, ClientError> {
        options.reply_to_story_id.get_or_insert(self.id);
        client.send_message(self.poster()?, text, options).await
    }

    /// pyrofork `Story.reply`: [`Story::reply_text`].
    pub async fn reply(
        &self,
        client: &Client,
        text: &str,
        options: crate::SendOptions,
    ) -> Result<Message, ClientError> {
        self.reply_text(client, text, options).await
    }

    /// Replies with an animation (pyrofork `Story.reply_animation`).
    pub async fn reply_animation(
        &self,
        client: &Client,
        animation: InputFile,
        attributes: AnimationAttributes,
        mut options: SendMediaOptions,
    ) -> Result<Message, ClientError> {
        options.reply_to_story_id.get_or_insert(self.id);
        client
            .send_animation(self.poster()?, animation, attributes, options)
            .await
    }

    /// Replies with an audio file (pyrofork `Story.reply_audio`).
    pub async fn reply_audio(
        &self,
        client: &Client,
        audio: InputFile,
        attributes: AudioAttributes,
        mut options: SendMediaOptions,
    ) -> Result<Message, ClientError> {
        options.reply_to_story_id.get_or_insert(self.id);
        client
            .send_audio(self.poster()?, audio, attributes, options)
            .await
    }

    /// Replies with a file already on Telegram (pyrofork
    /// `Story.reply_cached_media`).
    pub async fn reply_cached_media(
        &self,
        client: &Client,
        file_id: &str,
        mut options: SendMediaOptions,
    ) -> Result<Message, ClientError> {
        options.reply_to_story_id.get_or_insert(self.id);
        client
            .send_cached_media(self.poster()?, file_id, options)
            .await
    }

    /// Replies with an album (pyrofork `Story.reply_media_group`).
    pub async fn reply_media_group(
        &self,
        client: &Client,
        media: Vec<InputMedia>,
        mut options: SendMediaGroupOptions,
    ) -> Result<Vec<Message>, ClientError> {
        options.reply_to_story_id.get_or_insert(self.id);
        client
            .send_media_group(self.poster()?, media, options)
            .await
    }

    /// Replies with a photo (pyrofork `Story.reply_photo`).
    pub async fn reply_photo(
        &self,
        client: &Client,
        photo: InputFile,
        mut options: SendMediaOptions,
    ) -> Result<Message, ClientError> {
        options.reply_to_story_id.get_or_insert(self.id);
        client.send_photo(self.poster()?, photo, options).await
    }

    /// Replies with a sticker (pyrofork `Story.reply_sticker`).
    pub async fn reply_sticker(
        &self,
        client: &Client,
        sticker: InputFile,
        attributes: StickerAttributes,
        mut options: SendMediaOptions,
    ) -> Result<Message, ClientError> {
        options.reply_to_story_id.get_or_insert(self.id);
        client
            .send_sticker(self.poster()?, sticker, attributes, options)
            .await
    }

    /// Replies with a video (pyrofork `Story.reply_video`).
    pub async fn reply_video(
        &self,
        client: &Client,
        video: InputFile,
        attributes: VideoAttributes,
        mut options: SendMediaOptions,
    ) -> Result<Message, ClientError> {
        options.reply_to_story_id.get_or_insert(self.id);
        client
            .send_video(self.poster()?, video, attributes, options)
            .await
    }

    /// Replies with a video note (pyrofork `Story.reply_video_note`).
    pub async fn reply_video_note(
        &self,
        client: &Client,
        video_note: InputFile,
        attributes: VideoNoteAttributes,
        mut options: SendMediaOptions,
    ) -> Result<Message, ClientError> {
        options.reply_to_story_id.get_or_insert(self.id);
        client
            .send_video_note(self.poster()?, video_note, attributes, options)
            .await
    }

    /// Replies with a voice note (pyrofork `Story.reply_voice`).
    pub async fn reply_voice(
        &self,
        client: &Client,
        voice: InputFile,
        attributes: VoiceAttributes,
        mut options: SendMediaOptions,
    ) -> Result<Message, ClientError> {
        options.reply_to_story_id.get_or_insert(self.id);
        client
            .send_voice(self.poster()?, voice, attributes, options)
            .await
    }

    /// Deletes the story (pyrofork `Story.delete`).
    pub async fn delete(&self, client: &Client) -> Result<bool, ClientError> {
        client.delete_stories(&[self.id], self.own_chat()).await
    }

    /// Edits the story (pyrofork `Story.edit`).
    pub async fn edit(
        &self,
        client: &Client,
        options: EditStoryOptions,
    ) -> Result<StoryItem, ClientError> {
        client.edit_story(self.id, self.own_chat(), options).await
    }

    /// Replaces its media with an animation (pyrofork `Story.edit_animation`).
    pub async fn edit_animation(
        &self,
        client: &Client,
        animation: InputFile,
    ) -> Result<StoryItem, ClientError> {
        let options = EditStoryOptions {
            animation: Some(animation),
            ..EditStoryOptions::default()
        };
        self.edit(client, options).await
    }

    /// Replaces its caption (pyrofork `Story.edit_caption`).
    pub async fn edit_caption(
        &self,
        client: &Client,
        caption: &str,
        parse_mode: Option<ParseMode>,
        caption_entities: Option<Vec<MessageEntity>>,
    ) -> Result<StoryItem, ClientError> {
        let options = EditStoryOptions {
            caption: Some(caption.to_string()),
            parse_mode,
            caption_entities,
            ..EditStoryOptions::default()
        };
        self.edit(client, options).await
    }

    /// Replaces its media with a photo (pyrofork `Story.edit_photo`).
    pub async fn edit_photo(
        &self,
        client: &Client,
        photo: InputFile,
    ) -> Result<StoryItem, ClientError> {
        let options = EditStoryOptions {
            photo: Some(photo),
            ..EditStoryOptions::default()
        };
        self.edit(client, options).await
    }

    /// Changes who can see it (pyrofork `Story.edit_privacy`).
    pub async fn edit_privacy(
        &self,
        client: &Client,
        privacy: Option<StoriesPrivacyRules>,
        allowed_users: Vec<PeerRef>,
        denied_users: Vec<PeerRef>,
    ) -> Result<StoryItem, ClientError> {
        let options = EditStoryOptions {
            privacy,
            allowed_users,
            denied_users,
            ..EditStoryOptions::default()
        };
        self.edit(client, options).await
    }

    /// Replaces its media with a video (pyrofork `Story.edit_video`).
    pub async fn edit_video(
        &self,
        client: &Client,
        video: InputFile,
    ) -> Result<StoryItem, ClientError> {
        let options = EditStoryOptions {
            video: Some(video),
            ..EditStoryOptions::default()
        };
        self.edit(client, options).await
    }

    /// A link to it (pyrofork `Story.export_link`).
    pub async fn export_link(&self, client: &Client) -> Result<ExportedStoryLink, ClientError> {
        client.export_story_link(self.poster()?, self.id).await
    }

    /// Reposts it to a chat, the account's without one (pyrofork
    /// `Story.forward`).
    pub async fn forward(
        &self,
        client: &Client,
        chat: Option<PeerRef>,
        options: ForwardStoryOptions,
    ) -> Result<StoryItem, ClientError> {
        client
            .forward_story(self.poster()?, self.id, chat, options)
            .await
    }

    /// Downloads its media (pyrofork `Story.download`).
    pub async fn download(
        &self,
        client: &Client,
        file_name: impl AsRef<std::path::Path>,
        options: DownloadOptions,
    ) -> Result<std::path::PathBuf, ClientError> {
        client.download_media(self, file_name, options).await
    }
}
