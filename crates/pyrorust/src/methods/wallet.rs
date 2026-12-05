//! The TON wallet (pyrofork `methods/wallet`): its state, transactions,
//! NFTs and the wallets of users (D138); replacing and backing it up,
//! transfers and TON Center requests (D139); TON Connect and on-ramp
//! payments (D140).

use std::collections::HashMap;

use pyrorust_tl::{enums, functions, types};

use crate::client::{random_id, user_id};
use crate::types::rich_messages::input_user;
use crate::types::{
    OnRampPaymentAvailability, OnRampPaymentLimits, OnRampPaymentQuote, OnRampPaymentSession,
    OnRampProvider, TonCenterStreamingApiUrl, TonConnectChallenge, TonConnectRequests,
    TonConnectSession, TonNft, TonWalletBackupHolderDc, TonWalletGaslessTransfersInfo,
    TonWalletOwnershipProof, TonWalletOwnershipProofChallenge, TonWalletSecretPhraseParts,
    TonWalletState, TonWalletTransaction, TonWalletTransferResult, UserTonWalletAddress,
    WalletBotBalance,
};
use crate::{Client, ClientError, PeerRef};

/// The optional arguments of [`Client::create_on_ramp_payment_session`]
/// (pyrofork's keyword arguments; empty ones are none, as pyrofork's).
#[derive(Debug, Clone, Default)]
pub struct CreateOnRampPaymentSessionOptions {
    /// The way to pay.
    pub payment_method_name: Option<String>,
    /// The currency to pay with.
    pub base_currency: Option<String>,
    /// The amount to buy.
    pub cryptocurrency_amount: Option<String>,
    /// The amount to pay.
    pub base_currency_amount: Option<String>,
    /// The memo of the transfer.
    pub memo: Option<String>,
    /// The provider's page theme.
    pub theme: Option<String>,
    /// Where to go after paying.
    pub success_return_url: Option<String>,
    /// Where to go when paying fails.
    pub fail_return_url: Option<String>,
}

/// pyrofork's `x or None` of a text.
fn given(s: Option<&str>) -> Option<String> {
    s.filter(|s| !s.is_empty()).map(str::to_string)
}

/// pyrofork's "no limit": `(1 << 31) - 1`.
const ALL: usize = (1 << 31) - 1;

fn users_of(users: &[enums::User]) -> HashMap<i64, &enums::User> {
    users.iter().map(|u| (user_id(u), u)).collect()
}

/// The updates of an answer, as pyrofork reads them: an `Updates` or
/// `UpdatesCombined`'s, an `UpdateShort`'s one, else none.
pub(crate) fn updates_of(answer: enums::Updates) -> (Vec<enums::Update>, Vec<enums::User>) {
    match answer {
        enums::Updates::Updates(u) => (u.updates, u.users),
        enums::Updates::UpdatesCombined(u) => (u.updates, u.users),
        enums::Updates::UpdateShort(u) => (vec![u.update], Vec::new()),
        _ => (Vec::new(), Vec::new()),
    }
}

impl Client {
    /// The account's TON wallet (pyrofork `get_ton_wallet_state`).
    pub async fn get_ton_wallet_state(&self) -> Result<TonWalletState, ClientError> {
        let state = self.invoke(&functions::wallet::GetState {}).await?;
        Ok(TonWalletState::from_raw(&state))
    }

    /// The wallet's transactions, newest first, `limit` of them (0: all;
    /// pyrofork `get_ton_wallet_transactions`, its generator collected as
    /// D70) from `offset`, in pages of up to 100 read from the answer's next
    /// offset until a page is empty or has none; only the received or the
    /// sent ones with `is_inbound` / `is_outbound`.
    pub async fn get_ton_wallet_transactions(
        &self,
        limit: usize,
        offset: &str,
        is_inbound: bool,
        is_outbound: bool,
    ) -> Result<Vec<TonWalletTransaction>, ClientError> {
        let total = if limit == 0 { ALL } else { limit };
        let page = i32::try_from(total.min(100)).unwrap_or(100);
        let mut offset = offset.to_string();
        let mut out = Vec::new();
        loop {
            let enums::wallet::Transactions::Transactions(r) = self
                .invoke(&functions::wallet::GetTransactions {
                    inbound: is_inbound,
                    outbound: is_outbound,
                    offset,
                    limit: page,
                })
                .await?;
            if r.transactions.is_empty() {
                return Ok(out);
            }
            let users = users_of(&r.users);
            for transaction in &r.transactions {
                out.push(TonWalletTransaction::from_raw(transaction, &users));
                if out.len() >= total {
                    return Ok(out);
                }
            }
            match r.next_offset.filter(|o| !o.is_empty()) {
                Some(next) => offset = next,
                None => return Ok(out),
            }
        }
    }

