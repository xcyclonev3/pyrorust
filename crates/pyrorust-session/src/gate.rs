//! A hook that sees every request a session sends and may refuse it.
//!
//! The gate holds no policy: it is given facts about the request and its
//! answer is obeyed.

use std::fmt;
use std::future::Future;
use std::sync::{Arc, PoisonError, RwLock};

/// What the library added to a request, or made itself. Do not allow a request just because
/// `internal` is set: only [`Internal::DcAuthorization`] is a request the library sends on its
/// own, and for the other two `id` is still the application's request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Internal {
    /// A request pyrorust sends itself: exporting or importing an authorization for another
    /// data center.
    DcAuthorization,
    /// The `invokeWithBusinessConnection` wrapper in `wrappers` is the library's; `id` is the
    /// application's own request and must be judged on its own.
    BusinessConnection,
    /// The `invokeWithoutUpdates` or `invokeWithTakeout` wrapper in `wrappers` is the library's;
    /// `id` is the application's own request and must be judged on its own.
    ClientWrapper,
}

tokio::task_local! {
    static INTERNAL: Internal;
}

/// Runs `fut` marked as library-internal. If a scope is already active, its
/// kind stays: the outermost scope wins.
///
/// For the library's own protocol paths; marking application requests defeats a policy.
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
    /// Set when the library is involved in the request. It vouches only for what it names: see
    /// [`Internal`]. Do not allow a request just because this is set.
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
