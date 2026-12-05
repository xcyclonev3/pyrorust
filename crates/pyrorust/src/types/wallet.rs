//! The TON wallet, TON Connect and on-ramp payments (pyrofork
//! `types/wallet`): every type as pyrofork's `_parse` reads it; dates are
//! unix times, `None` for 0 as pyrofork's `timestamp_to_datetime`.

use std::collections::HashMap;
use std::fmt;

use pyrorust_tl::{enums, types};

use crate::types::{MediaAreaCoordinates, User};
use crate::ClientError;

fn time(t: i32) -> Option<i32> {
    (t != 0).then_some(t)
}

fn text(s: &str) -> Option<String> {
    (!s.is_empty()).then(|| s.to_string())
}

/// A file on the web (pyrofork `WebDocument`): its size and, from its
/// attributes, its dimensions and name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WebDocument {
    /// Its address.
    pub url: String,
    /// Its MIME type.
    pub mime_type: String,
    /// Its size in bytes.
    pub size: i32,
    /// Its access hash; `None` for a document Telegram doesn't proxy.
    pub access_hash: Option<i64>,
    /// Its width, for an image or a video.
    pub width: Option<i32>,
    /// Its height, for an image or a video.
    pub height: Option<i32>,
    /// Its file name.
    pub file_name: Option<String>,
}

impl WebDocument {
    /// pyrofork `WebDocument._parse`: the last size and name attributes win.
    pub fn from_raw(document: &enums::WebDocument) -> WebDocument {
        let (url, size, mime_type, access_hash, attributes) = match document {
            enums::WebDocument::WebDocument(d) => (
                &d.url,
                d.size,
                &d.mime_type,
                Some(d.access_hash),
                &d.attributes,
            ),
            enums::WebDocument::WebDocumentNoProxy(d) => {
                (&d.url, d.size, &d.mime_type, None, &d.attributes)
            }
        };
        let mut out = WebDocument {
            url: url.clone(),
            mime_type: mime_type.clone(),
            size,
            access_hash,
            ..WebDocument::default()
        };
        for attribute in attributes {
            match attribute {
                enums::DocumentAttribute::DocumentAttributeImageSize(a) => {
                    (out.width, out.height) = (Some(a.w), Some(a.h));
                }
                enums::DocumentAttribute::DocumentAttributeVideo(a) => {
                    (out.width, out.height) = (Some(a.w), Some(a.h));
                }
                enums::DocumentAttribute::DocumentAttributeFilename(a) => {
                    out.file_name = Some(a.file_name.clone());
                }
                _ => {}
            }
        }
        out
    }
}

/// A trait of an NFT (pyrofork `TonNftAttribute`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TonNftAttribute {
    /// The trait.
    pub trait_type: String,
    /// Its value.
    pub value: String,
}

/// An NFT on TON (pyrofork `TonNft`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TonNft {
    /// Its address.
    pub address: String,
    /// Its owner's address.
    pub owner_address: String,
    /// Its index in its collection.
    pub index: String,
    /// Its collection's address.
    pub collection_address: Option<String>,
    /// Its name.
    pub name: Option<String>,
    /// Its description.
    pub description: Option<String>,
    /// Its image.
    pub image: Option<WebDocument>,
    /// A small version of its image.
    pub thumbnail: Option<WebDocument>,
    /// Its content.
    pub content: Option<WebDocument>,
    /// Its animated sticker (Lottie).
    pub sticker: Option<WebDocument>,
    /// Its traits; `None` without any.
    pub attributes: Option<Vec<TonNftAttribute>>,
    /// Its extra data, the JSON text as given (pyrofork parses it, D138).
    pub extra: Option<String>,
}

