//! Stories (pyrofork `Story`, `StorySkipped`, `StoryDeleted`, `StoryViews`,
//! `StoryForwardHeader`, `MediaArea`, `MediaAreaChannelPost`,
//! `MediaAreaCoordinates`, `ExportedStoryLink` and `enums.StoryPrivacy`).
//! What needs Telegram (their users and chats) is read by
//! [`crate::Client`]: see `methods/stories.rs`.

use pyrorust_tl::{enums, types};

use crate::types::{Animation, Audio, Chat, MessageEntity, MessageMediaType, Photo, User, Video};
use crate::PeerRef;

/// Who can see a story (pyrofork `enums.StoryPrivacy`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StoryPrivacy {
    /// Everyone.
    Public,
    /// Close friends.
    CloseFriends,
    /// Contacts.
    Contacts,
    /// Only the poster.
    Private,
    /// Everyone but contacts.
    NoContacts,
}

impl StoryPrivacy {
    /// The pyrofork name (`PUBLIC`, `CLOSE_FRIENDS`...).
    pub fn name(self) -> &'static str {
        match self {
            StoryPrivacy::Public => "PUBLIC",
            StoryPrivacy::CloseFriends => "CLOSE_FRIENDS",
            StoryPrivacy::Contacts => "CONTACTS",
            StoryPrivacy::Private => "PRIVATE",
            StoryPrivacy::NoContacts => "NO_CONTACTS",
        }
    }
}

/// A story's views (pyrofork `StoryViews`): both `None` for a story without
/// views. `view_count` is the views' count (pyrofork reads a field the raw
/// views don't have, D134).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StoryViews {
    /// How many viewed it.
    pub view_count: Option<i32>,
    /// Ids of some of its viewers (an empty list when Telegram gives none).
    pub recent_viewers: Option<Vec<i64>>,
}

impl StoryViews {
    /// pyrofork `StoryViews._parse`.
    pub fn from_raw(views: Option<&enums::StoryViews>) -> StoryViews {
        match views {
            Some(enums::StoryViews::StoryViews(v)) => StoryViews {
                view_count: Some(v.views_count),
                recent_viewers: Some(v.recent_viewers.clone().unwrap_or_default()),
            },
            None => StoryViews::default(),
        }
    }
}

/// Where a reposted story comes from (pyrofork `StoryForwardHeader`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StoryForwardHeader {
    /// The user who posted it.
    pub user: Option<User>,
    /// The name of a poster who can't be shown.
    pub sender_name: Option<String>,
    /// The channel that posted it.
    pub chat: Option<Chat>,
    /// Id of the original story.
    pub story_id: Option<i32>,
    /// Whether the repost was changed.
    pub is_modified: bool,
}

/// The place of an area on a story, in percent of the media (pyrofork
/// `MediaAreaCoordinates`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MediaAreaCoordinates {
    /// Abscissa of the center.
    pub x: f64,
    /// Ordinate of the center.
    pub y: f64,
    /// Width.
    pub width: f64,
    /// Height.
    pub height: f64,
    /// Clockwise rotation, in degrees.
    pub rotation: f64,
}

impl MediaAreaCoordinates {
    /// pyrofork `MediaAreaCoordinates._parse`.
    pub fn from_raw(c: &enums::MediaAreaCoordinates) -> MediaAreaCoordinates {
        let enums::MediaAreaCoordinates::MediaAreaCoordinates(c) = c;
        MediaAreaCoordinates {
            x: c.x,
            y: c.y,
            width: c.w,
            height: c.h,
            rotation: c.rotation,
        }
    }
}

/// A channel post shown on a story (pyrofork `MediaAreaChannelPost`).
#[derive(Debug, Clone, PartialEq)]
pub struct MediaAreaChannelPost {
    /// Where it is.
    pub coordinates: MediaAreaCoordinates,
    /// The channel.
    pub chat: Option<Chat>,
    /// The post's id.
    pub message_id: i32,
}

/// An area of a story (pyrofork `MediaArea`): pyrofork reads channel posts
/// only, other areas are `None` in [`Story::media_areas`].
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum MediaArea {
    /// A channel post.
    ChannelPost(MediaAreaChannelPost),
}

