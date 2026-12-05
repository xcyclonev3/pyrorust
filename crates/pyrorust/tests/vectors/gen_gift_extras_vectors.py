#!/usr/bin/env python3
"""Golden requests of pyrofork's gift resale, crafting, gift code and
Premium gift methods (search_gifts_for_resale, send_resold_gift,
set_gift_resale_price, get_gifts_for_crafting, craft_gift, check_gift_code,
apply_gift_code, gift_premium_subscription), and of the gift, gift code and
gifted Premium of service messages: every request, the answers given to
them and what pyrofork reads, field by field.

The client and its peers are gen_gift_vectors.py's, whose raw gifts this
script reuses.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_gift_extras_vectors.py
"""
import asyncio
import json
import sys
from io import BytesIO
from pathlib import Path

from pyrogram import Client, enums, errors, raw, types
from pyrogram.raw.core import TLObject

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gen_gift_vectors as g  # noqa: E402

OUT = Path(__file__).resolve().parent / "pyrofork_gift_extras.json"
BOT_ID = g.BOT_ID
DATE = g.DATE
CHANNEL = g.CHANNEL
r = raw.types


def service(action, id=50, out=False, from_id=r.PeerUser(user_id=8), peer=r.PeerUser(user_id=8)):
    return r.MessageService(id=id, peer_id=peer, from_id=from_id, date=DATE + 3, action=action, out=out)


def updates(*items, users=(g.BOB, g.CID), chats=(g.CHAN,)):
    return r.Updates(updates=list(items), users=list(users), chats=list(chats), date=DATE, seq=0)


def new_message(message):
    return r.UpdateNewMessage(message=message, pts=1, pts_count=1)


def error(cls, value=None, message=None):
    e = cls(value) if value is not None else cls()
    if message:
        e.ID = message
    return e


class Unknown(errors.RPCError):
    """An error unknown to pyrofork: its value is "[CODE MESSAGE]"."""
    CODE = 400
    ID = None
    NAME = "Unknown"