impl TonNft {
    /// pyrofork `TonNft._parse`.
    pub fn from_raw(nft: &enums::wallet::NftItem) -> TonNft {
        let enums::wallet::NftItem::NftItem(n) = nft;
        let doc = |d: &Option<enums::WebDocument>| d.as_ref().map(WebDocument::from_raw);
        TonNft {
            address: n.address.clone(),
            owner_address: n.owner_address.clone(),
            index: n.index.clone(),
            collection_address: n.collection_address.clone(),
            name: n.name.clone(),
            description: n.description.clone(),
            image: doc(&n.image),
            thumbnail: doc(&n.image_small),
            content: doc(&n.content_url),
            sticker: doc(&n.lottie),
            attributes: n.attributes.as_ref().filter(|a| !a.is_empty()).map(|a| {
                a.iter()
                    .map(
                        |enums::wallet::NftAttribute::NftAttribute(a)| TonNftAttribute {
                            trait_type: a.trait_type.clone(),
                            value: a.value.clone(),
                        },
                    )
                    .collect()
            }),
            extra: n
                .extra
                .as_ref()
                .map(|enums::DataJSON::DataJSON(d)| d.data.clone()),
        }
    }
}

/// An NFT placed on a wallet card (pyrofork `TonWalletCardSticker`).
#[derive(Debug, Clone, PartialEq)]
pub struct TonWalletCardSticker {
    /// Where it is.
    pub position: MediaAreaCoordinates,
    /// The NFT.
    pub nft: TonNft,
}

/// The card of a user's TON wallet (pyrofork `TonWalletCard`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TonWalletCard {
    /// The wallet's address.
    pub address: String,
    /// Its balance, in nanotoncoins, as text.
    pub amount: String,
    /// The NFTs placed on it.
    pub stickers: Vec<TonWalletCardSticker>,
    /// The address of its background NFT.
    pub background_nft_address: Option<String>,
}

impl TonWalletCard {
    /// pyrofork `TonWalletCard._parse`.
    pub fn from_raw(card: &enums::wallet::Card) -> TonWalletCard {
        let enums::wallet::Card::Card(c) = card;
        TonWalletCard {
            address: c.address.clone(),
            amount: c.balance.to_string(),
            stickers: c
                .stickers
                .iter()
                .flatten()
                .map(
                    |enums::wallet::CardSticker::CardSticker(s)| TonWalletCardSticker {
                        position: MediaAreaCoordinates::from_raw(&s.coordinates),
                        nft: TonNft::from_raw(&s.nft),
                    },
                )
                .collect(),
            background_nft_address: c
                .bg_nft_item
                .as_ref()
                .map(|enums::wallet::NftItem::NftItem(n)| n.address.clone()),
        }
    }
}

/// The account's TON wallet (pyrofork `TonWalletState`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TonWalletState {
    /// There is no wallet yet, and one is being created.
    pub is_being_created: bool,
    /// Its secret phrase is backed up on Telegram.
    pub is_backup_enabled: bool,
    /// Its backup can be enabled.
    pub can_enable_backup: bool,
    /// Its secret phrase can be exported.
    pub can_export_phrase: bool,
    /// Its address; `None` without a wallet.
    pub address: Option<String>,
    /// Its public key; `None` without a wallet.
    pub public_key: Option<Vec<u8>>,
    /// Its balance in nanotoncoins; `None` without a wallet.
    pub balance: Option<i64>,
}

impl TonWalletState {
    /// pyrofork `TonWalletState._parse`.
    pub fn from_raw(state: &enums::WalletState) -> TonWalletState {
        match state {
            enums::WalletState::WalletStateEmpty(s) => TonWalletState {
                is_being_created: s.creating,
                ..TonWalletState::default()
            },
            enums::WalletState::WalletState(s) => TonWalletState {
                is_being_created: false,
                is_backup_enabled: s.backup_enabled,
                can_enable_backup: s.can_enable_backup,
                can_export_phrase: s.can_export_phrase,
                address: Some(s.address.clone()),
                public_key: Some(s.public_key.clone()),
                balance: Some(s.balance),
            },
        }
    }
}

/// What a wallet transaction did (pyrofork `enums.TonWalletTransactionType`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum TonWalletTransactionType {
    /// Toncoins sent or received.
    #[default]
    Transfer,
    /// An NFT sent or received.
    NftTransfer,
    /// Toncoins bought from an on-ramp provider.
    OnRampDeposit,
    /// The wallet's key changed.
    KeyChange,
}