    /// Transactions by id (pyrofork `get_ton_wallet_transaction`; always a
    /// list, D138).
    pub async fn get_ton_wallet_transaction(
        &self,
        transaction_ids: &[&str],
    ) -> Result<Vec<TonWalletTransaction>, ClientError> {
        let enums::wallet::Transactions::Transactions(r) = self
            .invoke(&functions::wallet::GetTransactionsByIDs {
                id: transaction_ids.iter().map(|i| i.to_string()).collect(),
            })
            .await?;
        let users = users_of(&r.users);
        Ok(r.transactions
            .iter()
            .map(|t| TonWalletTransaction::from_raw(t, &users))
            .collect())
    }

    /// Transactions by the hash of their message (pyrofork
    /// `get_ton_wallet_transaction_by_msg_hash`; always a list, D138).
    pub async fn get_ton_wallet_transaction_by_msg_hash(
        &self,
        msg_hashes: &[&str],
    ) -> Result<Vec<TonWalletTransaction>, ClientError> {
        let enums::wallet::Transactions::Transactions(r) = self
            .invoke(&functions::wallet::GetTransactionsByMsgHash {
                msg_hash: msg_hashes.iter().map(|h| h.to_string()).collect(),
            })
            .await?;
        let users = users_of(&r.users);
        Ok(r.transactions
            .iter()
            .map(|t| TonWalletTransaction::from_raw(t, &users))
            .collect())
    }

    /// The wallet's NFTs, `limit` of them (0: all; pyrofork
    /// `get_ton_wallet_nfts`, its generator collected) from `offset`, in
    /// pages of up to 20 as get_ton_wallet_transactions'.
    pub async fn get_ton_wallet_nfts(
        &self,
        limit: usize,
        offset: &str,
    ) -> Result<Vec<TonNft>, ClientError> {
        let total = if limit == 0 { ALL } else { limit };
        let page = i32::try_from(total.min(20)).unwrap_or(20);
        let mut offset = offset.to_string();
        let mut out = Vec::new();
        loop {
            let enums::wallet::NftItems::NftItems(r) = self
                .invoke(&functions::wallet::GetNfts {
                    offset,
                    limit: page,
                })
                .await?;
            if r.items.is_empty() {
                return Ok(out);
            }
            for item in &r.items {
                out.push(TonNft::from_raw(item));
                if out.len() >= total {
                    return Ok(out);
                }
            }
            match r.next_offset.filter(|o| !o.is_empty()) {
                Some(next) => offset = next,
                None => return Ok(out),
            }
        }
    }

    /// The TON wallets of users (pyrofork `get_user_ton_wallet_addresses`;
    /// always a list, D138). A chat that isn't a user is `InvalidArgument`.
    pub async fn get_user_ton_wallet_addresses(
        &self,
        users: &[PeerRef],
    ) -> Result<Vec<UserTonWalletAddress>, ClientError> {
        let mut id = Vec::with_capacity(users.len());
        for user in users {
            id.push(input_user(self.resolve_peer(user.clone()).await?)?);
        }
        let enums::wallet::UserAddresses::UserAddresses(r) = self
            .invoke(&functions::wallet::GetUserAddresses {
                force: false,
                id,
                addresses: Vec::new(),
            })
            .await?;
        let users = users_of(&r.users);
        Ok(r.addresses
            .iter()
            .map(|a| UserTonWalletAddress::from_raw(a, &users, None))
            .collect())
    }

    /// The wallet of an address (pyrofork `get_address_ton_wallet`): `None`
    /// when Telegram knows none.
    pub async fn get_address_ton_wallet(
        &self,
        address: &str,
    ) -> Result<Option<UserTonWalletAddress>, ClientError> {
        let enums::wallet::UserAddresses::UserAddresses(r) = self
            .invoke(&functions::wallet::GetUserAddresses {
                force: false,
                id: Vec::new(),
                addresses: vec![address.to_string()],
            })
            .await?;
        let users = users_of(&r.users);
        Ok(r.addresses
            .first()
            .map(|a| UserTonWalletAddress::from_raw(a, &users, None)))
    }

