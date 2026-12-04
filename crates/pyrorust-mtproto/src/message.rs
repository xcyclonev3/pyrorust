//! Message ids, sequence numbers and outgoing messages
//! (port of pyrogram/session/internals/msg_id.py, seq_no.py, msg_factory.py).

use std::time::{SystemTime, UNIX_EPOCH};

use pyrorust_tl::core::Message;

/// Generates client msg_ids: `unix_time << 32`, +4 for each further id in the
/// same second (pyrofork's `MsgId`), never going back even if the clock does.
#[derive(Debug, Clone, Default)]
pub struct MsgIdGenerator {
    last: i64,
    time_offset: i64,
}

impl MsgIdGenerator {
    /// A generator with no server time offset.
    pub fn new() -> Self {
        Self::default()
    }

    /// Seconds added to the local clock (server time - local time).
    pub fn set_time_offset(&mut self, seconds: i64) {
        self.time_offset = seconds;
    }

    /// The current server time offset in seconds.
    pub fn time_offset(&self) -> i64 {
        self.time_offset
    }

    /// The next msg_id for the current time.
    pub fn generate(&mut self) -> i64 {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        self.generate_at(now)
    }

    /// The next msg_id at `unix_seconds` (local clock).
    pub fn generate_at(&mut self, unix_seconds: i64) -> i64 {
        let candidate = unix_seconds
            .saturating_add(self.time_offset)
            .saturating_mul(1 << 32);
        let id = if candidate > self.last {
            candidate
        } else {
            self.last.saturating_add(4)
        };
        self.last = id;
        id
    }
}

/// Sequence numbers: twice the number of content-related messages sent
/// before, plus one for content-related messages.
#[derive(Debug, Clone, Default)]
pub struct SeqNo {
    content_related_sent: i32,
}

impl SeqNo {
    /// The seq_no of the next message.
    pub fn next(&mut self, content_related: bool) -> i32 {
        let seq_no = self.content_related_sent.wrapping_mul(2) + i32::from(content_related);
        if content_related {
            self.content_related_sent = self.content_related_sent.wrapping_add(1);
        }
        seq_no
    }
}

/// `ping`, `http_wait`, `msgs_ack` and `msg_container` are not content-related.
const NOT_CONTENT_RELATED: [u32; 4] = [0x7abe77ec, 0x9299359f, 0x62d6b459, 0x73f1f8dc];

/// Whether a serialised body is content-related (needs an ack and a odd seq_no).
pub fn is_content_related(body: &[u8]) -> bool {
    match body.get(..4) {
        Some(id) => {
            let mut b = [0u8; 4];
            b.copy_from_slice(id);
            !NOT_CONTENT_RELATED.contains(&u32::from_le_bytes(b))
        }
        None => true,
    }
}

/// Numbers outgoing messages (pyrofork's `MsgFactory`).
#[derive(Debug, Clone, Default)]
pub struct MessageFactory {
    /// The msg_id generator (its time offset is corrected by the session).
    pub msg_ids: MsgIdGenerator,
    seq_no: SeqNo,
}

impl MessageFactory {
    /// A factory for a new session.
    pub fn new() -> Self {
        Self::default()
    }

    /// A message for a serialised body.
    pub fn new_message(&mut self, body: Vec<u8>) -> Message {
        let msg_id = self.msg_ids.generate();
        let seq_no = self.seq_no.next(is_content_related(&body));
        Message {
            msg_id,
            seq_no,
            body,
        }
    }
}
