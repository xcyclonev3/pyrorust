//! A fake Telegram server for offline tests (feature `testing`).
//!
//! [`FakeAuthServer`] plays the server side of the key exchange with a test
//! RSA key, so the client state machine can be tested end to end without
//! Telegram's private keys.

use pyrorust_crypto::{
    dh_mod_pow, ige256_decrypt, ige256_encrypt, sha1, RsaPublicKey, CURRENT_DH_PRIME,
};
use pyrorust_tl::{enums, functions, types, Deserializable, Reader, Serializable};

use crate::auth::{new_nonce_hash, tmp_aes_key_iv};

/// What the fake server does wrong, to test the client's checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Misbehaviour {
    /// Nothing: a correct server.
    #[default]
    None,
    /// `resPQ` echoes another nonce.
    WrongNonce,
    /// `resPQ` lists only unknown key fingerprints.
    UnknownFingerprint,
    /// `pq` is a prime.
    PrimePq,
    /// `server_DH_params_fail` instead of the parameters.
    DhParamsFail,
    /// A DH prime other than Telegram's.
    WrongDhPrime,
    /// `g_a = 1`.
    BadGA,
    /// The answer's SHA-1 does not match.
    BadAnswerHash,
    /// `dh_gen_fail` at the end.
    DhGenFail,
    /// `dh_gen_ok` with a wrong `new_nonce_hash1`.
    BadNewNonceHash,
}

/// The server side of the key exchange.
pub struct FakeAuthServer {
    key: RsaPublicKey,
    private_exponent: Vec<u8>,
    misbehaviour: Misbehaviour,
    server_nonce: [u8; 16],
    nonce: [u8; 16],
    new_nonce: [u8; 32],
    a: [u8; 256],
    server_time: i32,
    auth_key: Option<[u8; 256]>,
}

impl std::fmt::Debug for FakeAuthServer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FakeAuthServer")
            .field("misbehaviour", &self.misbehaviour)
            .finish_non_exhaustive()
    }
}

impl FakeAuthServer {
    /// A server with the RSA key `key` (private exponent `d`, big-endian).
    pub fn new(
        key: RsaPublicKey,
        d: Vec<u8>,
        misbehaviour: Misbehaviour,
        server_time: i32,
    ) -> Self {
        FakeAuthServer {
            key,
            private_exponent: d,
            misbehaviour,
            server_nonce: [0x5a; 16],
            nonce: [0; 16],
            new_nonce: [0; 32],
            a: [0x77; 256],
            server_time,
            auth_key: None,
        }
    }

    /// The key the server computed, once the exchange is done.
    pub fn auth_key(&self) -> Option<[u8; 256]> {
        self.auth_key
    }

    /// Answers one request of the exchange (plain message bodies).
    pub fn handle(&mut self, request: &[u8]) -> Result<Vec<u8>, String> {
        let id = u32::from_bytes(request).map_err(|e| e.to_string())?;
        match id {
            0xbe7e8ef1 => self.req_pq(request),
            0xd712e4be => self.req_dh_params(request),
            0xf5045f1f => self.set_client_dh_params(request),
            other => Err(format!("unexpected request {other:#x}")),
        }
    }

    fn req_pq(&mut self, request: &[u8]) -> Result<Vec<u8>, String> {
        let req = functions::ReqPqMulti::from_bytes(request).map_err(|e| e.to_string())?;
        self.nonce = req.nonce;
        let pq: u64 = if self.misbehaviour == Misbehaviour::PrimePq {
            0x5391_1073
        } else {
            0x17ED_4894_1A08_F981
        };
        let nonce = if self.misbehaviour == Misbehaviour::WrongNonce {
            [9; 16]
        } else {
            req.nonce
        };
        let fingerprint = if self.misbehaviour == Misbehaviour::UnknownFingerprint {
            42
        } else {
            self.key.fingerprint
        };
        Ok(enums::ResPQ::from(types::ResPQ {
            nonce,
            server_nonce: self.server_nonce,
            pq: pq
                .to_be_bytes()
                .iter()
                .copied()
                .skip_while(|b| *b == 0)
                .collect(),
            server_public_key_fingerprints: vec![fingerprint],
        })
        .to_bytes())
    }