    /// Creates a TON wallet for a user who has none (pyrofork
    /// `create_user_ton_wallet`): its address, of the user asked for when the
    /// answer doesn't say; `None` without one.
    pub async fn create_user_ton_wallet(
        &self,
        user: impl Into<PeerRef>,
    ) -> Result<Option<UserTonWalletAddress>, ClientError> {
        let peer = input_user(self.resolve_peer(user).await?)?;
        let asked = match &peer {
            enums::InputUser::InputUser(u) => Some(u.user_id),
            enums::InputUser::InputUserFromMessage(u) => Some(u.user_id),
            _ => None,
        };
        let enums::wallet::UserAddresses::UserAddresses(r) = self
            .invoke(&functions::wallet::GetUserAddresses {
                force: true,
                id: vec![peer],
                addresses: Vec::new(),
            })
            .await?;
        let users = users_of(&r.users);
        Ok(r.addresses
            .first()
            .map(|a| UserTonWalletAddress::from_raw(a, &users, asked)))
    }

    /// The data centers that can hold parts of the wallet's backup (pyrofork
    /// `get_ton_wallet_backup_holder_dcs`).
    pub async fn get_ton_wallet_backup_holder_dcs(
        &self,
    ) -> Result<Vec<TonWalletBackupHolderDc>, ClientError> {
        let dcs = self
            .invoke(&functions::wallet::GetBackupHolderDcs {})
            .await?;
        Ok(dcs.iter().map(TonWalletBackupHolderDc::from_raw).collect())
    }

    /// The gasless transfers the wallet can make (pyrofork
    /// `get_ton_wallet_gasless_transfers_info`): the answer's first
    /// updateWalletGaslessInfo, `None` without one.
    pub async fn get_ton_wallet_gasless_transfers_info(
        &self,
    ) -> Result<Option<TonWalletGaslessTransfersInfo>, ClientError> {
        let answer = self.invoke(&functions::wallet::GetGaslessInfo {}).await?;
        let (updates, _) = updates_of(answer);
        Ok(updates.iter().find_map(|u| match u {
            enums::Update::UpdateWalletGaslessInfo(i) => {
                Some(TonWalletGaslessTransfersInfo::from_raw(i))
            }
            _ => None,
        }))
    }

    /// What to sign to prove a wallet is the account's (pyrofork
    /// `get_ton_wallet_ownership_proof_challenge`).
    pub async fn get_ton_wallet_ownership_proof_challenge(
        &self,
    ) -> Result<TonWalletOwnershipProofChallenge, ClientError> {
        let challenge = self
            .invoke(&functions::wallet::GetProofChallenge {})
            .await?;
        Ok(TonWalletOwnershipProofChallenge::from_raw(&challenge))
    }

    /// Whether the wallet bot holds a balance for the account (pyrofork
    /// `check_wallet_bot_balance`).
    pub async fn check_wallet_bot_balance(&self) -> Result<WalletBotBalance, ClientError> {
        let balance = self
            .invoke(&functions::wallet::GetExistingWaltBalance {})
            .await?;
        Ok(WalletBotBalance::from_raw(&balance))
    }

    /// The URL of the TON Center streaming API (pyrofork
    /// `get_ton_center_streaming_api_url`).
    pub async fn get_ton_center_streaming_api_url(
        &self,
    ) -> Result<TonCenterStreamingApiUrl, ClientError> {
        let url = self
            .invoke(&functions::toncenter::GetStreamingUrl {})
            .await?;
        Ok(TonCenterStreamingApiUrl::from_raw(&url))
    }
}

impl Client {
    /// The SRP proof of the two-step verification password, as pyrofork's
    /// `compute_password_check(GetPassword)` when a password is given (an
    /// empty one is none).
    async fn wallet_password(
        &self,
        password: Option<&str>,
    ) -> Result<Option<enums::InputCheckPasswordSRP>, ClientError> {
        match password.filter(|p| !p.is_empty()) {
            Some(password) => Ok(Some(self.password_check(password).await?)),
            None => Ok(None),
        }
    }

