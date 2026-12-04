//! Flood waits and retries of Session.invoke (port of pyrofork tests/test_session_invoke.py).

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::sync::{Arc, Mutex};
use std::time::Duration;

use pyrorust_errors::RpcError;
use pyrorust_session::{retry, InvocationError, RetryPolicy};

/// Runs the retry loop over these answers; returns the result and the total time slept.
async fn invoke_with_answers(
    answers: Vec<Result<&'static str, InvocationError>>,
    sleep_threshold: i64,
) -> (Result<&'static str, InvocationError>, Duration) {
    let answers = Arc::new(Mutex::new(answers));
    let start = tokio::time::Instant::now();
    let policy = RetryPolicy {
        sleep_threshold,
        ..RetryPolicy::default()
    };
    let result = retry::run("Ping", &policy, || {
        let answers = answers.clone();
        async move { answers.lock().unwrap().remove(0) }
    })
    .await;
    (result, start.elapsed())
}

fn flood(seconds: u64) -> InvocationError {
    InvocationError::Rpc(RpcError::new(420, &format!("FLOOD_WAIT_{seconds}")))
}

fn failures() -> Vec<InvocationError> {
    vec![
        InvocationError::ConnectionLost,
        InvocationError::Rpc(RpcError::new(500, "INTERNAL")),
        InvocationError::Rpc(RpcError::new(503, "Timeout")),
        InvocationError::Timeout,
    ]
}

/// test_a_retried_request_keeps_its_sleep_threshold
#[tokio::test(start_paused = true)]
async fn a_retried_request_keeps_its_sleep_threshold() {
    for first in failures() {
        for threshold in [60, -1] {
            let (result, slept) = invoke_with_answers(
                vec![Err(first.clone()), Err(flood(30)), Ok("answer")],
                threshold,
            )
            .await;
            assert_eq!(result.unwrap(), "answer", "{first:?} {threshold}");
            assert!(slept >= Duration::from_secs(30), "slept {slept:?}");
        }
    }
}

/// test_a_retried_request_still_raises_flood_waits_over_its_sleep_threshold
#[tokio::test(start_paused = true)]
async fn flood_waits_over_the_threshold_are_returned() {
    let (result, slept) = invoke_with_answers(
        vec![Err(InvocationError::ConnectionLost), Err(flood(30))],
        20,
    )
    .await;
    match result {
        Err(InvocationError::Rpc(e)) => assert_eq!(e.value, Some(30)),
        other => panic!("{other:?}"),
    }
    assert!(slept < Duration::from_secs(30));
}

#[tokio::test(start_paused = true)]
async fn retries_are_limited() {
    let answers: Vec<_> = (0..12)
        .map(|_| Err(InvocationError::ConnectionLost))
        .collect();
    let (result, _) = invoke_with_answers(answers, 10).await;
    assert!(matches!(result, Err(InvocationError::ConnectionLost)));
}

#[tokio::test(start_paused = true)]
async fn other_rpc_errors_are_returned_at_once() {
    let (result, slept) = invoke_with_answers(
        vec![Err(InvocationError::Rpc(RpcError::new(
            400,
            "PEER_ID_INVALID",
        )))],
        10,
    )
    .await;
    assert!(matches!(result, Err(InvocationError::Rpc(_))));
    assert_eq!(slept, Duration::ZERO);
}

#[test]
fn the_name_of_a_query_is_the_one_inside_its_wrappers() {
    use pyrorust_tl::{functions, Serializable};
    let query = functions::InvokeWithoutUpdates {
        query: functions::InvokeWithBusinessConnection {
            connection_id: "c".into(),
            query: functions::Ping { ping_id: 1 },
        },
    };
    assert_eq!(retry::query_name(&query.to_bytes()), "ping");
    let takeout = functions::InvokeWithTakeout {
        takeout_id: 5,
        query: functions::help::GetConfig {},
    };
    assert_eq!(retry::query_name(&takeout.to_bytes()), "help.getConfig");
    assert_eq!(retry::query_name(&[1, 2]), "unknown");
}
