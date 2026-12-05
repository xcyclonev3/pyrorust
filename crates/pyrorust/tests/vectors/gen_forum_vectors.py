#!/usr/bin/env python3
"""Golden requests of pyrofork's forum methods: every request, the answers
given to them and what pyrofork returns or raises.

pyrofork's Client runs offline as a user: resolve_peer answers
inputPeerChannel(400, 4) for -1000000000400.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_forum_vectors.py
"""
import asyncio
import json
from io import BytesIO
from pathlib import Path

from pyrogram import Client, errors, raw, types
from pyrogram.raw.core import TLObject

OUT = Path(__file__).resolve().parent / "pyrofork_forums.json"
ME_ID = 5000000001
DATE = 1_700_000_000
FORUM = -1000000000400
r = raw.types

SUPER = r.Channel(id=400, access_hash=4, title="Forum", photo=r.ChatPhotoEmpty(), date=DATE, megagroup=True,
                  forum=True)


def topic(topic_id, top_message, date=DATE):
    return r.ForumTopic(id=topic_id, date=date + topic_id, peer=r.PeerChannel(channel_id=400), title=f"T{topic_id}",
                        icon_color=0x6FB9F0, top_message=top_message, read_inbox_max_id=0, read_outbox_max_id=0,
                        unread_count=0, unread_mentions_count=0, unread_reactions_count=0, unread_poll_votes_count=0,
                        from_id=r.PeerUser(user_id=8), notify_settings=r.PeerNotifySettings())


def message(message_id, date):
    return r.Message(id=message_id, peer_id=r.PeerChannel(channel_id=400), date=date, message="m")


def topics(*items, messages=(), count=None, by_creation=False):
    return r.messages.ForumTopics(count=len(items) if count is None else count, topics=list(items),
                                  messages=list(messages), chats=[SUPER], users=[], pts=1,
                                  order_by_create_date=by_creation)


async def main():
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    await client.storage.open()
    await client.storage.dc_id(2)
    await client.storage.user_id(ME_ID)
    await client.storage.is_bot(False)
    client.me = types.User(id=ME_ID, first_name="Me")
    captured, answers, queue = [], [], []

    async def resolve_peer(peer_id):
        return r.InputPeerChannel(channel_id=400, access_hash=4)

    async def invoke(query, *args, **kwargs):
        captured.append(query)
        answer = queue.pop(0)
        if isinstance(answer, errors.RPCError):
            answers.append(f"error:{answer.CODE}:{answer.ID}")
            raise answer
        answers.append(answer.write().hex())
        return TLObject.read(BytesIO(answer.write()))

    client.resolve_peer = resolve_peer
    client.invoke = invoke
    empty = r.Updates(updates=[], users=[], chats=[], date=DATE, seq=0)
    created = r.Updates(updates=[
        r.UpdateMessageID(id=90, random_id=1),
        r.UpdateNewChannelMessage(message=r.MessageService(
            id=90, peer_id=r.PeerChannel(channel_id=400), date=DATE,
            action=r.MessageActionTopicCreate(title="New", icon_color=0xFFD67E, icon_emoji_id=77)), pts=1, pts_count=1)],
        users=[], chats=[SUPER], date=DATE, seq=0)
    created_plain = r.Updates(updates=[
        r.UpdateMessageID(id=91, random_id=1),
        r.UpdateNewChannelMessage(message=r.MessageService(
            id=91, peer_id=r.PeerChannel(channel_id=400), date=DATE, action=r.MessageActionPinMessage()), pts=1,
            pts_count=1)], users=[], chats=[SUPER],
        date=DATE, seq=0)
    affected = r.messages.AffectedHistory(pts=1, pts_count=1, offset=0)

    cases = [
        ("close", lambda: client.close_forum_topic(FORUM, 5), [empty]),
        ("reopen", lambda: client.reopen_forum_topic(FORUM, 5), [empty]),
        ("edit", lambda: client.edit_forum_topic(FORUM, 5, title="New", icon_emoji_id=9), [empty]),
        ("edit nothing", lambda: client.edit_forum_topic(FORUM, 5), [empty]),
        ("close general", lambda: client.close_general_topic(FORUM), [empty]),
        ("reopen general", lambda: client.reopen_general_topic(FORUM), [empty]),
        ("edit general", lambda: client.edit_general_topic(FORUM, "General!"), [empty]),
        ("hide general", lambda: client.hide_general_topic(FORUM), [empty]),
        ("unhide general", lambda: client.unhide_general_topic(FORUM), [empty]),
        ("create", lambda: client.create_forum_topic(FORUM, "New", icon_color=0xFFD67E, icon_emoji_id=77), [created]),
        ("create plain", lambda: client.create_forum_topic(FORUM, "Plain"), [created_plain]),
        ("delete", lambda: client.delete_forum_topic(FORUM, 5), [affected]),
        ("delete fails", lambda: client.delete_forum_topic(FORUM, 6), [errors.TopicIdInvalid()]),
        ("topics", lambda: listed(0), [
            topics(topic(9, 109), r.ForumTopicDeleted(id=8), topic(7, 107), count=5,
                   messages=[message(109, DATE + 50), message(107, DATE + 40)]),
            topics(topic(6, 106), r.ForumTopicDeleted(id=5), count=5),
            topics(count=5)]),
        ("topics limit", lambda: listed(2), [topics(topic(9, 109), topic(7, 107), topic(6, 106), count=3)]),
        ("topics by creation", lambda: listed(0), [
            topics(topic(9, 109), count=2, messages=[message(109, DATE + 50)], by_creation=True),
            topics(topic(9, 109), count=2, messages=[message(109, DATE + 50)], by_creation=True)]),
        ("topics deleted only", lambda: listed(0), [topics(r.ForumTopicDeleted(id=8))]),
        ("by id", lambda: client.get_forum_topics_by_id(FORUM, [7, 8]), [
            topics(topic(7, 107), r.ForumTopicDeleted(id=8))]),
        ("by one id", lambda: client.get_forum_topics_by_id(FORUM, 7), [topics(topic(7, 107))]),
        ("by no id", lambda: client.get_forum_topics_by_id(FORUM, []), []),
        ("count", lambda: client.get_forum_topics_count(FORUM), [topics(count=42)]),
    ]

    async def listed(limit):
        return [t async for t in client.get_forum_topics(FORUM, limit)]

    def described(result):
        if isinstance(result, bool):
            return {"value": result}
        if isinstance(result, int):
            return {"count": result}
        if isinstance(result, types.ForumTopicCreated):
            return {"created": [result.id, result.title, result.icon_color, result.custom_emoji_id]}
        if isinstance(result, (types.ForumTopic, types.ForumTopicDeleted)):
            result = [result]
        return {"topics": [[t.id, getattr(t, "title", None), isinstance(t, types.ForumTopicDeleted)] for t in result]}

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
        assert not queue, name
        case["requests"] = [q.write().hex() for q in captured]
        case["answers"] = list(answers)
        out.append(case)

    OUT.write_text(json.dumps({"cases": out}, indent=1) + "\n")
    print(f"{len(out)} cases -> {OUT}")


if __name__ == "__main__":
    asyncio.run(main())