    /// Deletes the account's TON wallet (pyrofork `delete_ton_wallet`),
    /// with the two-step verification password if the account has one.
    pub async fn delete_ton_wallet(
        &self,
        password: Option<&str>,
    ) -> Result<TonWalletState, ClientError> {
        let password = self.wallet_password(password).await?;
        let state = self
            .invoke(&functions::wallet::ReplaceWallet {
                wallet: enums::InputWalletReplacement::InputWalletNew,
                password,
            })
            .await?;
        Ok(TonWalletState::from_raw(&state))
    }

    /// Replaces the account's TON wallet with an imported one (pyrofork
    /// `replace_ton_wallet`): `proof` proves it is the account's.
    pub async fn replace_ton_wallet(
        &self,
        proof: &TonWalletOwnershipProof,
        anchor_public_key: Option<&[u8]>,
        password: Option<&str>,
    ) -> Result<TonWalletState, ClientError> {
        let wallet = types::InputWalletImported {
            public_key: proof.public_key.clone(),
            anchor_public_key: anchor_public_key
                .filter(|k| !k.is_empty())
                .map(<[u8]>::to_vec),
            proof: proof.to_raw()?,
        }
        .into();
        let password = self.wallet_password(password).await?;
        let state = self
            .invoke(&functions::wallet::ReplaceWallet { wallet, password })
            .await?;
        Ok(TonWalletState::from_raw(&state))
    }

    /// Backs the wallet's secret phrase up on Telegram, in parts encrypted
    /// for the holder data centers (pyrofork `enable_ton_wallet_backup`).
    pub async fn enable_ton_wallet_backup(
        &self,
        encrypted_parts: Vec<Vec<u8>>,
        proof: Option<&TonWalletOwnershipProof>,
    ) -> Result<TonWalletState, ClientError> {
        let state = self
            .invoke(&functions::wallet::EnableBackup {
                parts: encrypted_parts,
                new_public_key: proof.map(|p| p.public_key.clone()),
                proof: proof.map(TonWalletOwnershipProof::to_raw).transpose()?,
            })
            .await?;
        Ok(TonWalletState::from_raw(&state))
    }

    /// Removes the wallet's backup (pyrofork `disable_ton_wallet_backup`),
    /// with the two-step verification password if the account has one.
    pub async fn disable_ton_wallet_backup(
        &self,
        password: Option<&str>,
    ) -> Result<TonWalletState, ClientError> {
        let password = self.wallet_password(password).await?;
        let state = self
            .invoke(&functions::wallet::DisableBackup {
                password,
                new_public_key: None,
                proof: None,
            })
            .await?;
        Ok(TonWalletState::from_raw(&state))
    }

    /// Removes the wallet's backup, proving the wallet is the account's
    /// (pyrofork `disable_ton_wallet_backup_with_proof`).
    pub async fn disable_ton_wallet_backup_with_proof(
        &self,
        proof: &TonWalletOwnershipProof,
    ) -> Result<TonWalletState, ClientError> {
        let state = self
            .invoke(&functions::wallet::DisableBackup {
                password: None,
                new_public_key: Some(proof.public_key.clone()),
                proof: Some(proof.to_raw()?),
            })
            .await?;
        Ok(TonWalletState::from_raw(&state))
    }

    /// Where the parts of the wallet's secret phrase are (pyrofork
    /// `export_ton_wallet_secret_phrase`), with the two-step verification
    /// password if the account has one.
    pub async fn export_ton_wallet_secret_phrase(
        &self,
        password: Option<&str>,
    ) -> Result<TonWalletSecretPhraseParts, ClientError> {
        let password = self.wallet_password(password).await?;
        let parts = self
            .invoke(&functions::wallet::ExportSecretPhrase { password })
            .await?;
        Ok(TonWalletSecretPhraseParts::from_raw(&parts))
    }

