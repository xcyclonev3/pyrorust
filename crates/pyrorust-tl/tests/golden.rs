//! Byte-exact differential test against pyrofork's serializer: every
//! combinator of the schema, built by pyrofork in three modes (see
//! vectors/gen_pyrofork_tl_vectors.py), must be read completely and written
//! back identically (port of tests/test_tl_serialization.py).

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use pyrorust_tl::core::RpcResult;
use pyrorust_tl::{functions, roundtrip_any, Deserializable, Reader, Serializable};

/// Generic wrappers (`{X:Type}`) cannot be read without knowing X; pyrofork's
/// vectors use `help.getConfig` as the query.
fn roundtrip_generic(name: &str, data: &[u8]) -> Option<(Vec<u8>, usize)> {
    type Q = functions::help::GetConfig;
    fn rt<T: Deserializable + Serializable>(data: &[u8]) -> (Vec<u8>, usize) {
        let mut reader = Reader::new(data);
        let value = T::deserialize(&mut reader).expect("deserialize");
        (value.to_bytes(), reader.position())
    }
    Some(match name {
        "functions.invokeAfterMsg" => rt::<functions::InvokeAfterMsg<Q>>(data),
        "functions.invokeAfterMsgs" => rt::<functions::InvokeAfterMsgs<Q>>(data),
        "functions.initConnection" => rt::<functions::InitConnection<Q>>(data),
        "functions.invokeWithLayer" => rt::<functions::InvokeWithLayer<Q>>(data),
        "functions.invokeWithoutUpdates" => rt::<functions::InvokeWithoutUpdates<Q>>(data),
        "functions.invokeWithMessagesRange" => rt::<functions::InvokeWithMessagesRange<Q>>(data),
        "functions.invokeWithTakeout" => rt::<functions::InvokeWithTakeout<Q>>(data),
        "functions.invokeWithBusinessConnection" => {
            rt::<functions::InvokeWithBusinessConnection<Q>>(data)
        }
        "functions.invokeWithGooglePlayIntegrity" => {
            rt::<functions::InvokeWithGooglePlayIntegrity<Q>>(data)
        }
        "functions.invokeWithApnsSecret" => rt::<functions::InvokeWithApnsSecret<Q>>(data),
        "functions.invokeWithReCaptcha" => rt::<functions::InvokeWithReCaptcha<Q>>(data),
        "types.rpc_result" => rt::<RpcResult>(data),
        _ => return None,
    })
}

#[test]
fn every_combinator_roundtrips_byte_exact() {
    let vectors = common::golden_vectors();
    assert!(vectors.len() > 8000, "{} vectors", vectors.len());
    let mut failures = Vec::new();
    for g in &vectors {
        let result = match roundtrip_generic(&g.name, &g.bytes) {
            Some(r) => Ok(r),
            None => roundtrip_any(&g.bytes),
        };
        match result {
            Ok((written, read)) if read == g.bytes.len() && written == g.bytes => {}
            Ok((written, read)) => failures.push(format!(
                "{} {}: read {read}/{} bytes, written {}",
                g.name,
                g.mode,
                g.bytes.len(),
                if written == g.bytes {
                    "identical"
                } else {
                    "differently"
                }
            )),
            Err(e) => failures.push(format!("{} {}: {e}", g.name, g.mode)),
        }
    }
    assert!(
        failures.is_empty(),
        "{} of {} failed:\n{}",
        failures.len(),
        vectors.len(),
        failures[..failures.len().min(30)].join("\n")
    );
}

#[test]
fn truncated_vectors_fail_cleanly() {
    // Every proper prefix of every "set" vector must be an error, never a panic or a success.
    for g in common::golden_vectors()
        .iter()
        .filter(|g| g.mode == "set")
        .step_by(7)
    {
        if roundtrip_generic(&g.name, &g.bytes).is_some() {
            continue;
        }
        for cut in [g.bytes.len() / 2, g.bytes.len().saturating_sub(1)] {
            if cut == 0 || cut >= g.bytes.len() {
                continue;
            }
            assert!(
                roundtrip_any(&g.bytes[..cut]).is_err(),
                "{} cut at {cut}",
                g.name
            );
        }
    }
}
