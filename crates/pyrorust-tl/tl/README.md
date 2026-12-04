# TL schema

Copied verbatim from pyrofork `compiler/api/source/` (commit `5e4788f8`, layer 234):

- `auth_key.tl` — authorization key creation (MTProto)
- `sys_msgs.tl` — MTProto service messages
- `main_api.tl` — Telegram API; tdesktop's `api.tl` with pyrofork's header (source links kept on its first lines)

Lines commented out with `//` (bool, vector, message, msg_container, gzip_packed, future_salt(s), ...) are
implemented by hand in `pyrorust-tl`, as pyrofork does in `pyrogram/raw/core`. To update the layer, copy the
three files from pyrofork again and run the tests: they check every constructor id against its crc32.
