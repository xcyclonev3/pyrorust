#!/usr/bin/env python3
"""Golden requests of pyrofork's business account methods
(delete_business_messages, read_business_message, set_business_account_name /
bio / username, remove_business_account_profile_photo,
get_business_account_star_balance, transfer_business_account_stars): every
request each call makes, in order.

pyrofork's Client runs offline: resolve_peer answers inputPeerUser(id, 7 * id)
for a user id (the access hash of tests/common's users), the account is the
bot 5000000001, and invoke records the request and answers as the Rust test's
fake server does: the business connection "bc1" of user 4242, a balance of 50
Stars, a payment form of 50 Stars.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_business_account_vectors.py
"""
import asyncio
import json
from io import BytesIO
from pathlib import Path

from pyrogram import Client, raw, types
from pyrogram.raw.core import TLObject

OUT = Path(__file__).resolve().parent / "pyrofork_business_account.json"

BC = "bc1"
OWNER = 4242
BOT_ID = 5000000001


def inner(query):
    return query.query if isinstance(query, raw.functions.InvokeWithBusinessConnection) else query


async def main():
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    client.me = types.User(id=BOT_ID, is_bot=True, first_name="Test bot")
    captured = []

    async def resolve_peer(peer_id):
        if peer_id in ("me", "self"):
            return raw.types.InputPeerSelf()
        return raw.types.InputPeerUser(user_id=peer_id, access_hash=7 * peer_id)

    async def invoke(query, *args, business_connection_id=None, **kwargs):
        # What Client.invoke sends for business_connection_id.
        if business_connection_id is not None:
            query = raw.functions.InvokeWithBusinessConnection(
                connection_id=business_connection_id, query=query)
        captured.append(query)
        # Answers as read from the wire (absent vectors are empty lists).
        answer = answer_of(inner(query))
        return TLObject.read(BytesIO(answer.write()))

    def answer_of(q):
        if isinstance(q, (raw.functions.messages.DeleteMessages, raw.functions.messages.ReadHistory)):
            return raw.types.messages.AffectedMessages(pts=1, pts_count=2)
        if isinstance(q, raw.functions.account.GetBotBusinessConnection):
            connection = raw.types.BotBusinessConnection(
                connection_id=BC, user_id=OWNER, dc_id=2, date=1_700_000_000)
            return raw.types.Updates(
                updates=[raw.types.UpdateBotBusinessConnect(connection=connection, qts=1)],
                users=[raw.types.User(id=OWNER, access_hash=7 * OWNER, first_name="Owner")],
                chats=[], date=0, seq=0)
        if isinstance(q, raw.functions.payments.GetStarsStatus):
            return raw.types.payments.StarsStatus(
                balance=raw.types.StarsAmount(amount=50, nanos=0), chats=[], users=[])
        if isinstance(q, raw.functions.payments.GetPaymentForm):
            return raw.types.payments.PaymentFormStars(
                form_id=9, bot_id=BOT_ID, title="", description="",
                invoice=raw.types.Invoice(currency="XTR", prices=[raw.types.LabeledPrice(label="", amount=50)]),
                users=[])
        if isinstance(q, raw.functions.payments.SendStarsForm):
            return raw.types.payments.PaymentResult(
                updates=raw.types.Updates(updates=[], users=[], chats=[], date=0, seq=0))
        if isinstance(q, raw.functions.photos.UpdateProfilePhoto):
            return raw.types.photos.Photo(photo=raw.types.PhotoEmpty(id=0), users=[])
        return raw.types.UserEmpty(id=OWNER)

    client.resolve_peer = resolve_peer
    client.invoke = invoke

    cases = [
        ("delete", client.delete_business_messages(BC, [5, 6])),
        ("delete_one", client.delete_business_messages(BC, 7)),
        ("read", client.read_business_message(BC, OWNER, 9)),
        ("name", client.set_business_account_name(BC, "Ann", "Lee")),
        ("name_first_only", client.set_business_account_name(BC, "Ann")),
        ("bio", client.set_business_account_bio(BC, "about me")),
        ("bio_remove", client.set_business_account_bio(BC)),
        ("username", client.set_business_account_username(BC, "annlee")),
        ("username_remove", client.set_business_account_username(BC)),
        ("photo_remove", client.remove_business_account_profile_photo(BC)),
        ("photo_remove_public", client.remove_business_account_profile_photo(BC, is_public=True)),
        ("star_balance", client.get_business_account_star_balance(BC)),
        ("transfer", client.transfer_business_account_stars(BC, 50)),
    ]

    data = []
    for name, call in cases:
        captured.clear()
        result = await call
        data.append({"case": name, "result": result, "requests": [q.write().hex() for q in captured]})

    OUT.write_text(json.dumps({"connection_id": BC, "owner": OWNER, "cases": data}, indent=1) + "\n")


asyncio.run(main())