/// A story (pyrofork `Story`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Story {
    /// Its id.
    pub id: i32,
    /// The user who posted it.
    pub from_user: Option<User>,
    /// The channel that posted it.
    pub sender_chat: Option<Chat>,
    /// Unix time it was posted.
    pub date: Option<i32>,
    /// Unix time it expires.
    pub expire_date: Option<i32>,
    /// Its kind of media: a photo, a video or an animation.
    pub media: Option<MessageMediaType>,
    /// Whether it can't be forwarded or saved.
    pub has_protected_content: bool,
    /// Its animation.
    pub animation: Option<Animation>,
    /// Its photo.
    pub photo: Option<Photo>,
    /// Its video.
    pub video: Option<Video>,
    /// Whether it was edited.
    pub edited: bool,
    /// Whether it is pinned to the profile.
    pub pinned: bool,
    /// Whether everyone can see it.
    pub public: bool,
    /// Whether close friends only can see it.
    pub close_friends: bool,
    /// Whether contacts only can see it.
    pub contacts: bool,
    /// Whether some contacts only can see it.
    pub selected_contacts: bool,
    /// Its caption.
    pub caption: Option<String>,
    /// The entities of its caption.
    pub caption_entities: Option<Vec<MessageEntity>>,
    /// Its views.
    pub views: StoryViews,
    /// Who can see it (the last rule pyrofork knows).
    pub privacy: Option<StoryPrivacy>,
    /// Where it was reposted from.
    pub forward_from: Option<StoryForwardHeader>,
    /// Users allowed to see it.
    pub allowed_users: Option<Vec<i64>>,
    /// Users not allowed to see it.
    pub denied_users: Option<Vec<i64>>,
    /// Its areas (`None` for an area pyrofork doesn't read).
    pub media_areas: Option<Vec<Option<MediaArea>>>,
    /// Its music.
    pub music: Option<Audio>,
}

/// A story not sent yet: pyrofork `StorySkipped`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StorySkipped {
    /// Its id.
    pub id: i32,
    /// The user who posted it.
    pub from_user: Option<User>,
    /// The channel that posted it.
    pub sender_chat: Option<Chat>,
    /// Unix time it was posted.
    pub date: Option<i32>,
    /// Unix time it expires.
    pub expire_date: Option<i32>,
    /// Whether close friends only can see it.
    pub close_friends: bool,
}

/// A deleted story: pyrofork `StoryDeleted`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StoryDeleted {
    /// Its id.
    pub id: i32,
    /// The user who posted it.
    pub from_user: Option<User>,
    /// The channel that posted it.
    pub sender_chat: Option<Chat>,
}

/// What pyrofork's `Story._parse` gives: a story, or a skipped or deleted
/// one (D134).
#[derive(Debug, Clone, PartialEq)]
pub enum StoryItem {
    /// A story.
    Story(Box<Story>),
    /// A story not sent yet.
    Skipped(StorySkipped),
    /// A deleted story.
    Deleted(StoryDeleted),
}

impl StoryItem {
    /// The story's id.
    pub fn id(&self) -> i32 {
        match self {
            StoryItem::Story(s) => s.id,
            StoryItem::Skipped(s) => s.id,
            StoryItem::Deleted(s) => s.id,
        }
    }
}

/// The story of a message (pyrofork `MessageStory`, D136): its poster, read
/// from the message's users and chats (else from Telegram), and its id; for
/// a user account, the story itself (pyrofork's `Message.story` is then the
/// story instead).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MessageStory {
    /// The user who posted it.
    pub from_user: Option<User>,
    /// The channel that posted it.
    pub sender_chat: Option<Chat>,
    /// Its id.
    pub story_id: i32,
    /// The story, read with get_stories when the account is a user.
    pub story: Option<Box<StoryItem>>,
}

impl MessageStory {
    /// The part of pyrofork's `MessageStory._parse` that needs no request.
    pub(crate) fn from_raw(
        s: &types::MessageMediaStory,
        users: &std::collections::HashMap<i64, enums::User>,
        chats: &std::collections::HashMap<i64, enums::Chat>,
    ) -> MessageStory {
        let (from_user, sender_chat) = match &s.peer {
            enums::Peer::PeerChannel(p) => {
                (None, chats.get(&p.channel_id).and_then(Chat::from_raw))
            }
            enums::Peer::PeerUser(p) => (users.get(&p.user_id).and_then(User::from_raw), None),
            enums::Peer::PeerChat(_) => (None, None),
        };
        MessageStory {
            from_user,
            sender_chat,
            story_id: s.id,
            story: None,
        }
    }
}

/// A link to a story (pyrofork `ExportedStoryLink`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExportedStoryLink {
    /// The link.
    pub link: String,
}

/// pyrofork's `timestamp_to_datetime`: no time for 0.
fn time(t: i32) -> Option<i32> {
    (t != 0).then_some(t)
}

/// The last attribute of each kind wins, as pyrofork's `{type(i): i}`.
fn last<'a, T>(
    doc: &'a types::Document,
    pick: impl Fn(&'a enums::DocumentAttribute) -> Option<&'a T>,
) -> Option<&'a T> {
    doc.attributes.iter().rev().find_map(pick)
}

