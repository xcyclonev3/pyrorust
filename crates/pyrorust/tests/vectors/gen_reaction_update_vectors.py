#!/usr/bin/env python3
"""Golden reaction updates of pyrofork: updateBotMessageReaction and
updateBotMessageReactions as its dispatcher parses them (the object and its
handler), field by field (gen_wallet_vectors.py's `describe`). Updates whose
parser fails (a chat or user that didn't come along, a counted empty
reaction) are dropped by the dispatcher: their result is null.

pyrofork reads the chat of a reaction with the parser of a channel, and the
chat of a reaction count with the parser of a basic group, whatever kind the
chat is (D143): here both read each chat with the parser of its kind, as
pyrorust does.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_reaction_update_vectors.py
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

OUT = Path(__file__).resolve().parent / "pyrofork_reaction_updates.json"
r = raw.types
DATE = g.DATE

USERS = [g.BOB, g.CID, r.UserEmpty(id=13)]
CHATS = [
    g.CHAN,
    r.Channel(id=500, access_hash=5, title="Group", photo=r.ChatPhotoEmpty(), date=DATE, megagroup=True),
    r.Chat(id=12, title="Basic", photo=r.ChatPhotoEmpty(), participants_count=3, date=DATE, version=1),
]

THUMB = r.ReactionEmoji(emoticon="👍")
CUSTOM = r.ReactionCustomEmoji(document_id=5)
PAID = r.ReactionPaid()


def reaction(peer, actor, old=(), new=(THUMB,), date=DATE):
    return r.UpdateBotMessageReaction(peer=peer, msg_id=40, date=date, actor=actor, old_reactions=list(old),
                                      new_reactions=list(new), qts=1)


def count(peer, reactions, date=DATE):
    return r.UpdateBotMessageReactions(peer=peer, msg_id=41, date=date, reactions=list(reactions), qts=2)


def counted(reaction, n, chosen_order=None):
    return r.ReactionCount(reaction=reaction, count=n, chosen_order=chosen_order)


BOB = r.PeerUser(user_id=8)
STORIES = r.PeerChannel(channel_id=400)
GROUP = r.PeerChannel(channel_id=500)
BASIC = r.PeerChat(chat_id=12)


def kind_parser(original_chat, original_channel):
    def parse(client, chat):
        if isinstance(chat, (r.Chat, r.ChatForbidden)):
            return original_chat(client, chat)
        return original_channel(client, chat)

    return staticmethod(parse)


async def main():
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    await client.storage.open()
    await client.storage.dc_id(2)
    await client.storage.user_id(g.BOT_ID)
    await client.storage.is_bot(True)
    client.me = types.User(id=g.BOT_ID, first_name="Test bot", is_bot=True)
    by_kind = kind_parser(types.Chat._parse_chat_chat, types.Chat._parse_channel_chat)
    types.Chat._parse_chat_chat = by_kind
    types.Chat._parse_channel_chat = by_kind

    users = {u.id: wu.read(u) for u in USERS}
    chats = {c.id: wu.read(c) for c in CHATS}
    updates = [
        ("private", reaction(BOB, BOB, old=[THUMB], new=[CUSTOM, PAID])),
        ("removed", reaction(BOB, BOB, old=[CUSTOM], new=[])),
        ("group by unknown user", reaction(GROUP, r.PeerUser(user_id=99))),
        ("group by deleted user", reaction(GROUP, r.PeerUser(user_id=13))),
        ("anonymous admin", reaction(GROUP, GROUP, new=[PAID])),
        ("channel by another chat", reaction(STORIES, GROUP, date=0)),
        ("basic group", reaction(BASIC, r.PeerUser(user_id=9))),
        ("unknown chat", reaction(r.PeerChannel(channel_id=600), BOB)),
        ("unknown actor chat", reaction(GROUP, r.PeerChannel(channel_id=600))),
        ("unknown private chat", reaction(r.PeerUser(user_id=99), BOB)),
        ("count", count(STORIES, [counted(THUMB, 3, 1), counted(CUSTOM, 2), counted(PAID, 5, 2)])),
        ("count of a group", count(GROUP, [], date=0)),
        ("count of a basic group", count(BASIC, [counted(CUSTOM, 1)])),
        ("count private", count(BOB, [counted(THUMB, 1)])),
        ("count of an unknown chat", count(r.PeerChannel(channel_id=600), [counted(THUMB, 1)])),
        ("count of an empty reaction", count(STORIES, [counted(THUMB, 1), counted(r.ReactionEmpty(), 1)])),
    ]
    out = {"users": [u.write().hex() for u in USERS], "chats": [c.write().hex() for c in CHATS], "updates": []}
    for name, update in updates:
        parser = client.dispatcher.update_parsers[type(update)]
        try:
            parsed, handler = await parser(wu.read(update), users, chats)
            result = {"handler": handler.__name__, "result": w.describe(parsed)}
        except (KeyError, AttributeError):
            result = None
        out["updates"].append({"case": name, "update": update.write().hex(), "parsed": result})

    OUT.write_text(json.dumps(out, indent=1, ensure_ascii=False) + "\n")
    print(f"{len(out['updates'])} cases -> {OUT}")


if __name__ == "__main__":
    asyncio.run(main())
