# Test servers

Telegram runs a second, separate network for testing: other data centers, other accounts, and no
effect on the real one. Programs that create accounts, send many messages or try payments can run
there without risking a real account.

```rust
{{#include ../../crates/pyrorust/tests/guide/connection.rs:test}}
```

- `test_mode = true` connects to the test data centers. The api_id and api_hash are the same as
  for the real network.
- Phone numbers `+99966XYYYY` (X is a data center, 1 to 3; YYYY any digits) can be used by
  anyone, and their login code is X five times: `22222` for `+9996621234`. Others may use the
  same numbers, so don't keep anything private on them.
- Test accounts are separate from real ones: a session of one network doesn't work on the other,
  which is why the example keeps it `in_memory`.

Bots for the test network are made with @BotFather on the test network, from a test account.
Telegram's [documentation](https://core.telegram.org/api/auth#test-accounts) explains the
details.
