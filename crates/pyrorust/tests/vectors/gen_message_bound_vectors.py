#!/usr/bin/env python3
"""Golden requests of pyrofork's other Message bound methods (edit_text,
edit_caption, edit_media, edit_reply_markup, forward, delete, react,
retract_vote, vote, pin, unpin, transcribe, translate, summarize,
get_media_group): the first request each makes, refused. And pyrofork's
`Message.link` and deprecated `forward_*` accessors.

pyrofork's Client runs offline as a user: resolve_peer answers
inputPeerChannel(400, 4) for -1000000000400 and inputPeerUser(id, 7 * id) for
a user id.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_message_bound_vectors.py
"""
import asyncio
import json
import logging
from pathlib import Path

from pyrogram import Client, enums, raw, types
from pyrogram.file_id import FileId, FileType, ThumbnailSource

OUT = Path(__file__).resolve().parent / "pyrofork_message_bound.json"
ME_ID = 5000000001
SUPERGROUP = -1000000000400
r = raw.types

PHOTO_ID = FileId(
    file_type=FileType.PHOTO, dc_id=2, file_reference=b"ref", media_id=111, access_hash=222,
    volume_id=0, thumbnail_source=ThumbnailSource.THUMBNAIL,
    thumbnail_file_type=FileType.PHOTO, thumbnail_size="y", local_id=0,
).encode()


class Refused(Exception):
    pass


