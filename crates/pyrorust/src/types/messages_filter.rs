//! The kinds of messages a search looks for (pyrofork
//! `enums/messages_filter.py`).

use pyrorust_tl::{enums, types};

/// The kind of messages [`Client::search_messages`] and the global search
/// look for (pyrofork `enums.MessagesFilter`).
///
/// [`Client::search_messages`]: crate::Client::search_messages
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum MessagesFilter {
    /// Any kind of messages.
    #[default]
    Empty,
    /// Photo messages.
    Photo,
    /// Video messages.
    Video,
    /// Photo and video messages.
    PhotoVideo,
    /// Document messages.
    Document,
    /// Messages containing URLs.
    Url,
    /// Animation messages.
    Animation,
    /// Voice note messages.
    VoiceNote,
    /// Video note messages.
    VideoNote,
    /// Audio and video note messages (pyrofork's alias of `VideoNote`: the
    /// same filter).
    AudioVideoNote,
    /// Audio messages (music).
    Audio,
    /// Chat photo messages.
    ChatPhoto,
    /// Phone call messages.
    PhoneCall,
    /// Messages containing mentions.
    Mention,
    /// Location messages.
    Location,
    /// Contact messages.
    Contact,
    /// Pinned messages.
    Pinned,
    /// Poll messages.
    Poll,
}

impl MessagesFilter {
    /// The filter as Telegram takes it (pyrofork `filter.value()`).
    pub fn to_raw(self) -> enums::MessagesFilter {
        use enums::MessagesFilter as F;
        match self {
            MessagesFilter::Empty => F::InputMessagesFilterEmpty,
            MessagesFilter::Photo => F::InputMessagesFilterPhotos,
            MessagesFilter::Video => F::InputMessagesFilterVideo,
            MessagesFilter::PhotoVideo => F::InputMessagesFilterPhotoVideo,
            MessagesFilter::Document => F::InputMessagesFilterDocument,
            MessagesFilter::Url => F::InputMessagesFilterUrl,
            MessagesFilter::Animation => F::InputMessagesFilterGif,
            MessagesFilter::VoiceNote => F::InputMessagesFilterVoice,
            MessagesFilter::VideoNote | MessagesFilter::AudioVideoNote => {
                F::InputMessagesFilterRoundVideo
            }
            MessagesFilter::Audio => F::InputMessagesFilterMusic,
            MessagesFilter::ChatPhoto => F::InputMessagesFilterChatPhotos,
            MessagesFilter::PhoneCall => {
                types::InputMessagesFilterPhoneCalls { missed: false }.into()
            }
            MessagesFilter::Mention => F::InputMessagesFilterMyMentions,
            MessagesFilter::Location => F::InputMessagesFilterGeo,
            MessagesFilter::Contact => F::InputMessagesFilterContacts,
            MessagesFilter::Pinned => F::InputMessagesFilterPinned,
            MessagesFilter::Poll => F::InputMessagesFilterPoll,
        }
    }
}