async def main():
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    await client.storage.open()
    await client.storage.dc_id(2)
    await client.storage.user_id(BOT_ID)
    await client.storage.is_bot(True)
    client.me = types.User(id=BOT_ID, first_name="Bot", is_bot=True)
    captured, answers, queue = [], [], []

    async def resolve_peer(peer_id):
        if peer_id in ("me", "self"):
            return r.InputPeerSelf()
        if int(peer_id) == CHANNEL:
            return r.InputPeerChannel(channel_id=400, access_hash=4)
        return r.InputPeerUser(user_id=int(peer_id), access_hash=7 * int(peer_id))

    async def invoke(query, *args, **kwargs):
        captured.append(query)
        answer = queue.pop(0)
        if isinstance(answer, bool):
            answers.append("b5757299" if answer else "379779bc")
            return answer
        if isinstance(answer, errors.RPCError):
            text = answer.ID or str(answer.value).strip("[]").split(" ", 1)[-1]
            answers.append(f"rpc_error {answer.CODE} {text}")
            raise answer
        answers.append(answer.write().hex())
        return TLObject.read(BytesIO(answer.write()))

    client.resolve_peer = resolve_peer
    client.invoke = invoke

    async def collect(gen):
        return [x async for x in gen]

    resale = r.payments.ResaleStarGifts(count=3, gifts=[g.unique(), g.regular(4)], next_offset="r1", chats=[g.CHAN],
                                        users=[g.BOB, g.CID])
    resale_end = r.payments.ResaleStarGifts(count=1, gifts=[g.unique(id=11, owner=r.PeerChannel(channel_id=400),
                                                                     attributes=[])],
                                            chats=[g.CHAN], users=[])
    resale_empty = r.payments.ResaleStarGifts(count=0, gifts=[], chats=[], users=[])
    resale_empty_next = r.payments.ResaleStarGifts(count=0, gifts=[], next_offset="r2", chats=[], users=[])
    resale_no_next = r.payments.ResaleStarGifts(count=3, gifts=[g.regular(4)], next_offset="", chats=[], users=[])
    craft_page = g.saved_gifts(g.saved(g.unique(id=12), saved_id=3), next_offset="c1")
    craft_last = g.saved_gifts(g.saved(g.regular(13)))
    gift_action = r.MessageActionStarGift(
        gift=g.regular(14), name_hidden=True, saved=True, converted=True, upgraded=True, refunded=True,
        can_upgrade=True, message=r.TextWithEntities(text="For you", entities=[r.MessageEntityBold(offset=0,
                                                                                                    length=3)]),
        convert_stars=12, upgrade_msg_id=77, upgrade_stars=30, saved_id=5, peer=r.PeerUser(user_id=8))
    unique_action = r.MessageActionStarGiftUnique(
        gift=g.unique(id=15), upgrade=True, transferred=True, saved=True, refunded=True, craft=True,
        name_hidden=True, can_export_at=DATE + 7, transfer_stars=9, can_craft_at=DATE + 8, saved_id=6,
        peer=r.PeerUser(user_id=8), message=r.TextWithEntities(text="Upgraded", entities=[]))
    crafted = updates(r.UpdateMessageID(id=60, random_id=1), new_message(service(unique_action, id=61)))
    form = g.FORM
    premium_form = r.payments.PaymentFormStars(
        form_id=7, bot_id=BOT_ID, title="Premium", description="3 months",
        invoice=r.Invoice(currency="XTR", prices=[r.LabeledPrice(label="Premium", amount=1000),
                                                  r.LabeledPrice(label="Fee", amount=500)]), users=[])
    money_form = r.payments.PaymentForm(
        form_id=8, bot_id=BOT_ID, title="Premium", description="3 months",
        invoice=r.Invoice(currency="USD", prices=[r.LabeledPrice(label="Premium", amount=1500)]), provider_id=0,
        url="https://pay.example", users=[])
    usd_stars_form = r.payments.PaymentFormStars(
        form_id=9, bot_id=BOT_ID, title="Premium", description="3 months",
        invoice=r.Invoice(currency="USD", prices=[r.LabeledPrice(label="Premium", amount=1500)]), users=[])
    star_gift_form = r.payments.PaymentFormStarGift(
        form_id=10, invoice=r.Invoice(currency="XTR", prices=[r.LabeledPrice(label="Premium", amount=1500)]))
    resold = r.payments.PaymentResult(updates=updates(new_message(service(unique_action, id=62, out=True))))
    code = r.payments.CheckedGiftCode(via_giveaway=True, from_id=r.PeerChannel(channel_id=400), giveaway_msg_id=4,
                                      to_id=8, date=DATE, days=93, used_date=DATE + 1, chats=[g.CHAN],
                                      users=[g.BOB])

    cases = [
        ("resale", lambda: collect(client.search_gifts_for_resale(1)), [resale, resale_end]),
        ("resale price", lambda: collect(client.search_gifts_for_resale(
            1, order=enums.GiftForResaleOrder.PRICE, limit=1, offset="o", for_crafting=True, for_stars=True)),
         [resale]),
        ("resale number", lambda: collect(client.search_gifts_for_resale(1, order=enums.GiftForResaleOrder.NUMBER)),
         [resale_empty]),
        ("resale empty page", lambda: collect(client.search_gifts_for_resale(1)), [resale, resale_empty_next]),
        ("resale empty offset", lambda: collect(client.search_gifts_for_resale(1)), [resale_no_next]),
        ("resale negative limit", lambda: collect(client.search_gifts_for_resale(2, limit=-3)), [resale, resale_end]),
        ("resell", lambda: client.send_resold_gift("https://t.me/nft/Cake-5", 8), [form, resold]),
        ("resell private text", lambda: client.send_resold_gift("t.me/nft/Cake-5", CHANNEL, "**Yours**",
                                                                 is_private=True), [form, resold]),
        ("resell public", lambda: client.send_resold_gift("t.me/nft/Cake-5", 9, is_private=False),
         [form, r.payments.PaymentResult(updates=updates())]),
        ("resell verification", lambda: client.send_resold_gift("t.me/nft/Cake-5", 9),
         [form, r.payments.PaymentVerificationNeeded(url="https://verify.example")]),
        ("resell empty text", lambda: client.send_resold_gift("t.me/nft/Cake-5", 9, ""), [form, resold]),
        ("resell bad link", lambda: client.send_resold_gift("Cake-5", 9), []),
        ("resale price set", lambda: client.set_gift_resale_price("31", 100), [updates()]),
        ("resale price chat", lambda: client.set_gift_resale_price("-1000000000400_7", 0), [updates()]),
        ("resale price positive chat", lambda: client.set_gift_resale_price("8_7", 5), [updates()]),
        ("resale price link", lambda: client.set_gift_resale_price("https://t.me/nft/Cake-5", 5), [updates()]),
        ("resale price not an int", lambda: client.set_gift_resale_price("Cake", 5), []),
        ("crafting", lambda: collect(client.get_gifts_for_crafting(1)), [craft_page, craft_last]),
        ("crafting limit", lambda: collect(client.get_gifts_for_crafting(1, limit=1, offset="o")), [craft_page]),
        ("craft", lambda: client.craft_gift([31, "-1000000000400_7", "8_9", "t.me/nft/Cake-5", "32"]), [crafted]),
        ("craft channel", lambda: client.craft_gift([31]), [updates(r.UpdateNewChannelMessage(
            message=service(unique_action, id=63, peer=r.PeerChannel(channel_id=400)), pts=1, pts_count=1))]),
        ("craft fail", lambda: client.craft_gift([31]),
         [r.UpdateShort(update=r.UpdateStarGiftCraftFail(), date=DATE)]),
        ("craft fail in updates", lambda: client.craft_gift([31]),
         [updates(r.UpdateStarGiftCraftFail(), new_message(service(unique_action)))]),
        ("craft nothing", lambda: client.craft_gift([31]), [updates(new_message(service(gift_action)))]),
        ("craft too early", lambda: client.craft_gift([31]),
         [Unknown("[400 STARGIFT_CRAFT_TOO_EARLY_120]")]),
        ("craft unavailable", lambda: client.craft_gift([31]), [Unknown("[400 STARGIFT_CRAFT_UNAVAILABLE]")]),
        ("craft already", lambda: client.craft_gift([31]), [Unknown("[400 STARGIFT_ALREADY_CRAFTED]")]),
        ("craft other error", lambda: client.craft_gift([31]), [Unknown("[400 STARGIFT_INVALID]")]),
        ("check code", lambda: client.check_gift_code("https://t.me/giftcode/abc"), [code]),
        ("check code plain", lambda: client.check_gift_code("t.me/+abc-d"),
         [r.payments.CheckedGiftCode(date=DATE, days=30, chats=[], users=[])]),
        ("check code slug", lambda: client.check_gift_code("abc"),
         [r.payments.CheckedGiftCode(date=DATE, days=31, to_id=77, from_id=r.PeerUser(user_id=8), chats=[],
                                     users=[])]),
        ("apply code", lambda: client.apply_gift_code("https://telegram.me/giftcode/abc"), [updates()]),
        ("premium", lambda: client.gift_premium_subscription(8, 3, 1500), [premium_form, g.PAID]),
        ("premium text", lambda: client.gift_premium_subscription(
            8, 6, 1500, "**Hi** __you__ `code` [link](https://example.com)"), [premium_form, g.PAID]),
        ("premium empty text", lambda: client.gift_premium_subscription(8, 3, 1500, ""), [premium_form, g.PAID]),
        ("premium wrong price", lambda: client.gift_premium_subscription(8, 3, 1000), [premium_form]),
        ("premium money form", lambda: client.gift_premium_subscription(8, 3, 1500), [money_form]),
        ("premium usd", lambda: client.gift_premium_subscription(8, 3, 1500), [usd_stars_form]),
        ("premium gift form", lambda: client.gift_premium_subscription(8, 3, 1500), [star_gift_form, g.PAID]),
        ("premium no months", lambda: client.gift_premium_subscription(8, 0, 1500), []),
        ("premium no stars", lambda: client.gift_premium_subscription(8, 3, -1), []),
        ("premium zero stars", lambda: client.gift_premium_subscription(8, 3, 0), []),
        ("premium blank text", lambda: client.gift_premium_subscription(8, 3, 1500, "  "), [premium_form, g.PAID]),
    ]

    def gift_of(x):
        return x and g_describe(x)

    out = []
    for name, call, answer_queue in cases:
        captured.clear()
        answers.clear()
        queue[:] = answer_queue
        case = {"case": name}
        try:
            case.update(described(await call()))
        except (AttributeError, ValueError, TypeError) as e:
            case["error"] = type(e).__name__
        except errors.RPCError as e:
            case["error"] = "RPCError"
        assert not queue, name
        case["requests"] = [q.write().hex() for q in captured]
        case["answers"] = list(answers)
        out.append(case)

    # The service messages of gifts, gift codes and gifted Premium.
    messages = [
        ("gift", service(gift_action)),
        ("gift empty text", service(r.MessageActionStarGift(gift=g.regular(18), message=r.TextWithEntities(
            text="", entities=[])), id=54)),
        ("gift plain", service(r.MessageActionStarGift(gift=g.regular(16)), id=51)),
        ("gift unique", service(unique_action, id=52)),
        ("gift unique plain", service(r.MessageActionStarGiftUnique(gift=g.unique(id=17, attributes=[])), id=53)),
        ("gift code", service(r.MessageActionGiftCode(
            via_giveaway=True, unclaimed=True, boost_peer=r.PeerChannel(channel_id=400), days=184, slug="abc",
            currency="USD", amount=999, crypto_currency="TON", crypto_amount=5,
            message=r.TextWithEntities(text="x", entities=[])))),
        ("gift code plain", service(r.MessageActionGiftCode(days=7, slug="def"))),
        ("gift code unknown chat", service(r.MessageActionGiftCode(days=365, slug="ghi",
                                                                    boost_peer=r.PeerChannel(channel_id=999)))),
        ("gifted premium", service(r.MessageActionGiftPremium(currency="EUR", amount=1299, days=90,
                                                              crypto_currency="TON", crypto_amount=3))),
        ("gifted premium plain", service(r.MessageActionGiftPremium(currency="EUR", amount=1, days=45),
                                         from_id=r.PeerUser(user_id=9))),
    ]
    def read(x):
        return TLObject.read(BytesIO(x.write()))

    users = {u.id: read(u) for u in (g.BOB, g.CID)}
    chats = {g.CHAN.id: read(g.CHAN)}
    parsed = []
    for name, message in messages:
        m = await types.Message._parse(client, read(message), users, chats)
        parsed.append({
            "case": name,
            "message": message.write().hex(),
            "service": m.service and m.service.name,
            "gift": m.gift and g_describe(m.gift),
            "gift_code": m.gift_code and [m.gift_code.months, m.gift_code.days, m.gift_code.slug,
                                          m.gift_code.is_giveaway, m.gift_code.is_unclaimed,
                                          g_chat(m.gift_code.boosted_chat), m.gift_code.currency,
                                          m.gift_code.amount, m.gift_code.crypto_currency,
                                          m.gift_code.crypto_amount],
            "gifted_premium": m.gifted_premium and [
                m.gifted_premium.gifter_user_id, m.gifted_premium.currency, m.gifted_premium.amount,
                m.gifted_premium.cryptocurrency, m.gifted_premium.cryptocurrency_amount,
                m.gifted_premium.month_count, m.gifted_premium.day_count],
        })
    months = {days: __import__("pyrogram").utils.get_premium_duration_month_count(days)
              for days in range(0, 800)}
    OUT.write_text(json.dumps({"cases": out, "messages": parsed, "months": months}, indent=1,
                              ensure_ascii=False) + "\n")
    print(f"{len(out)} cases, {len(parsed)} messages -> {OUT}")


