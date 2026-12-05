#!/usr/bin/env python3
"""Golden requests of pyrofork's search_messages and search_messages_count:
every request each call makes, in order, the answers the Rust test's fake
server replays, and the messages each call gives.

pyrofork's Client runs offline: resolve_peer answers inputPeerChannel(400, 4)
for -1000000000400 and inputPeerUser(id, 7 * id) for a user id.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_search_vectors.py
"""
import asyncio
import json
from io import BytesIO
from pathlib import Path

from pyrogram import Client, enums, raw, types
from pyrogram.raw.core import TLObject

OUT = Path(__file__).resolve().parent / "pyrofork_search.json"

DATE = 1_700_000_000
SUPERGROUP = -1000000000400
r = raw.types

BOB = r.User(id=8, access_hash=56, first_name="Bob")
SUPER = r.Channel(id=400, access_hash=4, title="Super", photo=r.ChatPhotoEmpty(), date=DATE, megagroup=True)
# Every filter, AUDIO_VIDEO_NOTE included (an alias of VIDEO_NOTE in pyrofork).
FILTERS = ["EMPTY", "PHOTO", "VIDEO", "PHOTO_VIDEO", "DOCUMENT", "URL", "ANIMATION", "VOICE_NOTE", "VIDEO_NOTE",
           "AUDIO_VIDEO_NOTE", "AUDIO", "CHAT_PHOTO", "PHONE_CALL", "MENTION", "LOCATION", "CONTACT", "PINNED",
           "POLL"]


def peer(chat_id):
    if chat_id > 0:
        return r.PeerUser(user_id=chat_id)
    return r.PeerChannel(channel_id=-1000000000000 - chat_id)


def message(chat_id, msg_id):
    return r.Message(id=msg_id, peer_id=peer(chat_id), date=DATE + msg_id, message=f"m{msg_id}",
                     from_id=r.PeerUser(user_id=8) if chat_id < 0 else None)


def page(chat_id, ids, count=None):
    messages = [message(chat_id, i) for i in ids]
    if chat_id < 0:
        return r.messages.ChannelMessages(pts=1, count=count or len(ids), messages=messages, topics=[],
                                          chats=[SUPER], users=[BOB])
    if count is None:
        return r.messages.Messages(messages=messages, topics=[], chats=[], users=[BOB])
    return r.messages.MessagesSlice(count=count, messages=messages, topics=[], chats=[], users=[BOB])


EMPTY = r.messages.Messages(messages=[], topics=[], chats=[], users=[])


async def main():
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    await client.storage.open()
    await client.storage.user_id(5000000001)
    await client.storage.is_bot(False)
    client.me = types.User(id=5000000001, is_bot=False, first_name="Me")
    captured, answers, queue = [], [], []

    async def resolve_peer(peer_id):
        if peer_id == SUPERGROUP:
            return r.InputPeerChannel(channel_id=400, access_hash=4)
        return r.InputPeerUser(user_id=peer_id, access_hash=7 * peer_id)

    async def invoke(query, *args, **kwargs):
        captured.append(query)
        answer = queue.pop(0)
        answers.append(answer.write().hex())
        return TLObject.read(BytesIO(answer.write()))

    client.resolve_peer = resolve_peer
    client.invoke = invoke

    def search(chat_id=8, **kw):
        async def collect():
            return [m async for m in client.search_messages(chat_id, **kw)]
        return collect

    cases = [
        ("search", search(query="hi"), [page(8, [30, 29, 28]), EMPTY]),
        ("search limit", search(query="hi", limit=2), [page(8, [30, 29, 28])]),
        ("search pages", search(), [page(8, [30, 29], 3), page(8, [28], 3), EMPTY]),
        ("search limit over a page", search(limit=150), [page(8, [30], 1), EMPTY]),
        ("search every option", search(SUPERGROUP, query="x", offset=5, filter=enums.MessagesFilter.PHOTO,
                                       limit=3, from_user=9, thread_id=4),
         [page(SUPERGROUP, [40, 39], 9), page(SUPERGROUP, [38, 37], 9)]),
        ("search nothing", search(query="none"), [EMPTY]),
        ("count", lambda: client.search_messages_count(8, query="hi"), [page(8, [30], 57)]),
        ("count all", lambda: client.search_messages_count(8), [page(8, [30, 29])]),
        ("count channel", lambda: client.search_messages_count(
            SUPERGROUP, query="x", from_user=9, thread_id=4), [page(SUPERGROUP, [40], 99)]),
        ("count not modified", lambda: client.search_messages_count(8),
         [r.messages.MessagesNotModified(count=5)]),
    ] + [
        (f"filter {name}", lambda name=name: client.search_messages_count(8, filter=enums.MessagesFilter[name]),
         [page(8, [30], i + 1)]) for i, name in enumerate(FILTERS)
    ]

    def described(result):
        if isinstance(result, int):
            return {"value": result}
        return {"messages": [[m.id, m.chat.id if m.chat else None, m.text] for m in result]}

    data = []
    for name, call, replies in cases:
        captured.clear()
        answers.clear()
        queue[:] = replies
        result = described(await call())
        assert not queue, name
        data.append({"case": name, **result, "requests": [q.write().hex() for q in captured],
                     "answers": list(answers)})

    OUT.write_text(json.dumps({"cases": data}, indent=1) + "\n")
    print(f"{len(data)} cases -> {OUT}")


asyncio.run(main())
