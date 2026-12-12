# What are the IP addresses of Telegram's data centers?

Telegram's servers are in five data centers. An account lives in one of them, and the client
connects there; files may be in others, and the client opens a connection to those as needed.
These are the addresses pyrorust connects to first, on port 443:

| Data center | IPv4 | IPv6 |
|---|---|---|
| 1 | `149.154.175.53` | `2001:b28:f23d:f001::a` |
| 2 | `149.154.167.51` | `2001:67c:4e8:f002::a` |
| 3 | `149.154.175.100` | `2001:b28:f23d:f003::a` |
| 4 | `149.154.167.91` | `2001:67c:4e8:f004::a` |
| 5 | `91.108.56.130` | `2001:b28:f23f:f005::a` |

The [test servers](../test-servers.md) are data centers 1 to 3 at `149.154.175.10`,
`149.154.167.40` and `149.154.175.117`.

An account moves to another data center only when Telegram moves it; the client follows such
moves at login on its own.
