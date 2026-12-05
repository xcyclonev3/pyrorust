#!/usr/bin/env python3
"""Golden requests of pyrofork's get_inline_bot_results and
send_inline_bot_result: every request, the answers given to them and what
pyrofork returns.

pyrofork's Client runs offline as a user: -1001234567890 is the supergroup
inputPeerChannel(1234567890, 99), users are inputPeerUser(id, 7 * id).
random_id is replaced by 0 in the requests. pyrofork parses a quote twice and
fails on the second parse when it has entities: the quotes here have none;
it doesn't give get_reply_to the chat, and fails on a story reply: none here.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_inline_bot_vectors.py
"""
import asyncio
import json
from datetime import datetime
from io import BytesIO
from pathlib import Path

from pyrogram import Client, enums, raw, types
from pyrogram.raw.core import TLObject

OUT = Path(__file__).resolve().parent / "pyrofork_inline_bot.json"
ME_ID = 5000000001
SUPERGROUP = -1001234567890
r = raw.types
CHANNEL = r.Channel(id=1234567890, access_hash=99, title="Group", photo=r.ChatPhotoEmpty(), date=0, megagroup=True)
BOT = r.User(id=7, access_hash=49, first_name="Gif", username="gif", bot=True, bot_info_version=1)


def results(**kw):
    return r.messages.BotResults(
        query_id=987654321, cache_time=300, users=[BOT],
        results=[r.BotInlineResult(id="r1", type="article", title="Cat",
                                   send_message=r.BotInlineMessageText(message="meow"))], **kw)


def sent(update, users=(), chats=(CHANNEL,)):
    return r.Updates(updates=[update], users=list(users), chats=list(chats), date=1, seq=0)


def channel_message(msg_id, text, **kw):
    return r.Message(id=msg_id, peer_id=r.PeerChannel(channel_id=1234567890), date=1700000000, message=text,
                     out=True, via_bot_id=7, **kw)


async def main():
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    await client.storage.open()
    await client.storage.dc_id(2)
    await client.storage.user_id(ME_ID)
    await client.storage.is_bot(False)
    client.me = types.User(id=ME_ID, first_name="Me")
    captured, answers, queue = [], [], []

    async def resolve_peer(peer_id):
        if peer_id == SUPERGROUP:
            return r.InputPeerChannel(channel_id=1234567890, access_hash=99)
        return r.InputPeerUser(user_id=peer_id, access_hash=7 * peer_id)

    async def invoke(query, *args, **kwargs):
        if hasattr(query, "random_id"):
            query.random_id = 0
        captured.append(query)
        answer = queue.pop(0)
        answers.append(answer.write().hex())
        return TLObject.read(BytesIO(answer.write()))

    client.resolve_peer = resolve_peer
    client.invoke = invoke
    md = enums.ParseMode.MARKDOWN

    cases = [
        ("results", lambda: client.get_inline_bot_results(7, "cats"), [results()]),
        ("results here", lambda: client.get_inline_bot_results(7, "q", "10", latitude=1.5, longitude=-2.25),
         [results(next_offset="20", gallery=True)]),
        ("results latitude only", lambda: client.get_inline_bot_results(7, latitude=1.5), [results()]),
        ("send", lambda: client.send_inline_bot_result(SUPERGROUP, 987654321, "r1"), [sent(
            r.UpdateNewChannelMessage(message=channel_message(30, "meow"), pts=1, pts_count=1), users=[BOT])]),
        ("send reply", lambda: client.send_inline_bot_result(
            SUPERGROUP, 1, "r2", disable_notification=True, reply_to_message_id=5, quote_text="q x",
            parse_mode=md, quote_offset=2), [sent(
                r.UpdateNewChannelMessage(message=channel_message(31, "woof"), pts=2, pts_count=1))]),
        ("send in thread", lambda: client.send_inline_bot_result(
            SUPERGROUP, 2, "r3", message_thread_id=9, reply_to_chat_id=SUPERGROUP, reply_to_message_id=11,
            quote_text="z"), [sent(
                r.UpdateNewChannelMessage(message=channel_message(32, "x"), pts=3, pts_count=1))]),
        ("send scheduled", lambda: client.send_inline_bot_result(
            SUPERGROUP, 3, "r4", schedule_date=datetime.fromtimestamp(1800000000)), [sent(
                r.UpdateNewScheduledMessage(message=channel_message(33, "later", from_scheduled=True)))]),
        ("send no message", lambda: client.send_inline_bot_result(SUPERGROUP, 5, "r6"), [sent(
            r.UpdateMessageID(id=35, random_id=0))]),
    ]

    def described(result):
        if result is None:
            return {"message": None}
        if isinstance(result, types.Message):
            return {"message": [result.id, result.chat.id, result.text, result.scheduled,
                                result.via_bot.id if result.via_bot else None]}
        return {"answer": result.write().hex()}

    out = []
    for name, call, answer_queue in cases:
        captured.clear()
        answers.clear()
        queue[:] = answer_queue
        case = {"case": name}
        case.update(described(await call()))
        assert not queue, name
        case["requests"] = [q.write().hex() for q in captured]
        case["answers"] = list(answers)
        out.append(case)

    OUT.write_text(json.dumps({"cases": out}, indent=1) + "\n")
    print(f"{len(out)} cases -> {OUT}")


if __name__ == "__main__":
    asyncio.run(main())
