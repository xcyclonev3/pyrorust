//! The retry loop of `Session.invoke`: flood waits up to a threshold, and
//! retries after connection errors, 500 and 503.

use std::future::Future;
use std::time::Duration;

use crate::error::InvocationError;

/// How `invoke` retries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RetryPolicy {
    /// Retries after connection errors, 500 and 503.
    pub retries: u32,
    /// Flood waits up to this many seconds are slept through; longer ones are returned. Negative:
    /// always sleep.
    pub sleep_threshold: i64,
    /// Pause before a retry (0.5 s).
    pub retry_delay: Duration,
}

impl Default for RetryPolicy {
    fn default() -> Self {
        RetryPolicy {
            retries: 10,
            sleep_threshold: 10,
            retry_delay: Duration::from_millis(500),
        }
    }
}

/// Runs `attempt` until it succeeds or fails for good.
pub async fn run<T, F, Fut>(
    query_name: &str,
    policy: &RetryPolicy,
    mut attempt: F,
) -> Result<T, InvocationError>
where
    F: FnMut() -> Fut,
    Fut: Future<Output = Result<T, InvocationError>>,
{
    let mut retries_left = policy.retries;
    loop {
        let error = match attempt().await {
            Ok(value) => return Ok(value),
            Err(e) => e,
        };
        if let Some(seconds) = error.flood_wait() {
            let seconds_i64 = i64::try_from(seconds).unwrap_or(i64::MAX);
            if policy.sleep_threshold >= 0 && seconds_i64 > policy.sleep_threshold {
                return Err(error);
            }
            tracing::warn!(
                query = query_name,
                seconds,
                "waiting before continuing (flood wait)"
            );
            tokio::time::sleep(Duration::from_secs(seconds)).await;
            continue;
        }
        if error.is_retryable() {
            if retries_left == 0 {
                return Err(error);
            }
            let attempt_no = policy.retries - retries_left + 1;
            if retries_left < 2 {
                tracing::warn!(query = query_name, attempt = attempt_no, error = %error, "retrying");
            } else {
                tracing::info!(query = query_name, attempt = attempt_no, error = %error, "retrying");
            }
            retries_left -= 1;
            tokio::time::sleep(policy.retry_delay).await;
            continue;
        }
        return Err(error);
    }
}

/// `invokeWithoutUpdates`, `invokeWithTakeout`, `invokeWithBusinessConnection`:
/// errors and logs are about the query inside them.
const WRAPPERS: [u32; 3] = [0xbf9459b7, 0xaca9fd2e, 0xdd289f8e];

/// Walks the wrappers of a serialised request, calling `on_wrapper` with
/// each wrapper id from the outer one to the inner one, and returns the id
/// of the request inside. Allocates nothing; never panics.
fn walk(request: &[u8], mut on_wrapper: impl FnMut(u32)) -> u32 {
    let mut data = request;
    loop {
        let Some(id) = data
            .get(..4)
            .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        else {
            return 0;
        };
        let skip = match id {
            0xbf9459b7 => Some(4),
            0xaca9fd2e => Some(12),
            0xdd289f8e => tl_string_len(&data[4..]).map(|n| 4 + n),
            _ => None,
        };
        match skip.filter(|n| {
            WRAPPERS.contains(&id) && n.checked_add(4).is_some_and(|end| end <= data.len())
        }) {
            Some(n) => {
                on_wrapper(id);
                data = &data[n..];
            }
            None => return id,
        }
    }
}

/// Peels the wrappers off a serialised request: the ids of the wrappers
/// from the outer one to the inner one, and the id of the request inside.
///
/// A truncated or malformed wrapper ends the peeling and is reported as the
/// inner id itself; a body shorter than 4 bytes gives id 0. Never panics.
pub fn peel(request: &[u8]) -> (Vec<u32>, u32) {
    let mut wrappers = Vec::new();
    let id = walk(request, |w| wrappers.push(w));
    (wrappers, id)
}

/// The TL name of a serialised request, looking inside the wrappers.
///
/// Same rules as [`peel`] (a short body is `"unknown"`); allocates nothing.
pub fn query_name(request: &[u8]) -> &'static str {
    pyrorust_tl::name_for_id(walk(request, |_| {})).unwrap_or("unknown")
}

/// Serialised length (with padding) of the TL string at the start of `data`.
fn tl_string_len(data: &[u8]) -> Option<usize> {
    let first = *data.first()?;
    let (header, len) = if first <= 253 {
        (1, usize::from(first))
    } else {
        let b = data.get(1..4)?;
        (
            4,
            usize::from(b[0]) | usize::from(b[1]) << 8 | usize::from(b[2]) << 16,
        )
    };
    Some((header + len).next_multiple_of(4))
}
