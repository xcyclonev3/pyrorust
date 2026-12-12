# Why does a bot need an api_id and api_hash?

The Bot API, Telegram's HTTP service for bots, only needs the bot token, because it is itself an
MTProto client that logs the bot in for you. pyrorust talks MTProto directly, as the apps do, and
every MTProto client identifies itself with an api_id and an api_hash, bots included.

Any api_id and api_hash work for any bot: use the ones of your own account from
<https://my.telegram.org>, as [Installation](../installation.md#api-id-and-hash) shows. The bot
token alone decides which bot logs in.

See [MTProto and the Bot API](../mtproto-vs-botapi.md) for what else differs.