def g_chat(c):
    return c and [c.id, c.type.name, c.title or c.first_name]


def g_describe(x):
    return GIFT(x)


def described(result):
    if isinstance(result, bool):
        return {"value": result}
    if result is None:
        return {"none": True}
    if isinstance(result, types.Message):
        return {"message": [result.id, result.service and result.service.name, result.gift and GIFT(result.gift)]}
    if isinstance(result, types.CraftGiftResult):
        return {"craft": [result.type.name, result.gift and GIFT(result.gift), result.owned_gift_id,
                          result.retry_after]}
    if isinstance(result, types.CheckedGiftCode):
        c = result
        return {"code": [int(c.date.timestamp()), c.months, c.days, c.via_giveaway, g_chat(c.from_chat),
                         c.winner and c.winner.id, c.giveaway_message_id,
                         c.used_date and int(c.used_date.timestamp())]}
    return {"gifts": [GIFT(x) for x in result]}


GIFT = None

if __name__ == "__main__":
    # The gift description of gen_gift_vectors.py, field by field.
    import inspect
    source = inspect.getsource(g.main)
    start = source.index("    def ts(d):")
    end = source.index("    def described(result):")
    namespace = {}
    exec("\n".join(line[4:] for line in source[start:end].splitlines()), namespace)
    GIFT = namespace["gift"]
    asyncio.run(main())
