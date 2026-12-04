#!/usr/bin/env python3
"""Golden messages.sendMedia requests of pyrofork's send_contact,
send_location, send_venue and send_dice.

pyrofork's Client runs offline: resolve_peer answers inputPeerSelf for "me"
and inputPeerUser(777, 5439) for 777; invoke records the request. random_id
is set to 0. The Rust test caches the same peer and compares the bytes.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_misc_media_vectors.py
"""
import asyncio
import json
from datetime import datetime, timezone
from pathlib import Path

from pyrogram import Client, raw, types

OUT = Path(__file__).resolve().parent / "pyrofork_misc_media.json"


async def main():
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    captured = []

    async def resolve_peer(peer_id):
        if peer_id in ("me", "self"):
            return raw.types.InputPeerSelf()
        return raw.types.InputPeerUser(user_id=777, access_hash=5439)

    async def invoke(query, *args, **kwargs):
        captured.append(query)
        update = raw.types.UpdateNewMessage(message=raw.types.MessageEmpty(id=1), pts=0, pts_count=0)
        return raw.types.Updates(updates=[update], users=[], chats=[], date=0, seq=0)

    client.resolve_peer = resolve_peer
    client.invoke = invoke
    when = datetime.fromtimestamp(1_700_000_000, timezone.utc)
    keyboard = types.InlineKeyboardMarkup([[types.InlineKeyboardButton("b", callback_data="d")]])
    cases = [
        ("contact", client.send_contact(
            777, "+123", "A", last_name="B", vcard="V", disable_notification=True,
            reply_to_message_id=4, quote_text="**q**")),
        ("contact_minimal", client.send_contact("me", "+1", "A")),
        ("location", client.send_location(
            "me", 1.5, -2.25, horizontal_accuracy=12.3, schedule_date=when, protect_content=True,
            message_effect_id=9)),
        ("location_far", client.send_location("me", 0.0, 0.0, horizontal_accuracy=5000)),
        ("location_zero", client.send_location("me", 0.0, 0.0, horizontal_accuracy=0)),
        ("venue", client.send_venue(
            "me", 1.0, 2.0, "T", "Addr", foursquare_id="f", foursquare_type="t",
            allow_paid_broadcast=True)),
        ("venue_minimal", client.send_venue("me", 1.0, 2.0, "T", "Addr")),
        ("dice", client.send_dice("me")),
        ("dice_story_keyboard", client.send_dice(
            777, "\U0001F3AF", reply_to_story_id=3, reply_markup=keyboard)),
    ]
    vectors = []
    for name, call in cases:
        captured.clear()
        await asyncio.wait_for(call, 10)
        (query,) = captured
        query.random_id = 0
        vectors.append({"name": name, "request": query.write().hex()})
    OUT.write_text(json.dumps({"cases": vectors}, indent=1) + "\n")
    print(f"{OUT}: {len(vectors)} requests")


if __name__ == "__main__":
    asyncio.run(main())
