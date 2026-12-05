#!/usr/bin/env python3
"""Golden requests of pyrofork's send_reaction: every request, the answers
given to them and what pyrofork returns or raises (MessageReactions,
Reaction and MessageReactor included).

pyrofork's Client runs offline: users are inputPeerUser(id, 7 * id).

    .venv/bin/python crates/pyrorust/tests/vectors/gen_reaction_vectors.py
"""
import asyncio
import json
from io import BytesIO
from pathlib import Path

from pyrogram import Client, raw, types
from pyrogram.raw.core import TLObject

OUT = Path(__file__).resolve().parent / "pyrofork_reaction.json"
ME_ID = 5000000001
DATE = 1_700_000_000
r = raw.types

BOB = r.User(id=8, access_hash=56, first_name="Bob")
SUPER = r.Channel(id=400, access_hash=4, title="Super", photo=r.ChatPhotoEmpty(), date=DATE, broadcast=True)


def reactions_update(msg_id):
    return r.UpdateMessageReactions(peer=r.PeerUser(user_id=8), msg_id=msg_id, reactions=r.MessageReactions(
        results=[r.ReactionCount(chosen_order=0, reaction=r.ReactionEmoji(emoticon="👍"), count=3),
                 r.ReactionCount(reaction=r.ReactionCustomEmoji(document_id=5), count=1),
                 r.ReactionCount(reaction=r.ReactionPaid(), count=7)],
        top_reactors=[r.MessageReactor(top=True, my=True, peer_id=r.PeerUser(user_id=8), count=5),
                      r.MessageReactor(anonymous=True, peer_id=r.PeerUser(user_id=8), count=2),
                      r.MessageReactor(peer_id=r.PeerChannel(channel_id=400), count=1),
                      r.MessageReactor(peer_id=r.PeerUser(user_id=99), count=1)]))


def updates(*items):
    return r.Updates(updates=list(items), users=[BOB], chats=[SUPER], date=DATE, seq=0)


async def main():
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    await client.storage.open()
    await client.storage.dc_id(2)
    await client.storage.user_id(ME_ID)
    await client.storage.is_bot(False)
    client.me = types.User(id=ME_ID, first_name="Me")
    captured, answers, queue = [], [], []

    async def resolve_peer(peer_id):
        return r.InputPeerUser(user_id=peer_id, access_hash=7 * peer_id)

    async def invoke(query, *args, **kwargs):
        captured.append(query)
        answer = queue.pop(0)
        answers.append(answer.write().hex())
        return TLObject.read(BytesIO(answer.write()))

    client.resolve_peer = resolve_peer
    client.invoke = invoke
    s = client.send_reaction
    no_reactions = updates(r.UpdateEditMessage(message=r.MessageEmpty(id=1), pts=1, pts_count=1))

    cases = [
        ("emoji", lambda: s(8, 40, emoji=["👍"]), [updates(reactions_update(40))]),
        ("custom emoji", lambda: s(8, 40, emoji=[5], big=True, add_to_recent=True),
         [updates(no_reactions.updates[0], reactions_update(40))]),
        ("several", lambda: s(8, 41, emoji=["👍", 5]), [updates(reactions_update(41))]),
        ("two reaction updates", lambda: s(8, 42, emoji=["👍"]), [updates(
            r.UpdateMessageReactions(peer=r.PeerUser(user_id=8), msg_id=42, reactions=r.MessageReactions(
                results=[r.ReactionCount(reaction=r.ReactionPaid(), count=1)])),
            reactions_update(42))]),
        ("remove", lambda: s(8, 40), [no_reactions]),
        ("remove empty list", lambda: s(8, 40, emoji=[]), [no_reactions]),
        ("message and story", lambda: s(8, 40, 3, emoji=["👍"]), [updates(reactions_update(40))]),
        ("story", lambda: s(8, story_id=3, emoji="🔥", add_to_recent=True), [updates()]),
        ("neither", lambda: s(8, emoji="👍"), []),
    ]

    def described(result):
        if result is True:
            return {"value": True}
        if result is None:
            return {"reactions": None}
        return {"reactions": [[x.type.name, x.emoji, x.custom_emoji_id, x.count, x.chosen_order]
                              for x in result.reactions],
                "top_reactors": [[t.amount, bool(t.is_top), bool(t.is_my), bool(t.is_anonymous),
                                  t.from_user.id if t.from_user else None,
                                  t.sender_chat.id if t.sender_chat else None] for t in result.top_reactors]}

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

    # pyrofork can't send a story reaction without an emoji: reaction is required.
    queue[:] = [updates()]
    try:
        await s(8, story_id=3)
    except Exception as e:
        print("story without emoji:", type(e).__name__)


if __name__ == "__main__":
    asyncio.run(main())
