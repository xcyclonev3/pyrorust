//! Utility methods (port of pyrogram/methods/utilities: export_session_string,
//! ping, restart, run, idle, compose; start/stop/add_handler/remove_handler
//! live on the client itself).

use std::future::Future;
use std::pin::Pin;
use std::task::Poll;
use std::time::{Duration, Instant};

use pyrorust_tl::functions;

use crate::types::User;
use crate::{Client, ClientError};

impl Client {
    /// The session as a pyrofork-compatible session string (pyrofork
    /// `export_session_string`). It grants full access to the account: keep it secret.
    pub fn export_session_string(&self) -> Result<String, ClientError> {
        Ok(self.with_storage(|s| s.export_session_string())??)
    }

    /// Round-trip time of a `ping` to the server (pyrofork `ping`, which returns milliseconds).
    pub async fn ping(&self) -> Result<Duration, ClientError> {
        let mut id = [0u8; 8];
        // Any id will do: a failure of the random source keeps zeros.
        let _ = pyrorust_mtproto::encryption::random_bytes(&mut id);
        let started = Instant::now();
        self.invoke(&functions::Ping {
            ping_id: i64::from_le_bytes(id),
        })
        .await?;
        Ok(started.elapsed())
    }

    /// Starts, waits for a stop signal ([`idle`]) and stops (pyrofork `run`
    /// without a coroutine; to run a future instead, await it).
    pub async fn run(&self) -> Result<User, ClientError> {
        let me = self.start().await?;
        idle().await;
        self.stop().await;
        Ok(me)
    }

    /// Stops and starts again (pyrofork `restart`). As with [`Client::stop`],
    /// the handlers are removed: add them again afterwards.
    pub async fn restart(&self) -> Result<User, ClientError> {
        self.stop().await;
        self.start().await
    }
}

/// Waits for a stop signal: SIGINT (Ctrl+C), SIGTERM or SIGABRT (pyrofork
/// `idle`; Ctrl+C only off Unix). As pyrofork's, the signals stay caught
/// afterwards: they no longer end the process by themselves.
pub async fn idle() {
    let name = stop_signal().await;
    tracing::info!("Stop signal received ({name}). Exiting...");
}

#[cfg(unix)]
async fn stop_signal() -> &'static str {
    use tokio::signal::unix::{signal, SignalKind};
    const SIGABRT: i32 = 6;
    let mut signals = Vec::new();
    for (name, kind) in [
        ("SIGINT", SignalKind::interrupt()),
        ("SIGTERM", SignalKind::terminate()),
        ("SIGABRT", SignalKind::from_raw(SIGABRT)),
    ] {
        match signal(kind) {
            Ok(stream) => signals.push((name, stream)),
            Err(error) => tracing::warn!(%error, "unable to catch {name}"),
        }
    }
    std::future::poll_fn(|cx| {
        for (name, stream) in &mut signals {
            if stream.poll_recv(cx).is_ready() {
                return Poll::Ready(*name);
            }
        }
        Poll::Pending
    })
    .await
}

#[cfg(not(unix))]
async fn stop_signal() -> &'static str {
    if let Err(error) = tokio::signal::ctrl_c().await {
        tracing::warn!(%error, "unable to catch Ctrl+C");
        std::future::pending::<()>().await;
    }
    "SIGINT"
}

/// Starts the clients, waits for a stop signal ([`idle`]) and stops them
/// (pyrofork `compose`): one after the other when `sequential`, else all
/// together. A client that fails to start ends it with its error, before
/// the wait: when `sequential` the next ones aren't started; else the
/// others start anyway (pyrofork's `gather`), and the error is the one of
/// the first failing client in `clients`. As pyrofork's, the clients that
/// started stay started.
pub async fn compose(clients: &[Client], sequential: bool) -> Result<(), ClientError> {
    if sequential {
        for client in clients {
            client.start().await?;
        }
    } else {
        let started = join_all(clients.iter().map(|c| Box::pin(c.start())).collect()).await;
        if let Some(error) = started.into_iter().find_map(Result::err) {
            return Err(error);
        }
    }
    idle().await;
    if sequential {
        for client in clients {
            client.stop().await;
        }
    } else {
        join_all(clients.iter().map(|c| Box::pin(c.stop())).collect()).await;
    }
    Ok(())
}

/// Runs the futures together; their outputs in order (pyrofork's
/// `asyncio.gather`).
async fn join_all<F: Future + Unpin>(futures: Vec<F>) -> Vec<F::Output> {
    let mut pending: Vec<Option<F>> = futures.into_iter().map(Some).collect();
    let mut outputs: Vec<Option<F::Output>> = pending.iter().map(|_| None).collect();
    std::future::poll_fn(|cx| {
        let mut done = true;
        for (future, output) in pending.iter_mut().zip(outputs.iter_mut()) {
            if let Some(f) = future {
                match Pin::new(f).poll(cx) {
                    Poll::Ready(value) => {
                        *output = Some(value);
                        *future = None;
                    }
                    Poll::Pending => done = false,
                }
            }
        }
        if done {
            Poll::Ready(())
        } else {
            Poll::Pending
        }
    })
    .await;
    outputs.into_iter().flatten().collect()
}
