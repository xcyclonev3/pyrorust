//! What the account shows it is doing in a chat (pyrofork
//! `enums/chat_action.py`).

/// What [`Client::send_chat_action`] shows (pyrofork `enums.ChatAction`).
///
/// [`Client::send_chat_action`]: crate::Client::send_chat_action
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ChatAction {
    /// Typing a text message.
    Typing,
    /// Uploading a photo.
    UploadPhoto,
    /// Recording a video.
    RecordVideo,
    /// Uploading a video.
    UploadVideo,
    /// Recording a voice note.
    RecordAudio,
    /// Uploading an audio.
    UploadAudio,
    /// Uploading a document.
    UploadDocument,
    /// Finding a location.
    FindLocation,
    /// Recording a video note.
    RecordVideoNote,
    /// Uploading a video note.
    UploadVideoNote,
    /// Playing a game.
    Playing,
    /// Choosing a contact.
    ChooseContact,
    /// Speaking in a group call.
    Speaking,
    /// Importing history.
    ImportHistory,
    /// Choosing a sticker.
    ChooseSticker,
    /// Cancels the current action.
    Cancel,
    /// Plays the animation of an emoji (with its message and interaction).
    TriggerEmojiAnimation,
    /// Watches the animation of an emoji.
    WatchEmojiAnimation,
}
