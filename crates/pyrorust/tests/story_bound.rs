//! pyrofork `Story`'s bound methods (D137): each request goes to the chat
//! pyrofork sends it to. The fake server refuses every request; what was
//! sent is checked field by field.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;
mod story_json;

use pyrorust::methods::files::DownloadOptions;
use pyrorust::methods::media::{InputFile, SendMediaOptions};
use pyrorust::types::{Chat, ChatType, Downloadable, Photo, Story, User};
use pyrorust::{ClientError, ForwardStoryOptions, PeerRef, SendOptions};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, types, Deserializable, Identifiable};

use common::{responder, WorkDir};
use story_json::{client, is_get_me};

const REFUSED: [u32; 6] = [
    functions::messages::SendMessage::CONSTRUCTOR_ID,
    functions::messages::SendMedia::CONSTRUCTOR_ID,
    functions::stories::DeleteStories::CONSTRUCTOR_ID,
    functions::stories::EditStory::CONSTRUCTOR_ID,
    functions::stories::ExportStoryLink::CONSTRUCTOR_ID,
    functions::stories::SendStory::CONSTRUCTOR_ID,
];

fn last<T: Deserializable + Identifiable>(server: &FakeServer) -> T {
    server
        .requests()
        .iter()
        .rev()
        .find(|r| r.constructor_id() == T::CONSTRUCTOR_ID)
        .map(|r| T::from_bytes(&r.body).unwrap())
        .unwrap()
}

/// The last editStory sent. A caption without entities sets their flag
/// (both are flags.1) but leaves them out, as pyrofork's request: they are
/// read here as an empty list.
fn last_edit(server: &FakeServer) -> functions::stories::EditStory {
    let mut body = server
        .requests()
        .iter()
        .rev()
        .find(|r| r.constructor_id() == functions::stories::EditStory::CONSTRUCTOR_ID)
        .unwrap()
        .body
        .clone();
    functions::stories::EditStory::from_bytes(&body).unwrap_or_else(|_| {
        body.extend_from_slice(&[0x15, 0xc4, 0xb5, 0x1c, 0, 0, 0, 0]);
        functions::stories::EditStory::from_bytes(&body).unwrap()
    })
}

fn user_peer(user_id: i64) -> enums::InputPeer {
    types::InputPeerUser {
        user_id,
        access_hash: 7 * user_id,
    }
    .into()
}

#[tokio::test]
async fn requests_go_to_the_story_chat() {
    let serve = responder(move |r: &ReceivedRequest| {
        (REFUSED.contains(&r.constructor_id()) && !is_get_me(r))
            .then(|| vec![Reply::Error(400, "REFUSED".into())])
    });
    let server = FakeServer::start(TransportKind::Abridged, serve)
        .await
        .unwrap();
    let dir = WorkDir::new("story-bound");
    let client = client(&server, &dir).await;
    let bob = User {
        id: 8,
        ..User::default()
    };
    let channel = Chat::new(-1_000_000_000_400, ChatType::Channel);
    let mine = Story {
        id: 5,
        from_user: Some(bob),
        ..Story::default()
    };
    let channels = Story {
        id: 6,
        sender_chat: Some(channel),
        ..Story::default()
    };
    let channel_peer: enums::InputPeer = types::InputPeerChannel {
        channel_id: 400,
        access_hash: 4,
    }
    .into();

    // Replies go to the poster, as replies to the story.
    assert!(mine
        .reply_text(&client, "hi", SendOptions::default())
        .await
        .is_err());
    let sent: functions::messages::SendMessage = last(&server);
    assert_eq!(sent.peer, user_peer(8));
    let story_reply = |peer: enums::InputPeer, story_id| -> Option<enums::InputReplyTo> {
        Some(types::InputReplyToStory { peer, story_id }.into())
    };
    assert_eq!(sent.reply_to, story_reply(user_peer(8), 5));
    let other = SendOptions {
        reply_to_story_id: Some(7),
        ..SendOptions::default()
    };
    assert!(mine.reply_text(&client, "hi", other).await.is_err());
    let sent: functions::messages::SendMessage = last(&server);
    assert_eq!(sent.reply_to, story_reply(user_peer(8), 7));
    // Another story replied to wins, as pyrofork's reply_to_story_id.
    let other = SendMediaOptions {
        reply_to_story_id: Some(9),
        ..SendMediaOptions::default()
    };
    assert!(channels
        .reply_photo(&client, InputFile::Url("https://e.org/p.jpg".into()), other)
        .await
        .is_err());
    let media: functions::messages::SendMedia = last(&server);
    assert_eq!(media.peer, channel_peer);
    assert_eq!(media.reply_to, story_reply(channel_peer.clone(), 9));

    // Deleting and editing: the channel's story, else the account's.
    assert!(!mine.delete(&client).await.unwrap());
    let deleted: functions::stories::DeleteStories = last(&server);
    assert_eq!(
        (deleted.peer, deleted.id),
        (enums::InputPeer::InputPeerSelf, vec![5])
    );
    assert!(!channels.delete(&client).await.unwrap());
    let deleted: functions::stories::DeleteStories = last(&server);
    assert_eq!((deleted.peer, deleted.id), (channel_peer.clone(), vec![6]));
    assert!(channels
        .edit_caption(&client, "new", None, None)
        .await
        .is_err());
    let edited = last_edit(&server);
    assert_eq!(
        (edited.peer, edited.id, edited.caption),
        (channel_peer.clone(), 6, Some("new".into()))
    );
    assert!(mine
        .edit_photo(&client, InputFile::Url("https://e.org/p.jpg".into()))
        .await
        .is_err());
    let edited = last_edit(&server);
    assert_eq!(
        (edited.peer, edited.id, edited.caption),
        (enums::InputPeer::InputPeerSelf, 5, None)
    );
    assert!(matches!(
        edited.media,
        Some(enums::InputMedia::InputMediaPhotoExternal(_))
    ));

    // Links and reposts: the poster's story.
    assert!(mine.export_link(&client).await.is_err());
    let link: functions::stories::ExportStoryLink = last(&server);
    assert_eq!((link.peer, link.id), (user_peer(8), 5));
    assert!(channels
        .forward(
            &client,
            Some(PeerRef::Id(9)),
            ForwardStoryOptions::default()
        )
        .await
        .is_err());
    let repost: functions::stories::SendStory = last(&server);
    assert_eq!(
        (repost.peer, repost.fwd_from_id, repost.fwd_from_story),
        (user_peer(9), Some(channel_peer), Some(6))
    );

    // A story without its poster can't be replied to.
    assert!(matches!(
        Story::default().export_link(&client).await,
        Err(ClientError::InvalidArgument(_))
    ));
    assert!(matches!(
        Story::default()
            .download(&client, "x", DownloadOptions::default())
            .await,
        Err(ClientError::InvalidArgument(_))
    ));
}

/// A story's media to download: its photo, else animation, else video.
#[test]
fn stories_download_their_media() {
    let raw: enums::Photo = types::Photo {
        has_stickers: false,
        id: 3,
        access_hash: 4,
        file_reference: vec![5],
        date: 6,
        sizes: vec![types::PhotoSize {
            r#type: "x".into(),
            w: 1,
            h: 1,
            size: 1,
        }
        .into()],
        video_sizes: None,
        dc_id: 2,
    }
    .into();
    let photo = Photo::from_raw(&raw, None).unwrap();
    let story = Story {
        photo: Some(photo.clone()),
        ..Story::default()
    };
    assert_eq!(story.media_file().unwrap().file_id, photo.file_id);
    assert!(Story::default().media_file().is_none());
}