/// A transaction of the TON wallet (pyrofork `TonWalletTransaction`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TonWalletTransaction {
    /// Its id.
    pub id: String,
    /// What it did.
    pub r#type: TonWalletTransactionType,
    /// Its amount in nanotoncoins, negative when sent.
    pub amount: i64,
    /// Its fee in nanotoncoins.
    pub fee_amount: i64,
    /// Unix time it happened.
    pub date: Option<i32>,
    /// The wallet sent it.
    pub is_outgoing: bool,
    /// Its fee was paid by a relayer.
    pub is_gasless: bool,
    /// It failed.
    pub is_failed: bool,
    /// Its comment is encrypted.
    pub is_comment_encrypted: bool,
    /// The other wallet's address.
    pub peer_address: Option<String>,
    /// The other wallet's domain.
    pub peer_domain: Option<String>,
    /// The other wallet's user.
    pub peer_user: Option<User>,
    /// The on-ramp provider the toncoins were bought from.
    pub on_ramp_provider_name: Option<String>,
    /// Its comment.
    pub comment: Option<String>,
    /// Its hash.
    pub tx_hash: Option<String>,
    /// The NFT it moved.
    pub nft: Option<TonNft>,
}

impl TonWalletTransaction {
    /// pyrofork `TonWalletTransaction._parse`, the users of the answer by id.
    pub fn from_raw(
        transaction: &enums::WalletTransaction,
        users: &HashMap<i64, &enums::User>,
    ) -> TonWalletTransaction {
        let enums::WalletTransaction::WalletTransaction(t) = transaction;
        use enums::WalletTransactionPeer as P;
        let (address, domain, user_id, provider) = match &t.peer {
            P::WalletTransactionPeerUser(p) => (Some(&p.address), &p.domain, Some(p.user_id), None),
            P::WalletTransactionPeerAddress(p) => (Some(&p.address), &p.domain, None, None),
            P::WalletTransactionPeerOnramp(p) => {
                (Some(&p.address), &p.domain, None, Some(&p.provider_name))
            }
            P::WalletTransactionPeerChannel(p) => (Some(&p.address), &p.domain, None, None),
            _ => (None, &None, None, None),
        };
        let r#type = if t.nft.is_some() {
            TonWalletTransactionType::NftTransfer
        } else if provider.is_some_and(|p| !p.is_empty()) {
            TonWalletTransactionType::OnRampDeposit
        } else if t.key_change {
            TonWalletTransactionType::KeyChange
        } else {
            TonWalletTransactionType::Transfer
        };
        let amount = if !t.incoming && t.amount > 0 {
            -t.amount
        } else {
            t.amount
        };
        TonWalletTransaction {
            id: t.id.clone(),
            r#type,
            amount,
            fee_amount: t.fee,
            date: time(t.date),
            is_outgoing: !t.incoming,
            is_gasless: t.gasless,
            is_failed: t.failed,
            is_comment_encrypted: t.comment_encrypted,
            peer_address: address.cloned(),
            peer_domain: domain.clone(),
            peer_user: user_id
                .and_then(|id| users.get(&id))
                .and_then(|u| User::from_raw(u)),
            on_ramp_provider_name: provider.cloned(),
            comment: t.comment.clone(),
            tx_hash: t.tx_hash.clone(),
            nft: t.nft.as_ref().map(TonNft::from_raw),
        }
    }
}

/// The gasless transfers the wallet can make (pyrofork
/// `TonWalletGaslessTransfersInfo`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TonWalletGaslessTransfersInfo {
    /// Gasless transfers can be made.
    pub is_available: bool,
    /// How many are left; 0 when they can't be made.
    pub left_count: i32,
    /// The least amount of one, in nanotoncoins.
    pub min_amount: i64,
    /// The relayer's address; `None` when they can't be made.
    pub relayer_address: Option<String>,
    /// Unix time the count is reset.
    pub reset_date: Option<i32>,
}

