//! Calling the client from synchronous code.
//!
//! The API is async. [`block_on`] runs any of its futures to the end on one process-wide
//! multi-threaded runtime (the main loop), which keeps running the tasks of the clients started on
//! it (their sessions and handlers) between calls.
//!
//! ```no_run
//! use pyrorust::{sync, Client, ClientConfig};
//!
//! let client = Client::new(ClientConfig::new("my_account", 12345, "0123456789abcdef"));
//! sync::block_on(client.start())??;
//! let me = sync::block_on(client.get_me())??;
//! println!("{}", me.id);
//! # Ok::<(), pyrorust::ClientError>(())
//! ```

use std::future::Future;
use std::sync::OnceLock;

use tokio::runtime::{Builder, Runtime};

use crate::{Client, ClientError};

static RUNTIME: OnceLock<Result<Runtime, String>> = OnceLock::new();

/// The process-wide runtime of [`block_on`], built on first use.
pub fn runtime() -> Result<&'static Runtime, ClientError> {
    RUNTIME
        .get_or_init(|| {
            Builder::new_multi_thread()
                .enable_all()
                .thread_name("pyrorust-main")
                .build()
                .map_err(|e| e.to_string())
        })
        .as_ref()
        .map_err(|e| ClientError::Io(format!("unable to build the runtime: {e}")))
}

/// Runs `future` to the end on [`runtime`] and gives its output. Called from a task of another
/// runtime, which it must not block, it runs the future on a thread of its own; a future that needs
/// that other runtime to make progress (a client started on a single-threaded one) can't end then.
pub fn block_on<F>(future: F) -> Result<F::Output, ClientError>
where
    F: Future + Send,
    F::Output: Send,
{
    let runtime = runtime()?;
    if tokio::runtime::Handle::try_current().is_err() {
        return Ok(runtime.block_on(future));
    }
    std::thread::scope(|scope| {
        scope
            .spawn(|| runtime.block_on(future))
            .join()
            .map_err(|_| ClientError::Io("the future panicked".into()))
    })
}

/// Waits for a stop signal.
pub fn idle() -> Result<(), ClientError> {
    block_on(crate::methods::utilities::idle())
}

/// Starts the clients, waits for a stop signal and stops them.
pub fn compose(clients: &[Client], sequential: bool) -> Result<(), ClientError> {
    block_on(crate::methods::utilities::compose(clients, sequential))?
}
