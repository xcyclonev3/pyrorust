#!/usr/bin/env python3
"""Golden requests of pyrofork's send_paid_media, and the paid media,
successful payment, refund and paid message price of messages: every
request, the answers given to them and what pyrofork reads, field by field.

pyrofork's Client runs offline as a bot: resolve_peer answers
inputPeerChannel(400, 4) for the channel -1000000000400 and
inputPeerUser(id, 7 * id) for a user id. A refund's user comes from the
message's users (pyrofork asks Telegram with get_users: the generator
answers from the same users).

    .venv/bin/python crates/pyrorust/tests/vectors/gen_paid_media_vectors.py
"""
import asyncio
import json
from datetime import datetime
from io import BytesIO
from pathlib import Path

from pyrogram import Client, raw, types
from pyrogram.raw.core import TLObject

OUT = Path(__file__).resolve().parent / "pyrofork_paid_media.json"
BOT_ID = 5000000001
DATE = 1_700_000_000
CHANNEL = -1000000000400
r = raw.types

PHOTO_ID = "AgACAgIAAwNyZWYLAAcMAA8BAAMCAAN4AAceBA"
VIDEO_ID = "BAACAgIAAwR2cmVmAAMVAAcWAAceBA"
BOB = r.User(id=8, access_hash=56, first_name="Bob", username="bob")
CHAN = r.Channel(id=400, access_hash=4, title="Paid", photo=r.ChatPhotoEmpty(), date=DATE, broadcast=True)


def raw_photo(id=11):
    return r.Photo(id=id, access_hash=id + 1, file_reference=b"ref", date=DATE,
                   sizes=[r.PhotoSize(type="x", w=800, h=600, size=1000)], dc_id=2)


def raw_document(id=21, *attributes, mime="video/mp4"):
    return r.Document(id=id, access_hash=id + 1, file_reference=b"vref", date=DATE, mime_type=mime, size=5000,
                      dc_id=2, attributes=list(attributes) or [r.DocumentAttributeVideo(duration=3.5, w=640, h=480),
                                                               r.DocumentAttributeFilename(file_name="v.mp4")])


PAID = r.MessageMediaPaidMedia(stars_amount=25, extended_media=[
    r.MessageExtendedMediaPreview(w=90, h=60, thumb=r.PhotoStrippedSize(type="i", bytes=b"\x01\x02\x03"),
                                  video_duration=7),
    r.MessageExtendedMediaPreview(),
    r.MessageExtendedMedia(media=r.MessageMediaPhoto(photo=raw_photo(), ttl_seconds=5)),
    r.MessageExtendedMedia(media=r.MessageMediaPhoto(photo=raw_photo(12), video=raw_document(22))),
    r.MessageExtendedMedia(media=r.MessageMediaDocument(document=raw_document(), ttl_seconds=6)),
    r.MessageExtendedMedia(media=r.MessageMediaDocument(document=raw_document(
        23, r.DocumentAttributeAnimated(), r.DocumentAttributeVideo(duration=2, w=320, h=240),
        r.DocumentAttributeFilename(file_name="a.gif.mp4")))),
    r.MessageExtendedMedia(media=r.MessageMediaDocument(document=raw_document(
        24, r.DocumentAttributeAnimated(), r.DocumentAttributeFilename(file_name="b.mp4")))),
])


def message(media=PAID, id=40, peer=r.PeerChannel(channel_id=400), text="Look"):
    return r.Message(id=id, peer_id=peer, date=DATE, message=text, media=media, out=True,
                     entities=[r.MessageEntityBold(offset=0, length=2)] if text else None)


def sent(*messages, scheduled=False):
    kind = r.UpdateNewScheduledMessage if scheduled else r.UpdateNewChannelMessage
    updates = [r.UpdateMessageID(id=m.id, random_id=1) for m in messages]
    for m in messages:
        updates.append(kind(message=m) if scheduled else kind(message=m, pts=1, pts_count=1))
    return r.Updates(updates=updates, users=[BOB], chats=[CHAN], date=DATE, seq=0)