    /// A part of the wallet's secret phrase, encrypted for `public_key`, from
    /// the data center holding it (pyrofork
    /// `get_ton_wallet_encrypted_secret_phrase_part`).
    pub async fn get_ton_wallet_encrypted_secret_phrase_part(
        &self,
        token: &str,
        public_key: &[u8],
        dc_id: i32,
    ) -> Result<Vec<u8>, ClientError> {
        let enums::wallet::EncryptedSecretPhrasePart::EncryptedSecretPhrasePart(part) = self
            .invoke_on_dc(
                dc_id,
                &functions::wallet::FetchEncryptedSecretPhrasePart {
                    token: token.to_string(),
                    public_key: public_key.to_vec(),
                },
            )
            .await?;
        Ok(part.data)
    }

    /// Sends a transfer signed by the wallet (pyrofork
    /// `send_ton_wallet_transfer`), to a user's wallet with `user`: the
    /// answer's first updateSentWalletTransaction, `None` without one.
    pub async fn send_ton_wallet_transfer(
        &self,
        regular_transfer_data: &[u8],
        gasless_transfer_data: Option<&[u8]>,
        user: Option<PeerRef>,
    ) -> Result<Option<TonWalletTransferResult>, ClientError> {
        let user_id = match user {
            Some(user) => input_user(self.resolve_peer(user).await?)?,
            None => enums::InputUser::InputUserEmpty,
        };
        let answer = self
            .invoke(&functions::wallet::SendTransfer {
                data_normal: regular_transfer_data.to_vec(),
                data_gasless: gasless_transfer_data
                    .filter(|d| !d.is_empty())
                    .map(<[u8]>::to_vec),
                user_id,
                random_id: random_id(),
            })
            .await?;
        let (updates, users) = updates_of(answer);
        let users = users_of(&users);
        Ok(updates.iter().find_map(|u| match u {
            enums::Update::UpdateSentWalletTransaction(u) => {
                Some(TonWalletTransferResult::from_raw(u, &users))
            }
            _ => None,
        }))
    }

    /// Sends a request to the TON Center API through Telegram (pyrofork
    /// `send_ton_center_api_request`): a GET with `query`, a POST with
    /// `payload`, never both (`InvalidArgument`). It runs on the data center
    /// of web files, read from the config once.
    pub async fn send_ton_center_api_request(
        &self,
        endpoint: &str,
        query: Option<&str>,
        payload: Option<&str>,
    ) -> Result<String, ClientError> {
        if query.is_some() && payload.is_some() {
            return Err(ClientError::InvalidArgument(
                "Pass either a query (GET request) or a payload (POST request), not both",
            ));
        }
        let dc_id = *self
            .inner
            .webfile_dc_id
            .get_or_try_init(|| async {
                let enums::Config::Config(config) =
                    self.invoke(&functions::help::GetConfig {}).await?;
                Ok::<_, ClientError>(config.webfile_dc_id)
            })
            .await?;
        let enums::toncenter::ApiResponse::ApiResponse(r) = self
            .invoke_on_dc(
                dc_id,
                &functions::toncenter::PerformApiRequest {
                    post: payload.is_some(),
                    endpoint: endpoint.to_string(),
                    query: query.filter(|q| !q.is_empty()).map(str::to_string),
                    payload: payload.filter(|p| !p.is_empty()).map(str::to_string),
                },
            )
            .await?;
        let enums::DataJSON::DataJSON(data) = r.response;
        Ok(data.data)
    }
}

impl Client {
    /// Creates a TON Connect session with an app (pyrofork
    /// `create_ton_connect_session`).
    pub async fn create_ton_connect_session(
        &self,
        dapp_client_id: &str,
        manifest_url: &str,
    ) -> Result<TonConnectSession, ClientError> {
        let session = self
            .invoke(&functions::wallet::TonConnectCreateSession {
                dapp_client_id: dapp_client_id.to_string(),
                manifest_url: manifest_url.to_string(),
            })
            .await?;
        Ok(TonConnectSession::from_raw(&session))
    }

    /// The account's TON Connect sessions (pyrofork `get_ton_connect_sessions`).
    pub async fn get_ton_connect_sessions(&self) -> Result<Vec<TonConnectSession>, ClientError> {
        let enums::wallet::TonConnectSessions::TonConnectSessions(r) = self
            .invoke(&functions::wallet::TonConnectGetSessions {})
            .await?;
        Ok(r.sessions.iter().map(TonConnectSession::from_raw).collect())
    }

