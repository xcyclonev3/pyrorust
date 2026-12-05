//! The wallet types as JSON, the way gen_wallet_vectors.py's `describe`
//! gives pyrofork's: attributes by name, bytes as hex, users as
//! [id, first name], enums by name.

#![allow(dead_code, clippy::unwrap_used)]

use pyrorust::types::{
    MediaAreaCoordinates, OnRampPaymentAvailability, OnRampPaymentLimits, OnRampPaymentQuote,
    OnRampPaymentSession, OnRampProvider, TonCenterStreamingApiUrl, TonConnectChallenge,
    TonConnectManifest, TonConnectRequest, TonConnectRequests, TonConnectSession, TonNft,
    TonWalletBackupHolderDc, TonWalletCard, TonWalletGaslessTransfersInfo,
    TonWalletOwnershipProofChallenge, TonWalletSecretPhraseParts, TonWalletState,
    TonWalletTransaction, TonWalletTransfer, TonWalletTransferResult, User, UserTonWalletAddress,
    WalletBotBalance, WebDocument,
};
use serde_json::{json, Value};

use crate::story_json::upper;

pub fn user(u: Option<&User>) -> Value {
    json!(u.map(|u| json!([u.id, u.first_name])))
}

pub fn bytes(b: Option<&Vec<u8>>) -> Value {
    json!(b.map(hex::encode))
}

pub fn document(d: Option<&WebDocument>) -> Value {
    json!(d.map(|d| json!({
        "url": d.url,
        "mime_type": d.mime_type,
        "size": d.size,
        "access_hash": d.access_hash,
        "width": d.width,
        "height": d.height,
        "file_name": d.file_name,
    })))
}

pub fn nft(n: Option<&TonNft>) -> Value {
    json!(n.map(|n| json!({
        "address": n.address,
        "owner_address": n.owner_address,
        "index": n.index,
        "collection_address": n.collection_address,
        "name": n.name,
        "description": n.description,
        "image": document(n.image.as_ref()),
        "thumbnail": document(n.thumbnail.as_ref()),
        "content": document(n.content.as_ref()),
        "sticker": document(n.sticker.as_ref()),
        "attributes": n.attributes.as_ref().map(|a| a
            .iter()
            .map(|a| json!({"trait_type": a.trait_type, "value": a.value}))
            .collect::<Vec<_>>()),
        // pyrofork parses the JSON text, None when it isn't JSON (D138).
        "extra": n.extra.as_deref().and_then(|e| serde_json::from_str::<Value>(e).ok()),
    })))
}

pub fn coordinates(c: &MediaAreaCoordinates) -> Value {
    json!({"x": c.x, "y": c.y, "width": c.width, "height": c.height, "rotation": c.rotation})
}

pub fn card(c: Option<&TonWalletCard>) -> Value {
    json!(c.map(|c| json!({
        "address": c.address,
        "amount": c.amount,
        "stickers": c.stickers.iter().map(|s| json!({
            "position": coordinates(&s.position),
            "nft": nft(Some(&s.nft)),
        })).collect::<Vec<_>>(),
        "background_nft_address": c.background_nft_address,
    })))
}

pub fn state(s: &TonWalletState) -> Value {
    json!({
        "is_being_created": s.is_being_created,
        "is_backup_enabled": s.is_backup_enabled,
        "can_enable_backup": s.can_enable_backup,
        "can_export_phrase": s.can_export_phrase,
        "address": s.address,
        "public_key": bytes(s.public_key.as_ref()),
        "balance": s.balance,
    })
}

