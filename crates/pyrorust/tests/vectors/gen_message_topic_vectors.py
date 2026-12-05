#!/usr/bin/env python3
"""Golden topics of messages of pyrofork (`Message.topic`): the topics of a
`messages.Messages` answer (utils.parse_messages), and the topic its
dispatcher reads once for the messages of updates (utils.read_message_topic:
kept until a "topic edited" message, a deleted message reads it again, a
failed read is kept as none). Each case: the raw update or answer, the
topic (id and title, null for none) and the requests sent.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_message_topic_vectors.py
"""
import asyncio
import json
from io import BytesIO
from pathlib import Path

from pyrogram import Client, filters, raw, types
from pyrogram.errors import ChannelPrivate

OUT = Path(__file__).resolve().parent / "pyrofork_message_topics.json"
r = raw.types

ME_ID = 1
CHANNEL_ID = 500
CHAT = -1000000000500
FORUM = r.Channel(id=CHANNEL_ID, access_hash=5, title="Forum", photo=r.ChatPhotoEmpty(), date=1, megagroup=True,
                  forum=True)
USER = r.User(id=7, access_hash=2, first_name="A")
PEER = r.PeerChannel(channel_id=CHANNEL_ID)


def rt(o):
    """The object as read from its bytes (lists set, as Telegram's)."""
    return raw.core.TLObject.read(BytesIO(o.write()))


def message(id, thread=None, top=None, reply=None):
    reply_to = None
    if thread is not None:
        reply_to = r.MessageReplyHeader(forum_topic=True, reply_to_msg_id=thread, reply_to_top_id=top)
    elif reply is not None:
        reply_to = r.MessageReplyHeader(reply_to_msg_id=reply)
    return r.Message(id=id, peer_id=PEER, from_id=r.PeerUser(user_id=7), date=1, message="hi", reply_to=reply_to)


def service(id, thread, action):
    return r.MessageService(id=id, peer_id=PEER, from_id=r.PeerUser(user_id=7), date=1,
                            reply_to=r.MessageReplyHeader(forum_topic=True, reply_to_msg_id=thread), action=action)


def topic(id, title):
    return r.ForumTopic(id=id, date=1, peer=PEER, title=title, icon_color=1, top_message=id,
                        read_inbox_max_id=0, read_outbox_max_id=0, unread_count=0, unread_mentions_count=0,
                        unread_reactions_count=0, unread_poll_votes_count=0, from_id=r.PeerUser(user_id=7),
                        notify_settings=r.PeerNotifySettings())


def answer(messages, topics):
    return r.messages.ChannelMessages(pts=1, count=len(messages), messages=messages, topics=topics, chats=[FORUM],
                                      users=[USER])


def update(m):
    return r.UpdateNewChannelMessage(message=m, pts=1, pts_count=1)


def described(m):
    if m.topic is None:
        return None
    # A deleted topic is a ForumTopicDeleted, without a title.
    return [m.topic.id, getattr(m.topic, "title", None), isinstance(m.topic, types.ForumTopicDeleted)]


