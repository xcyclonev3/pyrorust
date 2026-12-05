#!/usr/bin/env python3
"""Golden requests of pyrofork's get_chat_history and get_chat_history_count:
every request each call makes, in order, the answers the Rust test's fake
server replays, and the messages each call gives.

pyrofork's Client runs offline: resolve_peer answers inputPeerChannel(400, 4)
for -1000000000400 and inputPeerUser(id, 7 * id) for a user id.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_history_vectors.py
"""
import asyncio
import json
from datetime import datetime
from io import BytesIO
from pathlib import Path

from pyrogram import Client, raw, types
from pyrogram.raw.core import TLObject

OUT = Path(__file__).resolve().parent / "pyrofork_history.json"

DATE = 1_700_000_000
SUPERGROUP = -1000000000400
r = raw.types

BOB = r.User(id=8, access_hash=56, first_name="Bob")
SUPER = r.Channel(id=400, access_hash=4, title="Super", photo=r.ChatPhotoEmpty(), date=DATE, megagroup=True)


def peer(chat_id):
    if chat_id > 0:
        return r.PeerUser(user_id=chat_id)
    return r.PeerChannel(channel_id=-1000000000000 - chat_id)


def message(chat_id, msg_id, reply_to=None):
    return r.Message(id=msg_id, peer_id=peer(chat_id), date=DATE + msg_id, message=f"m{msg_id}",
                     from_id=r.PeerUser(user_id=8) if chat_id < 0 else None,
                     reply_to=r.MessageReplyHeader(reply_to_msg_id=reply_to) if reply_to else None)


def page(chat_id, ids, count=None):
    messages = [message(chat_id, i) for i in ids]
    chats = [SUPER] if chat_id < 0 else []
    if chat_id < 0:
        return r.messages.ChannelMessages(pts=1, count=count or len(ids), messages=messages, topics=[], chats=chats,
                                          users=[BOB])
    if count is None:
        return r.messages.Messages(messages=messages, topics=[], chats=chats, users=[BOB])
    return r.messages.MessagesSlice(count=count, messages=messages, topics=[], chats=chats, users=[BOB])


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

    def history(chat_id=8, **kw):
        async def collect():
            return [m async for m in client.get_chat_history(chat_id, **kw)]
        return collect

    mixed = r.messages.MessagesSlice(count=9, messages=[
        message(8, 30, reply_to=29),
        r.MessageService(id=29, peer_id=peer(8), date=DATE, action=r.MessageActionHistoryClear()),
        r.MessageEmpty(id=28)], topics=[], chats=[], users=[BOB])

    cases = [
        ("one page", history(), [page(8, [30, 29, 28]), EMPTY]),
        ("pages", history(), [page(8, [30, 29, 28], 5), page(8, [27, 26], 5), EMPTY]),
        ("limit", history(limit=2), [page(8, [30, 29, 28])]),
        ("limit across pages", history(limit=4), [page(8, [30, 29, 28], 5), page(8, [27, 26], 5)]),
        ("limit over a page", history(limit=150), [page(8, [30, 29], 5), EMPTY]),
        ("every option", history(limit=4, offset=-5, offset_id=10, offset_date=datetime.fromtimestamp(1700000000), min_id=2, max_id=50,
                                 reverse=True), [page(8, [12, 11, 10]), page(8, [14, 13])]),
        ("channel", history(SUPERGROUP, limit=0), [page(SUPERGROUP, [40, 39]), page(SUPERGROUP, [])]),
        ("service and empty", history(), [mixed, EMPTY]),
        ("empty", history(), [EMPTY]),
        ("reactions", history(limit=1), [r.messages.Messages(messages=[r.Message(
            id=30, peer_id=peer(8), date=DATE, message="m30", reactions=r.MessageReactions(
                results=[r.ReactionCount(reaction=r.ReactionEmoji(emoticon="👍"), count=2, chosen_order=1)],
                top_reactors=[r.MessageReactor(peer_id=r.PeerUser(user_id=8), count=4, top=True)]))],
            topics=[], chats=[], users=[BOB])]),
        ("count all", lambda: client.get_chat_history_count(8), [page(8, [30, 29])]),
        ("count slice", lambda: client.get_chat_history_count(8), [page(8, [30], 57)]),
        ("count channel", lambda: client.get_chat_history_count(SUPERGROUP), [page(SUPERGROUP, [40], 99)]),
        ("count not modified", lambda: client.get_chat_history_count(8),
         [r.messages.MessagesNotModified(count=5)]),
    ]

    def described(result):
        if isinstance(result, int):
            return {"value": result}
        return {"messages": [[m.id, m.chat.id if m.chat else None, m.text, bool(m.empty), bool(m.service),
                              m.reply_to_message_id, m.reactions and [
                                  [[x.type.name, x.emoji, x.count, x.chosen_order] for x in m.reactions.reactions],
                                  [[t.amount, t.from_user.id if t.from_user else None]
                                   for t in m.reactions.top_reactors]]] for m in result]}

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
