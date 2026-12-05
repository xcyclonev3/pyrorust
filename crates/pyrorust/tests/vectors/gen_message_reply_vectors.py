#!/usr/bin/env python3
"""Golden requests of pyrofork's Message reply methods (reply_text, reply,
reply_photo, reply_cached_media, ...): the requests each bound method makes
for messages of private, bot, supergroup, topic and business chats. Every
request is refused: only what is sent is compared.

pyrofork's Client runs offline as a user: resolve_peer answers
inputPeerChannel(400, 4) for -1000000000400 and inputPeerUser(id, 7 * id) for
a user id.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_message_reply_vectors.py
"""
import asyncio
import json
from pathlib import Path

from pyrogram import Client, enums, raw, types
from pyrogram.file_id import FileId, FileType, ThumbnailSource

OUT = Path(__file__).resolve().parent / "pyrofork_message_replies.json"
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

    kinds = {
        "private": (8, enums.ChatType.PRIVATE),
        "bot": (9, enums.ChatType.BOT),
        "supergroup": (SUPERGROUP, enums.ChatType.SUPERGROUP),
    }

    def message(kind, thread=None, business=None):
        chat_id, chat_type = kinds[kind]
        return types.Message(
            id=10, chat=types.Chat(id=chat_id, type=chat_type, client=client),
            message_thread_id=thread, business_connection_id=business, client=client,
        )

    private = message("private")
    bot = message("bot")
    group = message("supergroup")
    topic = message("supergroup", thread=3)
    business = message("private", business="bc1")
    poll = [types.PollOption(text="A"), types.PollOption(text="B")]
    album = [types.InputMediaPhoto(PHOTO_ID), types.InputMediaPhoto(PHOTO_ID, caption="c")]

    cases = [
        # [name, message, call]
        ("text private", private, lambda m: m.reply_text("hi")),
        ("text bot", bot, lambda m: m.reply_text("hi")),
        ("text supergroup", group, lambda m: m.reply_text("hi")),
        ("text no quote", group, lambda m: m.reply_text("hi", quote=False)),
        ("text quote private", private, lambda m: m.reply_text("hi", quote=True)),
        ("text other message", group, lambda m: m.reply_text("hi", reply_to_message_id=11)),
        ("text other message no quote", private, lambda m: m.reply_text("hi", reply_to_message_id=11)),
        ("text topic", topic, lambda m: m.reply_text("hi")),
        ("text topic no quote", topic, lambda m: m.reply_text("hi", quote=False)),
        ("text business", business, lambda m: m.reply_text("hi")),
        ("text business given", business, lambda m: m.reply_text("hi", business_connection_id="bc2")),
        ("text empty business", message("private", business=""), lambda m: m.reply_text("hi")),
        ("text in chat", group, lambda m: m.reply_text("hi", reply_in_chat_id=8)),
        ("text in chat no quote", group, lambda m: m.reply_text("hi", quote=False, reply_in_chat_id=8)),
        ("text options", group, lambda m: m.reply_text(
            "**hi**", parse_mode=enums.ParseMode.MARKDOWN, disable_web_page_preview=True,
            disable_notification=True, quote_text="q", protect_content=True, allow_paid_broadcast=True,
            message_effect_id=77, invert_media=True)),
        ("reply", group, lambda m: m.reply("hi")),
        ("photo", topic, lambda m: m.reply_photo("https://e.org/p.jpg", caption="c")),
        ("photo business", business, lambda m: m.reply_photo(PHOTO_ID)),
        ("photo in chat", group, lambda m: m.reply_photo("https://e.org/p.jpg", reply_in_chat_id=8)),
        ("document", group, lambda m: m.reply_document("https://e.org/d.pdf")),
        ("cached media", group, lambda m: m.reply_cached_media(PHOTO_ID)),
        ("cached media business", business, lambda m: m.reply_cached_media(PHOTO_ID)),
        ("chat action", topic, lambda m: m.reply_chat_action(enums.ChatAction.TYPING)),
        ("chat action business", business, lambda m: m.reply_chat_action(enums.ChatAction.TYPING)),
        ("contact", group, lambda m: m.reply_contact("+1555", "Ann", last_name="Lee")),
        ("location", topic, lambda m: m.reply_location(1.5, -2.25)),
        ("venue", business, lambda m: m.reply_venue(1.5, -2.25, "Cafe", "Street 1")),
        ("game", group, lambda m: m.reply_game("tetris")),
        ("game business", business, lambda m: m.reply_game("tetris", quote=True)),
        ("inline bot result", topic, lambda m: m.reply_inline_bot_result(987654321, "r1")),
        ("media group", group, lambda m: m.reply_media_group(album)),
        ("media group business", business, lambda m: m.reply_media_group(album, reply_in_chat_id=SUPERGROUP)),
        ("poll", topic, lambda m: m.reply_poll("Q?", poll)),
        ("web page", group, lambda m: m.reply_web_page("https://w.example", "see")),
        ("web page business", business, lambda m: m.reply_web_page("https://w.example", quote=True)),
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

    OUT.write_text(json.dumps({"photo_id": PHOTO_ID, "cases": out}, indent=1) + "\n")
    print(f"{len(out)} cases -> {OUT}")


if __name__ == "__main__":
    asyncio.run(main())
