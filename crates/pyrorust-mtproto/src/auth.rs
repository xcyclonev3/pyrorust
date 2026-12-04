//! Authorization key generation (port of pyrogram/session/auth.py), as a
//! sans-I/O state machine plus an async driver.
//!
//! <https://core.telegram.org/mtproto/auth_key>. Compared with pyrofork:
//! every nonce is checked as soon as its message arrives, the DH parameters
//! and `g_a` are validated *before* `g_b` is sent, the answer's SHA-1 is
//! checked over the bytes actually received, and `dh_gen_ok` must carry the
//! expected `new_nonce_hash1` (`dh_gen_retry`/`dh_gen_fail` are errors).

use pyrorust_crypto::{
    check_dh_prime, check_dh_public_value, check_g, dh_mod_pow, ige256_decrypt, ige256_encrypt,
    sha1, split_pq, CryptoError, RsaPublicKey, SERVER_PUBLIC_KEYS,
};
use pyrorust_tl::{
    enums, functions, types, Deserializable, DeserializeError, Reader, Serializable,
};

use crate::connection::{ConnectionError, ConnectionReader, ConnectionWriter};
use crate::encryption::{
    pack_plain, random_bytes, unpack_plain, AuthKey, RandomError, SecurityError,
};
use crate::message::MsgIdGenerator;

