#!/usr/bin/env python3
"""Golden requests of pyrofork's get_discussion_message,
get_discussion_replies, get_discussion_replies_count,
get_message_read_participants, get_users, retract_vote and start_bot: every
request, the answers given to them and what pyrofork returns or raises.

pyrofork's Client runs offline as a user: resolve_peer answers
inputPeerChannel(400, 4) for -1000000000400 and inputPeerUser(id, 7 * id) for
a user id.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_thread_vectors.py
"""
import asyncio
import json
from io import BytesIO
from pathlib import Path

from pyrogram import Client, raw, types
from pyrogram.raw.core import TLObject, Vector

OUT = Path(__file__).resolve().parent / "pyrofork_threads.json"
ME_ID = 5000000001
DATE = 1_700_000_000
SUPERGROUP = -1000000000400
r = raw.types

BOB = r.User(id=8, access_hash=56, first_name="Bob")
CAROL = r.User(id=9, access_hash=63, first_name="Carol")
BOT = r.User(id=7, access_hash=49, first_name="Helper", bot=True, bot_info_version=1)
SUPER = r.Channel(id=400, access_hash=4, title="Super", photo=r.ChatPhotoEmpty(), date=DATE, megagroup=True)
POLL = r.Poll(
    id=-9001, question=r.TextWithEntities(text="Which?", entities=[]), hash=0,
    answers=[r.PollAnswer(text=r.TextWithEntities(text=t, entities=[]), option=o)
             for t, o in (("A", b"0"), ("B", b"1"))])


def peer(chat_id):
    if chat_id > 0:
        return r.PeerUser(user_id=chat_id)
    return r.PeerChannel(channel_id=-1000000000000 - chat_id)


def message(chat_id, msg_id, text="", **kw):
    return r.Message(id=msg_id, peer_id=peer(chat_id), date=DATE, message=text,
                     from_id=r.PeerUser(user_id=8) if chat_id < 0 else None, **kw)


def page(*ids, count=None):
    messages = [message(SUPERGROUP, i, f"reply {i}", reply_to=r.MessageReplyHeader(reply_to_msg_id=30))
                for i in ids]
    if count is None:
        return r.messages.Messages(messages=messages, topics=[], chats=[SUPER], users=[BOB])
    return r.messages.ChannelMessages(pts=1, count=count, messages=messages, topics=[], chats=[SUPER],
                                      users=[BOB])


