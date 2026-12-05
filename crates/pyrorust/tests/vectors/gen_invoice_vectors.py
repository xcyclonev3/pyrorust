#!/usr/bin/env python3
"""Golden requests of pyrofork's send_invoice, create_invoice_link,
get_payment_form and send_payment_form: every request, the answers given to
them and what pyrofork returns or raises, with the invoice pyrofork reads
from the sent message.

pyrofork's PaymentForm._parse hands the form's raw invoice to
Invoice._parse, which reads a message invoice: every form crashes. The
generator gives Invoice._parse the raw invoice's currency, total and flags
(the form's title and description are described apart), which is how
pyrorust reads it (D128).

pyrofork's Client runs offline as a bot on data center 2 (not in test
mode): resolve_peer answers inputPeerUser(id, 7 * id).

    .venv/bin/python crates/pyrorust/tests/vectors/gen_invoice_vectors.py
"""
import asyncio
import json
from io import BytesIO
from pathlib import Path

from pyrogram import Client, enums, raw, types
from pyrogram.raw.core import TLObject

OUT = Path(__file__).resolve().parent / "pyrofork_invoices.json"
BOT_ID = 5000000001
DATE = 1_700_000_000
r = raw.types


def invoice_media(**kwargs):
    values = dict(title="Item", description="An item", currency="XTR", total_amount=30, start_param="")
    values.update(kwargs)
    return r.MessageMediaInvoice(**values)


BOT = r.User(id=BOT_ID + 1, access_hash=11, first_name="Shop", bot=True, bot_info_version=1)
PROVIDER = r.User(id=77, access_hash=13, first_name="Provider")
RAW_INVOICE = r.Invoice(currency="XTR", prices=[r.LabeledPrice(label="Item", amount=10),
                                                r.LabeledPrice(label="Tax", amount=20)], test=True,
                        shipping_address_requested=True)


def stars_form(**kwargs):
    return r.payments.PaymentFormStars(form_id=kwargs.pop("form_id", 99), bot_id=BOT.id, title="Item",
                                       description="An item", invoice=RAW_INVOICE, users=[BOT], **kwargs)


def photo_media(**kwargs):
    return r.MessageMediaPhoto(photo=r.Photo(id=11, access_hash=12, file_reference=b"ref", date=DATE,
                                             sizes=[r.PhotoSize(type="x", w=800, h=600, size=1000)], dc_id=2),
                               **kwargs)


def video_media(*attributes):
    return r.MessageMediaDocument(document=r.Document(
        id=21, access_hash=22, file_reference=b"vref", date=DATE, mime_type="video/mp4", size=5000, dc_id=2,
        attributes=list(attributes) or [r.DocumentAttributeVideo(duration=3.5, w=640, h=480),
                                        r.DocumentAttributeFilename(file_name="v.mp4")]))


def paid(*updates):
    return r.payments.PaymentResult(updates=r.Updates(updates=list(updates), users=[], chats=[], date=DATE, seq=0))


def sent(media, message_id=40):
    return r.Updates(updates=[
        r.UpdateMessageID(id=message_id, random_id=1),
        r.UpdateNewMessage(message=r.Message(
            id=message_id, peer_id=r.PeerUser(user_id=8), from_id=r.PeerUser(user_id=BOT_ID), out=True, date=DATE,
            message="", media=media), pts=1, pts_count=1)],
        users=[r.User(id=8, access_hash=56, first_name="Bob"),
               r.User(id=BOT_ID, access_hash=1, first_name="Bot", bot=True, bot_info_version=1, is_self=True)],
        chats=[], date=DATE, seq=0)