impl TonWalletGaslessTransfersInfo {
    /// pyrofork `TonWalletGaslessTransfersInfo._parse`.
    pub fn from_raw(info: &types::UpdateWalletGaslessInfo) -> TonWalletGaslessTransfersInfo {
        TonWalletGaslessTransfersInfo {
            is_available: info.available,
            left_count: if info.available { info.left } else { 0 },
            min_amount: info.min_amount,
            relayer_address: if info.available {
                text(&info.relayer_address)
            } else {
                None
            },
            reset_date: time(info.reset_at),
        }
    }
}

/// Whether the wallet bot holds a balance for the account (pyrofork
/// `WalletBotBalance`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WalletBotBalance {
    /// It does.
    pub has_balance: bool,
    /// Where to move it from.
    pub url: Option<String>,
}

impl WalletBotBalance {
    /// pyrofork `WalletBotBalance._parse`.
    pub fn from_raw(balance: &enums::wallet::ExistingBalance) -> WalletBotBalance {
        let enums::wallet::ExistingBalance::ExistingBalance(b) = balance;
        WalletBotBalance {
            has_balance: b.has_balance,
            url: text(&b.url),
        }
    }
}

/// The TON wallet of a user (pyrofork `UserTonWalletAddress`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UserTonWalletAddress {
    /// The wallet's address.
    pub wallet_address: String,
    /// Its public key.
    pub public_key: Vec<u8>,
    /// Its user.
    pub user: Option<User>,
}

impl UserTonWalletAddress {
    /// pyrofork `UserTonWalletAddress._parse`: the user of the address, else
    /// `user_id`, from the users of the answer.
    pub fn from_raw(
        address: &enums::WalletUserAddress,
        users: &HashMap<i64, &enums::User>,
        user_id: Option<i64>,
    ) -> UserTonWalletAddress {
        let enums::WalletUserAddress::WalletUserAddress(a) = address;
        let user_id = a.user_id.filter(|id| *id != 0).or(user_id);
        UserTonWalletAddress {
            wallet_address: a.address.clone(),
            public_key: a.public_key.clone(),
            user: user_id
                .filter(|id| *id != 0)
                .and_then(|id| users.get(&id))
                .and_then(|u| User::from_raw(u)),
        }
    }
}

/// A transfer sent from the wallet (pyrofork `TonWalletTransferResult`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TonWalletTransferResult {
    /// The hash of its message.
    pub msg_hash: String,
    /// Its fee was paid by a relayer.
    pub is_gasless: bool,
    /// Its transaction, once there is one.
    pub transaction: Option<TonWalletTransaction>,
}

impl TonWalletTransferResult {
    /// pyrofork `TonWalletTransferResult._parse`.
    pub fn from_raw(
        update: &types::UpdateSentWalletTransaction,
        users: &HashMap<i64, &enums::User>,
    ) -> TonWalletTransferResult {
        TonWalletTransferResult {
            msg_hash: update.msg_hash.clone(),
            is_gasless: update.gasless,
            transaction: update
                .transaction
                .as_ref()
                .map(|t| TonWalletTransaction::from_raw(t, users)),
        }
    }
}

/// A proof that the account owns a wallet (pyrofork
/// `TonWalletOwnershipProof`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TonWalletOwnershipProof {
    /// The wallet's public key: 32 bytes.
    pub public_key: Vec<u8>,
    /// Unix time of the signature.
    pub timestamp: i32,
    /// The signature of the challenge: 64 bytes.
    pub signature: Vec<u8>,
}

impl TonWalletOwnershipProof {
    /// pyrofork `TonWalletOwnershipProof.write`: `InvalidArgument` for a
    /// key that isn't 32 bytes or a signature that isn't 64.
    pub fn to_raw(&self) -> Result<enums::WalletOwnershipProof, ClientError> {
        if self.public_key.len() != 32 {
            return Err(ClientError::InvalidArgument(
                "Invalid public key specified: it must be 32 bytes long",
            ));
        }
        if self.signature.len() != 64 {
            return Err(ClientError::InvalidArgument(
                "Invalid signature specified: it must be 64 bytes long",
            ));
        }
        Ok(types::WalletOwnershipProof {
            timestamp: self.timestamp,
            signature: self.signature.clone(),
        }
        .into())
    }
}