/// Why the key exchange failed.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum AuthError {
    /// A check of the exchange failed (pyrofork: `SecurityCheckMismatch`).
    #[error("security check failed: {0}")]
    Check(&'static str),
    /// A cryptographic check failed (pq, RSA, DH).
    #[error(transparent)]
    Crypto(#[from] CryptoError),
    /// A malformed answer.
    #[error("malformed answer: {0}")]
    Deserialize(#[from] DeserializeError),
    /// A malformed plain packet.
    #[error("malformed packet: {0}")]
    Packet(#[from] SecurityError),
    /// None of the server's key fingerprints is known.
    #[error("no known server public key among {0:?}")]
    UnknownFingerprints(Vec<i64>),
    /// The server answered `server_DH_params_fail`, `dh_gen_retry` or `dh_gen_fail`.
    #[error("the server refused the key exchange ({0})")]
    Refused(&'static str),
    /// The OS random number generator failed.
    #[error(transparent)]
    Random(#[from] RandomError),
    /// The connection failed.
    #[error(transparent)]
    Connection(#[from] ConnectionError),
}

/// The result of a successful exchange.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneratedKey {
    /// The new authorization key.
    pub auth_key: AuthKey,
    /// Server time minus local time, in seconds.
    pub time_offset: i32,
    /// The first server salt: `new_nonce[0..8] XOR server_nonce[0..8]`.
    pub first_salt: i64,
}

/// A source of random bytes (the OS one in production, fixed bytes in tests).
pub type Random<'a> = &'a mut dyn FnMut(&mut [u8]) -> Result<(), RandomError>;

/// Waiting for `resPQ`.
#[derive(Debug, Clone)]
pub struct Step1 {
    nonce: [u8; 16],
}

/// Waiting for `server_DH_params`.
#[derive(Debug, Clone)]
pub struct Step2 {
    nonce: [u8; 16],
    server_nonce: [u8; 16],
    new_nonce: [u8; 32],
}

/// Waiting for `dh_gen_ok`.
#[derive(Clone)]
pub struct Step3 {
    nonce: [u8; 16],
    server_nonce: [u8; 16],
    new_nonce: [u8; 32],
    auth_key: [u8; 256],
    time_offset: i32,
}

impl std::fmt::Debug for Step3 {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Step3").finish_non_exhaustive()
    }
}

fn check(condition: bool, what: &'static str) -> Result<(), AuthError> {
    if condition {
        Ok(())
    } else {
        Err(AuthError::Check(what))
    }
}

/// Step 1: `req_pq_multi` with a new nonce.
pub fn step1(rng: Random<'_>) -> Result<(Step1, Vec<u8>), AuthError> {
    let mut nonce = [0u8; 16];
    rng(&mut nonce)?;
    Ok((Step1 { nonce }, functions::ReqPqMulti { nonce }.to_bytes()))
}

/// Steps 2-4: checks `resPQ`, factors pq and sends the RSA-encrypted
/// `p_q_inner_data` with `req_DH_params`. `keys` are the known server keys
/// ([`SERVER_PUBLIC_KEYS`] in production).
pub fn step2(
    state: Step1,
    response: &[u8],
    keys: &[RsaPublicKey],
    rng: Random<'_>,
) -> Result<(Step2, Vec<u8>), AuthError> {
    let enums::ResPQ::ResPQ(res_pq) = enums::ResPQ::from_bytes(response)?;
    check(res_pq.nonce == state.nonce, "res_pq.nonce == nonce")?;
    let key = res_pq
        .server_public_key_fingerprints
        .iter()
        .find_map(|fp| keys.iter().find(|k| k.fingerprint == *fp))
        .ok_or_else(|| {
            AuthError::UnknownFingerprints(res_pq.server_public_key_fingerprints.clone())
        })?;

    check(
        res_pq.pq.len() <= 8 && !res_pq.pq.is_empty(),
        "len(pq) <= 8",
    )?;
    let mut pq_bytes = [0u8; 8];
    pq_bytes[8 - res_pq.pq.len()..].copy_from_slice(&res_pq.pq);
    let (p, q) = split_pq(u64::from_be_bytes(pq_bytes))?;

    let mut new_nonce = [0u8; 32];
    rng(&mut new_nonce)?;
    let inner = types::PQInnerData {
        pq: res_pq.pq.clone(),
        p: p.to_be_bytes().to_vec(),
        q: q.to_be_bytes().to_vec(),
        nonce: state.nonce,
        server_nonce: res_pq.server_nonce,
        new_nonce,
    }
    .to_bytes();
    // sha1 + data + random padding to 255 bytes, then raw RSA (pyrofork's padding).
    let mut data_with_hash = sha1(&[&inner]).to_vec();
    data_with_hash.extend_from_slice(&inner);
    let mut padding = vec![0u8; (255 - data_with_hash.len() % 255) % 255];
    rng(&mut padding)?;
    data_with_hash.extend_from_slice(&padding);
    let encrypted_data = key.encrypt(&data_with_hash)?.to_vec();

    let request = functions::ReqDHParams {
        nonce: state.nonce,
        server_nonce: res_pq.server_nonce,
        p: p.to_be_bytes().to_vec(),
        q: q.to_be_bytes().to_vec(),
        public_key_fingerprint: key.fingerprint,
        encrypted_data,
    };
    Ok((
        Step2 {
            nonce: state.nonce,
            server_nonce: res_pq.server_nonce,
            new_nonce,
        },
        request.to_bytes(),
    ))
}

/// The temporary AES key and IV derived from the nonces.
pub fn tmp_aes_key_iv(new_nonce: &[u8; 32], server_nonce: &[u8; 16]) -> ([u8; 32], [u8; 32]) {
    let ns = sha1(&[new_nonce, server_nonce]);
    let sn = sha1(&[server_nonce, new_nonce]);
    let nn = sha1(&[new_nonce, new_nonce]);
    let mut key = [0u8; 32];
    key[..20].copy_from_slice(&ns);
    key[20..].copy_from_slice(&sn[..12]);
    let mut iv = [0u8; 32];
    iv[..8].copy_from_slice(&sn[12..]);
    iv[8..28].copy_from_slice(&nn);
    iv[28..].copy_from_slice(&new_nonce[..4]);
    (key, iv)
}

/// Steps 5-6: decrypts and checks `server_DH_inner_data`, computes `g_b`
/// and the key, and sends `set_client_DH_params`. `now` is the local unix time.
pub fn step3(
    state: Step2,
    response: &[u8],
    now: i32,
    rng: Random<'_>,
) -> Result<(Step3, Vec<u8>), AuthError> {
    let params = match enums::ServerDHParams::from_bytes(response)? {
        enums::ServerDHParams::ServerDHParamsOk(ok) => ok,
        enums::ServerDHParams::ServerDHParamsFail(_) => {
            return Err(AuthError::Refused("server_DH_params_fail"))
        }
    };
    check(
        params.nonce == state.nonce,
        "server_dh_params.nonce == nonce",
    )?;
    check(
        params.server_nonce == state.server_nonce,
        "server_dh_params.server_nonce == server_nonce",
    )?;

    let (key, iv) = tmp_aes_key_iv(&state.new_nonce, &state.server_nonce);
    let answer_with_hash = ige256_decrypt(&params.encrypted_answer, &key, &iv)?;
    check(answer_with_hash.len() > 20, "len(answer_with_hash) > 20")?;
    let answer = &answer_with_hash[20..];
    let mut reader = Reader::new(answer);
    let enums::ServerDHInnerData::ServerDHInnerData(inner) =
        enums::ServerDHInnerData::deserialize(&mut reader)?;
    // https://core.telegram.org/mtproto/security_guidelines#checking-sha1-hash-values
    check(
        sha1(&[&answer[..reader.position()]])[..] == answer_with_hash[..20],
        "answer_with_hash[:20] == sha1(answer)",
    )?;
    check(
        inner.nonce == state.nonce,
        "server_dh_inner_data.nonce == nonce",
    )?;
    check(
        inner.server_nonce == state.server_nonce,
        "server_dh_inner_data.server_nonce == server_nonce",
    )?;

    check_dh_prime(&inner.dh_prime)?;
    check_g(inner.g, &inner.dh_prime)?;
    check_dh_public_value(&inner.g_a, &inner.dh_prime)?;

    let mut b = [0u8; 256];
    rng(&mut b)?;
    // check_g guarantees 1 < g.
    let g_b = dh_mod_pow(&(inner.g as u32).to_be_bytes(), &b, &inner.dh_prime)?;
    check_dh_public_value(&g_b, &inner.dh_prime)?;
    let auth_key = dh_mod_pow(&inner.g_a, &b, &inner.dh_prime)?;

    let client_inner = types::ClientDHInnerData {
        nonce: state.nonce,
        server_nonce: state.server_nonce,
        retry_id: 0,
        g_b: g_b.to_vec(),
    }
    .to_bytes();
    let mut data_with_hash = sha1(&[&client_inner]).to_vec();
    data_with_hash.extend_from_slice(&client_inner);
    let mut padding = vec![0u8; (16 - data_with_hash.len() % 16) % 16];
    rng(&mut padding)?;
    data_with_hash.extend_from_slice(&padding);
    let encrypted_data = ige256_encrypt(&data_with_hash, &key, &iv)?;

    let request = functions::SetClientDHParams {
        nonce: state.nonce,
        server_nonce: state.server_nonce,
        encrypted_data,
    };
    let next = Step3 {
        nonce: state.nonce,
        server_nonce: state.server_nonce,
        new_nonce: state.new_nonce,
        auth_key,
        time_offset: inner.server_time.wrapping_sub(now),
    };
    Ok((next, request.to_bytes()))
}

/// `new_nonce_hash{n}`: the last 128 bits of `sha1(new_nonce + n + sha1(auth_key)[0..8])`.
pub fn new_nonce_hash(new_nonce: &[u8; 32], n: u8, auth_key: &[u8; 256]) -> [u8; 16] {
    let aux_hash = sha1(&[auth_key]);
    let hash = sha1(&[new_nonce, &[n], &aux_hash[..8]]);
    let mut out = [0u8; 16];
    out.copy_from_slice(&hash[4..]);
    out
}

/// Steps 7-9: checks `dh_gen_ok` and returns the key and the first salt.
pub fn finish(state: Step3, response: &[u8]) -> Result<GeneratedKey, AuthError> {
    let ok = match enums::SetClientDHParamsAnswer::from_bytes(response)? {
        enums::SetClientDHParamsAnswer::DhGenOk(ok) => ok,
        enums::SetClientDHParamsAnswer::DhGenRetry(_) => {
            return Err(AuthError::Refused("dh_gen_retry"))
        }
        enums::SetClientDHParamsAnswer::DhGenFail(_) => {
            return Err(AuthError::Refused("dh_gen_fail"))
        }
    };
    check(
        ok.nonce == state.nonce,
        "set_client_dh_params_answer.nonce == nonce",
    )?;
    check(
        ok.server_nonce == state.server_nonce,
        "set_client_dh_params_answer.server_nonce == server_nonce",
    )?;
    check(
        ok.new_nonce_hash1 == new_nonce_hash(&state.new_nonce, 1, &state.auth_key),
        "new_nonce_hash1 == sha1(new_nonce + 1 + auth_key_aux_hash)",
    )?;
    let mut salt = [0u8; 8];
    for (i, s) in salt.iter_mut().enumerate() {
        *s = state.new_nonce[i] ^ state.server_nonce[i];
    }
    Ok(GeneratedKey {
        auth_key: AuthKey::from_bytes(state.auth_key),
        time_offset: state.time_offset,
        first_salt: i64::from_le_bytes(salt),
    })
}

fn unix_now() -> i32 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i32)
        .unwrap_or(0)
}

/// Runs the exchange over a fresh connection with Telegram's server keys.
pub async fn generate_auth_key(
    reader: &mut ConnectionReader,
    writer: &mut ConnectionWriter,
) -> Result<GeneratedKey, AuthError> {
    generate_auth_key_with_keys(reader, writer, &SERVER_PUBLIC_KEYS).await
}

/// Runs the exchange with a custom list of server keys (test servers).
pub async fn generate_auth_key_with_keys(
    reader: &mut ConnectionReader,
    writer: &mut ConnectionWriter,
    keys: &[RsaPublicKey],
) -> Result<GeneratedKey, AuthError> {
    let mut msg_ids = MsgIdGenerator::new();
    let mut rng = |buf: &mut [u8]| random_bytes(buf);
    let mut invoke = async |request: Vec<u8>| -> Result<Vec<u8>, AuthError> {
        writer
            .send(&pack_plain(msg_ids.generate(), &request))
            .await?;
        let packet = reader.recv().await?;
        Ok(unpack_plain(&packet)?)
    };
    let (s1, request) = step1(&mut rng)?;
    let (s2, request) = step2(s1, &invoke(request).await?, keys, &mut rng)?;
    let (s3, request) = step3(s2, &invoke(request).await?, unix_now(), &mut rng)?;
    let key = finish(s3, &invoke(request).await?)?;
    tracing::info!(auth_key_id = key.auth_key.id_i64(), "auth key created");
    Ok(key)
}
