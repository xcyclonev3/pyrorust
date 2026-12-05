//! Stories (pyrofork `methods/users`: get_stories, get_peer_stories,
//! get_all_stories, get_stories_history, get_story_album_stories,
//! export_story_link, delete_stories) and the requests pyrofork makes to
//! read a story (`Story._parse`): its poster, forward header and channel
//! posts.

use pyrorust_tl::{enums, functions};

use crate::types::{
    Chat, ExportedStoryLink, MediaArea, MediaAreaChannelPost, MediaAreaCoordinates, Message, Story,
    StoryDeleted, StoryForwardHeader, StoryItem, StorySkipped, User,
};
use crate::utils::{get_channel_id, input_channel, peer_id};
use crate::{Client, ClientError, PeerRef};

/// Whose story it is, from the peer pyrofork parses it with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Owner {
    /// A user, by id.
    User(i64),
    /// A channel, by its bare id.
    Channel(i64),
    /// The account (`inputPeerSelf`).
    Me,
    /// A basic group: pyrofork fails on it (a user_id it doesn't have);
    /// nobody is read.
    Other,
}

impl Owner {
    pub(crate) fn of_input(peer: &enums::InputPeer) -> Owner {
        use enums::InputPeer as P;
        match peer {
            P::InputPeerUser(p) => Owner::User(p.user_id),
            P::InputPeerUserFromMessage(p) => Owner::User(p.user_id),
            P::InputPeerChannel(p) => Owner::Channel(p.channel_id),
            P::InputPeerChannelFromMessage(p) => Owner::Channel(p.channel_id),
            P::InputPeerSelf => Owner::Me,
            _ => Owner::Other,
        }
    }

    pub(crate) fn of_peer(peer: &enums::Peer) -> Owner {
        match peer {
            enums::Peer::PeerUser(p) => Owner::User(p.user_id),
            enums::Peer::PeerChannel(p) => Owner::Channel(p.channel_id),
            enums::Peer::PeerChat(_) => Owner::Other,
        }
    }
}

impl Client {
    /// pyrofork `get_users` of one user: `None` for an empty user.
    async fn story_user(&self, user_id: i64) -> Result<Option<User>, ClientError> {
        Ok(self
            .get_users([user_id])
            .await?
            .into_iter()
            .next()
            .flatten())
    }

    /// The chat of a channel read with channels.getChannels, as pyrofork's
    /// `Story._parse` and `MediaAreaChannelPost._parse`.
    async fn story_channel(&self, channel_id: i64) -> Result<Option<Chat>, ClientError> {
        let peer = self.resolve_peer(get_channel_id(channel_id)).await?;
        let channel = input_channel(&peer).ok_or(ClientError::InvalidArgument(
            "the story's chat must be a channel",
        ))?;
        let chats = match self
            .invoke(&functions::channels::GetChannels { id: vec![channel] })
            .await?
        {
            enums::messages::Chats::Chats(r) => r.chats,
            enums::messages::Chats::ChatsSlice(r) => r.chats,
        };
        Ok(chats.first().and_then(Chat::from_raw))
    }

    /// The poster of a skipped or deleted story: pyrofork's get_chat for a
    /// channel (asked for its chat id, D134), the account for itself and
    /// get_users otherwise.
    async fn story_poster(
        &self,
        owner: Owner,
    ) -> Result<(Option<User>, Option<Chat>), ClientError> {
        Ok(match owner {
            Owner::Channel(id) => (None, Some(self.get_chat(get_channel_id(id)).await?)),
            Owner::Me => (self.me(), None),
            Owner::User(id) => (self.story_user(id).await?, None),
            Owner::Other => (None, None),
        })
    }