/// What to sign to prove a wallet is the account's (pyrofork
/// `TonWalletOwnershipProofChallenge`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TonWalletOwnershipProofChallenge {
    /// The payload to sign.
    pub payload: String,
    /// The domain to sign it for.
    pub domain: String,
    /// Unix time it expires.
    pub expiration_date: Option<i32>,
}

impl TonWalletOwnershipProofChallenge {
    /// pyrofork `TonWalletOwnershipProofChallenge._parse`.
    pub fn from_raw(challenge: &enums::wallet::ProofChallenge) -> TonWalletOwnershipProofChallenge {
        let enums::wallet::ProofChallenge::ProofChallenge(c) = challenge;
        TonWalletOwnershipProofChallenge {
            payload: c.payload.clone(),
            domain: c.domain.clone(),
            expiration_date: time(c.expires),
        }
    }
}

/// A data center holding a part of the wallet's backup (pyrofork
/// `TonWalletBackupHolderDc`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TonWalletBackupHolderDc {
    /// The data center.
    pub dc_id: i32,
    /// Its public key, to encrypt the part with.
    pub public_key: Vec<u8>,
}

impl TonWalletBackupHolderDc {
    /// pyrofork `TonWalletBackupHolderDc._parse`.
    pub fn from_raw(holder: &enums::wallet::HolderDc) -> TonWalletBackupHolderDc {
        let enums::wallet::HolderDc::HolderDc(h) = holder;
        TonWalletBackupHolderDc {
            dc_id: h.dc,
            public_key: h.public_key.clone(),
        }
    }
}

/// Where the parts of the wallet's secret phrase are (pyrofork
/// `TonWalletSecretPhraseParts`). Its `Debug` hides the token, as
/// pyrofork's `MASKED_ATTRIBUTES`.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct TonWalletSecretPhraseParts {
    /// The token to fetch them with.
    pub token: String,
    /// The data centers holding them.
    pub dc_ids: Vec<i32>,
}

impl fmt::Debug for TonWalletSecretPhraseParts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TonWalletSecretPhraseParts")
            .field("token", &"*".repeat(9))
            .field("dc_ids", &self.dc_ids)
            .finish()
    }
}

impl TonWalletSecretPhraseParts {
    /// pyrofork `TonWalletSecretPhraseParts._parse`.
    pub fn from_raw(parts: &enums::wallet::SecretPhraseParts) -> TonWalletSecretPhraseParts {
        let enums::wallet::SecretPhraseParts::SecretPhraseParts(p) = parts;
        TonWalletSecretPhraseParts {
            token: p.token.clone(),
            dc_ids: p.dcs.clone(),
        }
    }
}

/// A transfer of toncoins in a service message (pyrofork `TonWalletTransfer`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TonWalletTransfer {
    /// Its amount in nanotoncoins.
    pub amount: i64,
    /// The other wallet's address.
    pub peer_address: String,
    /// Its comment is encrypted.
    pub is_comment_encrypted: bool,
    /// Its transaction's id.
    pub transaction_id: Option<String>,
    /// Its comment.
    pub comment: Option<String>,
}

impl TonWalletTransfer {
    /// pyrofork `TonWalletTransfer._parse`.
    pub fn from_raw(action: &types::MessageActionGramTransfer) -> TonWalletTransfer {
        TonWalletTransfer {
            amount: action.amount,
            peer_address: action.peer_address.clone(),
            is_comment_encrypted: action.comment_encrypted,
            transaction_id: text(&action.transaction_id),
            comment: action.comment.clone(),
        }
    }
}

/// The URL of the TON Center streaming API (pyrofork `TonCenterStreamingApiUrl`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TonCenterStreamingApiUrl {
    /// The URL.
    pub url: String,
    /// Unix time it expires.
    pub expiration_date: Option<i32>,
}

impl TonCenterStreamingApiUrl {
    /// pyrofork `TonCenterStreamingApiUrl._parse`.
    pub fn from_raw(url: &enums::toncenter::StreamingUrl) -> TonCenterStreamingApiUrl {
        let enums::toncenter::StreamingUrl::StreamingUrl(u) = url;
        TonCenterStreamingApiUrl {
            url: u.url.clone(),
            expiration_date: time(u.expires),
        }
    }
}

