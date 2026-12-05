//! Group calls (pyrofork `methods/phone`).

use std::collections::HashMap;

use pyrorust_tl::{enums, functions, types};

use crate::client::{raw_chat_id, user_id};
use crate::types::GroupCallMember;
use crate::{Client, ClientError, PeerRef};

impl Client {
    /// The members of a group's active call, `limit` of them (0: all;
    /// pyrofork `get_call_members`), in pages of up to 20. Something not
    /// a group or channel, or a chat without an active call, is
    /// `InvalidArgument` with pyrofork's message.
    pub async fn get_call_members(
        &self,
        chat: impl Into<PeerRef>,
        limit: usize,
    ) -> Result<Vec<GroupCallMember>, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        let full = match &peer {
            enums::InputPeer::InputPeerChannel(c) => {
                let channel: enums::InputChannel = types::InputChannel {
                    channel_id: c.channel_id,
                    access_hash: c.access_hash,
                }
                .into();
                self.invoke(&functions::channels::GetFullChannel { channel })
                    .await?
            }
            enums::InputPeer::InputPeerChat(c) => {
                self.invoke(&functions::messages::GetFullChat { chat_id: c.chat_id })
                    .await?
            }
            _ => {
                return Err(ClientError::InvalidArgument(
                    "Target chat should be group, supergroup or channel.",
                ))
            }
        };
        let enums::messages::ChatFull::ChatFull(full) = full;
        let call = match &full.full_chat {
            enums::ChatFull::ChannelFull(f) => f.call.clone(),
            enums::ChatFull::ChatFull(f) => f.call.clone(),
            enums::ChatFull::CommunityFull(_) => None,
        }
        .ok_or(ClientError::InvalidArgument(
            "There is no active call in this chat.",
        ))?;
        let total = if limit == 0 { (1 << 31) - 1 } else { limit };
        let page = i32::try_from(total.min(20)).unwrap_or(20);
        let mut out = Vec::new();
        let mut offset = String::new();
        loop {
            let enums::phone::GroupParticipants::GroupParticipants(r) = self
                .invoke_with_sleep_threshold(
                    &functions::phone::GetGroupParticipants {
                        call: call.clone(),
                        ids: Vec::new(),
                        sources: Vec::new(),
                        offset: offset.clone(),
                        limit: page,
                    },
                    60,
                )
                .await?;
            let users: HashMap<i64, &enums::User> =
                r.users.iter().map(|u| (user_id(u), u)).collect();
            let chats: HashMap<i64, &enums::Chat> = r
                .chats
                .iter()
                .filter_map(|c| Some((raw_chat_id(c)?, c)))
                .collect();
            let members: Vec<GroupCallMember> = r
                .participants
                .iter()
                .filter_map(|m| GroupCallMember::from_raw(m, &users, &chats))
                .collect();
            if members.is_empty() {
                return Ok(out);
            }
            offset = r.next_offset.clone();
            for member in members {
                out.push(member);
                if out.len() >= total {
                    return Ok(out);
                }
            }
        }
    }
}
