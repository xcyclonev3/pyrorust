#!/usr/bin/env python3
"""Golden requests of pyrofork's send_message, send_photo, send_cached_media
and send_media_group with each kind of reply (utils.get_reply_to): replies,
quotes, threads, other chats, stories, monoforums, poll options.

pyrofork's Client runs offline: resolve_peer answers inputPeerSelf for "me",
inputPeerUser(777, 5439) for 777 and inputPeerChannel(1234, 8638) for
-1000000001234; invoke records the request. random_id is set to 0. The Rust test
caches the same peers and compares the bytes.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_reply_vectors.py
"""
import asyncio
import json
from pathlib import Path

from pyrogram import Client, enums, raw, types
from pyrogram.file_id import FileId, FileType, ThumbnailSource

OUT = Path(__file__).resolve().parent / "pyrofork_replies.json"

PHOTO_ID = FileId(
    file_type=FileType.PHOTO, dc_id=2, file_reference=b"ref", media_id=111, access_hash=222,
    volume_id=0, thumbnail_source=ThumbnailSource.THUMBNAIL,
    thumbnail_file_type=FileType.PHOTO, thumbnail_size="y", local_id=0,
).encode()

PEERS = {
    777: raw.types.InputPeerUser(user_id=777, access_hash=5439),
    -1000000001234: raw.types.InputPeerChannel(channel_id=1234, access_hash=8638),
}


async def main():
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    captured = []

    async def resolve_peer(peer_id):
        if peer_id in ("me", "self"):
            return raw.types.InputPeerSelf()
        return PEERS[peer_id]

    async def invoke(query, *args, **kwargs):
        captured.append(query)
        count = len(getattr(query, "multi_media", [None]))
        update = [raw.types.UpdateNewMessage(message=raw.types.MessageEmpty(id=i + 1),
                                             pts=0, pts_count=0) for i in range(count)]
        return raw.types.Updates(updates=update, users=[], chats=[], date=0, seq=0)

    client.resolve_peer = resolve_peer
    client.invoke = invoke

    msg = client.send_message
    bold = [types.MessageEntity(type=enums.MessageEntityType.BOLD, offset=0, length=1)]
    album = lambda: [types.InputMediaPhoto(PHOTO_ID), types.InputMediaPhoto(PHOTO_ID)]
    cases = [
        ("message_reply", msg("me", "t", reply_to_message_id=42)),
        ("message_quote", msg("me", "t", reply_to_message_id=42, quote_text="**q** x")),
        ("message_quote_entities", msg("me", "t", reply_to_message_id=42, quote_text="q",
                                       quote_entities=bold)),
        ("message_quote_parse_mode", msg("me", "**t**", reply_to_message_id=42,
                                         quote_text="<b>q</b> **r**",
                                         parse_mode=enums.ParseMode.MARKDOWN,
                                         quote_parse_mode=enums.ParseMode.HTML)),
        ("message_quote_follows_parse_mode", msg("me", "t", reply_to_message_id=42,
                                                 quote_text="**q**",
                                                 parse_mode=enums.ParseMode.DISABLED)),
        ("message_thread", msg("me", "t", message_thread_id=7)),
        ("message_thread_reply", msg("me", "t", message_thread_id=7, reply_to_message_id=42)),
        ("message_other_chat", msg("me", "t", reply_to_message_id=42, reply_to_chat_id=777)),
        ("message_story", msg(777, "t", reply_to_story_id=3)),
        ("message_zero_id_story", msg(777, "t", reply_to_message_id=0, reply_to_story_id=3)),
        ("message_monoforum", msg(-1000000001234, "t", reply_to_monoforum_id=777,
                                  reply_to_message_id=42)),
        ("message_poll_option", msg("me", "t", reply_to_message_id=42,
                                    reply_to_poll_option=b"\x01")),
        ("photo_quote_thread", client.send_photo(
            "me", PHOTO_ID, caption="<b>c</b>", parse_mode=enums.ParseMode.HTML,
            reply_to_message_id=42, quote_text="<i>q</i> **r**", message_thread_id=7)),
        ("photo_story", client.send_photo(777, PHOTO_ID, reply_to_story_id=5)),
        ("cached_quote_parse_mode", client.send_cached_media(
            "me", PHOTO_ID, reply_to_message_id=42, quote_text="**q**",
            quote_parse_mode=enums.ParseMode.DISABLED)),
        ("cached_monoforum", client.send_cached_media(
            -1000000001234, PHOTO_ID, reply_to_monoforum_id=777)),
        ("group_quote_other_chat", client.send_media_group(
            "me", album(), reply_to_message_id=42, quote_text="<b>q</b> **r**",
            parse_mode=enums.ParseMode.HTML, reply_to_chat_id=777)),
        ("group_story", client.send_media_group(777, album(), reply_to_story_id=9)),
        ("group_thread", client.send_media_group("me", album(), message_thread_id=7)),
    ]
    vectors = []
    for name, call in cases:
        captured.clear()
        await asyncio.wait_for(call, 10)
        (query,) = captured
        if isinstance(query, raw.functions.messages.SendMultiMedia):
            for single in query.multi_media:
                single.random_id = 0
        else:
            query.random_id = 0
        vectors.append({"name": name, "request": query.write().hex()})
    data = {"photo": PHOTO_ID, "cases": vectors}
    OUT.write_text(json.dumps(data, indent=1) + "\n")
    print(f"{OUT}: {len(vectors)} requests")


if __name__ == "__main__":
    asyncio.run(main())