/// The state of a TON Connect session (pyrofork `enums.TonConnectSessionState`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum TonConnectSessionState {
    /// It waits to be connected.
    #[default]
    Pending,
    /// It is connected.
    Ready,
    /// It is being closed.
    Closing,
    /// It is closed.
    Closed,
}

/// The manifest of a TON Connect app (pyrofork `TonConnectManifest`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TonConnectManifest {
    /// The app's address.
    pub url: String,
    /// Its name.
    pub name: String,
    /// Its icon.
    pub icon: Option<WebDocument>,
}

impl TonConnectManifest {
    /// pyrofork `TonConnectManifest._parse`.
    pub fn from_raw(manifest: &enums::TonConnectManifest) -> TonConnectManifest {
        let enums::TonConnectManifest::TonConnectManifest(m) = manifest;
        TonConnectManifest {
            url: m.url.clone(),
            name: m.name.clone(),
            icon: m.icon.as_ref().map(WebDocument::from_raw),
        }
    }
}

/// A TON Connect session with an app (pyrofork `TonConnectSession`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TonConnectSession {
    /// Its id.
    pub id: i64,
    /// The app's client id.
    pub dapp_client_id: String,
    /// Its state.
    pub state: TonConnectSessionState,
    /// Unix time it was created.
    pub creation_date: Option<i32>,
    /// Its nonce.
    pub nonce: Vec<u8>,
    /// The wallet's client id.
    pub wallet_client_id: Option<String>,
    /// The app's manifest.
    pub manifest: Option<TonConnectManifest>,
    /// Why the manifest couldn't be read.
    pub manifest_error: Option<i32>,
}

impl TonConnectSession {
    /// pyrofork `TonConnectSession._parse`: pending, else closing, else
    /// closed, else ready.
    pub fn from_raw(session: &enums::TonConnectSession) -> TonConnectSession {
        let enums::TonConnectSession::TonConnectSession(s) = session;
        let state = if s.pending {
            TonConnectSessionState::Pending
        } else if s.closing {
            TonConnectSessionState::Closing
        } else if s.closed {
            TonConnectSessionState::Closed
        } else {
            TonConnectSessionState::Ready
        };
        TonConnectSession {
            id: s.id,
            dapp_client_id: s.dapp_client_id.clone(),
            state,
            creation_date: time(s.date),
            nonce: s.nonce.clone(),
            wallet_client_id: s.client_id.clone(),
            manifest: s.manifest.as_ref().map(TonConnectManifest::from_raw),
            manifest_error: s.manifest_error.filter(|e| *e != 0),
        }
    }
}

/// A request of a TON Connect app (pyrofork `TonConnectRequest`): pending,
/// or of a service message.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TonConnectRequest {
    /// Its session.
    pub session_id: i64,
    /// Its message id.
    pub message_id: Option<i32>,
    /// Its body.
    pub body: Option<Vec<u8>>,
    /// Unix time it expires.
    pub expiration_date: Option<i32>,
    /// Its topic.
    pub topic: Option<String>,
    /// Its trace id.
    pub trace_id: Option<String>,
    /// The app's name (service messages).
    pub dapp_name: Option<String>,
    /// It was accepted (service messages).
    pub is_accepted: Option<bool>,
    /// It was rejected (service messages).
    pub is_rejected: Option<bool>,
}

impl TonConnectRequest {
    /// pyrofork `TonConnectRequest._parse`.
    pub fn from_raw(request: &enums::TonConnectRequest) -> TonConnectRequest {
        let enums::TonConnectRequest::TonConnectRequest(r) = request;
        TonConnectRequest {
            session_id: r.session_id,
            message_id: Some(r.msg_id),
            body: Some(r.body.clone()),
            expiration_date: time(r.expires),
            topic: r.topic.clone(),
            trace_id: r.trace_id.clone(),
            ..TonConnectRequest::default()
        }
    }

