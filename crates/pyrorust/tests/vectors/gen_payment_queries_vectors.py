#!/usr/bin/env python3
"""Golden requests of pyrofork's answer_shipping_query,
answer_pre_checkout_query and confirm_business_connected_bot, and what
pyrofork reads of shipping and pre-checkout queries, bought paid media and
business bots connected to the account, field by field.

pyrofork's Client runs offline: resolve_peer answers inputPeerUser(id,
7 * id). pyrofork reads a `country_code` of addresses Telegram doesn't send
(it fails on every address): the generator lends PostAddress one, its
`country_iso2` (D132).

    .venv/bin/python crates/pyrorust/tests/vectors/gen_payment_queries_vectors.py
"""
import asyncio
import json
from io import BytesIO
from pathlib import Path

from pyrogram import Client, raw, types
from pyrogram.raw.core import TLObject

OUT = Path(__file__).resolve().parent / "pyrofork_payment_queries.json"
BOT_ID = 5000000001
DATE = 1_700_000_000
r = raw.types

r.PostAddress.country_code = property(lambda a: a.country_iso2)

BOB = r.User(id=8, access_hash=56, first_name="Bob", username="bob")
HELPER = r.User(id=77, access_hash=539, first_name="Helper", bot=True, bot_info_version=1)


async def main():
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    await client.storage.open()
    await client.storage.dc_id(2)
    await client.storage.user_id(BOT_ID)
    await client.storage.is_bot(True)
    client.me = types.User(id=BOT_ID, first_name="Bot", is_bot=True)
    captured, answers, queue = [], [], []

    async def resolve_peer(peer_id):
        return r.InputPeerUser(user_id=int(peer_id), access_hash=7 * int(peer_id))

    async def invoke(query, *args, **kwargs):
        captured.append(query)
        answer = queue.pop(0)
        answers.append(answer)
        return answer

    client.resolve_peer = resolve_peer
    client.invoke = invoke
    option = types.ShippingOption
    price = types.LabeledPrice

    cases = [
        ("shipping ok", lambda: client.answer_shipping_query("123", True, [
            option("fast", "Fast", [price("Courier", 500), price("Tax", 50)]),
            option("slow", "Slow", [])]), [True]),
        ("shipping ok with error", lambda: client.answer_shipping_query(
            "128", True, [option("slow", "Slow", [])], error_message="ignored"), [True]),
        ("shipping ok no options", lambda: client.answer_shipping_query("124", True, []), [True]),
        ("shipping error", lambda: client.answer_shipping_query("125", False, error_message="Too far"), [True]),
        ("shipping empty error", lambda: client.answer_shipping_query("-126", False, error_message=""), [True]),
        ("shipping no error", lambda: client.answer_shipping_query("127", False), [False]),
        ("pre-checkout ok", lambda: client.answer_pre_checkout_query("200", success=True), [True]),
        ("pre-checkout error", lambda: client.answer_pre_checkout_query("201", error="Sold out"), [True]),
        ("pre-checkout empty error", lambda: client.answer_pre_checkout_query("-202", success=False, error=""),
         [True]),
        ("pre-checkout both", lambda: client.answer_pre_checkout_query("203", True, "x"), [False]),
        ("confirm bot", lambda: client.confirm_business_connected_bot(77), [True]),
    ]

    out = []
    for name, call, answer_queue in cases:
        captured.clear()
        answers.clear()
        queue[:] = answer_queue
        case = {"case": name, "value": await call()}
        assert not queue, name
        case["requests"] = [q.write().hex() for q in captured]
        case["answers"] = ["b5757299" if a else "379779bc" for a in answers]
        out.append(case)

    def read(x):
        return TLObject.read(BytesIO(x.write()))

    users = {u.id: read(u) for u in (BOB, HELPER)}

    def payload(p):
        # pyrofork's payloads are strings when UTF-8, else bytes.
        return ["bytes", p.hex()] if isinstance(p, bytes) else ["str", p]

    def address(a):
        return a and [a.street_line1, a.street_line2, a.city, a.state, a.post_code, a.country_code]

    def user(u):
        return u and [u.id, u.first_name]

    address_raw = r.PostAddress(street_line1="1 Road", street_line2="Flat 2", city="Town", state="ST",
                                country_iso2="ID", post_code="12345")
    info = r.PaymentRequestedInfo(name="Bob B", phone="123", email="b@example.com", shipping_address=address_raw)
    updates = [
        ("shipping", r.UpdateBotShippingQuery(query_id=123, user_id=8, payload=b"order-1",
                                              shipping_address=address_raw)),
        ("shipping bytes unknown user", r.UpdateBotShippingQuery(query_id=-5, user_id=99, payload=b"\xff",
                                                                 shipping_address=address_raw)),
        ("shipping empty payload", r.UpdateBotShippingQuery(query_id=6, user_id=8, payload=b"",
                                                            shipping_address=address_raw)),
        ("pre-checkout", r.UpdateBotPrecheckoutQuery(query_id=200, user_id=8, payload=b"order-2", currency="USD",
                                                     total_amount=999, info=info, shipping_option_id="fast")),
        ("pre-checkout plain", r.UpdateBotPrecheckoutQuery(query_id=-201, user_id=99, payload=b"\xfe\x00",
                                                           currency="XTR", total_amount=5)),
        ("pre-checkout partial info", r.UpdateBotPrecheckoutQuery(
            query_id=202, user_id=8, payload=b"", currency="XTR", total_amount=5,
            info=r.PaymentRequestedInfo(phone="9"))),
        ("purchased", r.UpdateBotPurchasedPaidMedia(user_id=8, payload="p1", qts=1)),
        ("purchased unknown user", r.UpdateBotPurchasedPaidMedia(user_id=99, payload="", qts=2)),
        ("connected bot", r.UpdateNewBotConnection(confirmed=True, bot_id=77, date=DATE, device="Phone",
                                                   location="Jakarta")),
        ("connected bot plain", r.UpdateNewBotConnection(bot_id=99, date=0, device="", location="")),
    ]
    parsed = []
    for name, update in updates:
        update = read(update)
        case = {"case": name, "update": update.write().hex()}
        if isinstance(update, r.UpdateBotShippingQuery):
            q = await types.ShippingQuery._parse(client, update, users)
            case["shipping_query"] = [q.id, user(q.from_user), payload(q.payload), address(q.shipping_address)]
        elif isinstance(update, r.UpdateBotPrecheckoutQuery):
            q = await types.PreCheckoutQuery._parse(client, update, users)
            i = q.payment_info
            case["pre_checkout_query"] = [
                int(q.id), user(q.from_user), q.currency, q.total_amount, payload(q.payload), q.shipping_option_id,
                i and [i.name, i.phone_number, i.email, address(i.shipping_address)]]
        elif isinstance(update, r.UpdateBotPurchasedPaidMedia):
            p = types.PurchasedPaidMedia._parse(client, update, users)
            case["purchased_paid_media"] = [user(p.from_user), p.payload]
        else:
            b = types.BusinessConnectedBot._parse(client, update, users)
            case["business_connected_bot"] = [
                user(b.bot), b.is_confirmed, b.connection_date and int(b.connection_date.timestamp()),
                b.device_model, b.location]
        parsed.append(case)

    OUT.write_text(json.dumps({"cases": out, "updates": parsed}, indent=1, ensure_ascii=False) + "\n")
    print(f"{len(out)} cases, {len(parsed)} updates -> {OUT}")


if __name__ == "__main__":
    asyncio.run(main())
