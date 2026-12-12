# Proxies

A client can connect through a SOCKS4, SOCKS5 or HTTP proxy. Set it in the configuration, before
the client starts; every connection of the client, to every data center, goes through it.

```rust
{{#include ../../crates/pyrorust/tests/guide/connection.rs:proxy}}
```

| `ProxyKind` | Protocol | Authentication |
|---|---|---|
| `Socks5` | SOCKS5 | user name and password, optional |
| `Socks4` | SOCKS4 | the user name is sent as the user id |
| `Http` | HTTP `CONNECT` | basic, optional |

`host` may be a name or an IP address. The `Debug` output of a
[`Proxy`](https://xcyclonev3.github.io/pyrorust/api/pyrorust/struct.Proxy.html) hides the password,
so a configuration can be logged.

MTProto proxies (the `tg://proxy?server=…&secret=…` links) are a different protocol and are not
supported.

## Other connection settings

| Field | Default | Use |
|---|---|---|
| `ipv6` | `false` | Connect to Telegram's IPv6 addresses |
| `alt_port` | `false` | Connect on port 5222 instead of 443, where 443 is blocked |
| `transport` | `TransportKind::Abridged` | The MTProto transport: `Abridged`, `Intermediate` or `Full` |
