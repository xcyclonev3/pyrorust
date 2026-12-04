#!/usr/bin/env python3
"""Golden parses of pyrofork's InlineQuery._parse and
ChosenInlineResult._parse: each raw update (and its users) with the fields
pyrofork gives. The Rust test parses the same bytes with Update::parse.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_inline_update_vectors.py
"""
import json
from io import BytesIO
from pathlib import Path

import pyrogram
from pyrogram import raw, types
from pyrogram.raw.core import TLObject

OUT = Path(__file__).resolve().parent / "pyrofork_inline_updates.json"

USER = raw.types.User(id=7, access_hash=49, first_name="A", username="a7")
GEO = raw.types.GeoPoint(long=2.5, lat=-1.25, access_hash=3, accuracy_radius=10)


def wire(obj):
    return TLObject.read(BytesIO(obj.write()))


def location(loc):
    return None if loc is None else [loc.longitude, loc.latitude, loc.horizontal_accuracy]


def user(u):
    return {"id": u.id, "first_name": u.first_name, "username": u.username}


client = pyrogram.Client("vectors", api_id=1, api_hash="x", in_memory=True)
cases = []


def query(name, users=(USER,), **kwargs):
    update = raw.types.UpdateBotInlineQuery(query_id=-5, user_id=7, query="q", offset="o", **kwargs)
    parsed = types.InlineQuery._parse(client, wire(update), {u.id: wire(u) for u in users})
    cases.append({
        "case": name, "kind": "inline_query", "update": update.write().hex(),
        "users": [u.write().hex() for u in users],
        "id": int(parsed.id), "from_user": user(parsed.from_user), "query": parsed.query,
        "offset": parsed.offset, "chat_type": parsed.chat_type.name if parsed.chat_type else None,
        "location": location(parsed.location),
    })


def chosen(name, users=(USER,), **kwargs):
    update = raw.types.UpdateBotInlineSend(user_id=7, query="q", id="r1", **kwargs)
    parsed = types.ChosenInlineResult._parse(client, wire(update), {u.id: wire(u) for u in users})
    cases.append({
        "case": name, "kind": "chosen_inline_result", "update": update.write().hex(),
        "users": [u.write().hex() for u in users],
        "result_id": parsed.result_id, "from_user": user(parsed.from_user), "query": parsed.query,
        "location": location(parsed.location), "inline_message_id": parsed.inline_message_id,
    })


query("no peer type")
query("same bot pm", peer_type=raw.types.InlineQueryPeerTypeSameBotPM())
query("pm", peer_type=raw.types.InlineQueryPeerTypePM())
query("chat", peer_type=raw.types.InlineQueryPeerTypeChat())
query("megagroup", peer_type=raw.types.InlineQueryPeerTypeMegagroup())
query("broadcast", peer_type=raw.types.InlineQueryPeerTypeBroadcast())
query("bot pm", peer_type=raw.types.InlineQueryPeerTypeBotPM())
query("geo", geo=GEO)
query("unknown user", users=())
chosen("plain")
chosen("geo", geo=GEO)
chosen("inline message", msg_id=raw.types.InputBotInlineMessageID(dc_id=2, id=77, access_hash=-5))
chosen("inline message 64", msg_id=raw.types.InputBotInlineMessageID64(dc_id=4, owner_id=9, id=77, access_hash=-5))
chosen("unknown user", users=())

OUT.write_text(json.dumps(cases, indent=1) + "\n")
