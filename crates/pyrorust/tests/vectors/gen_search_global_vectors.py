#!/usr/bin/env python3
"""Golden requests of pyrofork's search_global, search_global_count,
search_global_hashtag_messages and search_global_hashtag_messages_count:
every request each call makes, in order, the answers the Rust test's fake
server replays, and the messages each call gives.

pyrofork's Client runs offline: resolve_peer answers inputPeerChannel(id,
id // 100) for the channels -1000000000400 and -1000000000401 and
inputPeerUser(id, 7 * id) for a user id.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_search_global_vectors.py
"""
import asyncio
import json
from datetime import datetime
from io import BytesIO
from pathlib import Path

from pyrogram import Client, enums, raw, types
from pyrogram.raw.core import TLObject

OUT = Path(__file__).resolve().parent / "pyrofork_search_global.json"

DATE = 1_700_000_000
SUPERGROUP = -1000000000400
NEWS_ID = -1000000000401
r = raw.types

BOB = r.User(id=8, access_hash=56, first_name="Bob")
CAROL_MIN = r.User(id=9, access_hash=123, first_name="Carol", min=True)
SUPER = r.Channel(id=400, access_hash=4, title="Super", photo=r.ChatPhotoEmpty(), date=DATE, megagroup=True)
NEWS = r.Channel(id=401, access_hash=5, title="News", photo=r.ChatPhotoEmpty(), date=DATE, broadcast=True)


def peer(chat_id):
    if chat_id > 0:
        return r.PeerUser(user_id=chat_id)
    return r.PeerChannel(channel_id=-1000000000000 - chat_id)


def message(chat_id, msg_id):
    return r.Message(id=msg_id, peer_id=peer(chat_id), date=DATE + msg_id, message=f"m{msg_id}",
                     from_id=r.PeerUser(user_id=8) if chat_id == SUPERGROUP else None)


def page(items, next_rate=None, count=50, users=(BOB,), chats=(SUPER, NEWS)):
    messages = [message(*m) if isinstance(m, tuple) else m for m in items]
    return r.messages.MessagesSlice(count=count, messages=messages, topics=[], chats=list(chats), users=list(users),
                                    next_rate=next_rate)


async def main():
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    await client.storage.open()
    await client.storage.user_id(5000000001)
    await client.storage.is_bot(False)
    client.me = types.User(id=5000000001, is_bot=False, first_name="Me")
    captured, answers, queue = [], [], []

    async def resolve_peer(peer_id):
        if peer_id in (SUPERGROUP, NEWS_ID):
            channel_id = -1000000000000 - peer_id
            return r.InputPeerChannel(channel_id=channel_id, access_hash=channel_id // 100)
        return r.InputPeerUser(user_id=peer_id, access_hash=7 * peer_id)

    async def invoke(query, *args, **kwargs):
        captured.append(query)
        answer = queue.pop(0)
        answers.append(answer.write().hex())
        return TLObject.read(BytesIO(answer.write()))

    client.resolve_peer = resolve_peer
    client.invoke = invoke

    def search(**kw):
        async def collect():
            return [m async for m in client.search_global(**kw)]
        return collect

    def hashtag(*args, **kw):
        async def collect():
            return [m async for m in client.search_global_hashtag_messages(*args, **kw)]
        return collect

    first = page([(8, 30), (SUPERGROUP, 29)], next_rate=DATE + 500)
    second = page([(SUPERGROUP, 25), (8, 20)])
    end = page([])
    service = r.MessageService(id=18, peer_id=peer(NEWS_ID), date=DATE + 3, action=r.MessageActionHistoryClear())

    cases = [
        ("all at once", search(query="hi"), [r.messages.Messages(
            messages=[message(8, 30), message(SUPERGROUP, 29)], topics=[], chats=[SUPER], users=[BOB])]),
        ("pages", search(query="hi"), [first, second, end]),
        ("same page", search(), [first, first]),
        ("limit", search(limit=3), [first, second]),
        ("limit over a page", search(limit=150), [r.messages.Messages(
            messages=[message(8, 30)], topics=[], chats=[], users=[BOB])]),
        ("every option", search(query="x", filter=enums.MessagesFilter.VIDEO, channels_only=True, groups_only=False,
                                users_only=True, limit=1, community_id=SUPERGROUP), [first]),
        ("groups only", search(groups_only=True, limit=1), [first]),
        ("community not a channel", search(community_id=8), []),
        ("last empty", search(), [page([(9, 31), r.MessageEmpty(id=3)], users=(CAROL_MIN,)), end]),
        ("last service", search(), [page([(8, 32), service]), end]),
        ("no message", search(), [page([r.MessageEmpty(id=3)])]),
        ("count", lambda: client.search_global_count(query="hi"), [page([(8, 30)], count=77)]),
        ("count all", lambda: client.search_global_count(), [r.messages.Messages(
            messages=[message(8, 30), message(8, 29)], topics=[], chats=[], users=[BOB])]),
        ("count every option", lambda: client.search_global_count(
            "x", enums.MessagesFilter.PINNED, True, False, True, SUPERGROUP), [page([], count=3)]),
        ("count community not a channel", lambda: client.search_global_count(community_id=8), []),
        ("hashtag", hashtag("news", offset_id=5, offset_date=datetime.fromtimestamp(DATE)),
         [page([(NEWS_ID, 40), (NEWS_ID, 39)], next_rate=DATE + 9), page([(NEWS_ID, 38)]), end]),
        ("hashtag limit", hashtag("news", limit=2), [page([(NEWS_ID, 40)], next_rate=DATE + 9),
                                                     page([(NEWS_ID, 39), (NEWS_ID, 38)])]),
        ("hashtag all at once", hashtag(), [r.messages.ChannelMessages(
            pts=1, count=1, messages=[message(NEWS_ID, 40)], topics=[], chats=[NEWS], users=[])]),
        ("hashtag count", lambda: client.search_global_hashtag_messages_count("news"), [page([], count=12)]),
        ("hashtag count empty", lambda: client.search_global_hashtag_messages_count(), [r.messages.Messages(
            messages=[message(NEWS_ID, 40)], topics=[], chats=[NEWS], users=[])]),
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
        try:
            result = described(await call())
        except ValueError:
            result = {"error": "ValueError"}
        assert not queue, name
        data.append({"case": name, **result, "requests": [q.write().hex() for q in captured],
                     "answers": list(answers)})

    OUT.write_text(json.dumps({"cases": data}, indent=1) + "\n")
    print(f"{len(data)} cases -> {OUT}")


asyncio.run(main())
