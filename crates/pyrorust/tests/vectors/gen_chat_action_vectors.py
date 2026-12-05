#!/usr/bin/env python3
"""Golden requests of pyrofork's send_chat_action: every request, the answers
given to them and what pyrofork returns or raises, for every ChatAction.

pyrofork's Client runs offline: users are inputPeerUser(id, 7 * id).

    .venv/bin/python crates/pyrorust/tests/vectors/gen_chat_action_vectors.py
"""
import asyncio
import json
from pathlib import Path

from pyrogram import Client, enums, types

OUT = Path(__file__).resolve().parent / "pyrofork_chat_action.json"
ME_ID = 5000000001
INTERACTION = '{"v":1,"a":[{"t":0,"i":3}]}'


async def main():
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    await client.storage.open()
    await client.storage.dc_id(2)
    await client.storage.user_id(ME_ID)
    await client.storage.is_bot(True)
    client.me = types.User(id=ME_ID, is_bot=True, first_name="Test bot")
    captured = []
    from pyrogram import raw

    async def resolve_peer(peer_id):
        return raw.types.InputPeerUser(user_id=peer_id, access_hash=7 * peer_id)

    async def invoke(query, *args, **kwargs):
        captured.append(query)
        return True

    client.resolve_peer = resolve_peer
    client.invoke = invoke
    A = enums.ChatAction
    s = client.send_chat_action

    cases = [(f"action {a.name}", lambda a=a: s(8, a)) for a in A
             if a not in (A.WATCH_EMOJI_ANIMATION, A.TRIGGER_EMOJI_ANIMATION)] + [
        ("watch emoji", lambda: s(8, A.WATCH_EMOJI_ANIMATION, emoji="🎉")),
        ("watch emoji without emoji", lambda: s(8, A.WATCH_EMOJI_ANIMATION)),
        ("trigger emoji", lambda: s(8, A.TRIGGER_EMOJI_ANIMATION, emoji="🎉", emoji_message_id=40,
                                    emoji_message_interaction=raw.types.DataJSON(data=INTERACTION))),
        ("trigger emoji without emoji", lambda: s(8, A.TRIGGER_EMOJI_ANIMATION, emoji_message_id=40)),
        ("trigger emoji without message", lambda: s(8, A.TRIGGER_EMOJI_ANIMATION, emoji="🎉")),
        ("in a thread", lambda: s(8, A.TYPING, message_thread_id=3)),
        ("business", lambda: s(8, A.UPLOAD_PHOTO, business_connection_id="bc1")),
        ("empty business", lambda: s(8, A.CANCEL, business_connection_id="")),
    ]

    out = []
    for name, call in cases:
        captured.clear()
        case = {"case": name}
        try:
            case["value"] = await call()
        except ValueError:
            case["error"] = "ValueError"
        case["requests"] = [q.write().hex() for q in captured]
        case["answers"] = ["b5757299" for _ in captured]
        out.append(case)

    OUT.write_text(json.dumps({"cases": out}, indent=1) + "\n")
    print(f"{len(out)} cases -> {OUT}")


if __name__ == "__main__":
    asyncio.run(main())