async def main():
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    await client.storage.open()
    await client.storage.dc_id(2)
    await client.storage.user_id(BOT_ID)
    await client.storage.is_bot(True)
    client.me = types.User(id=BOT_ID, first_name="Bot", is_bot=True)
    captured, answers, queue = [], [], []

    async def resolve_peer(peer_id):
        if int(peer_id) == CHANNEL:
            return r.InputPeerChannel(channel_id=400, access_hash=4)
        return r.InputPeerUser(user_id=int(peer_id), access_hash=7 * int(peer_id))

    async def invoke(query, *args, **kwargs):
        captured.append(query)
        answer = queue.pop(0)
        answers.append(answer.write().hex())
        return TLObject.read(BytesIO(answer.write()))

    client.resolve_peer = resolve_peer
    client.invoke = invoke
    photo = types.InputMediaPhoto
    video = types.InputMediaVideo
    uploaded_photo = r.MessageMediaPhoto(photo=raw_photo(31))
    uploaded_video = r.MessageMediaDocument(document=raw_document(32))

    def url_video(url, **kwargs):
        # pyrofork reads a cover and a start timestamp InputMediaVideo
        # doesn't have (an AttributeError): none of either is sent (D131).
        v = video(url, **kwargs)
        v.cover = None
        v.start_timestamp = None
        return v

    cases = [
        ("file ids", lambda: client.send_paid_media(CHANNEL, 25, [photo(PHOTO_ID), video(VIDEO_ID)]), [sent(message())]),
        ("everything", lambda: client.send_paid_media(
            CHANNEL, 50, [photo(PHOTO_ID, has_spoiler=True), video(VIDEO_ID, has_spoiler=True)], caption="**Look**",
            disable_notification=True, protect_content=True, invert_media=True, payload="p1"),
         [sent(message(), message(id=41))]),
        ("scheduled", lambda: client.send_paid_media(CHANNEL, 1, [photo(PHOTO_ID)], caption="Look",
                                                     schedule_date=datetime.fromtimestamp(DATE + 60)),
         [sent(message(), scheduled=True)]),
        ("entities", lambda: client.send_paid_media(8, 1, [photo(PHOTO_ID)], caption="Look", caption_entities=[
            types.MessageEntity(type=__import__("pyrogram").enums.MessageEntityType.ITALIC, offset=0, length=4)]),
         [sent(message(peer=r.PeerUser(user_id=8)))]),
        ("urls", lambda: client.send_paid_media(CHANNEL, 3, [photo("https://example.com/p.jpg"),
                                                             url_video("https://example.com/v.mp4", has_spoiler=True)]),
         [uploaded_photo, uploaded_video, sent(message())]),
        ("no message", lambda: client.send_paid_media(CHANNEL, 3, [photo(PHOTO_ID)]),
         [r.Updates(updates=[], users=[], chats=[], date=DATE, seq=0)]),
        ("wrong file id", lambda: client.send_paid_media(CHANNEL, 3, [photo(VIDEO_ID)]), []),
        ("live photo", lambda: client.send_paid_media(CHANNEL, 3, [photo(PHOTO_ID, live_video=VIDEO_ID)]),
         [sent(message())]),
        ("animation", lambda: client.send_paid_media(CHANNEL, 3, [types.InputMediaAnimation(VIDEO_ID)]),
         [sent(message())]),
        ("video wrong file id", lambda: client.send_paid_media(CHANNEL, 3, [video(PHOTO_ID)]), []),
        ("audio", lambda: client.send_paid_media(CHANNEL, 3, [types.InputMediaAudio(VIDEO_ID)]), []),
    ]

    def ts(d):
        return d and int(d.timestamp())

    def media(m):
        kind = type(m).__name__
        if kind == "ExtendedMediaPreview":
            return [kind, m.width, m.height, m.thumb and m.thumb.data.hex(), m.video_duration]
        live = getattr(m, "live_video", None)
        return [kind, m.file_id, m.width, m.height, getattr(m, "duration", None), getattr(m, "file_name", None),
                getattr(m, "ttl_seconds", None), live and live.file_id]

    def described_message(m):
        p = m.paid_media
        return [m.id, m.media and m.media.name, m.caption, m.text,
                p and [p.stars_amount, [media(x) for x in p.extended_media]]]

    out = []
    for name, call, answer_queue in cases:
        captured.clear()
        answers.clear()
        queue[:] = answer_queue
        case = {"case": name}
        try:
            result = await call()
            case["messages"] = [described_message(m) for m in result]
        except (ValueError, AttributeError) as e:
            case["error"] = type(e).__name__
        assert not queue, name
        case["requests"] = [q.write().hex() for q in captured]
        case["answers"] = list(answers)
        out.append(case)

    def read(x):
        return TLObject.read(BytesIO(x.write()))

    users = {8: read(BOB)}
    chats = {400: read(CHAN)}

    async def get_users(user_id):
        return types.User._parse(client, users.get(user_id))

    client.get_users = get_users

    def service(action, id=50, out=False):
        return r.MessageService(id=id, peer_id=r.PeerUser(user_id=8), from_id=r.PeerUser(user_id=8), date=DATE,
                                action=action, out=out)

    info = r.PaymentRequestedInfo(name="Bob B", phone="123", email="b@example.com",
                                  shipping_address=r.PostAddress(street_line1="1 Road", street_line2="", city="Town",
                                                                 state="ST", country_iso2="ID", post_code="12345"))
    charge = r.PaymentCharge(id="tg-1", provider_charge_id="prov-1")
    messages = [
        ("paid media", message()),
        # pyrofork keeps the last attribute of each type.
        ("paid media two videos", message(media=r.MessageMediaPaidMedia(stars_amount=4, extended_media=[
            r.MessageExtendedMedia(media=r.MessageMediaDocument(document=raw_document(
                26, r.DocumentAttributeVideo(duration=1, w=10, h=20), r.DocumentAttributeFilename(file_name="1.mp4"),
                r.DocumentAttributeVideo(duration=2, w=30, h=40), r.DocumentAttributeFilename(file_name="2.mp4")))),
            r.MessageExtendedMedia(media=r.MessageMediaDocument(document=raw_document(
                27, r.DocumentAttributeVideo(duration=1, w=10, h=20), r.DocumentAttributeAnimated(),
                r.DocumentAttributeVideo(duration=2, w=30, h=40)))),
        ]))),
        ("paid media empty", message(media=r.MessageMediaPaidMedia(stars_amount=0, extended_media=[]), text="")),
        # A live photo next to a static one (pyrofork test_paid_live_photo).
        ("paid live photo", message(media=r.MessageMediaPaidMedia(stars_amount=5, extended_media=[
            r.MessageExtendedMedia(media=r.MessageMediaPhoto(photo=raw_photo(14), live_photo=True,
                                                             video=raw_document(28))),
            r.MessageExtendedMedia(media=r.MessageMediaPhoto(photo=raw_photo(15))),
        ]))),
        ("payment sent", service(r.MessageActionPaymentSent(currency="XTR", total_amount=30, recurring_init=True,
                                                            invoice_slug="abc", subscription_until_date=DATE))),
        ("payment sent me", service(r.MessageActionPaymentSentMe(
            currency="USD", total_amount=999, payload=b"order-1", charge=charge, info=info,
            shipping_option_id="fast"))),
        ("payment sent me bytes", service(r.MessageActionPaymentSentMe(
            currency="XTR", total_amount=1, payload=b"\xff\x00", charge=r.PaymentCharge(id="", provider_charge_id="")))),
        # Info without an address: pyrofork fails on it (D131).
        ("payment sent me no info", service(r.MessageActionPaymentSentMe(
            currency="XTR", total_amount=1, payload=b"x", charge=charge))),
        ("refunded", service(r.MessageActionPaymentRefunded(peer=r.PeerUser(user_id=8), currency="XTR",
                                                            total_amount=30, payload=b"order-1", charge=charge))),
        ("refunded empty charge", service(r.MessageActionPaymentRefunded(
            peer=r.PeerUser(user_id=8), currency="XTR", total_amount=30,
            charge=r.PaymentCharge(id="", provider_charge_id="")))),
        ("refunded bytes", service(r.MessageActionPaymentRefunded(
            peer=r.PeerUser(user_id=8), currency="XTR", total_amount=30, payload=b"\xfe",
            charge=r.PaymentCharge(id="tg-2", provider_charge_id="")))),
        ("price", service(r.MessageActionPaidMessagesPrice(stars=7, broadcast_messages_allowed=True))),
    ]

    def address(a):
        return a and [a.street_line1, a.street_line2, a.city, a.state, a.post_code, a.country_code]

    def payload(p):
        # pyrofork's payloads are strings when UTF-8, else bytes.
        return ["bytes", p.hex()] if isinstance(p, bytes) else p and ["str", p]

    parsed = []
    for name, raw_message in messages:
        m = await types.Message._parse(client, read(raw_message), users, chats)
        s = m.successful_payment
        f = m.payment_refunded
        i = s and s.payment_info
        parsed.append({
            "case": name,
            "message": raw_message.write().hex(),
            "service": m.service and m.service.name,
            "paid_media": m.paid_media and described_message(m),
            "successful_payment": s and [s.currency, s.total_amount, payload(s.payload), s.telegram_payment_charge_id,
                                         s.provider_payment_charge_id, s.shipping_option_id,
                                         i and [i.name, i.phone_number, i.email, address(i.shipping_address)]],
            "payment_refunded": f and [f.user and f.user.id, f.currency, f.total_amount,
                                       f.telegram_payment_charge_id, f.provider_payment_charge_id,
                                       payload(f.payload)],
            "paid_message_price_changed": m.paid_message_price_changed and m.paid_message_price_changed.stars_amount,
        })
    # What pyrofork fails on (D131): info without an address, a refund to a
    # chat, a video document without a video attribute, an empty photo and
    # a thumbnail that is not stripped.
    deviations = {
        "partial info": service(r.MessageActionPaymentSentMe(
            currency="XTR", total_amount=1, payload=b"x", charge=charge,
            info=r.PaymentRequestedInfo(name="N"))).write().hex(),
        "refund to a chat": service(r.MessageActionPaymentRefunded(
            peer=r.PeerChannel(channel_id=400), currency="XTR", total_amount=30, charge=charge)).write().hex(),
        "unreadable media": message(media=r.MessageMediaPaidMedia(stars_amount=2, extended_media=[
            r.MessageExtendedMedia(media=r.MessageMediaDocument(document=raw_document(
                25, r.DocumentAttributeFilename(file_name="x.bin")))),
            r.MessageExtendedMedia(media=r.MessageMediaPhoto()),
            r.MessageExtendedMedia(media=r.MessageMediaPhoto(photo=r.PhotoEmpty(id=1))),
            r.MessageExtendedMedia(media=r.MessageMediaDocument()),
            r.MessageExtendedMedia(media=r.MessageMediaDice(value=1, emoticon="x")),
            r.MessageExtendedMediaPreview(thumb=r.PhotoSize(type="s", w=1, h=1, size=1)),
        ])).write().hex(),
    }
    OUT.write_text(json.dumps({"cases": out, "messages": parsed, "deviations": deviations}, indent=1,
                              ensure_ascii=False) + "\n")
    print(f"{len(out)} cases, {len(parsed)} messages -> {OUT}")


if __name__ == "__main__":
    asyncio.run(main())
