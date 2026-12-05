#!/usr/bin/env python3
"""Golden requests of pyrofork's set_my_settings: every request, the answers
given to them and what pyrofork returns or raises, and whether its `me`
changed.

pyrofork's Client runs offline: users are inputPeerUser(id, 7 * id).

    .venv/bin/python crates/pyrorust/tests/vectors/gen_my_settings_vectors.py
"""
import asyncio
import json
from io import BytesIO
from pathlib import Path

from pyrogram import Client, raw, types
from pyrogram.raw.core import TLObject

OUT = Path(__file__).resolve().parent / "pyrofork_my_settings.json"
ME_ID = 5000000001
r = raw.types


async def main():
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    await client.storage.open()
    await client.storage.dc_id(2)
    await client.storage.user_id(ME_ID)
    await client.storage.is_bot(True)
    me = types.User(id=ME_ID, is_bot=True, first_name="Test bot")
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

    def myself(first_name):
        """This bot, named differently in every case to see `me` change."""
        return r.User(id=ME_ID, access_hash=1, first_name=first_name, username="new_bot", bot=True,
                      bot_info_version=2, is_self=True)

    owned = r.User(id=8, access_hash=56, first_name="Owned", username="owned_bot", bot=True, bot_info_version=3)
    s = client.set_my_settings

    cases = [
        ("nothing", lambda: s(), []),
        ("nothing for a bot", lambda: s(bot_id=7), []),
        ("inline", lambda: s(supports_inline_queries=True, inline_query_placeholder="Search…"), [myself("A")]),
        ("every setting", lambda: s(
            supports_inline_queries=False, inline_query_placeholder="", needs_inline_query_location=True,
            inline_feedback_share_denominator=100, can_join_groups=False, can_read_all_group_messages=True,
            can_connect_to_business=False, can_manage_bots=True, supports_guest_queries=False,
            supports_join_request_queries=True, has_topics_enabled=False, allows_users_to_create_topics=True,
            has_topic_sidebar=False, can_communicate_with_bots=True, callback_query_mode="default"), [myself("B")]),
        ("auto mode", lambda: s(can_join_groups=True, callback_query_mode="auto"), [myself("C")]),
        ("inline mode", lambda: s(callback_query_mode="inline"), [owned]),
        ("no feedback", lambda: s(inline_feedback_share_denominator=0), [myself("D")]),
        ("feedback 1000", lambda: s(inline_feedback_share_denominator=1000), [myself("E")]),
        ("bad denominator", lambda: s(inline_feedback_share_denominator=5), []),
        ("bad mode", lambda: s(callback_query_mode="never"), []),
        ("owned bot", lambda: s(inline_feedback_share_denominator=1, bot_id=8), [owned]),
        ("owned bot answering self", lambda: s(can_manage_bots=False, bot_id=8), [myself("F")]),
    ]

    out = []
    for name, call, answer_queue in cases:
        captured.clear()
        answers.clear()
        queue[:] = answer_queue
        client.me = me
        case = {"case": name}
        try:
            case["value"] = await call()
        except ValueError:
            case["error"] = "ValueError"
        case["me"] = None if client.me is me else [client.me.id, client.me.first_name, client.me.username]
        assert not queue, name
        case["requests"] = [q.write().hex() for q in captured]
        case["answers"] = list(answers)
        out.append(case)

    OUT.write_text(json.dumps({"cases": out}, indent=1) + "\n")
    print(f"{len(out)} cases -> {OUT}")


if __name__ == "__main__":
    asyncio.run(main())
