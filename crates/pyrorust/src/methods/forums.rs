//! Forum topics (pyrofork `methods/forums`).

use pyrorust_tl::{enums, functions};

use crate::client::random_id;
use crate::types::{ForumTopic, ForumTopicCreated};
use crate::{Client, ClientError, PeerRef};

/// The general topic's id.
const GENERAL_TOPIC: i32 = 1;

/// What an edit of a topic changes (messages.editForumTopic's fields).
#[derive(Default)]
struct TopicEdit {
    title: Option<String>,
    icon_emoji_id: Option<i64>,
    closed: Option<bool>,
    hidden: Option<bool>,
}

impl Client {
    /// messages.editForumTopic, true as pyrofork's.
    async fn edit_topic(
        &self,
        chat: impl Into<PeerRef>,
        topic_id: i32,
        edit: TopicEdit,
    ) -> Result<bool, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        self.invoke(&functions::messages::EditForumTopic {
            peer,
            topic_id,
            title: edit.title,
            icon_emoji_id: edit.icon_emoji_id,
            closed: edit.closed,
            hidden: edit.hidden,
        })
        .await?;
        Ok(true)
    }

    /// Closes a topic (pyrofork `close_forum_topic`).
    pub async fn close_forum_topic(
        &self,
        chat: impl Into<PeerRef>,
        topic_id: i32,
    ) -> Result<bool, ClientError> {
        let edit = TopicEdit {
            closed: Some(true),
            ..TopicEdit::default()
        };
        self.edit_topic(chat, topic_id, edit).await
    }

    /// Reopens a topic (pyrofork `reopen_forum_topic`).
    pub async fn reopen_forum_topic(
        &self,
        chat: impl Into<PeerRef>,
        topic_id: i32,
    ) -> Result<bool, ClientError> {
        let edit = TopicEdit {
            closed: Some(false),
            ..TopicEdit::default()
        };
        self.edit_topic(chat, topic_id, edit).await
    }

    /// Changes a topic's title and icon; `None` keeps each (pyrofork
    /// `edit_forum_topic`).
    pub async fn edit_forum_topic(
        &self,
        chat: impl Into<PeerRef>,
        topic_id: i32,
        title: Option<&str>,
        icon_emoji_id: Option<i64>,
    ) -> Result<bool, ClientError> {
        let edit = TopicEdit {
            title: title.map(str::to_owned),
            icon_emoji_id,
            ..TopicEdit::default()
        };
        self.edit_topic(chat, topic_id, edit).await
    }

    /// Closes the general topic (pyrofork `close_general_topic`).
    pub async fn close_general_topic(&self, chat: impl Into<PeerRef>) -> Result<bool, ClientError> {
        self.close_forum_topic(chat, GENERAL_TOPIC).await
    }

    /// Reopens the general topic (pyrofork `reopen_general_topic`).
    pub async fn reopen_general_topic(
        &self,
        chat: impl Into<PeerRef>,
    ) -> Result<bool, ClientError> {
        self.reopen_forum_topic(chat, GENERAL_TOPIC).await
    }

    /// Renames the general topic (pyrofork `edit_general_topic`).
    pub async fn edit_general_topic(
        &self,
        chat: impl Into<PeerRef>,
        title: &str,
    ) -> Result<bool, ClientError> {
        self.edit_forum_topic(chat, GENERAL_TOPIC, Some(title), None)
            .await
    }

    /// Hides the general topic (pyrofork `hide_general_topic`).
    pub async fn hide_general_topic(&self, chat: impl Into<PeerRef>) -> Result<bool, ClientError> {
        let edit = TopicEdit {
            hidden: Some(true),
            ..TopicEdit::default()
        };
        self.edit_topic(chat, GENERAL_TOPIC, edit).await
    }

    /// Shows the general topic again (pyrofork `unhide_general_topic`).
    pub async fn unhide_general_topic(
        &self,
        chat: impl Into<PeerRef>,
    ) -> Result<bool, ClientError> {
        let edit = TopicEdit {
            hidden: Some(false),
            ..TopicEdit::default()
        };
        self.edit_topic(chat, GENERAL_TOPIC, edit).await
    }

    /// Creates a topic (pyrofork `create_forum_topic`): read from the
    /// second update's message, as pyrofork's; an answer without it is
    /// `UnexpectedAnswer`.
    pub async fn create_forum_topic(
        &self,
        chat: impl Into<PeerRef>,
        title: &str,
        icon_color: Option<i32>,
        icon_emoji_id: Option<i64>,
    ) -> Result<ForumTopicCreated, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        let updates = self
            .invoke(&functions::messages::CreateForumTopic {
                title_missing: false,
                peer,
                title: title.to_owned(),
                icon_color,
                icon_emoji_id,
                random_id: random_id(),
                send_as: None,
            })
            .await?;
        let list = match &updates {
            enums::Updates::Updates(u) => &u.updates,
            enums::Updates::UpdatesCombined(u) => &u.updates,
            _ => return Err(ClientError::UnexpectedAnswer("no updates in the answer")),
        };
        match list.get(1) {
            Some(enums::Update::UpdateNewMessage(u)) => Ok(ForumTopicCreated::from_raw(&u.message)),
            Some(enums::Update::UpdateNewChannelMessage(u)) => {
                Ok(ForumTopicCreated::from_raw(&u.message))
            }
            _ => Err(ClientError::UnexpectedAnswer(
                "no new message in the answer",
            )),
        }
    }

    /// Deletes a topic with its messages (pyrofork `delete_forum_topic`):
    /// false when that fails, as pyrofork's, which prints the error (here
    /// a warning).
    pub async fn delete_forum_topic(
        &self,
        chat: impl Into<PeerRef>,
        topic_id: i32,
    ) -> Result<bool, ClientError> {
        let deleted = async {
            let peer = self.resolve_peer(chat).await?;
            self.invoke(&functions::messages::DeleteTopicHistory {
                peer,
                top_msg_id: topic_id,
            })
            .await
        }
        .await;
        match deleted {
            Ok(_) => Ok(true),
            Err(e) => {
                tracing::warn!(error = %e, "unable to delete the forum topic");
                Ok(false)
            }
        }
    }

    /// The topics of a forum, `limit` of them (0: all; pyrofork
    /// `get_forum_topics`), in pages of up to 100. The next page starts
    /// after the last topic that isn't deleted, at the date of its last
    /// message (of its creation when the topics are in that order, or
    /// without its message), as pyrofork's and TDLib's; the same page twice
    /// ends it.
    pub async fn get_forum_topics(
        &self,
        chat: impl Into<PeerRef>,
        limit: usize,
    ) -> Result<Vec<ForumTopic>, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        let total = if limit == 0 { (1 << 31) - 1 } else { limit };
        let chunk = i32::try_from(total.min(100)).unwrap_or(100);
        let mut out = Vec::new();
        let (mut offset_date, mut offset_id, mut offset_topic) = (0, 0, 0);
        let mut offset_key = None;
        loop {
            let enums::messages::ForumTopics::ForumTopics(r) = self
                .invoke_with_sleep_threshold(
                    &functions::messages::GetForumTopics {
                        peer: peer.clone(),
                        q: None,
                        icon_emoji_id: None,
                        closed: None,
                        offset_date,
                        offset_id,
                        offset_topic,
                        limit: chunk,
                    },
                    -1,
                )
                .await?;
            for topic in &r.topics {
                out.push(ForumTopic::from_raw(topic));
                if out.len() >= total {
                    return Ok(out);
                }
            }
            let Some(last) = r.topics.iter().rev().find_map(|t| match t {
                enums::ForumTopic::ForumTopic(t) => Some(t),
                enums::ForumTopic::ForumTopicDeleted(_) => None,
            }) else {
                return Ok(out);
            };
            let top_message = r.messages.iter().find_map(|m| match m {
                enums::Message::Message(m) if m.id == last.top_message => Some(m.date),
                enums::Message::MessageService(m) if m.id == last.top_message => Some(m.date),
                _ => None,
            });
            let date = match top_message {
                Some(date) if !r.order_by_create_date => date,
                _ => last.date,
            };
            let next_key = (
                date,
                if top_message.is_some() {
                    last.top_message
                } else {
                    0
                },
                last.id,
            );
            if offset_key == Some(next_key) {
                return Ok(out);
            }
            offset_key = Some(next_key);
            (offset_date, offset_id, offset_topic) = next_key;
        }
    }

    /// Topics of a forum by their ids (pyrofork `get_forum_topics_by_id`;
    /// its single topic for a single id is a list of one). No ids is
    /// `InvalidArgument`, as pyrofork's ValueError.
    pub async fn get_forum_topics_by_id(
        &self,
        chat: impl Into<PeerRef>,
        topic_ids: &[i32],
    ) -> Result<Vec<ForumTopic>, ClientError> {
        if topic_ids.is_empty() {
            return Err(ClientError::InvalidArgument(
                "No argument supplied. Either pass topic_ids",
            ));
        }
        let peer = self.resolve_peer(chat).await?;
        let enums::messages::ForumTopics::ForumTopics(r) = self
            .invoke_with_sleep_threshold(
                &functions::messages::GetForumTopicsByID {
                    peer,
                    topics: topic_ids.to_vec(),
                },
                -1,
            )
            .await?;
        Ok(r.topics.iter().map(ForumTopic::from_raw).collect())
    }

    /// How many topics a forum has (pyrofork `get_forum_topics_count`).
    pub async fn get_forum_topics_count(
        &self,
        chat: impl Into<PeerRef>,
    ) -> Result<i32, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        let enums::messages::ForumTopics::ForumTopics(r) = self
            .invoke_with_sleep_threshold(
                &functions::messages::GetForumTopics {
                    peer,
                    q: None,
                    icon_emoji_id: None,
                    closed: None,
                    offset_date: 0,
                    offset_id: 0,
                    offset_topic: 0,
                    limit: 0,
                },
                -1,
            )
            .await?;
        Ok(r.count)
    }
}