def updates(*items):
    return r.Updates(updates=list(items), users=[BOB, BOT], chats=[SUPER], date=DATE, seq=0)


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
            return r.InputPeerChannel(channel_id=400, access_hash=4)
        return r.InputPeerUser(user_id=peer_id, access_hash=7 * peer_id)

    async def invoke(query, *args, **kwargs):
        captured.append(query)
        answer = queue.pop(0)
        data = Vector(answer) if isinstance(answer, list) else answer.write()
        answers.append(data.hex())
        return TLObject.read(BytesIO(data))

    client.resolve_peer = resolve_peer
    client.invoke = invoke

    def discussion(*messages):
        return r.messages.DiscussionMessage(messages=list(messages), unread_count=0, chats=[SUPER],
                                            users=[BOB], max_id=60)

    replied = r.messages.ChannelMessages(pts=1, count=1, messages=[message(SUPERGROUP, 30, "the post copy")],
                                         topics=[], chats=[SUPER], users=[BOB])
    read = [r.ReadParticipantDate(user_id=8, date=DATE + 5), r.ReadParticipantDate(user_id=9, date=DATE + 9)]
    voted = updates(r.UpdateMessagePoll(poll_id=POLL.id, poll=POLL, results=r.PollResults(
        results=[r.PollAnswerVoters(option=b"1", voters=3)], total_voters=3)))
    started = updates(r.UpdateMessageID(id=70, random_id=1), r.UpdateNewMessage(
        message=message(7, 70, "/start ref1", out=True), pts=1, pts_count=1))
    sent = updates(r.UpdateMessageID(id=71, random_id=1), r.UpdateNewMessage(
        message=message(7, 71, "/start", out=True), pts=1, pts_count=1))

    async def collect(gen):
        return [m async for m in gen]

    cases = [
        ("discussion message", lambda: client.get_discussion_message(SUPERGROUP, 30),
         [discussion(message(SUPERGROUP, 50, "the post copy"))]),
        ("discussion message reply", lambda: client.get_discussion_message(SUPERGROUP, 31),
         [discussion(message(SUPERGROUP, 51, "in thread", reply_to=r.MessageReplyHeader(reply_to_msg_id=30)),
                     message(SUPERGROUP, 50, "other")), replied]),
        ("discussion message empty", lambda: client.get_discussion_message(SUPERGROUP, 32), [discussion()]),
        ("replies", lambda: collect(client.get_discussion_replies(SUPERGROUP, 30)),
         [page(55, 54, count=3), page(53, count=3), page(count=3)]),
        ("replies limit", lambda: collect(client.get_discussion_replies(SUPERGROUP, 30, limit=2)),
         [page(55, 54, 53, count=3)]),
        ("replies big limit", lambda: collect(client.get_discussion_replies(SUPERGROUP, 30, limit=150)),
         [page(55, 54), page()]),
        ("replies count", lambda: client.get_discussion_replies_count(SUPERGROUP, 30), [page(55, count=17)]),
        ("read participants", lambda: collect(client.get_message_read_participants(8, 40)),
         [read, [BOB], [CAROL]]),
        ("read participant empty user", lambda: collect(client.get_message_read_participants(SUPERGROUP, 41)),
         [read[1:], [r.UserEmpty(id=9)]]),
        ("no read participants", lambda: collect(client.get_message_read_participants(8, 42)), [[]]),
        ("users", lambda: client.get_users([8, 9]), [[BOB, CAROL]]),
        ("user", lambda: client.get_users(8), [[BOB]]),
        ("retract vote", lambda: client.retract_vote(8, 40), [voted]),
        ("start bot", lambda: client.start_bot(7), [sent]),
        ("start bot with param", lambda: client.start_bot(7, "ref1"), [started]),
        ("start bot no message", lambda: client.start_bot(7, "ref2"), [updates()]),
    ]

    def user(u):
        return u and [u.id, u.first_name]

    def described(result):
        if result is None:
            return {"message": None}
        if isinstance(result, int):
            return {"value": result}
        if isinstance(result, types.Poll):
            return {"poll": [int(result.id), result.total_voter_count, [o.voter_count for o in result.options]]}
        if isinstance(result, types.User):
            return {"users": [user(result)]}
        if isinstance(result, types.Message):
            return {"message": message_of(result)}
        if result and isinstance(result[0], types.ReadParticipant):
            return {"read": [[user(p.user), int(p.date.timestamp())] for p in result]}
        if result and isinstance(result[0], types.User):
            return {"users": [user(u) for u in result]}
        return {"messages": [message_of(m) for m in result]}

    def message_of(m):
        return [m.id, m.chat.id, m.text, m.reply_to_message_id,
                m.reply_to_message and [m.reply_to_message.id, m.reply_to_message.text]]

    out = []
    for name, call, answer_queue in cases:
        captured.clear()
        answers.clear()
        queue[:] = answer_queue
        case = {"case": name}
        try:
            case.update(described(await call()))
        except (ValueError, IndexError) as e:
            case["error"] = type(e).__name__
        assert not queue, name
        case["requests"] = [q.write().hex() for q in captured]
        case["answers"] = list(answers)
        out.append(case)

    OUT.write_text(json.dumps({"cases": out}, indent=1) + "\n")
    print(f"{len(out)} cases -> {OUT}")


if __name__ == "__main__":
    asyncio.run(main())
