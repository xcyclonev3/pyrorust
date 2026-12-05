#!/usr/bin/env python3
"""Golden requests of pyrofork's share_chat_with_bot, share_users_with_bot
and get_collectible_item_info: every request, the answers given to them and
what pyrofork returns or raises.

pyrofork's Client runs offline as a user: -1001234567890 is the supergroup
inputPeerChannel(1234567890, 99), users are inputPeerUser(id, 7 * id).

    .venv/bin/python crates/pyrorust/tests/vectors/gen_bot_share_vectors.py
"""
import asyncio
import json
from io import BytesIO
from pathlib import Path

from pyrogram import Client, raw, types
from pyrogram.raw.core import TLObject

OUT = Path(__file__).resolve().parent / "pyrofork_bot_share.json"
ME_ID = 5000000001
SUPERGROUP = -1001234567890
r = raw.types


async def main():
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    await client.storage.open()
    await client.storage.dc_id(2)
    await client.storage.user_id(ME_ID)
    await client.storage.is_bot(False)
    client.me = types.User(id=ME_ID, first_name="Me")
    captured, answers, queue = [], [], []

    async def resolve_peer(peer_id):
        if peer_id == SUPERGROUP:
            return r.InputPeerChannel(channel_id=1234567890, access_hash=99)
        return r.InputPeerUser(user_id=peer_id, access_hash=7 * peer_id)

    async def invoke(query, *args, **kwargs):
        captured.append(query)
        answer = queue.pop(0)
        answers.append(answer.write().hex())
        return TLObject.read(BytesIO(answer.write()))

    client.resolve_peer = resolve_peer
    client.invoke = invoke
    empty = r.Updates(updates=[], users=[], chats=[], date=1, seq=0)
    info = r.fragment.CollectibleInfo(purchase_date=1700000000, currency="USD", amount=150000,
                                      crypto_currency="TON", crypto_amount=25000000000, url="https://fragment.com/x")

    cases = [
        ("share chat", lambda: client.share_chat_with_bot(7, 2, SUPERGROUP, message_id=10), [empty]),
        ("share chat prepared", lambda: client.share_chat_with_bot(7, 3, SUPERGROUP, prepared_button_id="p1"),
         [empty]),
        ("share chat both", lambda: client.share_chat_with_bot(7, 3, SUPERGROUP, 10, "p1"), []),
        ("share chat neither", lambda: client.share_chat_with_bot(7, 3, SUPERGROUP), []),
        ("share user", lambda: client.share_users_with_bot(7, 4, 9, message_id=11), [empty]),
        ("share users", lambda: client.share_users_with_bot(7, 5, [9, 10], prepared_button_id="p2"), [empty]),
        ("collectible username", lambda: client.get_collectible_item_info(username="durov"), [info]),
        ("collectible phone", lambda: client.get_collectible_item_info(phone_number="+888123"), [info]),
        ("collectible both", lambda: client.get_collectible_item_info("durov", "+888123"), [info]),
        ("collectible empty username", lambda: client.get_collectible_item_info("", "+888123"), [info]),
        ("collectible neither", lambda: client.get_collectible_item_info(), []),
    ]

    def described(result):
        if isinstance(result, bool):
            return {"value": result}
        return {"info": [int(result.purchase_date.timestamp()), result.currency, result.amount,
                         result.cryptocurrency, result.cryptocurrency_amount, result.url]}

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


if __name__ == "__main__":
    asyncio.run(main())
