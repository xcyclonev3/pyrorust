# Can a bot use webhooks?

There is nothing to set up: webhooks are a Bot API feature, the way an HTTP service pushes
updates to a server. pyrorust talks MTProto, where the client keeps a connection to Telegram open
and the updates come through it as they happen, with no public URL, TLS certificate or polling.

A program that must handle updates elsewhere, for example in a web service, can forward them from
its handlers: through a channel to other tasks, a queue, or an HTTP request of its own.
