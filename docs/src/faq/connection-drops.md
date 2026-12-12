# The connection drops

Networks fail, and Telegram closes idle or overloaded connections now and then. pyrorust
reconnects on its own: within a second, then waiting longer between tries (up to 8 to 16 seconds)
for as long as the client runs. A request made while it reconnects waits for the connection and
is retried a few times; only when that fails too does it return an error. Handlers keep running.

A disconnect handler (`Handler::disconnect`) runs when the connection is lost, for programs that
want to know. With [logging](../debugging.md#logs) on, reconnections show at the `info` level.

If the client can never connect, check that the network allows outgoing connections on port 443
(or 5222 with `alt_port`), set a [proxy](../proxy.md) if one is needed, and try `ipv6 = false`
where IPv6 is broken. See [When things go wrong](../scale.md#when-things-go-wrong) for how
thousands of accounts reconnect without all doing it at once.