    /// pyrofork `Story._parse`, with the requests it makes, in its order:
    /// the poster, the story's sender, its forward header and its channel
    /// posts.
    pub(crate) async fn parse_story(
        &self,
        item: &enums::StoryItem,
        owner: Owner,
    ) -> Result<StoryItem, ClientError> {
        let s = match item {
            enums::StoryItem::StoryItemSkipped(s) => {
                let (from_user, sender_chat) = self.story_poster(owner).await?;
                return Ok(StoryItem::Skipped(StorySkipped {
                    from_user,
                    sender_chat,
                    ..StorySkipped::from_item(s)
                }));
            }
            enums::StoryItem::StoryItemDeleted(s) => {
                let (from_user, sender_chat) = self.story_poster(owner).await?;
                return Ok(StoryItem::Deleted(StoryDeleted {
                    id: s.id,
                    from_user,
                    sender_chat,
                }));
            }
            enums::StoryItem::StoryItem(s) => s,
        };
        let mut story = Story::from_item(s);
        match owner {
            Owner::Channel(id) => story.sender_chat = self.story_channel(id).await?,
            Owner::Me => story.from_user = self.me(),
            Owner::User(id) => story.from_user = self.story_user(id).await?,
            Owner::Other => {}
        }
        match &s.from_id {
            Some(enums::Peer::PeerUser(p)) => story.from_user = self.story_user(p.user_id).await?,
            Some(enums::Peer::PeerChannel(p)) => {
                story.sender_chat = self.story_channel(p.channel_id).await?;
            }
            // pyrofork asks channels.getChannels for the group's id.
            Some(enums::Peer::PeerChat(p)) => {
                story.sender_chat = self.story_channel(p.chat_id).await?;
            }
            None => {}
        }
        if let Some(enums::StoryFwdHeader::StoryFwdHeader(f)) = &s.fwd_from {
            let mut header = StoryForwardHeader {
                sender_name: f.from_name.clone(),
                story_id: f.story_id,
                is_modified: f.modified,
                ..StoryForwardHeader::default()
            };
            match &f.from {
                Some(enums::Peer::PeerChannel(p)) => {
                    header.chat = Some(self.get_chat(get_channel_id(p.channel_id)).await?);
                }
                Some(enums::Peer::PeerUser(p)) => header.user = self.story_user(p.user_id).await?,
                Some(enums::Peer::PeerChat(_)) | None => {}
            }
            story.forward_from = Some(header);
        }
        if let Some(areas) = s.media_areas.as_ref().filter(|a| !a.is_empty()) {
            let mut parsed = Vec::with_capacity(areas.len());
            for area in areas {
                parsed.push(match area {
                    enums::MediaArea::MediaAreaChannelPost(a) => {
                        Some(MediaArea::ChannelPost(MediaAreaChannelPost {
                            chat: self.story_channel(a.channel_id).await?,
                            coordinates: MediaAreaCoordinates::from_raw(&a.coordinates),
                            message_id: a.msg_id,
                        }))
                    }
                    _ => None,
                });
            }
            story.media_areas = Some(parsed);
        }
        Ok(StoryItem::Story(Box::new(story)))
    }

    pub(crate) async fn parse_stories(
        &self,
        items: &[enums::StoryItem],
        owner: Owner,
    ) -> Result<Vec<StoryItem>, ClientError> {
        let mut out = Vec::with_capacity(items.len());
        for item in items {
            out.push(self.parse_story(item, owner).await?);
        }
        Ok(out)
    }

    /// The rest of pyrofork's `MessageStory._parse`: the poster when the
    /// message doesn't carry it, then, for a user account, the story itself.
    /// A failure leaves what was read, as pyrofork's (logged).
    pub(crate) async fn complete_message_story(&self, raw: &enums::Message, message: &mut Message) {
        let enums::Message::Message(m) = raw else {
            return;
        };
        let Some(enums::MessageMedia::MessageMediaStory(s)) = &m.media else {
            return;
        };
        let Some(story) = message.story.as_deref_mut() else {
            return;
        };
        let result: Result<(), ClientError> = async {
            match &s.peer {
                enums::Peer::PeerChannel(p) if story.sender_chat.is_none() => {
                    story.sender_chat = self.story_channel(p.channel_id).await?;
                }
                enums::Peer::PeerUser(p) if story.from_user.is_none() => {
                    story.from_user = self.story_user(p.user_id).await?;
                }
                _ => {}
            }
            let is_bot = match self.me() {
                Some(me) => me.is_bot,
                None => matches!(self.with_storage(|s| s.is_bot()), Ok(Ok(Some(true)))),
            };
            if !is_bot {
                // Boxed: reading a story may read a chat, and its pinned message.
                let read = Box::pin(self.get_stories(peer_id(&s.peer), &[s.id])).await?;
                story.story = read.into_iter().next().map(Box::new);
            }
            Ok(())
        }
        .await;
        if let Err(error) = result {
            tracing::debug!(%error, story_id = s.id, "the story of a message can't be read");
        }
    }