    /// pyrofork `TonConnectRequest._parse_action`: the request of a service
    /// message.
    pub fn from_action(
        action: &types::MessageActionWalletTonConnectRequest,
        message_id: Option<i32>,
    ) -> TonConnectRequest {
        TonConnectRequest {
            session_id: action.session_id,
            message_id,
            body: None,
            expiration_date: time(action.expires),
            topic: action.topic.clone(),
            trace_id: action.trace_id.clone(),
            dapp_name: action.dapp_name.clone(),
            is_accepted: Some(action.accepted),
            is_rejected: Some(action.declined),
        }
    }
}

/// The pending requests of a TON Connect session (pyrofork `TonConnectRequests`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TonConnectRequests {
    /// The session.
    pub session: TonConnectSession,
    /// Its requests.
    pub requests: Vec<TonConnectRequest>,
}

impl TonConnectRequests {
    /// pyrofork `TonConnectRequests._parse`.
    pub fn from_raw(pending: &enums::wallet::TonConnectPending) -> TonConnectRequests {
        let enums::wallet::TonConnectPending::TonConnectPending(p) = pending;
        TonConnectRequests {
            session: TonConnectSession::from_raw(&p.session),
            requests: p.requests.iter().map(TonConnectRequest::from_raw).collect(),
        }
    }
}

/// The challenge of a TON Connect session (pyrofork `TonConnectChallenge`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TonConnectChallenge {
    /// The challenge.
    pub challenge: Vec<u8>,
    /// Its event id.
    pub event_id: i64,
}

impl TonConnectChallenge {
    /// pyrofork `TonConnectChallenge._parse`.
    pub fn from_raw(challenge: &enums::wallet::TonConnectChallenge) -> TonConnectChallenge {
        let enums::wallet::TonConnectChallenge::TonConnectChallenge(c) = challenge;
        TonConnectChallenge {
            challenge: c.challenge.clone(),
            event_id: c.event_id,
        }
    }
}

/// TON Connect sessions about to be closed (pyrofork
/// `TonConnectPendingDisconnect`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TonConnectPendingDisconnect {
    /// Their ids.
    pub session_ids: Vec<i64>,
}

/// A provider of toncoins bought with money (pyrofork `OnRampProvider`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OnRampProvider {
    /// Its id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// The cryptocurrencies it sells.
    pub cryptocurrencies: Vec<String>,
    /// It gives its base currencies.
    pub supports_base_currencies: bool,
    /// It gives its limits.
    pub supports_limits: bool,
    /// It gives quotes.
    pub supports_quote: bool,
}

impl OnRampProvider {
    /// pyrofork `OnRampProvider._parse`.
    pub fn from_raw(provider: &enums::OnrampProviderInfo) -> OnRampProvider {
        let enums::OnrampProviderInfo::OnrampProviderInfo(p) = provider;
        OnRampProvider {
            id: p.id.clone(),
            name: p.name.clone(),
            cryptocurrencies: p.crypto_currencies.clone(),
            supports_base_currencies: p.supports_base_currencies,
            supports_limits: p.supports_limits,
            supports_quote: p.supports_quote,
        }
    }
}

/// A way to pay an on-ramp provider (pyrofork `OnRampPaymentMethod`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OnRampPaymentMethod {
    /// Its name.
    pub name: String,
    /// It can be used.
    pub is_available: bool,
}

/// Whether toncoins can be bought (pyrofork `OnRampPaymentAvailability`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OnRampPaymentAvailability {
    /// The provider can be used.
    pub is_allowed: bool,
    /// Toncoins can be bought from it.
    pub is_purchase_allowed: bool,
    /// The ways to pay.
    pub methods: Vec<OnRampPaymentMethod>,
    /// The account's country.
    pub country_code: String,
    /// The account's state.
    pub state: Option<String>,
}

