#!/usr/bin/env python3
"""Golden wallet updates, service messages and wallet cards of pyrofork:
the four wallet updates as its dispatcher parses them (the object and its
handler), the TON wallet transfers and TON Connect requests of service
messages (Message._parse) and the wallet card of a full user
(Chat._parse_full), field by field (gen_wallet_vectors.py's `describe`).

    .venv/bin/python crates/pyrorust/tests/vectors/gen_wallet_update_vectors.py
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
import gen_wallet_connect_vectors as wc  # noqa: E402

OUT = Path(__file__).resolve().parent / "pyrofork_wallet_updates.json"
r = raw.types
DATE = g.DATE


def read(o):
    """As received: absent vectors read as empty lists, as pyrofork gets them."""
    return TLObject.read(BytesIO(o.write()))


def service(action, id=40):
    return r.MessageService(id=id, peer_id=r.PeerUser(user_id=8), from_id=r.PeerUser(user_id=8), date=DATE,
                            action=action)


def full_user(card=None):
    return r.users.UserFull(
        full_user=r.UserFull(id=8, settings=r.PeerSettings(), notify_settings=r.PeerNotifySettings(),
                             common_chats_count=0, wallet_card=card),
        chats=[], users=[g.BOB])


def coordinates(x):
    return r.MediaAreaCoordinates(x=x, y=x + 1, w=x + 2, h=x + 3, rotation=x + 4)


async def main():
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    await client.storage.open()
    await client.storage.dc_id(2)
    await client.storage.user_id(g.BOT_ID)
    await client.storage.is_bot(False)
    client.me = types.User(id=g.BOT_ID, first_name="Me", is_bot=False)

    updates = [
        ("state", r.UpdateWalletState(state=r.WalletState(can_export_phrase=True, address="EQ", public_key=b"k",
                                                          balance=-1))),
        ("state empty", r.UpdateWalletState(state=r.WalletStateEmpty(creating=True))),
        ("gasless", w.gasless(True, 2, "EQrelay", 0)),
        ("gasless off", w.gasless(False, 7, "EQrelay", DATE)),
        ("session", r.UpdateWalletTonConnectSession(session=wc.SESSIONS[0])),
        ("session ready", r.UpdateWalletTonConnectSession(session=wc.SESSIONS[3])),
        ("pending disconnect", r.UpdateWalletTonConnectPendingDisconnect(session_ids=[1, 2, 3])),
    ]
    messages = [
        ("transfer", service(r.MessageActionGramTransfer(amount=-5, peer_address="EQpeer", transaction_id="",
                                                         comment="hi", comment_encrypted=True))),
        ("transfer of a provider", service(r.MessageActionGramTransfer(amount=7, peer_address="EQr",
                                                                       transaction_id="tx",
                                                                       onramp_provider_name="Ramp"))),
        ("connect request", service(r.MessageActionWalletTonConnectRequest(
            session_id=3, expires=DATE, topic="t", trace_id="x", dapp_name="App", accepted=True), id=41)),
        ("connect request declined", service(r.MessageActionWalletTonConnectRequest(
            session_id=4, expires=0, declined=True))),
    ]
    sticker_nft = w.nft("EQs", name="Sticker", lottie=w.doc("https://e.org/l.json", False))
    cards = [
        ("card", r.wallet.Card(address="EQcard", balance=123456789,
                               stickers=[r.wallet.CardSticker(coordinates=coordinates(1.5), nft=sticker_nft),
                                         r.wallet.CardSticker(coordinates=coordinates(10), nft=w.nft())],
                               bg_nft_item=w.nft("EQbg"))),
        ("card plain", r.wallet.Card(address="EQcard", balance=0)),
        ("no card", None),
    ]

    out = {"updates": [], "messages": [], "chats": []}
    for name, update in updates:
        parser = client.dispatcher.update_parsers[type(update)]
        parsed, handler = await parser(read(update), {}, {})
        out["updates"].append({"case": name, "update": update.write().hex(), "handler": handler.__name__,
                               "result": w.describe(parsed)})
    for name, message in messages:
        m = await types.Message._parse(client, read(message), {8: read(g.BOB)}, {})
        out["messages"].append({"case": name, "message": message.write().hex(),
                                "result": [m.service.name, w.describe(m.ton_wallet_transfer),
                                           w.describe(m.ton_connect_request)]})
    for name, card in cards:
        full = full_user(card)
        chat = await types.Chat._parse_full(client, read(full))
        out["chats"].append({"case": name, "full": full.write().hex(), "result": w.describe(chat.ton_wallet_card)})

    OUT.write_text(json.dumps(out, indent=1, ensure_ascii=False) + "\n")
    print(f"{sum(map(len, out.values()))} cases -> {OUT}")


if __name__ == "__main__":
    asyncio.run(main())