pub fn transaction(t: Option<&TonWalletTransaction>) -> Value {
    json!(t.map(|t| json!({
        "id": t.id,
        "type": upper(format!("{:?}", t.r#type)),
        "amount": t.amount,
        "fee_amount": t.fee_amount,
        "date": t.date,
        "is_outgoing": t.is_outgoing,
        "is_gasless": t.is_gasless,
        "is_failed": t.is_failed,
        "is_comment_encrypted": t.is_comment_encrypted,
        "peer_address": t.peer_address,
        "peer_domain": t.peer_domain,
        "peer_user": user(t.peer_user.as_ref()),
        "on_ramp_provider_name": t.on_ramp_provider_name,
        "comment": t.comment,
        "tx_hash": t.tx_hash,
        "nft": nft(t.nft.as_ref()),
    })))
}

pub fn transactions(t: &[TonWalletTransaction]) -> Value {
    json!(t.iter().map(|t| transaction(Some(t))).collect::<Vec<_>>())
}

pub fn nfts(n: &[TonNft]) -> Value {
    json!(n.iter().map(|n| nft(Some(n))).collect::<Vec<_>>())
}

pub fn address(a: Option<&UserTonWalletAddress>) -> Value {
    json!(a.map(|a| json!({
        "wallet_address": a.wallet_address,
        "public_key": hex::encode(&a.public_key),
        "user": user(a.user.as_ref()),
    })))
}

pub fn holder(h: &TonWalletBackupHolderDc) -> Value {
    json!({"dc_id": h.dc_id, "public_key": hex::encode(&h.public_key)})
}

pub fn gasless(g: Option<&TonWalletGaslessTransfersInfo>) -> Value {
    json!(g.map(|g| json!({
        "is_available": g.is_available,
        "left_count": g.left_count,
        "min_amount": g.min_amount,
        "relayer_address": g.relayer_address,
        "reset_date": g.reset_date,
    })))
}

pub fn challenge(c: &TonWalletOwnershipProofChallenge) -> Value {
    json!({"payload": c.payload, "domain": c.domain, "expiration_date": c.expiration_date})
}

pub fn bot_balance(b: &WalletBotBalance) -> Value {
    json!({"has_balance": b.has_balance, "url": b.url})
}

pub fn streaming_url(u: &TonCenterStreamingApiUrl) -> Value {
    json!({"url": u.url, "expiration_date": u.expiration_date})
}

pub fn phrase_parts(p: &TonWalletSecretPhraseParts) -> Value {
    json!({"token": p.token, "dc_ids": p.dc_ids})
}

pub fn transfer_result(r: Option<&TonWalletTransferResult>) -> Value {
    json!(r.map(|r| json!({
        "msg_hash": r.msg_hash,
        "is_gasless": r.is_gasless,
        "transaction": transaction(r.transaction.as_ref()),
    })))
}

pub fn transfer(t: Option<&TonWalletTransfer>) -> Value {
    json!(t.map(|t| json!({
        "amount": t.amount,
        "peer_address": t.peer_address,
        "is_comment_encrypted": t.is_comment_encrypted,
        "transaction_id": t.transaction_id,
        "comment": t.comment,
    })))
}

pub fn manifest(m: Option<&TonConnectManifest>) -> Value {
    json!(m.map(|m| json!({"url": m.url, "name": m.name, "icon": document(m.icon.as_ref())})))
}

pub fn session(s: &TonConnectSession) -> Value {
    json!({
        "id": s.id,
        "dapp_client_id": s.dapp_client_id,
        "state": upper(format!("{:?}", s.state)),
        "creation_date": s.creation_date,
        "nonce": hex::encode(&s.nonce),
        "wallet_client_id": s.wallet_client_id,
        "manifest": manifest(s.manifest.as_ref()),
        "manifest_error": s.manifest_error,
    })
}

pub fn request(r: Option<&TonConnectRequest>) -> Value {
    json!(r.map(|r| json!({
        "session_id": r.session_id,
        "message_id": r.message_id,
        "body": bytes(r.body.as_ref()),
        "expiration_date": r.expiration_date,
        "topic": r.topic,
        "trace_id": r.trace_id,
        "dapp_name": r.dapp_name,
        "is_accepted": r.is_accepted,
        "is_rejected": r.is_rejected,
    })))
}

pub fn requests(r: &TonConnectRequests) -> Value {
    json!({
        "session": session(&r.session),
        "requests": r.requests.iter().map(|q| request(Some(q))).collect::<Vec<_>>(),
    })
}

pub fn connect_challenge(c: &TonConnectChallenge) -> Value {
    json!({"challenge": hex::encode(&c.challenge), "event_id": c.event_id})
}

pub fn provider(p: &OnRampProvider) -> Value {
    json!({
        "id": p.id,
        "name": p.name,
        "cryptocurrencies": p.cryptocurrencies,
        "supports_base_currencies": p.supports_base_currencies,
        "supports_limits": p.supports_limits,
        "supports_quote": p.supports_quote,
    })
}

pub fn availability(a: &OnRampPaymentAvailability) -> Value {
    json!({
        "is_allowed": a.is_allowed,
        "is_purchase_allowed": a.is_purchase_allowed,
        "methods": a.methods.iter().map(|m| json!({"name": m.name, "is_available": m.is_available})).collect::<Vec<_>>(),
        "country_code": a.country_code,
        "state": a.state,
    })
}

pub fn limits(l: &OnRampPaymentLimits) -> Value {
    json!({
        "payment_method": l.payment_method,
        "base_currency": l.base_currency,
        "base_currency_min_amount": l.base_currency_min_amount,
        "base_currency_max_amount": l.base_currency_max_amount,
        "cryptocurrency_min_amount": l.cryptocurrency_min_amount,
        "cryptocurrency_max_amount": l.cryptocurrency_max_amount,
    })
}

pub fn quote(q: &OnRampPaymentQuote) -> Value {
    json!({
        "payment_method": q.payment_method,
        "base_currency": q.base_currency,
        "base_currency_amount": q.base_currency_amount,
        "cryptocurrency": q.cryptocurrency,
        "cryptocurrency_amount": q.cryptocurrency_amount,
        "cryptocurrency_price": q.cryptocurrency_price,
        "fee_amount": q.fee_amount,
        "extra_fee_amount": q.extra_fee_amount,
        "network_fee_amount": q.network_fee_amount,
        "total_amount": q.total_amount,
        "expiration_date": q.expiration_date,
    })
}

pub fn payment_session(s: &OnRampPaymentSession) -> Value {
    json!({
        "provider_id": s.provider_id,
        "session_id": s.session_id,
        "url": s.url,
        "expiration_date": s.expiration_date,
    })
}