    /// Gives a session the wallet's client id; the challenge to answer
    /// (pyrofork `set_ton_connect_session_wallet_client_id`).
    pub async fn set_ton_connect_session_wallet_client_id(
        &self,
        session_id: i64,
        wallet_client_id: &str,
    ) -> Result<TonConnectChallenge, ClientError> {
        let challenge = self
            .invoke(&functions::wallet::TonConnectRegisterKey {
                session_id,
                client_id: wallet_client_id.to_string(),
            })
            .await?;
        Ok(TonConnectChallenge::from_raw(&challenge))
    }

    /// Sends the result of connecting a session (pyrofork
    /// `send_ton_connect_session_connect_result`).
    pub async fn send_ton_connect_session_connect_result(
        &self,
        session_id: i64,
        challenge_answer: &[u8],
        body: &[u8],
        is_error: bool,
        trace_id: Option<&str>,
    ) -> Result<bool, ClientError> {
        self.invoke(&functions::wallet::TonConnectSubmitConnectResult {
            error: is_error,
            session_id,
            challenge_answer: challenge_answer.to_vec(),
            body: body.to_vec(),
            trace_id: given(trace_id),
        })
        .await
    }

    /// The id of a session's next event (pyrofork
    /// `get_ton_connect_session_next_event_id`).
    pub async fn get_ton_connect_session_next_event_id(
        &self,
        session_id: i64,
    ) -> Result<i64, ClientError> {
        let enums::TonConnectNextEventId::TonConnectNextEventId(r) = self
            .invoke(&functions::wallet::TonConnectNextEventId { session_id })
            .await?;
        Ok(r.event_id)
    }

    /// The pending requests of a session (pyrofork
    /// `get_ton_connect_session_pending_requests`).
    pub async fn get_ton_connect_session_pending_requests(
        &self,
        session_id: i64,
    ) -> Result<TonConnectRequests, ClientError> {
        let pending = self
            .invoke(&functions::wallet::TonConnectGetPending {
                dapp_client_id: None,
                session_id: Some(session_id),
            })
            .await?;
        Ok(TonConnectRequests::from_raw(&pending))
    }

    /// The pending requests of an app (pyrofork
    /// `get_ton_connect_dapp_pending_requests`).
    pub async fn get_ton_connect_dapp_pending_requests(
        &self,
        dapp_client_id: &str,
    ) -> Result<TonConnectRequests, ClientError> {
        let pending = self
            .invoke(&functions::wallet::TonConnectGetPending {
                dapp_client_id: Some(dapp_client_id.to_string()),
                session_id: None,
            })
            .await?;
        Ok(TonConnectRequests::from_raw(&pending))
    }

    /// Claims a request of an app, or rejects it (pyrofork
    /// `claim_ton_connect_request`).
    pub async fn claim_ton_connect_request(
        &self,
        session_id: i64,
        message_id: i32,
        dapp_request_id: &str,
        is_rejected: bool,
        challenge_answer: Option<&[u8]>,
    ) -> Result<bool, ClientError> {
        self.invoke(&functions::wallet::TonConnectClaimRequest {
            declined: is_rejected,
            session_id,
            msg_id: message_id,
            app_request_id: dapp_request_id.to_string(),
            challenge_answer: challenge_answer
                .filter(|a| !a.is_empty())
                .map(<[u8]>::to_vec),
        })
        .await
    }

    /// Answers a request of an app (pyrofork `answer_ton_connect_request`).
    pub async fn answer_ton_connect_request(
        &self,
        session_id: i64,
        message_id: i32,
        body: &[u8],
        trace_id: Option<&str>,
    ) -> Result<bool, ClientError> {
        self.invoke(&functions::wallet::TonConnectSubmitResponse {
            session_id,
            msg_id: message_id,
            body: body.to_vec(),
            trace_id: given(trace_id),
        })
        .await
    }

    /// Closes a session (pyrofork `disconnect_ton_connect_session`).
    pub async fn disconnect_ton_connect_session(
        &self,
        session_id: i64,
        body: Option<&[u8]>,
    ) -> Result<bool, ClientError> {
        self.invoke(&functions::wallet::TonConnectCloseSession {
            session_id,
            body: body.filter(|b| !b.is_empty()).map(<[u8]>::to_vec),
        })
        .await
    }

