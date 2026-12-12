# MTProto and the Bot API

Bots can talk to Telegram in two ways: the [Bot API](https://core.telegram.org/bots/api), an HTTP
service Telegram runs in front of its servers, or [MTProto](https://core.telegram.org/mtproto),
Telegram's own protocol, which the official apps use. pyrorust uses MTProto.

## What MTProto changes for a bot

- **One connection, no HTTP.** The client keeps a connection open to Telegram; updates come
  through it as they happen. There is no polling, no webhook to host, and no Bot API server in
  between.
- **Bigger files.** Bots upload and download files of up to 2 GB; the Bot API limits downloads
  to 20 MB and uploads to 50 MB.
- **The whole API.** Everything Telegram's API lets a bot do is available through
  [`invoke`](raw-api.md), not only what the Bot API exposes.
- **Users too.** The same code logs in as a user account, which can read histories, join chats and
  do what the apps do.

## What it asks for

- **An api_id and api_hash**, besides the bot token: MTProto clients identify themselves with them.
  See [Installation](installation.md#api-id-and-hash).
- **A session**, kept between runs in a file or a string. See
  [Sessions and storage](storage.md).

## What stays the same

Bot API concepts carry over. The ids of users, groups and channels are the Bot API's (channels
`-100…`), file ids are the Bot API's own, so a `file_id` from a Bot API bot can be sent here, and
the other way around. Keyboards, inline mode, callback queries and payments work the same way.