    fn req_dh_params(&mut self, request: &[u8]) -> Result<Vec<u8>, String> {
        let req = functions::ReqDHParams::from_bytes(request).map_err(|e| e.to_string())?;
        if self.misbehaviour == Misbehaviour::DhParamsFail {
            return Ok(enums::ServerDHParams::from(types::ServerDHParamsFail {
                nonce: req.nonce,
                server_nonce: self.server_nonce,
                new_nonce_hash: [0; 16],
            })
            .to_bytes());
        }
        // RSA decryption with the private exponent: sha1 (20) + p_q_inner_data + padding.
        let plain = dh_mod_pow(
            &req.encrypted_data,
            &self.private_exponent,
            &self.key.modulus,
        )
        .map_err(|e| e.to_string())?;
        let data = &plain[1..]; // 255 bytes were encrypted
        let mut reader = Reader::new(&data[20..]);
        let enums::PQInnerData::PQInnerData(inner) =
            enums::PQInnerData::deserialize(&mut reader).map_err(|e| e.to_string())?
        else {
            return Err("unexpected p_q_inner_data constructor".into());
        };
        if sha1(&[&data[20..20 + reader.position()]])[..] != data[..20] {
            return Err("p_q_inner_data hash mismatch".into());
        }
        if inner.nonce != self.nonce || inner.server_nonce != self.server_nonce {
            return Err("nonce mismatch".into());
        }
        if inner.p != 0x494C_553Bu32.to_be_bytes() || inner.q != 0x5391_1073u32.to_be_bytes() {
            return Err("wrong p, q".into());
        }
        self.new_nonce = inner.new_nonce;

        let mut dh_prime = CURRENT_DH_PRIME.to_vec();
        if self.misbehaviour == Misbehaviour::WrongDhPrime {
            dh_prime[255] ^= 2;
        }
        let g_a = if self.misbehaviour == Misbehaviour::BadGA {
            let mut one = vec![0u8; 256];
            one[255] = 1;
            one
        } else {
            dh_mod_pow(&[3], &self.a, &CURRENT_DH_PRIME)
                .map_err(|e| e.to_string())?
                .to_vec()
        };
        let answer = enums::ServerDHInnerData::from(types::ServerDHInnerData {
            nonce: self.nonce,
            server_nonce: self.server_nonce,
            g: 3,
            dh_prime,
            g_a,
            server_time: self.server_time,
        })
        .to_bytes();
        let mut with_hash = sha1(&[&answer]).to_vec();
        if self.misbehaviour == Misbehaviour::BadAnswerHash {
            with_hash[0] ^= 1;
        }
        with_hash.extend_from_slice(&answer);
        with_hash.resize(with_hash.len().next_multiple_of(16), 0);
        let (key, iv) = tmp_aes_key_iv(&self.new_nonce, &self.server_nonce);
        let encrypted_answer = ige256_encrypt(&with_hash, &key, &iv).map_err(|e| e.to_string())?;
        Ok(enums::ServerDHParams::from(types::ServerDHParamsOk {
            nonce: self.nonce,
            server_nonce: self.server_nonce,
            encrypted_answer,
        })
        .to_bytes())
    }

    fn set_client_dh_params(&mut self, request: &[u8]) -> Result<Vec<u8>, String> {
        let req = functions::SetClientDHParams::from_bytes(request).map_err(|e| e.to_string())?;
        let (key, iv) = tmp_aes_key_iv(&self.new_nonce, &self.server_nonce);
        let plain = ige256_decrypt(&req.encrypted_data, &key, &iv).map_err(|e| e.to_string())?;
        let mut reader = Reader::new(&plain[20..]);
        let enums::ClientDHInnerData::ClientDHInnerData(inner) =
            enums::ClientDHInnerData::deserialize(&mut reader).map_err(|e| e.to_string())?;
        if sha1(&[&plain[20..20 + reader.position()]])[..] != plain[..20] {
            return Err("client_DH_inner_data hash mismatch".into());
        }
        let auth_key =
            dh_mod_pow(&inner.g_b, &self.a, &CURRENT_DH_PRIME).map_err(|e| e.to_string())?;
        self.auth_key = Some(auth_key);
        let mut hash = new_nonce_hash(&self.new_nonce, 1, &auth_key);
        if self.misbehaviour == Misbehaviour::BadNewNonceHash {
            hash[0] ^= 1;
        }
        Ok(match self.misbehaviour {
            Misbehaviour::DhGenFail => enums::SetClientDHParamsAnswer::from(types::DhGenFail {
                nonce: self.nonce,
                server_nonce: self.server_nonce,
                new_nonce_hash3: new_nonce_hash(&self.new_nonce, 3, &auth_key),
            }),
            _ => enums::SetClientDHParamsAnswer::from(types::DhGenOk {
                nonce: self.nonce,
                server_nonce: self.server_nonce,
                new_nonce_hash1: hash,
            }),
        }
        .to_bytes())
    }
}
