//! Suggested posts and view metrics (pyrofork
//! `methods/messages/approve_suggested_post.py`, `decline_suggested_post.py`
//! and `send_message_view_metrics.py`).

use pyrorust_tl::{functions, types};

use crate::client::random_id;
use crate::{Client, ClientError, PeerRef};

/// How a message was seen, for [`Client::send_message_view_metrics`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MessageViewMetrics {
    /// How long the message was in view, in milliseconds (at most 10⁹).
    pub time_in_view_ms: i32,
    /// How long the user was active with the message in view (at most 10⁹).
    pub active_time_in_view_ms: i32,
    /// The height of the message to the viewport's, per mille.
    pub height_to_viewport_ratio_per_mille: i32,
    /// How much of the message was seen, per mille (at most 1000).
    pub seen_range_ratio_per_mille: i32,
}

impl Client {
    /// Approves a post suggested to a channel, published now or at
    /// `send_date` (pyrofork `approve_suggested_post`).
    pub async fn approve_suggested_post(
        &self,
        chat: impl Into<PeerRef>,
        message_id: i32,
        send_date: Option<i32>,
    ) -> Result<bool, ClientError> {
        self.invoke(&functions::messages::ToggleSuggestedPostApproval {
            reject: false,
            peer: self.resolve_peer(chat).await?,
            msg_id: message_id,
            schedule_date: send_date,
            reject_comment: None,
        })
        .await?;
        Ok(true)
    }

    /// Declines a post suggested to a channel, with a comment (pyrofork
    /// `decline_suggested_post`).
    pub async fn decline_suggested_post(
        &self,
        chat: impl Into<PeerRef>,
        message_id: i32,
        comment: Option<&str>,
    ) -> Result<bool, ClientError> {
        self.invoke(&functions::messages::ToggleSuggestedPostApproval {
            reject: true,
            peer: self.resolve_peer(chat).await?,
            msg_id: message_id,
            schedule_date: None,
            reject_comment: comment.filter(|c| !c.is_empty()).map(str::to_owned),
        })
        .await?;
        Ok(true)
    }

    /// Tells Telegram how a message was seen (pyrofork
    /// `send_message_view_metrics`), as one view with a random non-zero id.
    /// Metrics out of range are `InvalidArgument`.
    pub async fn send_message_view_metrics(
        &self,
        chat: impl Into<PeerRef>,
        message_id: i32,
        metrics: MessageViewMetrics,
    ) -> Result<bool, ClientError> {
        let m = metrics;
        if !(0..=1_000_000_000).contains(&m.time_in_view_ms)
            || !(0..=1_000_000_000).contains(&m.active_time_in_view_ms)
            || m.height_to_viewport_ratio_per_mille < 0
            || !(0..=1000).contains(&m.seen_range_ratio_per_mille)
        {
            return Err(ClientError::InvalidArgument("Invalid metrics specified."));
        }
        // A random non-zero identifier of this view, as TDLib's.
        let view_id = match random_id() & i64::MAX {
            0 => 1,
            id => id,
        };
        self.invoke(&functions::messages::ReportReadMetrics {
            peer: self.resolve_peer(chat).await?,
            metrics: vec![types::InputMessageReadMetric {
                msg_id: message_id,
                view_id,
                time_in_view_ms: m.time_in_view_ms,
                active_time_in_view_ms: m.active_time_in_view_ms,
                height_to_viewport_ratio_permille: m.height_to_viewport_ratio_per_mille,
                seen_range_ratio_permille: m.seen_range_ratio_per_mille,
            }
            .into()],
        })
        .await
    }
}
