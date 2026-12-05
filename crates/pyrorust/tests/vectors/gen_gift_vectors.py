#!/usr/bin/env python3
"""Golden requests of pyrofork's gift methods (get_available_gifts,
send_gift, get_chat_gifts, get_chat_gifts_count, hide_gift, show_gift,
convert_gift, upgrade_gift, transfer_gift, set_pinned_gifts,
get_upgraded_gift): every request, the answers given to them and the gifts
pyrofork reads, field by field.

pyrofork's Client runs offline as a bot: resolve_peer answers inputPeerSelf
for "me", inputPeerChannel(400, 4) for the supergroup -1000000000400 and
inputPeerUser(id, 7 * id) for a user id (an int, or a str of digits, which
pyrofork's storage compares as a number). An answer "rpc_error <code>
<message>" is that error.

Gift stickers belong to no set: pyrofork would ask Telegram for a set's
name (pyrorust doesn't read it, D112).

    .venv/bin/python crates/pyrorust/tests/vectors/gen_gift_vectors.py
"""
import asyncio
import json
from io import BytesIO
from pathlib import Path

from pyrogram import Client, enums, errors, raw, types
from pyrogram.raw.core import TLObject

OUT = Path(__file__).resolve().parent / "pyrofork_gifts.json"
BOT_ID = 5000000001
DATE = 1_700_000_000
CHANNEL = -1000000000400
r = raw.types

BOB = r.User(id=8, access_hash=56, first_name="Bob", username="bob")
CID = r.User(id=9, access_hash=63, first_name="Cid")
CHAN = r.Channel(id=400, access_hash=4, title="Super", photo=r.ChatPhotoEmpty(), date=DATE, megagroup=True)


def doc(id, mime="application/x-tgsticker", *extra):
    return r.Document(id=id, access_hash=id + 1, file_reference=b"ref%d" % id, date=DATE, mime_type=mime,
                      size=100, dc_id=2,
                      attributes=[r.DocumentAttributeSticker(alt="🎁", stickerset=r.InputStickerSetEmpty()),
                                  *extra])


def regular(id=1, **kwargs):
    return r.StarGift(id=id, sticker=doc(100 + id), stars=kwargs.pop("stars", 50),
                      convert_stars=kwargs.pop("convert_stars", 40), **kwargs)


RARE = r.StarGiftAttributeRarityRare()
ATTRIBUTES = [
    r.StarGiftAttributeModel(name="Model", document=doc(201, "video/webm",
                                                         r.DocumentAttributeImageSize(w=100, h=90)),
                             rarity=r.StarGiftAttributeRarity(permille=15), crafted=True),
    r.StarGiftAttributeModel(name="Plain", document=doc(202), rarity=r.StarGiftAttributeRarityEpic()),
    r.StarGiftAttributePattern(name="Pattern", document=doc(203), rarity=RARE),
    r.StarGiftAttributeBackdrop(name="Backdrop", backdrop_id=3, center_color=1, edge_color=2, pattern_color=3,
                                text_color=4, rarity=r.StarGiftAttributeRarityLegendary()),
    r.StarGiftAttributeOriginalDetails(sender_id=r.PeerUser(user_id=8), recipient_id=r.PeerUser(user_id=9),
                                       date=DATE + 5,
                                       message=r.TextWithEntities(text="Hi Cid", entities=[
                                           r.MessageEntityBold(offset=0, length=2)])),
    r.StarGiftAttributeOriginalDetails(recipient_id=r.PeerUser(user_id=77), date=DATE + 6),
    r.StarGiftAttributeBackdrop(name="Uncommon", backdrop_id=4, center_color=0, edge_color=0, pattern_color=0,
                                text_color=0, rarity=r.StarGiftAttributeRarityUncommon()),
]


def unique(id=2, owner=r.PeerUser(user_id=8), **kwargs):
    return r.StarGiftUnique(id=id, gift_id=kwargs.pop("gift_id", 1), title="Cake", slug="Cake-5", num=5,
                            owner_id=owner, attributes=kwargs.pop("attributes", ATTRIBUTES),
                            availability_issued=10, availability_total=100, **kwargs)


def saved(gift, **kwargs):
    return r.SavedStarGift(date=kwargs.pop("date", DATE), gift=gift, **kwargs)


def saved_gifts(*gifts, next_offset=None, count=None):
    return r.payments.SavedStarGifts(count=len(gifts) if count is None else count, gifts=list(gifts),
                                     next_offset=next_offset, chats=[CHAN], users=[BOB, CID])


FORM = r.payments.PaymentFormStars(form_id=99, bot_id=BOT_ID, title="Gift", description="A gift",
                                   invoice=r.Invoice(currency="XTR", prices=[r.LabeledPrice(label="Gift", amount=50)]),
                                   users=[])
