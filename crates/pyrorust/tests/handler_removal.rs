//! pyrofork's `add_handler` / `remove_handler`: the handler and group given
//! back, and a handler (or a clone of it) removed from its group only; error
//! and disconnect handlers (D147).

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use pyrorust::dispatcher::{RawUpdate, Update};
use pyrorust::{Client, ClientConfig, Dispatcher, Handler};
use pyrorust_tl::enums;

fn logging(log: &Arc<Mutex<Vec<String>>>, name: &'static str) -> Handler {
    let log = log.clone();
    Handler::poll(
        move |_, _| {
            let log = log.clone();
            async move {
                log.lock().unwrap().push(name.into());
                Ok(())
            }
        },
        None,
    )
}

fn raw() -> RawUpdate {
    RawUpdate {
        update: enums::Update::UpdateConfig,
        users: HashMap::new(),
        chats: HashMap::new(),
    }
}

#[tokio::test]
async fn handlers_are_removed_from_their_group() {
    let log: Arc<Mutex<Vec<String>>> = Arc::default();
    let mut d = Dispatcher::default();
    let a = logging(&log, "a");
    let b = logging(&log, "b");
    d.add_handler(a.clone(), 0);
    d.add_handler(b.clone(), 1);
    d.add_handler(a.clone(), 2);
    assert!(a.same(&a.clone()));
    assert!(!a.same(&b));
    // Not in that group, or no such group.
    assert!(!d.remove_handler(&b, 0));
    assert!(!d.remove_handler(&a, 7));
    assert_eq!(d.len(), 3);
    // A clone is the same handler; only its group loses it.
    assert!(d.remove_handler(&a.clone(), 0));
    assert!(!d.remove_handler(&a, 0));
    assert_eq!(d.len(), 2);
    let client = Client::new(ClientConfig::new("handler-removal", 1, "x"));
    let poll = Update::Poll(Box::default());
    d.dispatch(&client, &raw(), Some(&poll)).await;
    assert_eq!(*log.lock().unwrap(), ["b", "a"]);
    assert!(d.remove_handler(&a, 2));
    assert!(d.remove_handler(&b, 1));
    assert!(d.is_empty());
}

#[tokio::test]
async fn error_and_disconnect_handlers_are_removed() {
    let mut d = Dispatcher::default();
    let error = Handler::error(|_, _, _| async { true });
    let other_error = Handler::error(|_, _, _| async { true });
    let disconnect = Handler::disconnect(|_| async {});
    d.add_handler(error.clone(), 5);
    d.add_handler(disconnect.clone(), 0);
    assert_eq!(d.len(), 0);
    // Error handlers belong to no group.
    assert!(!d.remove_handler(&other_error, 5));
    assert!(d.remove_handler(&error, 3));
    assert!(!d.remove_handler(&error, 5));
    // The disconnect handler goes whichever is given (pyrofork).
    assert!(d.remove_handler(&Handler::disconnect(|_| async {}), 9));
    assert!(!d.remove_handler(&disconnect, 0));
}

#[test]
fn the_client_gives_back_the_handler_and_its_group() {
    let client = Client::new(ClientConfig::new("handler-removal-client", 1, "x"));
    let log: Arc<Mutex<Vec<String>>> = Arc::default();
    let (handler, group) = client.add_handler(logging(&log, "a"), 4);
    assert_eq!(group, 4);
    assert!(!client.remove_handler(&handler, 0));
    assert!(client.remove_handler(&handler, group));
    assert!(!client.remove_handler(&handler, group));
}
