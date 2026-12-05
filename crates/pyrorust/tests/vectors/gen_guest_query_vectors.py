#!/usr/bin/env python3
"""Golden guest queries of pyrofork: updateBotGuestChatQuery as its
dispatcher parses it (the query and its handler), field by field (messages
by id, chat, sender, text and replied message id), and the request and
result of its `answer`.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_guest_query_vectors.py
"""
import asyncio
import json
import sys
from pathlib import Path

from pyrogram import Client, raw, types

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gen_story_vectors as g  # noqa: E402
import gen_wallet_vectors as w  # noqa: E402
import gen_wallet_update_vectors as wu  # noqa: E402

OUT = Path(__file__).resolve().parent / "pyrofork_guest_queries.json"
r = raw.types
DATE = g.DATE

USERS = [g.BOB, g.CID]
CHATS = [r.Channel(id=500, access_hash=5, title="Group", photo=r.ChatPhotoEmpty(), date=DATE, megagroup=True)]


def message(id, peer, sender, text, reply_to=None):
    return r.Message(id=id, peer_id=peer, from_id=sender, date=DATE, message=text,
                     reply_to=r.MessageReplyHeader(reply_to_msg_id=reply_to) if reply_to else None)


PRIVATE = message(50, r.PeerUser(user_id=9), r.PeerUser(user_id=8), "@guest_bot hello", reply_to=49)
REPLIED = message(49, r.PeerUser(user_id=9), r.PeerUser(user_id=9), "replied")
QUOTED = message(48, r.PeerUser(user_id=9), r.PeerUser(user_id=8), "quoted")
GROUP = message(7, r.PeerChannel(channel_id=500), r.PeerUser(user_id=9), "@guest_bot hi")


def query(query_id, msg, references):
    return r.UpdateBotGuestChatQuery(query_id=query_id, message=msg, reference_messages=references, qts=1)


def describe(o):
    if isinstance(o, types.Message):
        return [o.id, w.describe(o.chat), w.describe(o.from_user), o.text, o.reply_to_message_id]
    if isinstance(o, list):
        return [describe(x) for x in o]
    if isinstance(o, types.GuestQuery):
        return {k: describe(v) for k, v in vars(o).items() if not k.startswith("_")}
    return w.describe(o)


async def main():
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    await client.storage.open()
    await client.storage.dc_id(2)
    await client.storage.user_id(g.BOT_ID)
    await client.storage.is_bot(True)
    client.me = types.User(id=g.BOT_ID, first_name="Test bot", is_bot=True)
    captured = []

    async def invoke(query, *args, **kwargs):
        captured.append(query)
        return r.InputBotInlineMessageID64(dc_id=2, owner_id=5, id=6, access_hash=-7)

    client.invoke = invoke
    users = {u.id: wu.read(u) for u in USERS}
    chats = {c.id: wu.read(c) for c in CHATS}
    article = types.InlineQueryResultArticle("Title", types.InputTextMessageContent("**hi**"), id="7",
                                             description="d")
    updates = [
        ("private", query(-77, PRIVATE, [REPLIED, QUOTED])),
        ("group", query(78, GROUP, None)),
        ("no references", query(79, GROUP, [])),
    ]
    out = {"users": [u.write().hex() for u in USERS], "chats": [c.write().hex() for c in CHATS], "updates": []}
    for name, update in updates:
        parser = client.dispatcher.update_parsers[type(update)]
        parsed, handler = await parser(wu.read(update), users, chats)
        captured.clear()
        answer = await parsed.answer(article)
        out["updates"].append({"case": name, "update": update.write().hex(), "handler": handler.__name__,
                               "result": describe(parsed), "answer": answer,
                               "requests": [q.write().hex() for q in captured]})

    OUT.write_text(json.dumps(out, indent=1, ensure_ascii=False) + "\n")
    print(f"{len(out['updates'])} cases -> {OUT}")


if __name__ == "__main__":
    asyncio.run(main())
