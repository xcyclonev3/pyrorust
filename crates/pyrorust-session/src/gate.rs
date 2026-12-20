//! A hook that sees every request a session sends and may refuse it.
//!
//! The gate holds no policy: it is given facts about the request and its
//! answer is obeyed.

use std::fmt;
use std::future::Future;
use std::sync::{Arc, PoisonError, RwLock};

/// A request made by the library itself rather than by the application.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Internal {
    /// Exporting or importing an authorization for another data center.
    DcAuthorization,
    /// A request sent on behalf of a business connection.
    BusinessConnection,
    /// A wrapper the client adds around the application's request.
    ClientWrapper,
}

tokio::task_local! {
    static INTERNAL: Internal;
}

/// Runs `fut` marked as library-internal. If a scope is already active, its
/// kind stays: the outermost scope wins.
pub async fn internal<F: Future>(kind: Internal, fut: F) -> F::Output {
    match current_internal() {
        Some(_) => fut.await,
        None => INTERNAL.scope(kind, fut).await,
    }
}

/// The kind of the active [`internal`] scope, if any.
pub fn current_internal() -> Option<Internal> {
    INTERNAL.try_with(|kind| *kind).ok()
}

/// What the gate is told about a request.
#[derive(Debug, Clone, Copy)]
pub struct RequestInfo<'a> {
    /// The constructor id of the request inside its wrappers.
    pub id: u32,
    /// Its TL name, or `"unknown"`.
    pub name: &'static str,
    /// The ids of the wrappers around it, outer first.
    pub wrappers: &'a [u32],
    /// Set when the library sends the request itself.
    pub internal: Option<Internal>,
    /// The data center the session talks to.
    pub dc_id: i32,
}

/// Decides whether a request may be sent: `Err(reason)` blocks it.
pub type RequestGate = Arc<dyn Fn(&RequestInfo<'_>) -> Result<(), String> + Send + Sync>;

/// A gate that can be replaced while the session runs. Clones share it.
#[derive(Clone, Default)]
pub struct GateSlot(Arc<RwLock<Option<RequestGate>>>);

impl GateSlot {
    /// Installs a gate, or removes it with `None`.
    pub fn set(&self, gate: Option<RequestGate>) {
        *self.0.write().unwrap_or_else(PoisonError::into_inner) = gate;
    }

    /// The current gate.
    pub fn get(&self) -> Option<RequestGate> {
        self.0
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl fmt::Debug for GateSlot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "GateSlot {{ set: {} }}", self.get().is_some())
    }
}
