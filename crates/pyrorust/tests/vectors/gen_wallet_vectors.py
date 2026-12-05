#!/usr/bin/env python3
"""Golden requests of pyrofork's TON wallet methods that read: its state,
transactions, NFTs, the wallets of users, backup holders, gasless transfers,
the proof challenge, the wallet bot balance and the TON Center streaming
URL: every request, the answers given to them and what pyrofork gives,
field by field (`describe`).

pyrofork's Client runs offline as gen_story_vectors.py's.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_wallet_vectors.py
"""
import asyncio
import json
import sys
from datetime import datetime
from enum import Enum
from io import BytesIO
from pathlib import Path

from pyrogram import Client, errors, raw, types
from pyrogram.raw.core import TLObject
from pyrogram.types.object import Object

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gen_story_vectors as g  # noqa: E402

OUT = Path(__file__).resolve().parent / "pyrofork_wallet.json"
r = raw.types
DATE = g.DATE


def describe(o):
    """pyrofork's objects as JSON: users as [id, first name], chats as
    [id, type, title], bytes as hex,
    dates as unix times, enums by name, other objects by attribute."""
    if o is None or isinstance(o, (bool, int, float, str, dict)):
        return o
    if isinstance(o, bytes):
        return o.hex()
    if isinstance(o, datetime):
        return int(o.timestamp())
    if isinstance(o, Enum):
        return o.name
    if isinstance(o, list):
        return [describe(x) for x in o]
    if isinstance(o, types.User):
        return [o.id, o.first_name]
    if isinstance(o, types.Chat):
        return [o.id, o.type.name, o.title]
    if isinstance(o, Object):
        return {k: describe(v) for k, v in vars(o).items() if not k.startswith("_")}
    raise TypeError(type(o))


def doc(url="https://e.org/i.png", proxy=True, *attributes):
    if proxy:
        return r.WebDocument(url=url, access_hash=77, size=1234, mime_type="image/png", attributes=list(attributes))
    return r.WebDocumentNoProxy(url=url, size=99, mime_type="video/mp4", attributes=list(attributes))


def nft(address="EQnft", **kwargs):
    return r.wallet.NftItem(address=address, owner_address="EQowner", index="7", **kwargs)


FULL_NFT = nft(
    "EQfull", collection_address="EQcoll", name="Cat", description="A cat",
    image=doc("https://e.org/a.png", True, r.DocumentAttributeImageSize(w=10, h=20),
              r.DocumentAttributeFilename(file_name="a.png")),
    image_small=doc("https://e.org/s.mp4", False, r.DocumentAttributeVideo(duration=1.5, w=3, h=4),
                    r.DocumentAttributeImageSize(w=5, h=6), r.DocumentAttributeFilename(file_name="x"),
                    r.DocumentAttributeFilename(file_name="s.mp4")),
    content_url=doc("https://e.org/c", True, r.DocumentAttributeVideo(duration=2, w=30, h=40)),
    lottie=doc("https://e.org/l.json", False, r.DocumentAttributeAnimated()),
    attributes=[r.wallet.NftAttribute(trait_type="Fur", value="Black"),
                r.wallet.NftAttribute(trait_type="Eyes", value="Green")],
    extra=r.DataJSON(data='{"a": [1, 2], "b": "c"}'),
)


def transaction(id="t1", amount=1000, peer=None, **kwargs):
    return r.WalletTransaction(id=id, amount=amount, fee=5, date=DATE,
                               peer=peer or r.WalletTransactionPeerAddress(address="EQpeer"), **kwargs)


TRANSACTIONS = [
    transaction("in", 1000, r.WalletTransactionPeerUser(user_id=8, address="EQbob", domain="bob.ton"),
                incoming=True, comment="hi", tx_hash="h1"),
    transaction("out", 2000, r.WalletTransactionPeerUser(user_id=99, address="EQghost"), gasless=True,
                comment_encrypted=True),
    transaction("neg", -300, r.WalletTransactionPeerAddress(address="EQa", domain="a.ton"), failed=True),
    transaction("ramp", 400, r.WalletTransactionPeerOnramp(address="EQr", provider_name="Ramp"), incoming=True),
    transaction("ramp empty", 0, r.WalletTransactionPeerOnramp(address="EQr", provider_name=""), key_change=True),
    transaction("channel", 5, r.WalletTransactionPeerChannel(channel_id=400, address="EQch", domain="ch.ton"),
                incoming=True),
    transaction("gift", 6, r.WalletTransactionPeerTelegramGift(own_profile=True), nft=nft()),
    transaction("unsupported", 7, r.WalletTransactionPeerUnsupported(), key_change=True),
]