    /// The providers that sell a cryptocurrency, all without one (pyrofork
    /// `get_on_ramp_providers`).
    pub async fn get_on_ramp_providers(
        &self,
        cryptocurrency: Option<&str>,
    ) -> Result<Vec<OnRampProvider>, ClientError> {
        let providers = self
            .invoke(&functions::payments::GetOnrampProviders {
                crypto_currency: given(cryptocurrency),
            })
            .await?;
        Ok(providers.iter().map(OnRampProvider::from_raw).collect())
    }

    /// The currencies a provider takes for a cryptocurrency (pyrofork
    /// `get_on_ramp_provider_base_currencies`).
    pub async fn get_on_ramp_provider_base_currencies(
        &self,
        provider_id: &str,
        cryptocurrency: &str,
    ) -> Result<Vec<String>, ClientError> {
        self.invoke(&functions::payments::GetOnrampBaseCurrencies {
            provider: provider_id.to_string(),
            crypto_currency: cryptocurrency.to_string(),
        })
        .await
    }

    /// Whether a cryptocurrency can be bought from a provider (pyrofork
    /// `get_on_ramp_payment_availability`).
    pub async fn get_on_ramp_payment_availability(
        &self,
        provider_id: &str,
        cryptocurrency: &str,
        base_currency: Option<&str>,
    ) -> Result<OnRampPaymentAvailability, ClientError> {
        let availability = self
            .invoke(&functions::payments::GetOnrampAvailability {
                provider: provider_id.to_string(),
                crypto_currency: cryptocurrency.to_string(),
                base_currency: given(base_currency),
            })
            .await?;
        Ok(OnRampPaymentAvailability::from_raw(&availability))
    }

    /// How much can be bought (pyrofork `get_on_ramp_payment_limits`).
    pub async fn get_on_ramp_payment_limits(
        &self,
        provider_id: &str,
        cryptocurrency: &str,
        base_currency: &str,
        payment_method_name: Option<&str>,
    ) -> Result<OnRampPaymentLimits, ClientError> {
        let limits = self
            .invoke(&functions::payments::GetOnrampLimits {
                provider: provider_id.to_string(),
                crypto_currency: cryptocurrency.to_string(),
                base_currency: base_currency.to_string(),
                payment_method: given(payment_method_name),
            })
            .await?;
        Ok(OnRampPaymentLimits::from_raw(&limits))
    }

    /// The price of an amount bought or paid (pyrofork
    /// `get_on_ramp_payment_quote`).
    pub async fn get_on_ramp_payment_quote(
        &self,
        provider_id: &str,
        cryptocurrency: &str,
        base_currency: &str,
        cryptocurrency_amount: Option<&str>,
        base_currency_amount: Option<&str>,
        payment_method_name: Option<&str>,
    ) -> Result<OnRampPaymentQuote, ClientError> {
        let quote = self
            .invoke(&functions::payments::GetOnrampQuote {
                provider: provider_id.to_string(),
                crypto_currency: cryptocurrency.to_string(),
                base_currency: base_currency.to_string(),
                base_amount: given(base_currency_amount),
                crypto_amount: given(cryptocurrency_amount),
                payment_method: given(payment_method_name),
            })
            .await?;
        Ok(OnRampPaymentQuote::from_raw(&quote))
    }

    /// Starts buying a cryptocurrency for `address` (pyrofork
    /// `create_on_ramp_payment_session`).
    pub async fn create_on_ramp_payment_session(
        &self,
        provider_id: &str,
        cryptocurrency: &str,
        address: &str,
        options: CreateOnRampPaymentSessionOptions,
    ) -> Result<OnRampPaymentSession, ClientError> {
        let o = &options;
        let session = self
            .invoke(&functions::payments::CreateOnrampSession {
                provider: provider_id.to_string(),
                crypto_currency: cryptocurrency.to_string(),
                address: address.to_string(),
                payment_method: given(o.payment_method_name.as_deref()),
                base_currency: given(o.base_currency.as_deref()),
                base_amount: given(o.base_currency_amount.as_deref()),
                memo: given(o.memo.as_deref()),
                theme: given(o.theme.as_deref()),
                success_return_url: given(o.success_return_url.as_deref()),
                fail_return_url: given(o.fail_return_url.as_deref()),
                crypto_amount: given(o.cryptocurrency_amount.as_deref()),
            })
            .await?;
        Ok(OnRampPaymentSession::from_raw(&session))
    }
}
