#!/usr/bin/env python3
"""Golden requests of pyrofork's delete_message_reactions_from_sender,
delete_all_recent_message_reactions_from_sender, approve_suggested_post,
decline_suggested_post, send_message_view_metrics, stop_pending_message and
get_personal_chat_history: every request, the answers given to them and
what pyrofork returns or raises.

pyrofork's Client runs offline as a user: resolve_peer answers
inputPeerChannel(400, 4) for -1000000000400 and inputPeerUser(id, 7 * id) for
a user id.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_message_extra_vectors.py
"""
import asyncio
import json
from datetime import datetime
from io import BytesIO
from pathlib import Path

from pyrogram import Client, errors, raw, types
from pyrogram.raw.core import TLObject

OUT = Path(__file__).resolve().parent / "pyrofork_message_extras.json"
ME_ID = 5000000001
DATE = 1_700_000_000
CHANNEL = -1000000000400
r = raw.types

BOB = r.User(id=8, access_hash=56, first_name="Bob")
CHAN = r.Channel(id=400, access_hash=4, title="Chan", photo=r.ChatPhotoEmpty(), date=DATE, broadcast=True)


async def main():
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    await client.storage.open()
    await client.storage.dc_id(2)
    await client.storage.user_id(ME_ID)
    await client.storage.is_bot(False)
    client.me = types.User(id=ME_ID, first_name="Me")
    captured, answers, queue = [], [], []

    async def resolve_peer(peer_id):
        if peer_id == CHANNEL:
            return r.InputPeerChannel(channel_id=400, access_hash=4)
        return r.InputPeerUser(user_id=peer_id, access_hash=7 * peer_id)

    async def invoke(query, *args, **kwargs):
        captured.append(query)
        answer = queue.pop(0)
        if isinstance(answer, errors.RPCError):
            answers.append(f"error:{answer.CODE}:{answer.ID}")
            raise answer
        if isinstance(answer, bool):
            answers.append("b5757299" if answer else "379779bc")
            return answer
        answers.append(answer.write().hex())
        return TLObject.read(BytesIO(answer.write()))

    client.resolve_peer = resolve_peer
    client.invoke = invoke
    empty = r.Updates(updates=[], users=[], chats=[], date=DATE, seq=0)
    posts = r.messages.Messages(messages=[
        r.Message(id=12, peer_id=r.PeerChannel(channel_id=400), date=DATE, message="latest"),
        r.Message(id=11, peer_id=r.PeerChannel(channel_id=400), date=DATE, message="older",
                  reply_to=r.MessageReplyHeader(reply_to_msg_id=10))], topics=[], chats=[CHAN], users=[BOB])

    cases = [
        ("delete reactions", lambda: client.delete_message_reactions_from_sender(CHANNEL, 40, 8), [empty]),
        ("delete reactions none", lambda: client.delete_message_reactions_from_sender(CHANNEL, 41, 9),
         [errors.MessageNotModified()]),
        ("delete reactions other error", lambda: client.delete_message_reactions_from_sender(CHANNEL, 42, 8),
         [errors.MsgIdInvalid()]),
        ("delete recent reactions", lambda: client.delete_all_recent_message_reactions_from_sender(CHANNEL, 8),
         [False]),
        ("approve", lambda: client.approve_suggested_post(CHANNEL, 40), [empty]),
        ("approve later", lambda: client.approve_suggested_post(
            CHANNEL, 40, send_date=datetime.fromtimestamp(1_800_000_000)), [empty]),
        ("decline", lambda: client.decline_suggested_post(CHANNEL, 41, comment="Not now"), [empty]),
        ("decline silently", lambda: client.decline_suggested_post(CHANNEL, 41, comment=""), [empty]),
        ("view metrics", lambda: client.send_message_view_metrics(CHANNEL, 40, 1500, 1200, 300, 1000), [True]),
        ("view metrics limits", lambda: client.send_message_view_metrics(8, 41, 0, 1_000_000_000, 0, 0),
         [False]),
        ("view metrics time", lambda: client.send_message_view_metrics(8, 41, 1_000_000_001, 0, 0, 0), []),
        ("view metrics active", lambda: client.send_message_view_metrics(8, 41, 0, -1, 0, 0), []),
        ("view metrics height", lambda: client.send_message_view_metrics(8, 41, 0, 0, -1, 0), []),
        ("view metrics range", lambda: client.send_message_view_metrics(8, 41, 0, 0, 0, 1001), []),
        ("view metrics negative time", lambda: client.send_message_view_metrics(8, 41, -1, 0, 0, 0), []),
        ("view metrics negative range", lambda: client.send_message_view_metrics(8, 41, 0, 0, 0, -1), []),
        ("stop pending", lambda: client.stop_pending_message(8, 99), [True]),
        ("stop pending thread", lambda: client.stop_pending_message(CHANNEL, -3, message_thread_id=5), [True]),
        ("personal history", lambda: client.get_personal_chat_history(8), [posts]),
        ("personal history limit", lambda: client.get_personal_chat_history(8, limit=1), [posts]),
        ("personal history no limit", lambda: client.get_personal_chat_history(8, limit=0), []),
    ]

    def described(result):
        if isinstance(result, bool):
            return {"value": result}
        return {"messages": [[m.id, m.chat.id, m.text, m.reply_to_message_id, bool(m.reply_to_message)]
                             for m in result]}

    out = []
    for name, call, answer_queue in cases:
        captured.clear()
        answers.clear()
        queue[:] = answer_queue
        case = {"case": name}
        try:
            case.update(described(await call()))
        except ValueError:
            case["error"] = "ValueError"
        except errors.RPCError as e:
            case["error"] = e.ID
        assert not queue, name
        case["requests"] = [q.write().hex() for q in captured]
        case["answers"] = list(answers)
        out.append(case)

    OUT.write_text(json.dumps({"cases": out}, indent=1) + "\n")
    print(f"{len(out)} cases -> {OUT}")


if __name__ == "__main__":
    asyncio.run(main())
