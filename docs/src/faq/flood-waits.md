# FLOOD_WAIT: how to avoid flood waits

`FLOOD_WAIT_X` is Telegram saying "too many requests: wait X seconds". The limits aren't
published, change over time, and depend on the method and the account; there is no way to avoid
them except sending fewer requests.

What pyrorust does: flood waits up to `sleep_threshold` seconds (10 by default) are waited out
and the request sent again, so short ones go unnoticed. Longer ones come back as errors; see
[Flood waits](../errors.md#flood-waits) to raise the threshold or handle them.

What helps:

- **Don't repeat requests.** Keep answers you need again, such as `get_chat` or `get_users`,
  instead of asking each time.
- **Spread work out.** Sending to many chats, joining chats and resolving usernames have strict
  limits; a pause between requests costs less than a long flood wait.
- **Use the methods that do many at once**: `get_messages` with a list of ids, `get_users` with a
  list of users, `forward_messages` with several messages.
- **Many accounts are limited each on its own**, and by IP when they connect. Start them in
  batches; see [Running many accounts](../scale.md#starting-and-stopping).