async def main():
    logging.disable(logging.WARNING)
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    await client.storage.open()
    await client.storage.dc_id(2)
    await client.storage.user_id(ME_ID)
    await client.storage.is_bot(False)
    client.me = types.User(id=ME_ID, first_name="Me")
    captured = []

    async def resolve_peer(peer_id):
        if peer_id == SUPERGROUP:
            return r.InputPeerChannel(channel_id=400, access_hash=4)
        return r.InputPeerUser(user_id=peer_id, access_hash=7 * peer_id)

    async def invoke(query, *args, **kwargs):
        captured.append(query)
        raise Refused()

    client.resolve_peer = resolve_peer
    client.invoke = invoke

    def message(chat_id, chat_type, business=None):
        return types.Message(
            id=10, chat=types.Chat(id=chat_id, type=chat_type, client=client),
            business_connection_id=business, client=client,
        )

    group = message(SUPERGROUP, enums.ChatType.SUPERGROUP)
    private = message(8, enums.ChatType.PRIVATE)
    business = message(8, enums.ChatType.PRIVATE, business="bc1")
    keyboard = types.InlineKeyboardMarkup([[types.InlineKeyboardButton("Go", callback_data="go")]])

    cases = [
        ("edit text", group, lambda m: m.edit_text("**hi**", disable_web_page_preview=True)),
        ("edit", group, lambda m: m.edit("hi", reply_markup=keyboard)),
        ("edit text business", business, lambda m: m.edit_text("hi")),
        ("edit text business given", business, lambda m: m.edit_text("hi", business_connection_id="bc2")),
        ("edit caption", group, lambda m: m.edit_caption("c", invert_media=True)),
        ("edit caption business", business, lambda m: m.edit_caption("c")),
        ("edit media", group, lambda m: m.edit_media(types.InputMediaPhoto(PHOTO_ID, caption="p"))),
        ("edit media business", business, lambda m: m.edit_media(types.InputMediaPhoto(PHOTO_ID))),
        ("edit reply markup", group, lambda m: m.edit_reply_markup(keyboard)),
        ("edit reply markup none", private, lambda m: m.edit_reply_markup()),
        ("edit reply markup business", business, lambda m: m.edit_reply_markup(keyboard)),
        ("edit reply markup business given", business,
         lambda m: m.edit_reply_markup(keyboard, business_connection_id="bc2")),
        ("forward", group, lambda m: m.forward(8)),
        ("forward options", private, lambda m: m.forward(
            SUPERGROUP, message_thread_id=3, disable_notification=True, protect_content=True,
            drop_author=True, remove_caption=True)),
        ("delete", group, lambda m: m.delete()),
        ("delete private", private, lambda m: m.delete()),
        ("delete no revoke", private, lambda m: m.delete(revoke=False)),
        ("react", group, lambda m: m.react("🔥")),
        ("react big", private, lambda m: m.react("👍", big=True, add_to_recent=False)),
        ("react retract", group, lambda m: m.react()),
        ("retract vote", group, lambda m: m.retract_vote()),
        ("vote", group, lambda m: m.vote(1)),
        ("pin", group, lambda m: m.pin()),
        ("pin options", business, lambda m: m.pin(disable_notification=True, both_sides=True)),
        ("pin silent", private, lambda m: m.pin(disable_notification=True)),
        ("unpin", business, lambda m: m.unpin()),
        ("transcribe", group, lambda m: m.transcribe()),
        ("translate", group, lambda m: m.translate("en")),
        ("translate tone", private, lambda m: m.translate("de", tone="formal")),
        ("summarize", group, lambda m: m.summarize()),
        ("summarize options", private, lambda m: m.summarize("en", tone="formal")),
        ("get media group", group, lambda m: m.get_media_group()),
    ]

    out = []
    for name, m, call in cases:
        captured.clear()
        try:
            await call(m)
        except Refused:
            pass
        else:
            raise AssertionError(f"{name}: not refused")
        assert len(captured) == 1, name
        out.append({"case": name, "requests": [q.write().hex() for q in captured]})

    # Message.link: [chat id, chat type, username, thread, sender id, link]
    links = []
    for chat_id, chat_type, username, thread, sender in [
        (SUPERGROUP, "SUPERGROUP", "grp", None, None),
        (SUPERGROUP, "SUPERGROUP", "grp", 3, None),
        (SUPERGROUP, "SUPERGROUP", None, None, None),
        (SUPERGROUP, "SUPERGROUP", None, 3, None),
        (SUPERGROUP, "SUPERGROUP", None, 0, None),
        (SUPERGROUP, "SUPERGROUP", "grp", 0, None),
        (SUPERGROUP, "SUPERGROUP", "", 3, None),
        (-1000000000500, "CHANNEL", "chan", 3, None),
        (-1000000000500, "CHANNEL", None, None, None),
        (-1000000000600, "FORUM", "forum", 3, None),
        (-1000000000700, "MONOFORUM", None, None, None),
        (-600, "GROUP", "old", 3, None),
        (-600, "GROUP", None, None, None),
        (8, "PRIVATE", None, None, 8),
        (8, "PRIVATE", "bob", 3, 5000000001),
        (9, "BOT", "robot", None, 9),
    ]:
        m = types.Message(
            id=10, chat=types.Chat(id=chat_id, type=enums.ChatType[chat_type], username=username),
            message_thread_id=thread, from_user=sender and types.User(id=sender),
        )
        links.append([chat_id, chat_type, username, thread, sender, m.link])

    # The deprecated forward accessors of each origin.
    user = types.User(id=8, first_name="Bob")
    chat = types.Chat(id=SUPERGROUP, type=enums.ChatType.SUPERGROUP, title="Super")
    origins = {
        "user": types.MessageOriginUser(date=None, sender_user=user),
        "hidden user": types.MessageOriginHiddenUser(date=None, sender_user_name="Ann"),
        "chat": types.MessageOriginChat(date=None, sender_chat=chat, author_signature="sig"),
        "channel": types.MessageOriginChannel(date=None, chat=chat, message_id=77, author_signature="post"),
        "import": types.MessageOriginImport(date=None, sender_user_name="Old"),
        "none": None,
    }
    forwards = []
    for name, origin in origins.items():
        if origin is not None:
            origin.date = None  # a datetime in pyrofork; compared as present
        m = types.Message(id=10, forward_origin=origin)
        forwards.append({
            "origin": name,
            "from": m.forward_from and m.forward_from.id,
            "sender_name": m.forward_sender_name,
            "from_chat": m.forward_from_chat and m.forward_from_chat.id,
            "from_message_id": m.forward_from_message_id,
            "signature": m.forward_signature,
            "has_date": hasattr(origin, "date"),
        })

    OUT.write_text(json.dumps({"photo_id": PHOTO_ID, "cases": out, "links": links, "forwards": forwards},
                              indent=1, ensure_ascii=False) + "\n")
    print(f"{len(out)} cases, {len(links)} links, {len(forwards)} forwards -> {OUT}")


if __name__ == "__main__":
    asyncio.run(main())
