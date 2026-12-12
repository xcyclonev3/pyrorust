# PeerNotFound or PEER_ID_INVALID

To use a user, group or channel, Telegram wants its id **and** an access hash, which each account
learns when it sees the peer. pyrorust keeps the ids and hashes it has seen in the session; an id
alone it has never seen fails with `ClientError::PeerNotFound`, or with Telegram's
`PEER_ID_INVALID` when the hash is no longer right.

To make an id known:

- **Use a username instead**, if the peer has one: `"telegram"` or `"@telegram"`. pyrorust
  resolves it with a request the first time.
- **Let the account see it first**: a message from the user, the chat in `get_dialogs`, a member
  in `get_chat_members`. Every peer that comes in an update or an answer is remembered.
- **Keep the session.** A new session, or one in memory, knows nothing yet; peers are saved in the
  `.session` file between runs.

Bots can't list dialogs or read histories, so a bot learns a user's id when the user writes to it
first, or appears in a group the bot is in.

The id must also be in the Bot API's form: users positive, basic groups negative, channels and
supergroups `-100` followed by the channel id. See
[The client](../client.md#chats-and-users).