def transactions(*items, next_offset=None, users=(g.BOB,)):
    return r.wallet.Transactions(balance=10, transactions=list(items), next_offset=next_offset, chats=[],
                                 users=list(users))


def nfts(*items, next_offset=None):
    return r.wallet.NftItems(items=list(items), next_offset=next_offset)


def addresses(*items, users=(g.BOB, g.CID)):
    return r.wallet.UserAddresses(addresses=list(items), users=list(users))


def gasless(available=True, left=3, relayer="EQrelay", reset_at=DATE):
    return r.UpdateWalletGaslessInfo(available=available, left=left, reset_at=reset_at, min_amount=500,
                                     relayer_address=relayer)


def updates(*items):
    return r.Updates(updates=list(items), users=[], chats=[], date=DATE, seq=0)


KEY = bytes(range(32))


async def main():
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    await client.storage.open()
    await client.storage.dc_id(2)
    await client.storage.user_id(g.BOT_ID)
    await client.storage.is_bot(False)
    client.me = types.User(id=g.BOT_ID, first_name="Me", is_bot=False)
    captured, answers, queue = [], [], []

    async def resolve_peer(peer_id):
        if peer_id in ("me", "self"):
            return r.InputPeerSelf()
        peer_id = int(peer_id)
        if peer_id <= -1000000000000:
            channel_id = -peer_id - 1000000000000
            return r.InputPeerChannel(channel_id=channel_id, access_hash=channel_id // 100)
        return r.InputPeerUser(user_id=peer_id, access_hash=7 * peer_id)

    async def invoke(query, *args, **kwargs):
        captured.append(query)
        answer = queue.pop(0)
        if isinstance(answer, errors.RPCError):
            answers.append(f"error:{answer.CODE}:{answer.ID}")
            raise answer
        if isinstance(answer, list):
            answers.append(g.vector([u.write() for u in answer]))
            return [TLObject.read(BytesIO(u.write())) for u in answer]
        answers.append(answer.write().hex())
        return TLObject.read(BytesIO(answer.write()))

    client.resolve_peer = resolve_peer
    client.invoke = invoke

    async def collect(generator):
        return [x async for x in generator]

    c = client
    cases = [
        ("state empty", lambda: c.get_ton_wallet_state(), [r.WalletStateEmpty(creating=True)]),
        ("state", lambda: c.get_ton_wallet_state(),
         [r.WalletState(backup_enabled=True, can_export_phrase=True, address="EQme", public_key=KEY,
                        balance=123456789)]),
        ("state no backup", lambda: c.get_ton_wallet_state(),
         [r.WalletState(can_enable_backup=True, address="EQme", public_key=b"k", balance=0)]),
        ("transactions", lambda: collect(c.get_ton_wallet_transactions()),
         [transactions(*TRANSACTIONS[:5], next_offset="n1"), transactions(*TRANSACTIONS[5:], users=())]),
        ("transactions limit", lambda: collect(c.get_ton_wallet_transactions(limit=3, offset="o", is_inbound=True)),
         [transactions(*TRANSACTIONS[:5], next_offset="n1")]),
        ("transactions pages", lambda: collect(c.get_ton_wallet_transactions(limit=150, is_outbound=True)),
         [transactions(TRANSACTIONS[0], next_offset="n1"), transactions(TRANSACTIONS[1], next_offset="")]),
        ("transactions empty", lambda: collect(c.get_ton_wallet_transactions()),
         [transactions(next_offset="n1")]),
        ("transaction", lambda: c.get_ton_wallet_transaction(["in", "out"]), [transactions(*TRANSACTIONS[:2])]),
        ("transaction by hash", lambda: c.get_ton_wallet_transaction_by_msg_hash(["h1"]),
         [transactions(TRANSACTIONS[0])]),
        ("nfts", lambda: collect(c.get_ton_wallet_nfts()),
         [nfts(FULL_NFT, nft(attributes=[], extra=r.DataJSON(data="not json")), next_offset="n2"),
          nfts(nft("EQlast", extra=r.DataJSON(data="[1]")), next_offset="n3"), nfts(next_offset="n4")]),
        ("nfts limit", lambda: collect(c.get_ton_wallet_nfts(limit=25, offset="x")),
         [nfts(FULL_NFT, next_offset=None)]),
        ("nfts one", lambda: collect(c.get_ton_wallet_nfts(limit=1)), [nfts(FULL_NFT, nft(), next_offset="n")]),
        ("user addresses", lambda: c.get_user_ton_wallet_addresses([8, 9, "me"]),
         [addresses(r.WalletUserAddress(address="EQbob", public_key=KEY, user_id=8),
                    r.WalletUserAddress(address="EQnone", public_key=b"k"),
                    r.WalletUserAddress(address="EQzero", public_key=b"k", user_id=0),
                    r.WalletUserAddress(address="EQgone", public_key=b"k", user_id=55))]),
        ("address", lambda: c.get_address_ton_wallet("EQcid"),
         [addresses(r.WalletUserAddress(address="EQcid", public_key=KEY, user_id=9),
                    r.WalletUserAddress(address="EQx", public_key=KEY))]),
        ("address unknown", lambda: c.get_address_ton_wallet("EQ?"), [addresses()]),
        ("create", lambda: c.create_user_ton_wallet(8),
         [addresses(r.WalletUserAddress(address="EQnew", public_key=KEY))]),
        ("create named", lambda: c.create_user_ton_wallet(9),
         [addresses(r.WalletUserAddress(address="EQnew", public_key=KEY, user_id=8))]),
        ("create zero", lambda: c.create_user_ton_wallet(9),
         [addresses(r.WalletUserAddress(address="EQnew", public_key=KEY, user_id=0))]),
        ("create mine", lambda: c.create_user_ton_wallet("me"),
         [addresses(r.WalletUserAddress(address="EQme", public_key=KEY))]),
        ("create none", lambda: c.create_user_ton_wallet(8), [addresses()]),
        ("create channel", lambda: c.create_user_ton_wallet(g.CHANNEL), []),
        ("holder dcs", lambda: c.get_ton_wallet_backup_holder_dcs(),
         [[r.wallet.HolderDc(dc=1, public_key=b"one"), r.wallet.HolderDc(dc=4, public_key=KEY)]]),
        ("gasless", lambda: c.get_ton_wallet_gasless_transfers_info(),
         [updates(r.UpdateConfig(), gasless(), gasless(left=9))]),
        ("gasless short", lambda: c.get_ton_wallet_gasless_transfers_info(),
         [r.UpdateShort(update=gasless(False, 4, "EQno", 0), date=DATE)]),
        ("gasless no relayer", lambda: c.get_ton_wallet_gasless_transfers_info(),
         [updates(gasless(relayer=""))]),
        ("gasless none", lambda: c.get_ton_wallet_gasless_transfers_info(), [updates(r.UpdateConfig())]),
        ("challenge", lambda: c.get_ton_wallet_ownership_proof_challenge(),
         [r.wallet.ProofChallenge(payload="p", expires=DATE, domain="d.org")]),
        ("challenge no expiry", lambda: c.get_ton_wallet_ownership_proof_challenge(),
         [r.wallet.ProofChallenge(payload="p", expires=0, domain="d.org")]),
        ("bot balance", lambda: c.check_wallet_bot_balance(),
         [r.wallet.ExistingBalance(has_balance=True, url="https://t.me/wallet")]),
        ("bot balance none", lambda: c.check_wallet_bot_balance(), [r.wallet.ExistingBalance(url="")]),
        ("streaming url", lambda: c.get_ton_center_streaming_api_url(),
         [r.toncenter.StreamingUrl(url="wss://s", expires=DATE)]),
    ]

    out = []
    for name, call, answer_queue in cases:
        captured.clear()
        answers.clear()
        queue[:] = answer_queue
        try:
            result = describe(await call())
        except ValueError as e:
            result = f"ValueError: {e}"
        assert not queue, name
        out.append({"case": name, "result": result, "requests": [q.write().hex() for q in captured],
                    "answers": list(answers)})

    OUT.write_text(json.dumps({"cases": out}, indent=1, ensure_ascii=False) + "\n")
    print(f"{len(out)} cases -> {OUT}")


if __name__ == "__main__":
    asyncio.run(main())