PAID = r.payments.PaymentResult(updates=r.Updates(updates=[], users=[], chats=[], date=DATE, seq=0))
NO_UPDATES = r.Updates(updates=[], users=[], chats=[], date=DATE, seq=0)
PAYMENT_REQUIRED = errors.PaymentRequired()
PAYMENT_REQUIRED.CODE = 400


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
            answers.append(f"rpc_error {answer.CODE} {answer.ID}")
            raise answer
        answers.append(answer.write().hex())
        return TLObject.read(BytesIO(answer.write()))

    client.resolve_peer = resolve_peer
    client.invoke = invoke

    async def collect(gen):
        return [g async for g in gen]

    regulars = r.payments.StarGifts(hash=1, gifts=[
        regular(1),
        regular(2, limited=True, sold_out=True, birthday=True, availability_remains=3, availability_total=10,
                availability_resale=2, resell_min_stars=7, first_sale_date=DATE, last_sale_date=DATE + 9, upgrade_stars=25,
                stars=500, convert_stars=0),
    ], chats=[], users=[])
    page1 = saved_gifts(
        saved(regular(3), name_hidden=True, unsaved=True, refunded=True, can_upgrade=True,
              from_id=r.PeerUser(user_id=8), message=r.TextWithEntities(text="Happy day", entities=[
                  r.MessageEntityItalic(offset=6, length=3)]), msg_id=31, saved_id=7, convert_stars=30,
              upgrade_stars=20, transfer_stars=10, can_export_at=DATE + 1, can_craft_at=DATE + 2),
        saved(unique(burned=True, crafted=True, craft_chance_permille=250, owner_name="Bob B",
                     owner_address="EQ-owner", gift_address="EQ-gift"),
              from_id=r.PeerChannel(channel_id=400), message=r.TextWithEntities(text="", entities=[])),
        next_offset="n1")
    page2 = saved_gifts(
        saved(unique(id=6, owner=r.PeerChannel(channel_id=400), attributes=[]), date=0),
        saved(unique(id=7, owner=None, attributes=[])),
        saved(regular(8)),
        next_offset="n2")
    last = saved_gifts()

    cases = [
        ("available", lambda: client.get_available_gifts(), [regulars]),
        ("available empty", lambda: client.get_available_gifts(), [r.payments.StarGifts(hash=0, gifts=[], chats=[],
                                                                                         users=[])]),
        ("send", lambda: client.send_gift(8, 1), [FORM, PAID]),
        ("send text", lambda: client.send_gift(8, 2, "**Hi** there", hide_my_name=True, pay_for_upgrade=True),
         [FORM, PAID]),
        ("send entities", lambda: client.send_gift(CHANNEL, 3, "Hi", entities=[
            types.MessageEntity(type=enums.MessageEntityType.ITALIC, offset=0, length=2)], hide_my_name=False),
         [FORM, PAID]),
        ("send empty text", lambda: client.send_gift(8, 4, ""), [FORM, PAID]),
        ("send plain text", lambda: client.send_gift(8, 5, "plain text"), [FORM, PAID]),
        ("chat gifts", lambda: collect(client.get_chat_gifts(8)), [page1, page2, last]),
        ("chat gifts limit", lambda: collect(client.get_chat_gifts(CHANNEL, limit=3, offset="o")), [page1, page2]),
        ("chat gifts negative limit", lambda: collect(client.get_chat_gifts(8, limit=-2)), [page1]),
        ("chat gifts flags", lambda: collect(client.get_chat_gifts(
            "me", exclude_unsaved=True, exclude_saved=True, exclude_unlimited=True, exclude_upgraded=True,
            sort_by_value=True, exclude_upgradable=True, exclude_unupgradable=True)), [last]),
        ("chat gifts limited", lambda: collect(client.get_chat_gifts(8, exclude_limited=True)), [last]),
        ("chat gifts empty page", lambda: collect(client.get_chat_gifts(8)), [saved_gifts(next_offset="n")]),
        ("chat gifts empty offset", lambda: collect(client.get_chat_gifts(8)),
         [saved_gifts(saved(regular(10)), next_offset="")]),
        ("chat gifts end", lambda: collect(client.get_chat_gifts(8)), [saved_gifts(saved(regular(9)))]),
        ("count", lambda: client.get_chat_gifts_count(8), [saved_gifts(count=42)]),
        ("count flags", lambda: client.get_chat_gifts_count(
            CHANNEL, exclude_unsaved=True, exclude_saved=True, exclude_unlimited=True, exclude_limited=True,
            exclude_upgraded=True), [saved_gifts(count=0)]),
        ("count upgradable", lambda: client.get_chat_gifts_count(
            "me", exclude_upgradable=True, exclude_unupgradable=False), [saved_gifts(count=1)]),
        ("hide", lambda: client.hide_gift(31), [True]),
        ("show", lambda: client.show_gift(31), [False]),
        ("convert", lambda: client.convert_gift(31), [True]),
        ("upgrade", lambda: client.upgrade_gift(31), [NO_UPDATES]),
        ("upgrade keep", lambda: client.upgrade_gift(31, keep_details=True), [NO_UPDATES]),
        ("upgrade paid", lambda: client.upgrade_gift(31, keep_details=False), [PAYMENT_REQUIRED, FORM, PAID]),
        ("transfer", lambda: client.transfer_gift(31, 8), [NO_UPDATES]),
        ("transfer self", lambda: client.transfer_gift(31, "me"), [NO_UPDATES]),
        ("transfer paid", lambda: client.transfer_gift(31, 9), [PAYMENT_REQUIRED, FORM, PAID]),
        ("transfer channel", lambda: client.transfer_gift(31, CHANNEL), []),
        ("pinned", lambda: client.set_pinned_gifts(8, ["31", "8_7", "https://t.me/nft/Cake-5", "t.me/+Pie-1"]),
         [True]),
        ("pinned none", lambda: client.set_pinned_gifts(CHANNEL, []), [False]),
        # Not a chat's gift (no sign in pyrofork's pattern): Python's int() reads "-100400_7" as -1004007.
        ("pinned negative", lambda: client.set_pinned_gifts(8, ["-100400_7", " +5 "]), [True]),
        ("pinned bad", lambda: client.set_pinned_gifts(8, ["Cake-5"]), []),
        ("pinned too big", lambda: client.set_pinned_gifts(8, ["4294967296"]), [True]),
        ("pinned not a str", lambda: client.set_pinned_gifts(8, [31]), []),
        ("upgraded", lambda: client.get_upgraded_gift("https://t.me/nft/Cake-5"),
         [r.payments.UniqueStarGift(gift=unique(), chats=[], users=[BOB, CID])]),
        ("upgraded slug", lambda: client.get_upgraded_gift("Cake 5"),
         [r.payments.UniqueStarGift(gift=unique(owner=None, attributes=[]), chats=[], users=[])]),
        ("upgraded not a link", lambda: client.get_upgraded_gift("see t.me/nft/Cake-5"),
         [r.payments.UniqueStarGift(gift=unique(owner=None, attributes=[]), chats=[], users=[])]),
        ("upgraded channel", lambda: client.get_upgraded_gift("Cake-5"),
         [r.payments.UniqueStarGift(gift=unique(owner=r.PeerChannel(channel_id=400), attributes=[]), chats=[CHAN],
                                    users=[])]),
    ]

    def ts(d):
        return d and int(d.timestamp())

    def entities(e):
        return e and [[x.type.name, x.offset, x.length] for x in e]

    def sticker(s):
        return s and [s.file_id, s.file_unique_id, s.width, s.height, s.emoji, s.is_animated, s.is_video]

    def chat(c):
        return c and [c.id, c.type.name, c.title or c.first_name]

    def attribute(a):
        return [a.type.name, a.name, a.rarity, ts(a.date), a.caption, entities(a.caption_entities),
                a.from_user and a.from_user.id, a.to_user and a.to_user.id, sticker(a.sticker), a.center_color,
                a.edge_color, a.pattern_color, a.text_color, a.rarity_type and a.rarity_type.name, a.is_crafted]

    def gift(g):
        return [g.id, sticker(g.sticker), g.caption, entities(g.caption_entities), g.message_id,
                getattr(g, "saved_id", None), ts(g.date), ts(g.first_sale_date), ts(g.last_sale_date),
                g.from_user and g.from_user.id, chat(g.owner), g.owner_name, g.owner_address, g.ton_address,
                g.price, g.convert_price, g.upgrade_price, g.transfer_price, g.upgrade_message_id, g.name, g.title,
                g.collectible_id, g.attributes and [attribute(a) for a in g.attributes], g.available_amount,
                g.resale_amount, g.total_amount, g.can_upgrade, ts(g.can_export_at), g.is_limited,
                g.is_name_hidden, g.is_saved, g.is_sold_out, g.is_converted, g.is_upgraded, g.is_refunded,
                g.is_transferred, g.is_birthday, g.regular_gift_id, g.is_burned, g.is_crafted,
                g.craft_probability_per_mille, ts(g.can_craft_at), g.link]

    def described(result):
        if isinstance(result, bool):
            return {"value": result}
        if isinstance(result, int):
            return {"count": result}
        if isinstance(result, types.Gift):
            return {"gift": gift(result)}
        return {"gifts": [gift(g) for g in result]}

    out = []
    for name, call, answer_queue in cases:
        captured.clear()
        answers.clear()
        queue[:] = answer_queue
        case = {"case": name}
        try:
            case.update(described(await call()))
        except (AttributeError, ValueError, TypeError, OverflowError) as e:
            case["error"] = type(e).__name__
        assert not queue, name
        try:
            case["requests"] = [q.write().hex() for q in captured]
        except (AttributeError, TypeError, OverflowError) as e:
            # Telegram would never get it: invoke writes the request first
            case = {"case": name, "error": type(e).__name__, "requests": []}
            answers.clear()
        case["answers"] = list(answers)
        out.append(case)
    OUT.write_text(json.dumps({"cases": out}, indent=1, ensure_ascii=False) + "\n")
    print(f"{len(out)} cases -> {OUT}")


if __name__ == "__main__":
    asyncio.run(main())