impl Story {
    /// The fields of pyrofork's `Story._parse` that need no requests: the
    /// rest (its users and chats, forward header and areas) is set by the
    /// client.
    pub(crate) fn from_item(s: &types::StoryItem) -> Story {
        use enums::DocumentAttribute as A;
        let mut story = Story {
            id: s.id,
            date: time(s.date),
            expire_date: time(s.expire_date),
            has_protected_content: s.noforwards,
            edited: s.edited,
            pinned: s.pinned,
            public: s.public,
            close_friends: s.close_friends,
            contacts: s.contacts,
            selected_contacts: s.selected_contacts,
            caption: s.caption.clone(),
            caption_entities: s
                .entities
                .as_ref()
                .filter(|e| !e.is_empty())
                .map(|e| e.iter().map(MessageEntity::from_raw).collect()),
            views: StoryViews::from_raw(s.views.as_ref()),
            ..Story::default()
        };
        match &s.media {
            enums::MessageMedia::MessageMediaPhoto(m) => {
                story.photo = m
                    .photo
                    .as_ref()
                    .and_then(|p| Photo::from_raw(p, m.ttl_seconds));
                story.media = Some(MessageMediaType::Photo);
            }
            enums::MessageMedia::MessageMediaDocument(m) => {
                if let Some(enums::Document::Document(doc)) = &m.document {
                    let video = last(doc, |a| match a {
                        A::DocumentAttributeVideo(v) => Some(&**v),
                        _ => None,
                    });
                    if doc
                        .attributes
                        .iter()
                        .any(|a| matches!(a, A::DocumentAttributeAnimated))
                    {
                        story.animation = Some(Animation::from_document(doc, video, None));
                        story.media = Some(MessageMediaType::Animation);
                    } else if let Some(video) = video {
                        story.video = Some(Video::from_document(doc, video, None, m.ttl_seconds));
                        story.media = Some(MessageMediaType::Video);
                    }
                }
            }
            _ => {}
        }
        if let Some(enums::Document::Document(doc)) = &s.music {
            let silent = types::DocumentAttributeAudio {
                voice: false,
                duration: 0,
                title: None,
                performer: None,
                waveform: None,
            };
            let audio = last(doc, |a| match a {
                A::DocumentAttributeAudio(a) => Some(&**a),
                _ => None,
            })
            .unwrap_or(&silent);
            story.music = Some(Audio::from_document(
                doc,
                audio,
                crate::types::media::document_file_name(doc),
            ));
        }
        for rule in s.privacy.iter().flatten() {
            use enums::PrivacyRule as P;
            match rule {
                P::PrivacyValueAllowAll => story.privacy = Some(StoryPrivacy::Public),
                P::PrivacyValueAllowCloseFriends => {
                    story.privacy = Some(StoryPrivacy::CloseFriends)
                }
                P::PrivacyValueAllowContacts => story.privacy = Some(StoryPrivacy::Contacts),
                P::PrivacyValueDisallowAll => story.privacy = Some(StoryPrivacy::Private),
                P::PrivacyValueDisallowContacts => story.privacy = Some(StoryPrivacy::NoContacts),
                P::PrivacyValueAllowUsers(u) => story.allowed_users = Some(u.users.clone()),
                P::PrivacyValueDisallowUsers(u) => story.denied_users = Some(u.users.clone()),
                _ => {}
            }
        }
        story
    }
}

impl StorySkipped {
    pub(crate) fn from_item(s: &types::StoryItemSkipped) -> StorySkipped {
        StorySkipped {
            id: s.id,
            date: time(s.date),
            expire_date: time(s.expire_date),
            close_friends: s.close_friends,
            ..StorySkipped::default()
        }
    }
}

impl ExportedStoryLink {
    /// pyrofork `ExportedStoryLink._parse`.
    pub fn from_raw(link: &enums::ExportedStoryLink) -> ExportedStoryLink {
        let enums::ExportedStoryLink::ExportedStoryLink(l) = link;
        ExportedStoryLink {
            link: l.link.clone(),
        }
    }
}

/// Who can see a story to post (pyrofork `enums.StoriesPrivacyRules`,
/// written by its `StoriesPrivacyRules` type).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StoriesPrivacyRules {
    /// Everyone.
    Public,
    /// Close friends.
    CloseFriends,
    /// Contacts.
    Contacts,
    /// Only the poster.
    Private,
    /// Everyone but contacts.
    NoContacts,
}

impl StoriesPrivacyRules {
    /// pyrofork `StoriesPrivacyRules.write`.
    pub(crate) fn to_raw(self) -> enums::InputPrivacyRule {
        use enums::InputPrivacyRule as R;
        match self {
            StoriesPrivacyRules::Public => R::InputPrivacyValueAllowAll,
            StoriesPrivacyRules::CloseFriends => R::InputPrivacyValueAllowCloseFriends,
            StoriesPrivacyRules::Contacts => R::InputPrivacyValueAllowContacts,
            StoriesPrivacyRules::NoContacts => R::InputPrivacyValueDisallowContacts,
            StoriesPrivacyRules::Private => R::InputPrivacyValueDisallowAll,
        }
    }
}

/// A channel post to show on a story (pyrofork
/// `InputMediaAreaChannelPost`).
#[derive(Debug, Clone, PartialEq)]
pub struct InputMediaAreaChannelPost {
    /// Where it is (0 is the official apps' default, as pyrofork).
    pub coordinates: MediaAreaCoordinates,
    /// The channel.
    pub chat: PeerRef,
    /// The post's id.
    pub message_id: i32,
}

/// An area to show on a story (pyrofork `InputMediaArea`).
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum InputMediaArea {
    /// A channel post.
    ChannelPost(InputMediaAreaChannelPost),
}
