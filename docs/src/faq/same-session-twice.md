# AUTH_KEY_DUPLICATED: one session in two programs

A session (a `.session` file or a session string) must be used by one running client at a time.
When two programs connect with the same session at once, Telegram sees the same authorization
twice, answers `AUTH_KEY_DUPLICATED`, and ends that session for good: both programs are logged
out and the account must log in again.

To run the same account in two programs, log in twice, so that each has its own session: two
session names, or two session strings. Each appears as its own device in the account's
**Settings > Devices**.

Copying a session file while a client uses it can give the same problem later, and can copy an
incomplete file: copy it only when no client runs. See
[Session files](../storage.md#session-files).