    /// Stories of a chat by id (pyrofork `get_stories`; one id is a list of
    /// at most one, D134).
    pub async fn get_stories(
        &self,
        chat: impl Into<PeerRef>,
        story_ids: &[i32],
    ) -> Result<Vec<StoryItem>, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        let enums::stories::Stories::Stories(r) = self
            .invoke_with_sleep_threshold(
                &functions::stories::GetStoriesByID {
                    peer: peer.clone(),
                    id: story_ids.to_vec(),
                },
                -1,
            )
            .await?;
        self.parse_stories(&r.stories, Owner::of_input(&peer)).await
    }

    /// The active stories of a chat (pyrofork `get_peer_stories`; its
    /// generator collected, as D70).
    pub async fn get_peer_stories(
        &self,
        chat: impl Into<PeerRef>,
    ) -> Result<Vec<StoryItem>, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        let enums::stories::PeerStories::PeerStories(r) = self
            .invoke_with_sleep_threshold(
                &functions::stories::GetPeerStories { peer: peer.clone() },
                -1,
            )
            .await?;
        let enums::PeerStories::PeerStories(stories) = &r.stories;
        self.parse_stories(&stories.stories, Owner::of_input(&peer))
            .await
    }

    /// The active stories of every chat the account follows (pyrofork
    /// `get_all_stories`; nothing when Telegram says nothing changed, where
    /// pyrofork fails, D134).
    pub async fn get_all_stories(&self) -> Result<Vec<StoryItem>, ClientError> {
        let r = match self
            .invoke_with_sleep_threshold(
                &functions::stories::GetAllStories {
                    next: false,
                    hidden: false,
                    state: None,
                },
                -1,
            )
            .await?
        {
            enums::stories::AllStories::AllStories(r) => r,
            enums::stories::AllStories::AllStoriesNotModified(_) => return Ok(Vec::new()),
        };
        let mut out = Vec::new();
        for enums::PeerStories::PeerStories(p) in &r.peer_stories {
            out.extend(
                self.parse_stories(&p.stories, Owner::of_peer(&p.peer))
                    .await?,
            );
        }
        Ok(out)
    }

    /// The archived stories of a chat, the account's without one (pyrofork
    /// `get_stories_history`).
    pub async fn get_stories_history(
        &self,
        chat: Option<PeerRef>,
        limit: i32,
        offset_id: i32,
    ) -> Result<Vec<StoryItem>, ClientError> {
        let peer = self.resolve_peer(chat.unwrap_or(PeerRef::Me)).await?;
        let enums::stories::Stories::Stories(r) = self
            .invoke_with_sleep_threshold(
                &functions::stories::GetStoriesArchive {
                    peer: peer.clone(),
                    offset_id,
                    limit,
                },
                -1,
            )
            .await?;
        self.parse_stories(&r.stories, Owner::of_input(&peer)).await
    }

    /// The stories of an album, page after page (pyrofork
    /// `get_story_album_stories`; `limit` 0: all of them).
    pub async fn get_story_album_stories(
        &self,
        chat: impl Into<PeerRef>,
        story_album_id: i32,
        limit: i32,
        mut offset: i32,
    ) -> Result<Vec<StoryItem>, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        let owner = Owner::of_input(&peer);
        let total = match limit.unsigned_abs() {
            0 => i32::MAX as usize,
            n => n as usize,
        };
        let mut out = Vec::new();
        loop {
            let enums::stories::Stories::Stories(r) = self
                .invoke_with_sleep_threshold(
                    &functions::stories::GetAlbumStories {
                        peer: peer.clone(),
                        album_id: story_album_id,
                        offset,
                        limit: (total - out.len()).min(100) as i32,
                    },
                    60,
                )
                .await?;
            if r.stories.is_empty() {
                return Ok(out);
            }
            for item in &r.stories {
                out.push(self.parse_story(item, owner).await?);
                if out.len() >= total {
                    return Ok(out);
                }
            }
            offset += r.stories.len() as i32;
            if offset >= r.count {
                return Ok(out);
            }
        }
    }

    /// A link to a story (pyrofork `export_story_link`).
    pub async fn export_story_link(
        &self,
        chat: impl Into<PeerRef>,
        story_id: i32,
    ) -> Result<ExportedStoryLink, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        let link = self
            .invoke_with_sleep_threshold(
                &functions::stories::ExportStoryLink { peer, id: story_id },
                -1,
            )
            .await?;
        Ok(ExportedStoryLink::from_raw(&link))
    }

    /// Deletes stories of a chat, the account's without one (pyrofork
    /// `delete_stories`: `false` when Telegram refuses).
    pub async fn delete_stories(
        &self,
        story_ids: &[i32],
        chat: Option<PeerRef>,
    ) -> Result<bool, ClientError> {
        let peer = self.resolve_peer(chat.unwrap_or(PeerRef::Me)).await?;
        Ok(self
            .invoke(&functions::stories::DeleteStories {
                peer,
                id: story_ids.to_vec(),
            })
            .await
            .is_ok())
    }
}

#[cfg(test)]
mod tests {
    use super::Owner;
    use pyrorust_tl::{enums, types};

    /// The peers of messages are their user's or channel's.
    #[test]
    fn owners_of_message_peers() {
        let peer = |user_id| -> enums::InputPeer {
            types::InputPeerUser {
                user_id,
                access_hash: 1,
            }
            .into()
        };
        let user: enums::InputPeer = types::InputPeerUserFromMessage {
            peer: peer(1),
            msg_id: 2,
            user_id: 8,
        }
        .into();
        assert_eq!(Owner::of_input(&user), Owner::User(8));
        let channel: enums::InputPeer = types::InputPeerChannelFromMessage {
            peer: peer(1),
            msg_id: 2,
            channel_id: 400,
        }
        .into();
        assert_eq!(Owner::of_input(&channel), Owner::Channel(400));
        assert_eq!(
            Owner::of_input(&enums::InputPeer::InputPeerEmpty),
            Owner::Other
        );
        let chat: enums::Peer = types::PeerChat { chat_id: 5 }.into();
        assert_eq!(Owner::of_peer(&chat), Owner::Other);
    }
}
