#!/usr/bin/env python3
"""Golden requests of pyrofork's `MessageStory._parse`: the stories of
messages read with get_messages, by a bot (the story's poster, read when
the message doesn't carry it) and by a user (the story itself, with
get_stories): every request, the answers given to them and the story each
message has, field by field (gen_story_vectors.py's description).

pyrofork's Client runs offline as gen_story_vectors.py's; client.me is a bot
or a user, as the case says.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_message_story_vectors.py
"""
import asyncio
import json
import sys
from io import BytesIO
from pathlib import Path

from pyrogram import Client, errors, raw, types
from pyrogram.raw.core import TLObject

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gen_story_vectors as g  # noqa: E402

OUT = Path(__file__).resolve().parent / "pyrofork_message_stories.json"
r = raw.types
USER_ID = 7000


def story_message(peer, id=40, chat=r.PeerUser(user_id=8)):
    return r.Message(id=id, peer_id=chat, date=g.DATE, message="", media=r.MessageMediaStory(peer=peer, id=5))


def messages(*items, users=(g.BOB,), chats=(g.CHAN,)):
    return r.messages.Messages(messages=list(items), users=list(users), chats=list(chats), topics=[])


async def main():
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    await client.storage.open()
    await client.storage.dc_id(2)
    await client.storage.user_id(g.BOT_ID)
    await client.storage.is_bot(True)
    bot = types.User(id=g.BOT_ID, first_name="Test bot", is_bot=True)
    user = types.User(id=USER_ID, first_name="Me", is_bot=False)
    captured, answers, queue = [], [], []

    async def resolve_peer(peer_id):
        if peer_id in ("me", "self"):
            return r.InputPeerSelf()
        peer_id = int(peer_id)
        if peer_id <= -1000000000000:
            channel_id = -peer_id - 1000000000000
            return r.InputPeerChannel(channel_id=channel_id, access_hash=channel_id // 100)
        return r.InputPeerUser(user_id=peer_id, access_hash=7 * peer_id)

    async def invoke(query, *args, **kwargs):
        captured.append(query)
        answer = queue.pop(0)
        if isinstance(answer, errors.RPCError):
            answers.append(f"error:{answer.CODE}:{answer.ID}")
            raise answer
        if isinstance(answer, list):
            answers.append(g.vector([u.write() for u in answer]))
            return [TLObject.read(BytesIO(u.write())) for u in answer]
        answers.append(answer.write().hex())
        return TLObject.read(BytesIO(answer.write()))

    client.resolve_peer = resolve_peer
    client.invoke = invoke
    g.deviations(client)

    def error(name):
        e = errors.BadRequest(name)
        e.CODE, e.ID = 400, name
        return e

    user8 = r.PeerUser(user_id=8)
    user9 = r.PeerUser(user_id=9)
    chan = r.PeerChannel(channel_id=400)
    other = r.PeerChannel(channel_id=500)
    cases = [
        # A bot: the poster only.
        ("bot", "user known", 8, [messages(story_message(user8))]),
        ("bot", "user unknown", 8, [messages(story_message(user9)), [g.CID]]),
        ("bot", "channel known", 8, [messages(story_message(chan))]),
        ("bot", "channel unknown", 8, [messages(story_message(other)), g.chats(g.OTHER)]),
        ("bot", "poster fails", 8, [messages(story_message(user9)), error("USER_ID_INVALID")]),
        ("bot", "two messages", g.CHANNEL, [messages(story_message(user9, 40, chan), story_message(other, 41, chan)),
                                            [g.CID], g.chats(g.OTHER)]),
        # A user: the story, read with get_stories.
        ("user", "story", 8, [messages(story_message(user8)), g.stories(g.FULL), [g.BOB]]),
        ("user", "channel story", 8, [messages(story_message(other)), g.chats(g.OTHER),
                                      g.stories(g.DELETED), g.channel_full(500)]),
        ("user", "no story", 8, [messages(story_message(user8)), g.stories()]),
        ("user", "story fails", 8, [messages(story_message(user8)), error("STORY_ID_INVALID")]),
    ]

    def described(m):
        s = m.story
        if s is None:
            return [m.id, m.media and m.media.name, None]
        if isinstance(s, types.MessageStory):
            return [m.id, m.media.name, ["MessageStory", g.user(s.from_user), g.chat(s.sender_chat), s.story_id]]
        return [m.id, m.media.name, g.story(s)]

    out = []
    for account, name, chat, answer_queue in cases:
        client.me = bot if account == "bot" else user
        captured.clear()
        answers.clear()
        queue[:] = answer_queue
        result = await client.get_messages(chat, [40, 41] if name == "two messages" else 40)
        result = result if isinstance(result, list) else [result]
        assert not queue, name
        out.append({"case": name, "bot": account == "bot", "messages": [described(m) for m in result],
                    "requests": [q.write().hex() for q in captured], "answers": list(answers)})

    # The story a message of an update replies to (`reply_to_story`), read
    # with get_stories by any account; none when it can't be read.
    def story_reply(peer):
        return r.Message(id=42, peer_id=user8, date=g.DATE, message="hi",
                         reply_to=r.MessageReplyStoryHeader(peer=peer, story_id=5))

    parse = client.dispatcher.update_parsers[r.UpdateNewMessage]
    replies = []
    for account, name, message, answer_queue in [
        ("user", "reply to a story", story_reply(user8), [g.stories(g.FULL), [g.BOB]]),
        ("bot", "reply to a story by a bot", story_reply(user8), [g.stories(g.FULL), [g.BOB]]),
        ("user", "reply to a channel story", story_reply(other), [g.stories(g.DELETED), g.channel_full(500)]),
        ("user", "reply to a missing story", story_reply(user8), [g.stories()]),
        ("user", "reply to a story that fails", story_reply(user8), [error("STORY_ID_INVALID")]),
    ]:
        client.me = bot if account == "bot" else user
        captured.clear()
        answers.clear()
        queue[:] = answer_queue
        update = r.UpdateNewMessage(message=message, pts=1, pts_count=1)
        parsed, _ = await parse(TLObject.read(BytesIO(update.write())),
                                {8: TLObject.read(BytesIO(g.BOB.write()))}, {})
        assert not queue, name
        story = parsed.reply_to_story
        replies.append({"case": name, "bot": account == "bot", "update": update.write().hex(),
                        "story": g.story(story) if story else None,
                        "requests": [q.write().hex() for q in captured], "answers": list(answers)})

    OUT.write_text(json.dumps({"cases": out, "replies": replies}, indent=1, ensure_ascii=False) + "\n")
    print(f"{len(out)} cases, {len(replies)} replies -> {OUT}")


if __name__ == "__main__":
    asyncio.run(main())