async def main():
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    await client.storage.open()
    await client.storage.dc_id(2)
    await client.storage.user_id(ME_ID)
    await client.storage.is_bot(True)
    client.me = types.User(id=ME_ID, is_bot=True, first_name="Test bot")
    captured, queue = [], []

    async def resolve_peer(peer_id):
        return r.InputPeerChannel(channel_id=CHANNEL_ID, access_hash=5)

    async def invoke(query, *args, **kwargs):
        captured.append(query)
        reply = queue.pop(0)
        if isinstance(reply, Exception):
            raise reply
        return reply

    client.resolve_peer = resolve_peer
    client.invoke = invoke
    users = {USER.id: USER}
    chats = {FORUM.id: FORUM}
    parse = client.dispatcher.update_parsers[r.UpdateNewChannelMessage]

    steps = [
        # get_messages: the topics of the answer, none read.
        ("answer", "answer with the topic", [message(60, thread=10), message(61, thread=10, top=10)],
         [topic(10, "T")]),
        ("answer", "answer without the topic", [message(62, thread=11)], [topic(10, "T")]),
        ("answer", "answer of a deleted topic", [message(63, thread=12)], [r.ForumTopicDeleted(id=12)]),
        ("answer", "answer out of topics", [message(64)], [topic(10, "T")]),
        # Updates: the topic read once per topic.
        ("update", "first message of a topic", message(50, thread=10),
         [answer([message(50, thread=10)], [topic(10, "T")])]),
        ("update", "next message, kept", message(51, thread=10), []),
        ("update", "other service message of the topic", service(66, 10, r.MessageActionChatEditTitle(title="x")),
         []),
        ("update", "still kept", message(67, thread=10), []),
        ("update", "topic edited", service(52, 10, r.MessageActionTopicEdit(title="New")), []),
        ("update", "read again after the edit", message(53, thread=10),
         [answer([message(53, thread=10)], [topic(10, "T2")])]),
        ("update", "not in a topic", message(54), []),
        ("update", "reply in the general topic", message(68, reply=40), [answer([message(40)], [])]),
        ("update", "reply in a topic", message(69, thread=14, top=14),
         [answer([message(69, thread=14, top=14)], [topic(14, "V")]), answer([message(14)], [])]),
        ("update", "deleted before it is read", message(55, thread=11),
         [answer([r.MessageEmpty(id=55, peer_id=PEER)], [])]),
        ("update", "read again after a deleted one", message(56, thread=11),
         [answer([message(56, thread=11)], [topic(11, "U")])]),
        ("update", "failed read", message(57, thread=12), [ChannelPrivate()]),
        ("update", "a failed read is kept", message(58, thread=12), []),
        ("update", "answer without the topic", message(59, thread=13), [answer([message(59, thread=13)], [])]),
        ("update", "a missing topic is kept", message(65, thread=13), []),
        # A "topic edited" message of an answer drops the topic too.
        # A service message has no topic, even in the answer.
        ("answer", "answer with a topic edited", [service(70, 10, r.MessageActionTopicEdit(title="New"))],
         [topic(10, "T")]),
        ("update", "read again after an edit read", message(71, thread=10),
         [answer([message(71, thread=10)], [topic(10, "T3")])]),
        # A reply to a message of the topic: the topic kept, the replied
        # message read.
        ("update", "reply to a message of a topic", message(72, thread=9, top=10),
         [answer([message(9, thread=10)], [topic(10, "T3")])]),
    ]
    out = {"steps": []}
    for kind, name, value, replies in steps:
        captured.clear()
        step = {"kind": kind, "case": name}
        if kind == "answer":
            data = answer(value, replies)
            queue[:] = [rt(data)]
            parsed = await client.get_messages(CHAT, [m.id for m in value], replies=0)
            step.update({"answer": data.write().hex(), "ids": [m.id for m in value],
                         "topics": [described(m) for m in parsed]})
        else:
            data = update(value)
            queue[:] = [a if isinstance(a, Exception) else rt(a) for a in replies]
            parsed, _ = await parse(rt(data), {k: rt(v) for k, v in users.items()},
                                    {k: rt(v) for k, v in chats.items()})
            # Where the update says the message is, whether its topic was
            # read or not, and the topic filter of the general topic, the
            # topic 10 and both.
            where = [parsed.is_topic_message, parsed.message_thread_id,
                     [bool(await filters.topic(t)(client, parsed)) for t in (1, 10, [1, 10])]]
            step.update({"update": data.write().hex(), "topic": described(parsed), "where": where,
                         "answers": [a.write().hex() if not isinstance(a, Exception) else "CHANNEL_PRIVATE"
                                     for a in replies]})
        assert not queue, name
        step["requests"] = [q.write().hex() for q in captured]
        out["steps"].append(step)
    out["users"] = [USER.write().hex()]
    out["chats"] = [FORUM.write().hex()]

    OUT.write_text(json.dumps(out, indent=1, ensure_ascii=False) + "\n")
    print(f"{len(out['steps'])} steps -> {OUT}")


if __name__ == "__main__":
    asyncio.run(main())
