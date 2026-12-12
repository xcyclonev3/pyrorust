# The client started, but nothing happens

Handlers that never run usually come from one of these:

- **The program ends right away.** `start` returns once the client is connected; the program must
  then wait, with `pyrorust::idle().await` (until Ctrl+C) or `client.run()`, which does all of
  `start`, `idle` and `stop`. When `main` returns, the client goes with it.
- **The filter never matches.** Try the handler without a filter, or add a handler with no filter
  in group `-1` that prints what comes, to see the updates as they are.
- **Another handler of the same group took the update.** In a group, only the first matching
  handler runs. Put the second one in another group, or return
  `Err(HandlerError::ContinuePropagation)` from the first; see
  [Groups and propagation](../updates.md#groups-and-propagation).
- **The bot doesn't receive group messages.** Bots start with *privacy mode* on: in groups, they
  only get commands, replies to their messages and service messages. Turn it off with
  `/setprivacy` in [@BotFather](https://t.me/BotFather), then remove the bot from the group and
  add it again; or make the bot an administrator.
- **Updates are turned off.** `no_updates = true` in the configuration means no updates at all.
- **The updates came while the program was off.** By default they are skipped
  (`skip_updates = true`); see [Missed updates](../updates.md#missed-updates).

With [logging](../debugging.md#logs) on, `RUST_LOG=pyrorust=info` shows whether the client
connected and logged in, and a handler's errors.
