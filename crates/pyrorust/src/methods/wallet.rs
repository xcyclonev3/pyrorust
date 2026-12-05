//! The TON wallet (pyrofork `methods/wallet`): its state, transactions,
//! NFTs and the wallets of users (D138).

use std::collections::HashMap;

use pyrorust_tl::{enums, functions};

use crate::client::user_id;
use crate::types::rich_messages::input_user;
use crate::types::{
    TonCenterStreamingApiUrl, TonNft, TonWalletBackupHolderDc, TonWalletGaslessTransfersInfo,
    TonWalletOwnershipProofChallenge, TonWalletState, TonWalletTransaction, UserTonWalletAddress,
    WalletBotBalance,
};
use crate::{Client, ClientError, PeerRef};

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