async def main():
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    await client.storage.open()
    await client.storage.dc_id(2)
    await client.storage.user_id(BOT_ID)
    await client.storage.is_bot(True)
    client.me = types.User(id=BOT_ID, first_name="Bot", is_bot=True)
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
    parse_invoice = types.Invoice._parse

    def form_invoice(invoice):
        if not isinstance(invoice, r.Invoice):
            return parse_invoice(invoice)
        return types.Invoice(title=None, description=None, currency=invoice.currency,
                             total_amount=sum(p.amount for p in invoice.prices), start_parameter=None,
                             shipping_address_requested=invoice.shipping_address_requested, test=invoice.test)

    types.Invoice._parse = staticmethod(form_invoice)
    price = types.LabeledPrice
    prices = [price("Item", 10), price("Tax", 20)]
    url_button = types.InlineKeyboardButton("Site", url="https://example.com")
    link = r.payments.ExportedInvoice(url="https://t.me/$abc")

    def markup(*rows):
        return types.InlineKeyboardMarkup([list(row) for row in rows])

    cases = [
        ("stars", lambda: client.send_invoice(8, "Item", "An item", "XTR", prices), [sent(invoice_media())]),
        ("everything", lambda: client.send_invoice(
            8, "Item", "An item", "USD", prices, provider="prov", provider_data='{"a": 1}', payload="pay",
            photo_url="https://example.com/p.jpg", photo_size=100, photo_mime_type="image/png", start_parameter="st",
            reply_to_message_id=5, allow_paid_broadcast=True, message_effect_id=9),
         [sent(invoice_media(currency="USD", start_param="st", shipping_address_requested=True, test=True,
                             receipt_msg_id=3))]),
        ("empty provider data", lambda: client.send_invoice(8, "Item", "An item", "XTR", prices, provider_data=""),
         [sent(invoice_media())]),
        ("photo defaults", lambda: client.send_invoice(8, "Item", "An item", "XTR", prices,
                                                       photo_url="https://example.com/p.jpg"),
         [sent(invoice_media())]),
        ("stars button", lambda: client.send_invoice(8, "Item", "An item", "XTR", prices,
                                                     reply_markup=markup([url_button])),
         [sent(invoice_media())]),
        ("pay button", lambda: client.send_invoice(8, "Item", "An item", "EUR", prices,
                                                   reply_markup=markup([url_button], [url_button])),
         [sent(invoice_media(currency="EUR"))]),
        ("own buy button", lambda: client.send_invoice(
            8, "Item", "An item", "XTR", prices,
            reply_markup=markup([url_button], [types.InlineKeyboardButtonBuy("Buy now")])),
         [sent(invoice_media())]),
        ("empty markup", lambda: client.send_invoice(8, "Item", "An item", "XTR", prices, reply_markup=markup()),
         [sent(invoice_media())]),
        ("quote", lambda: client.send_invoice(8, "Item", "An item", "XTR", prices, reply_to_message_id=5,
                                              quote_text="Ite"),
         [sent(invoice_media())]),
        ("thread", lambda: client.send_invoice(8, "Item", "An item", "XTR", prices, message_thread_id=7),
         [sent(invoice_media())]),
        ("no message", lambda: client.send_invoice(8, "Item", "An item", "XTR", prices),
         [r.Updates(updates=[], users=[], chats=[], date=DATE, seq=0)]),
        ("link", lambda: client.create_invoice_link("Item", "An item", "pay", "XTR", prices), [link]),
        ("link everything", lambda: client.create_invoice_link(
            "Item", "An item", b"\xffpay", "USD", prices, provider_token="tok", start_parameter="st",
            provider_data='{"a": 1}', photo_url="https://example.com/p.jpg", photo_size=100, photo_width=640,
            photo_height=480, need_name=True, need_phone_number=True, need_email=True, need_shipping_address=True,
            send_phone_number_to_provider=True, send_email_to_provider=True, is_flexible=True), [link]),
        ("link flags off", lambda: client.create_invoice_link(
            "Item", "An item", "pay", "USD", prices, need_name=False, is_flexible=False), [link]),
        ("link photo without size", lambda: client.create_invoice_link(
            "Item", "An item", "pay", "XTR", prices, photo_url="https://example.com/p.jpg"), [link]),
    ]
    form = stars_form()
    links = ["https://t.me/$abc", "t.me/$abc", "www.telegram.me/$a-b_c", "http://telegram.dog/$x9",
             "telegram.org/$x", "https://t.me/abc", "abc", "https://t.me/$abc\n", "https://t.me/$ab c",
             "https://t.me/$äb", "https://www.t.me/$abc/", "ftp://t.me/$abc", "https://telegram.me/$"]
    cases += [(f"form link {link!r}", lambda link=link: client.get_payment_form(invoice_link=link), [form])
              for link in links]
    ext = r.UpdateMessageExtendedMedia
    cases += [
        ("form message", lambda: client.get_payment_form(chat_id=8, message_id=5), [form]),
        ("form message and link", lambda: client.get_payment_form(chat_id=8, message_id=5, invoice_link="abc"),
         [form]),
        ("form chat and link", lambda: client.get_payment_form(chat_id=8, invoice_link="abc"), [form]),
        ("form nothing", lambda: client.get_payment_form(), []),
        ("form chat only", lambda: client.get_payment_form(chat_id=8), []),
        ("form unknown bot", lambda: client.get_payment_form(invoice_link="abc"),
         [r.payments.PaymentFormStars(form_id=1, bot_id=4, title="T", description="D", invoice=RAW_INVOICE,
                                      users=[])]),
        ("form provider", lambda: client.get_payment_form(invoice_link="abc"),
         [r.payments.PaymentForm(form_id=2, bot_id=BOT.id, title="T", description="D",
                                 invoice=r.Invoice(currency="USD", prices=[r.LabeledPrice(label="A", amount=500)]),
                                 provider_id=77, url="https://pay.example", users=[BOT, PROVIDER],
                                 can_save_credentials=True, password_missing=True, native_provider="stripe",
                                 native_params=r.DataJSON(data="{}"))]),
        ("form star gift", lambda: client.get_payment_form(invoice_link="abc"),
         [r.payments.PaymentFormStarGift(form_id=3, invoice=RAW_INVOICE)]),
        ("pay", lambda: client.send_payment_form(chat_id=8, message_id=5),
         [form, paid(r.UpdateMessageID(id=1, random_id=2),
                     ext(peer=r.PeerUser(user_id=8), msg_id=5,
                         extended_media=[r.MessageExtendedMedia(media=photo_media()),
                                         r.MessageExtendedMedia(media=video_media()),
                                         r.MessageExtendedMedia(media=r.MessageMediaDice(value=1, emoticon="x"))]),
                     ext(peer=r.PeerUser(user_id=8), msg_id=6,
                         extended_media=[r.MessageExtendedMedia(media=photo_media())]))]),
        ("pay link", lambda: client.send_payment_form(invoice_link="https://t.me/$abc"),
         [stars_form(form_id=-5), paid(ext(peer=r.PeerUser(user_id=8), msg_id=5, extended_media=[]))]),
        ("pay round video", lambda: client.send_payment_form(invoice_link="abc"),
         [form, paid(ext(peer=r.PeerUser(user_id=8), msg_id=5, extended_media=[r.MessageExtendedMedia(
             media=video_media(r.DocumentAttributeVideo(duration=2, w=240, h=240, round_message=True))),
         ]))]),
        ("pay live photo", lambda: client.send_payment_form(invoice_link="abc"),
         [form, paid(ext(peer=r.PeerUser(user_id=8), msg_id=5, extended_media=[r.MessageExtendedMedia(
             media=photo_media(video=video_media().document, ttl_seconds=9)),
             r.MessageExtendedMedia(media=r.MessageMediaDocument(document=video_media().document, ttl_seconds=9))]))]),
        ("pay document", lambda: client.send_payment_form(invoice_link="abc"),
         [form, paid(ext(peer=r.PeerUser(user_id=8), msg_id=5, extended_media=[r.MessageExtendedMedia(
             media=video_media(r.DocumentAttributeFilename(file_name="a.bin")))]))]),
        ("pay nothing", lambda: client.send_payment_form(invoice_link="abc"), [form, paid()]),
        ("pay verification", lambda: client.send_payment_form(invoice_link="abc"),
         [form, r.payments.PaymentVerificationNeeded(url="https://verify.example")]),
        ("pay nothing given", lambda: client.send_payment_form(), []),
    ]

    def described(result):
        if isinstance(result, types.PaymentForm):
            i = result.invoice
            return {"form": [result.id, result.bot and result.bot.id, result.title, result.description,
                             i.currency, i.total_amount, i.shipping_address_requested, i.test,
                             result.provider and result.provider.id, result.url, result.can_save_credentials,
                             result.is_password_missing, result.native_provider]}
        if isinstance(result, list):
            def live(m):
                v = getattr(m, "live_video", None)
                return v and [v.file_id, v.duration, v.ttl_seconds]
            return {"media": [[type(m).__name__, m.file_id, m.file_unique_id, m.width, m.height,
                               getattr(m, "duration", None), getattr(m, "file_name", None), m.ttl_seconds, live(m)]
                              for m in result]}
        if isinstance(result, str):
            return {"url": result}
        if result is None:
            return {"none": True}
        i = result.invoice
        return {"message": [result.id, result.media and result.media.name, i and [
            i.title, i.description, i.currency, i.total_amount, i.start_parameter, i.shipping_address_requested,
            i.test, i.receipt_message_id]]}

    out = []
    for name, call, answer_queue in cases:
        captured.clear()
        answers.clear()
        queue[:] = answer_queue
        case = {"case": name}
        try:
            case.update(described(await call()))
            requests = [q.write().hex() for q in captured]
        except (AttributeError, TypeError, ValueError, KeyError) as e:
            case = {"case": name, "error": type(e).__name__}
            # Written before pyrofork fails reading the answer, Telegram gets them;
            # a request that can't be written never leaves.
            try:
                requests = [q.write().hex() for q in captured]
            except AttributeError:
                requests = []
            if not requests:
                answers.clear()
        case["requests"] = requests
        case["answers"] = list(answers)
        out.append(case)
    OUT.write_text(json.dumps({"cases": out}, indent=1, ensure_ascii=False) + "\n")
    print(f"{len(out)} cases -> {OUT}")


if __name__ == "__main__":
    asyncio.run(main())
