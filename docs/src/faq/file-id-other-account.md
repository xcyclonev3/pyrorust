# A file id doesn't work on another account

A `file_id` holds a file reference that is valid for the account that received it. Another
account, or a bot and a user, can't send or download the file with it, and Telegram answers with
an error such as `FILE_REFERENCE_INVALID` or `MEDIA_EMPTY`.

To send the same file from another account, send it from its source again (a path, bytes or a
URL), or forward the message that holds it. A `file_unique_id` is the same for every account and
over time: use it to recognize a file, not to send it.

File ids of pyrorust, pyrofork, Pyrogram and the Bot API are the same, so an id stays valid when
the same account moves between them. See [File ids](../files.md#file-ids).
