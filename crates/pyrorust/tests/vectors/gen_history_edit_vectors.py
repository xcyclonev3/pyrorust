#!/usr/bin/env python3
"""Golden requests of pyrofork's read_chat_history, delete_chat_history,
get_scheduled_messages and delete_scheduled_messages: every request each
call makes, in order, the answers the Rust test's fake server replays, and
what each call gives.

pyrofork's Client runs offline: resolve_peer answers inputPeerChannel(400, 4)
for -1000000000400 and inputPeerUser(id, 7 * id) for a user id.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_history_edit_vectors.py
"""
import asyncio
import json
from datetime import datetime
from io import BytesIO
from pathlib import Path

from pyrogram import Client, raw, types
from pyrogram.raw.core import TLObject

OUT = Path(__file__).resolve().parent / "pyrofork_history_edit.json"

DATE = 1_700_000_000
SUPERGROUP = -1000000000400
r = raw.types

BOB = r.User(id=8, access_hash=56, first_name="Bob")


def scheduled(msg_id, reply_to=None):
    return r.Message(id=msg_id, peer_id=r.PeerUser(user_id=8), date=DATE + msg_id, message=f"s{msg_id}", out=True,
                     reply_to=r.MessageReplyHeader(reply_to_msg_id=reply_to) if reply_to else None)


def updates(*items):
    return r.Updates(updates=list(items), users=[], chats=[], date=DATE, seq=0)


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
        if isinstance(answer, bool):
            answers.append("b5757299" if answer else "379779bc")
            return answer
        answers.append(answer.write().hex())
        return TLObject.read(BytesIO(answer.write()))

    client.resolve_peer = resolve_peer
    client.invoke = invoke
    affected = r.messages.AffectedHistory(pts=10, pts_count=4, offset=0)
    deleted_scheduled = r.UpdateDeleteScheduledMessages(peer=r.PeerUser(user_id=8), messages=[5, 6])

    cases = [
        ("read", lambda: client.read_chat_history(8), [r.messages.AffectedMessages(pts=3, pts_count=1)]),
        ("read up to", lambda: client.read_chat_history(8, 12), [r.messages.AffectedMessages(pts=3, pts_count=1)]),
        ("read channel", lambda: client.read_chat_history(SUPERGROUP, 30), [True]),
        ("delete", lambda: client.delete_chat_history(8), [affected]),
        ("delete every option", lambda: client.delete_chat_history(
            8, max_id=9, revoke=True, just_clear=True, min_date=datetime.fromtimestamp(DATE),
            max_date=datetime.fromtimestamp(DATE + 60)), [affected]),
        ("delete channel", lambda: client.delete_chat_history(SUPERGROUP, revoke=True), [updates(
            r.UpdateDeleteChannelMessages(channel_id=400, messages=[1, 2, 3], pts=5, pts_count=3))]),
        ("delete channel up to", lambda: client.delete_chat_history(SUPERGROUP, max_id=7), [updates(
            r.UpdateDeleteMessages(messages=[7], pts=5, pts_count=1),
            r.UpdateDeleteChannelMessages(channel_id=400, messages=[1, 2, 3], pts=5, pts_count=3))]),
        ("get scheduled", lambda: client.get_scheduled_messages(8, [5, 6, 7, 9]), [r.messages.Messages(
            messages=[scheduled(5, reply_to=2), scheduled(6), scheduled(7, reply_to=3), r.Message(
                id=9, peer_id=r.PeerUser(user_id=8), date=DATE, message="s9", out=True,
                reply_to=r.MessageReplyHeader(reply_to_msg_id=4, reply_to_peer_id=r.PeerUser(user_id=7),
                                              reply_from=r.MessageFwdHeader(date=DATE)))],
            topics=[], chats=[], users=[BOB]),
            r.messages.Messages(messages=[r.Message(id=2, peer_id=r.PeerUser(user_id=8), date=DATE, message="earlier",
                                                    reply_to=r.MessageReplyHeader(reply_to_msg_id=1))],
                                topics=[], chats=[], users=[BOB]),
            r.messages.Messages(messages=[r.MessageEmpty(id=3)], topics=[], chats=[], users=[])]),
        ("get scheduled none", lambda: client.get_scheduled_messages(8, [9]),
         [r.messages.Messages(messages=[], topics=[], chats=[], users=[])]),
        ("delete scheduled", lambda: client.delete_scheduled_messages(8, [5, 6]), [updates(
            r.UpdateDeleteMessages(messages=[1], pts=5, pts_count=1), deleted_scheduled,
            r.UpdateDeleteScheduledMessages(peer=r.PeerUser(user_id=8), messages=[7]))]),
        ("delete scheduled short", lambda: client.delete_scheduled_messages(8, [5]), [r.UpdateShort(
            update=r.UpdateDeleteScheduledMessages(peer=r.PeerUser(user_id=8), messages=[5]), date=DATE)]),
        ("delete scheduled combined", lambda: client.delete_scheduled_messages(8, [5, 6]), [r.UpdatesCombined(
            updates=[deleted_scheduled], users=[], chats=[], date=DATE, seq_start=0, seq=0)]),
        ("delete scheduled too long", lambda: client.delete_scheduled_messages(8, [5]), [r.UpdatesTooLong()]),
    ]

    def described(result):
        if isinstance(result, (bool, int)):
            return {"value": result}
        if result and isinstance(result[0], int):
            return {"ids": result}
        if isinstance(result, list) and not result:
            return {"ids": []} if not isinstance(result, types.List) else {"messages": []}
        return {"messages": [[m.id, m.chat.id if m.chat else None, m.text, bool(m.scheduled), m.reply_to_message_id,
                              m.reply_to_message and [m.reply_to_message.id, m.reply_to_message.text,
                                                      bool(m.reply_to_message.empty)]] for m in result]}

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
