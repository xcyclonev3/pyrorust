#!/usr/bin/env python3
"""Golden chat join results and user subscription updates of pyrofork:
updateJoinChatWebViewDecision and updateBotStarsSubscription as its
dispatcher parses them (the object and its handler), field by field
(gen_wallet_vectors.py's `describe`).

    .venv/bin/python crates/pyrorust/tests/vectors/gen_join_subscription_vectors.py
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

OUT = Path(__file__).resolve().parent / "pyrofork_join_subscription_updates.json"
r = raw.types

USERS = [g.BOB, g.CID, r.UserEmpty(id=13)]
CHATS = [g.CHAN, r.Chat(id=12, title="Basic", photo=r.ChatPhotoEmpty(), participants_count=3, date=g.DATE, version=1)]


def decision(peer, result, query_id=-5):
    return r.UpdateJoinChatWebViewDecision(peer=peer, query_id=query_id, result=result)


def subscription(user_id=8, payload=b"plan", **flags):
    return r.UpdateBotStarsSubscription(user_id=user_id, payload=payload, qts=1, **flags)


async def main():
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    await client.storage.open()
    await client.storage.dc_id(2)
    await client.storage.user_id(g.BOT_ID)
    await client.storage.is_bot(False)
    client.me = types.User(id=g.BOT_ID, first_name="Me", is_bot=False)

    users = {u.id: wu.read(u) for u in USERS}
    chats = {c.id: wu.read(c) for c in CHATS}
    updates = [
        ("approved", decision(r.PeerChannel(channel_id=400), r.JoinChatBotResultApproved())),
        ("declined", decision(r.PeerChat(chat_id=12), r.JoinChatBotResultDeclined(), query_id=7)),
        ("queued", decision(r.PeerChannel(channel_id=600), r.JoinChatBotResultQueued())),
        ("web app", decision(r.PeerChannel(channel_id=400), r.JoinChatBotResultWebView(url="https://g.org/a"))),
        ("unknown basic group", decision(r.PeerChat(chat_id=77), r.JoinChatBotResultQueued())),
        ("user", decision(r.PeerUser(user_id=8), r.JoinChatBotResultApproved())),
        ("canceled", subscription(canceled=True)),
        ("restored", subscription(user_id=9, payload=b"\xff\x00", restored=True)),
        ("payment failed", subscription(user_id=99, payload=b"", payment_failed=True)),
        ("deleted user", subscription(user_id=13, canceled=True)),
    ]
    out = {"users": [u.write().hex() for u in USERS], "chats": [c.write().hex() for c in CHATS], "updates": []}
    for name, update in updates:
        parser = client.dispatcher.update_parsers[type(update)]
        parsed, handler = await parser(wu.read(update), users, chats)
        out["updates"].append({"case": name, "update": update.write().hex(), "handler": handler.__name__,
                               "result": w.describe(parsed)})

    OUT.write_text(json.dumps(out, indent=1, ensure_ascii=False) + "\n")
    print(f"{len(out['updates'])} cases -> {OUT}")


if __name__ == "__main__":
    asyncio.run(main())