impl OnRampPaymentAvailability {
    /// pyrofork `OnRampPaymentAvailability._parse`.
    pub fn from_raw(availability: &enums::OnrampAvailability) -> OnRampPaymentAvailability {
        let enums::OnrampAvailability::OnrampAvailability(a) = availability;
        OnRampPaymentAvailability {
            is_allowed: a.allowed,
            is_purchase_allowed: a.buy_allowed,
            methods: a
                .methods
                .iter()
                .map(
                    |enums::OnrampMethodAvailability::OnrampMethodAvailability(m)| {
                        OnRampPaymentMethod {
                            name: m.payment_method.clone(),
                            is_available: m.available,
                        }
                    },
                )
                .collect(),
            country_code: a.country_code.clone(),
            state: a.state.clone(),
        }
    }
}

/// How much can be bought (pyrofork `OnRampPaymentLimits`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OnRampPaymentLimits {
    /// The way to pay.
    pub payment_method: String,
    /// The currency paid.
    pub base_currency: String,
    /// The least amount paid.
    pub base_currency_min_amount: String,
    /// The largest amount paid.
    pub base_currency_max_amount: String,
    /// The least amount bought.
    pub cryptocurrency_min_amount: String,
    /// The largest amount bought.
    pub cryptocurrency_max_amount: String,
}

impl OnRampPaymentLimits {
    /// pyrofork `OnRampPaymentLimits._parse`.
    pub fn from_raw(limits: &enums::OnrampLimits) -> OnRampPaymentLimits {
        let enums::OnrampLimits::OnrampLimits(l) = limits;
        OnRampPaymentLimits {
            payment_method: l.payment_method.clone(),
            base_currency: l.base_currency.clone(),
            base_currency_min_amount: l.base_min_amount.clone(),
            base_currency_max_amount: l.base_max_amount.clone(),
            cryptocurrency_min_amount: l.crypto_min_amount.clone(),
            cryptocurrency_max_amount: l.crypto_max_amount.clone(),
        }
    }
}

/// The price of toncoins (pyrofork `OnRampPaymentQuote`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OnRampPaymentQuote {
    /// The way to pay.
    pub payment_method: String,
    /// The currency paid.
    pub base_currency: String,
    /// The amount paid.
    pub base_currency_amount: String,
    /// The cryptocurrency bought.
    pub cryptocurrency: String,
    /// The amount bought.
    pub cryptocurrency_amount: String,
    /// The price of one.
    pub cryptocurrency_price: String,
    /// The provider's fee.
    pub fee_amount: String,
    /// Its extra fee.
    pub extra_fee_amount: String,
    /// The network's fee.
    pub network_fee_amount: String,
    /// The total paid.
    pub total_amount: String,
    /// Unix time it expires.
    pub expiration_date: Option<i32>,
}

impl OnRampPaymentQuote {
    /// pyrofork `OnRampPaymentQuote._parse`.
    pub fn from_raw(quote: &enums::OnrampQuote) -> OnRampPaymentQuote {
        let enums::OnrampQuote::OnrampQuote(q) = quote;
        OnRampPaymentQuote {
            payment_method: q.payment_method.clone(),
            base_currency: q.base_currency.clone(),
            base_currency_amount: q.base_amount.clone(),
            cryptocurrency: q.crypto_currency.clone(),
            cryptocurrency_amount: q.crypto_amount.clone(),
            cryptocurrency_price: q.crypto_price.clone(),
            fee_amount: q.fee_amount.clone(),
            extra_fee_amount: q.extra_fee_amount.clone(),
            network_fee_amount: q.network_fee_amount.clone(),
            total_amount: q.total_amount.clone(),
            expiration_date: time(q.expires_date),
        }
    }
}

/// A session to buy toncoins (pyrofork `OnRampPaymentSession`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OnRampPaymentSession {
    /// The provider.
    pub provider_id: String,
    /// Its id.
    pub session_id: String,
    /// Where to pay.
    pub url: String,
    /// Unix time it expires.
    pub expiration_date: Option<i32>,
}

impl OnRampPaymentSession {
    /// pyrofork `OnRampPaymentSession._parse`.
    pub fn from_raw(session: &enums::OnrampSession) -> OnRampPaymentSession {
        let enums::OnrampSession::OnrampSession(s) = session;
        OnRampPaymentSession {
            provider_id: s.provider.clone(),
            session_id: s.session_id.clone(),
            url: s.url.clone(),
            expiration_date: time(s.expires_date),
        }
    }
}
