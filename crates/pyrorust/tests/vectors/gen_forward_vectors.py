#!/usr/bin/env python3
"""Golden requests of pyrofork's forward_messages.

pyrofork's Client runs offline: resolve_peer answers inputPeerSelf for "me"
and inputPeerUser(777, 5439) for 777; invoke records the request. The random
ids are set to 0. The Rust test caches the same peer and compares the bytes.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_forward_vectors.py
"""
import asyncio
import json
from datetime import datetime, timezone
from pathlib import Path

from pyrogram import Client, raw

OUT = Path(__file__).resolve().parent / "pyrofork_forward.json"


async def main():
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    captured = []

    async def resolve_peer(peer_id):
        if peer_id in ("me", "self"):
            return raw.types.InputPeerSelf()
        return raw.types.InputPeerUser(user_id=777, access_hash=5439)

    async def invoke(query, *args, **kwargs):
        captured.append(query)
        update = [raw.types.UpdateNewMessage(message=raw.types.MessageEmpty(id=i + 1),
                                             pts=0, pts_count=0) for i in range(len(query.id))]
        return raw.types.Updates(updates=update, users=[], chats=[], date=0, seq=0)

    client.resolve_peer = resolve_peer
    client.invoke = invoke
    when = datetime.fromtimestamp(1_700_000_000, timezone.utc)
    cases = [
        ("forward_one", client.forward_messages(777, "me", 5)),
        ("forward_many", client.forward_messages(
            "me", 777, [1, 2, 3], message_thread_id=7, disable_notification=True,
            schedule_date=when, protect_content=True, allow_paid_broadcast=True, drop_author=True,
            remove_caption=True, new_video_start_timestamp=4, from_ephemeral=True)),
    ]
    vectors = []
    for name, call in cases:
        captured.clear()
        await asyncio.wait_for(call, 10)
        (query,) = captured
        query.random_id = [0] * len(query.random_id)
        vectors.append({"name": name, "request": query.write().hex()})
    OUT.write_text(json.dumps({"cases": vectors}, indent=1) + "\n")
    print(f"{OUT}: {len(vectors)} requests")


if __name__ == "__main__":
    asyncio.run(main())
