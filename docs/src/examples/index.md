# Examples

Each example is a complete program: copy it into `src/main.rs` of a project set up as in
[Installation](../installation.md), put in your own api_id and api_hash (and the bot token for
bots), and `cargo run`. They are compiled with the library on every change, so they match the
current API.

The first run of a user account asks for the phone number and the code on the terminal, then
saves the session in `my_account.session`; keep that file private, as it gives full access to the
account.

## First programs

- [Hello world](hello-world.md): log in as a user and send a message to Saved Messages.
- [Echo bot](../quick-start.md): answer every private text with the same text.
- [Welcome bot](welcome-bot.md): greet the members who join a group.

## Keyboards and inline mode

- [Bot keyboards](bot-keyboards.md): reply keyboards and inline keyboards.
- [Callback queries](callback-queries.md): answer presses on inline buttons.
- [Inline queries](inline-queries.md): answer `@your_bot query` typed in any chat.
- [Use inline bots](use-inline-bots.md): ask another bot for inline results and send one.

## Reading chats and updates

- [Get dialogs](get-dialogs.md): list the account's chats with their unread counts.
- [Get chat history](get-chat-history.md): read the latest messages of a chat.
- [Get chat members](get-chat-members.md): list the members and administrators of a group.
- [Raw updates](raw-updates.md): see every update Telegram sends, unparsed.
- [Download media](download-media.md): save every file sent to a bot.

The repository's
[`crates/pyrorust/examples`](https://github.com/xcyclonev3/pyrorust/tree/main/crates/pyrorust/examples)
has three of them ready to run, reading their settings from the environment:

```sh
API_ID=12345 API_HASH=0123... BOT_TOKEN=123:ABC cargo run --example echo_bot
```
