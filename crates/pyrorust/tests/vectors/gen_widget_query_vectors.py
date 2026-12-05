#!/usr/bin/env python3
"""Golden widget queries of pyrofork: updateBotWidgetQuery,
updateInlineBotWidgetQuery and updateBotWidgetCopyQuery as its dispatcher
parses them (the query and its handler), field by field
(gen_wallet_vectors.py's `describe`), and the request of their `answer`.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_widget_query_vectors.py
"""
import asyncio
import json
import sys
from io import BytesIO
from pathlib import Path

from pyrogram import Client, raw, types
from pyrogram.raw.core import TLObject

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gen_story_vectors as g  # noqa: E402
import gen_wallet_vectors as w  # noqa: E402
import gen_wallet_update_vectors as wu  # noqa: E402

OUT = Path(__file__).resolve().parent / "pyrofork_widget_queries.json"
r = raw.types

WALLET = r.UserWallet(address="EQw", balance=42, public_key=bytes([0, 1, 254, 255]), state_init=b"\xfb\xef\x00state\xff")
PLAIN_WALLET = r.UserWallet(address="EQp", balance=0, public_key=b"", state_init=b"ab")
DATA = r.WidgetQueryTypeData(with_wallet=True)
SIGN = r.WidgetQueryTypeSignData(wallet=WALLET, sign_data=r.DataJSON(data='{"text": "sign me"}'))
SENT = r.WidgetQueryTypeSentTransaction(wallet=PLAIN_WALLET, msg_hash="hash")
CARD = r.wallet.Card(address="EQcard", balance=9, bg_nft_item=w.nft("EQbg"))


def query(query_type, peer=r.PeerUser(user_id=8), data=b"hello", **kwargs):
    return r.UpdateBotWidgetQuery(query_id=-77, query_type=query_type, user_id=8, peer=peer, msg_id=40,
                                  chat_instance=-123456789, chat_type="private", data=data, **kwargs)


def inline(query_type, **kwargs):
    return r.UpdateInlineBotWidgetQuery(
        query_id=78, query_type=query_type, user_id=9,
        inline_message_id=r.InputBotInlineMessageID64(dc_id=2, owner_id=5, id=6, access_hash=-7),
        chat_instance=55, chat_type="supergroup", data=b"\xff\xfe", **kwargs)


def copy(query_type, **kwargs):
    return r.UpdateBotWidgetCopyQuery(query_id=79, query_type=query_type, user_id=99, data=b"", widget_id=5,
                                      **kwargs)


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
        return True

    client.invoke = invoke
    users = {u.id: wu.read(u) for u in (g.BOB, g.CID)}
    chats = {400: wu.read(g.CHAN)}

    updates = [
        ("data", query(DATA, wallet_card=CARD, widget_id=3)),
        ("data without card", query(r.WidgetQueryTypeData())),
        ("sign", query(SIGN, peer=r.PeerChannel(channel_id=400), data=b"\xff")),
        ("sent", query(SENT, peer=r.PeerChannel(channel_id=500), widget_id=4)),
        ("unknown user", query(SENT, peer=r.PeerUser(user_id=99))),
        ("basic group", query(SENT, peer=r.PeerChat(chat_id=12))),
        ("inline", inline(SIGN, widget_id=6, wallet_card=CARD)),
        ("inline data", inline(DATA)),
        ("shared", copy(DATA, wallet_card=CARD)),
        ("shared sign", copy(SIGN)),
        ("shared sent", copy(SENT)),
    ]
    out = {"updates": [], "answers": []}
    for name, update in updates:
        parser = client.dispatcher.update_parsers[type(update)]
        parsed, handler = await parser(wu.read(update), users, chats)
        out["updates"].append({"case": name, "update": update.write().hex(), "handler": handler.__name__,
                               "result": w.describe(parsed)})
        captured.clear()
        assert await parsed.answer(name) is True
        assert await parsed.answer() is True
        out["answers"].append([q.write().hex() for q in captured])

    OUT.write_text(json.dumps(out, indent=1, ensure_ascii=False) + "\n")
    print(f"{len(out['updates'])} cases -> {OUT}")


if __name__ == "__main__":
    asyncio.run(main())
