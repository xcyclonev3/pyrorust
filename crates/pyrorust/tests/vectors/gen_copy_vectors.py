#!/usr/bin/env python3
"""Golden requests of pyrofork's copy_message and Message.copy: texts (with
mentions of known and unknown users, link previews), media sent again by file
id (kept or new captions, spoilers, live photos, stickers, video notes),
contacts, locations, venues, dice, and the keyboards of copies (kept, copied
from another bot's message, removed, replaced).

pyrofork's Client runs offline as a bot (id 5000000001, "me"): the messages are
in the private chat with user 777 (inputPeerUser(777, 5439), in the storage);
messages.getMessages answers the case's raw message ("answer"), users.getUsers knows no
one else, and the send request is recorded with random_id 0. The Rust test
serves the same messages and compares the bytes.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_copy_vectors.py
"""
import asyncio
import json
import logging
from datetime import datetime, timezone
from io import BytesIO
from pathlib import Path

from pyrogram import Client, enums, raw, types
from pyrogram.raw.core import TLObject

logging.disable(logging.CRITICAL)

OUT = Path(__file__).resolve().parent / "pyrofork_copy.json"
BOT_ID = 5_000_000_001
USER = raw.types.User(id=777, access_hash=5439, first_name="U")
# Users Telegram tells about (users.getUsers), each mentioned in one case only.
FOUND = {i: raw.types.User(id=i, access_hash=i * 10, first_name="F") for i in (997, 998, 999)}
# ... as a message brings them along: without an access hash this account can use.
MIN_FOUND = [raw.types.User(id=i, access_hash=1, first_name="F", min=True) for i in FOUND]
BOT = raw.types.User(id=BOT_ID, access_hash=1, first_name="Test bot", username="TestBot", bot=True,
                     bot_info_version=1, is_self=True)
DATE = 1_700_000_000

PHOTO = raw.types.Photo(id=111, access_hash=222, file_reference=b"ref", date=DATE, dc_id=2,
                        sizes=[raw.types.PhotoSize(type="y", w=1280, h=960, size=70000)])


def document(doc_id, mime, *attributes):
    return raw.types.Document(id=doc_id, access_hash=-doc_id, file_reference=b"\x01", date=DATE, mime_type=mime,
                              size=1000, dc_id=4, attributes=list(attributes))


def media_document(doc_id, mime, *attributes, **flags):
    return raw.types.MessageMediaDocument(document=document(doc_id, mime, *attributes), **flags)


LIVE = document(902, "video/mp4", raw.types.DocumentAttributeVideo(duration=2.5, w=10, h=20))
GEO = raw.types.GeoPoint(long=13.4, lat=52.5, access_hash=0)


def inline(*rows):
    return raw.types.ReplyInlineMarkup(rows=[raw.types.KeyboardInlineButtonRow(buttons=list(r)) for r in rows])


def button(text, kind):
    return raw.types.KeyboardInlineButton(text=text, type=kind)


OTHER_BOT_BUTTONS = inline(
    [button("cb", raw.types.InlineButtonTypeCallback(data=b"x"))],
    [button("u", raw.types.InlineButtonTypeUrl(url="https://e.x/"))],
    [button("login", raw.types.InlineButtonTypeUrlAuth(url="https://l.x/", button_id=3))],
    [button("known", raw.types.InlineButtonTypeUserProfile(user_id=777)),
     button("unknown", raw.types.InlineButtonTypeUserProfile(user_id=888))],
    [button("copy", raw.types.InlineButtonTypeCopy(copy_text="c"))],
    [button("buy", raw.types.InlineButtonTypeBuy())],
    [button("sw", raw.types.InlineButtonTypeSwitchInline(query="q"))],
    [button("web", raw.types.InlineButtonTypeWebView(url="https://w.x/"))],
)

# Buttons of this account's own messages, sent again as they are.
OWN_BUTTONS = inline(
    [button("cb", raw.types.InlineButtonTypeCallback(data=b"x", requires_password=True))],
    [button("known", raw.types.InlineButtonTypeUserProfile(user_id=777))],
    [button("sw", raw.types.InlineButtonTypeSwitchInline(query="q", same_peer=True))],
    [button("web", raw.types.InlineButtonTypeWebView(url="https://w.x/"))],
)


def poll_text(text, *entities):
    return raw.types.TextWithEntities(text=text, entities=list(entities))


POLL = raw.types.Poll(
    id=1, question=poll_text("Who? A B C", raw.types.MessageEntityMentionName(offset=5, length=1, user_id=777),
                             raw.types.MessageEntityMentionName(offset=7, length=1, user_id=888),
                             raw.types.MessageEntityMentionName(offset=9, length=1, user_id=997)),
    answers=[raw.types.PollAnswer(text=poll_text("x", raw.types.MessageEntityBold(offset=0, length=1)), option=b"0"),
             raw.types.PollAnswer(text=poll_text("y"), option=b"1")],
    public_voters=True, multiple_choice=True, open_answers=True, shuffle_answers=True, hash=0)
QUIZ = raw.types.Poll(id=2, question=poll_text("2+2?"), answers=[
    raw.types.PollAnswer(text=poll_text("3"), option=b"0"), raw.types.PollAnswer(text=poll_text("4"), option=b"1")],
    quiz=True, revoting_disabled=True, hash=0)


def message(msg_id, text="", **fields):
    return raw.types.Message(id=msg_id, peer_id=raw.types.PeerUser(user_id=777), date=DATE, message=text, **fields)


# (name, raw message, copy_message keyword arguments; "chat" is the target, "me" by default)
CASES = [
    ("text_entities", message(1, "hi A B c", entities=[
        raw.types.MessageEntityBold(offset=0, length=2),
        raw.types.MessageEntityMentionName(offset=3, length=1, user_id=777),
        raw.types.MessageEntityMentionName(offset=5, length=1, user_id=888),
    ]), dict(reply_to_message_id=42, disable_notification=True, protect_content=True,
             allow_paid_broadcast=True)),
    ("text_preview", message(2, "see https://x.y", invert_media=True, media=raw.types.MessageMediaWebPage(
        webpage=raw.types.WebPage(id=1, url="https://x.y", display_url="x.y", hash=0))), dict(chat=777)),
    ("text_preview_below", message(3, "see https://x.y", invert_media=True, media=raw.types.MessageMediaWebPage(
        webpage=raw.types.WebPage(id=1, url="https://x.y", display_url="x.y", hash=0))),
     dict(invert_media=False)),
    ("text_quote", message(4, "t"), dict(method="copy", reply_to_message_id=42, quote_text="<b>q</b> **r**",
                                         parse_mode=enums.ParseMode.HTML)),
    ("photo_kept", message(10, "cap", entities=[raw.types.MessageEntityItalic(offset=0, length=3)],
                           media=raw.types.MessageMediaPhoto(photo=PHOTO, spoiler=True),
                           reply_markup=OTHER_BOT_BUTTONS), {}),
    ("photo_new_caption", message(11, "cap", media=raw.types.MessageMediaPhoto(photo=PHOTO, spoiler=True),
                                  reply_markup=OTHER_BOT_BUTTONS),
     dict(caption="<b>n</b> **m**", parse_mode=enums.ParseMode.HTML, has_spoiler=False, reply_markup=None,
          reply_to_message_id=42, reply_to_chat_id=777, message_thread_id=7, disable_notification=True,
          schedule_date=datetime.fromtimestamp(DATE + 60, timezone.utc), protect_content=True,
          allow_paid_broadcast=True, invert_media=True)),
    ("photo_caption_entities", message(12, "cap", media=raw.types.MessageMediaPhoto(photo=PHOTO)),
     dict(caption="new", caption_entities=[types.MessageEntity(type=enums.MessageEntityType.BOLD, offset=0,
                                                                length=3)])),
    ("photo_live", message(13, "", media=raw.types.MessageMediaPhoto(photo=PHOTO, live_photo=True, video=LIVE),
                           invert_media=True), {}),
    ("document_caption_removed", message(20, "doc", media=media_document(
        900, "application/pdf", raw.types.DocumentAttributeFilename(file_name="a.pdf"))), dict(caption="")),
    ("video", message(21, "v", media=media_document(
        901, "video/mp4", raw.types.DocumentAttributeVideo(duration=3, w=640, h=480, supports_streaming=True),
        spoiler=True)), {}),
    ("animation", message(22, "", media=media_document(
        903, "video/mp4", raw.types.DocumentAttributeVideo(duration=1, w=64, h=48),
        raw.types.DocumentAttributeAnimated())), {}),
    ("audio", message(23, "a", media=media_document(
        904, "audio/mpeg", raw.types.DocumentAttributeAudio(duration=60, title="t", performer="p"))), {}),
    ("voice", message(24, "", media=media_document(
        905, "audio/ogg", raw.types.DocumentAttributeAudio(duration=2, voice=True))), {}),
    ("sticker", message(25, "", media=media_document(
        906, "image/webp", raw.types.DocumentAttributeSticker(alt="x", stickerset=raw.types.InputStickerSetEmpty()),
        raw.types.DocumentAttributeImageSize(w=512, h=512))), dict(caption="ignored")),
    ("video_note", message(26, "", media=media_document(
        907, "video/mp4", raw.types.DocumentAttributeVideo(duration=5, w=240, h=240, round_message=True))), {}),
    ("contact", message(30, "", media=raw.types.MessageMediaContact(
        phone_number="+100", first_name="F", last_name="L", vcard="V", user_id=777)),
     dict(reply_to_message_id=42)),
    ("location", message(31, "", media=raw.types.MessageMediaGeo(geo=raw.types.GeoPoint(
        long=13.4, lat=52.5, access_hash=0, accuracy_radius=30))), {}),
    ("live_location", message(32, "", media=raw.types.MessageMediaGeoLive(geo=GEO, period=60, heading=9)), {}),
    ("venue", message(33, "", media=raw.types.MessageMediaVenue(
        geo=GEO, title="T", address="A", provider="foursquare", venue_id="vid", venue_type="food")), {}),
    ("venue_without_id", message(35, "", media=raw.types.MessageMediaVenue(
        geo=GEO, title="T", address="A", provider="", venue_id="", venue_type="")), {}),
    ("location_quote", message(36, "", media=raw.types.MessageMediaGeo(geo=GEO)),
     dict(method="copy", reply_to_message_id=3, quote_text="<b>q</b>", parse_mode=enums.ParseMode.HTML,
          protect_content=True, disable_notification=True)),
    ("photo_spoiler_set", message(14, "", media=raw.types.MessageMediaPhoto(photo=PHOTO)), dict(has_spoiler=True)),
    ("photo_quote_original_markup", message(15, "<b>original</b>", media=raw.types.MessageMediaPhoto(photo=PHOTO)),
     dict(method="copy", reply_to_message_id=3, quote_text="<b>q</b>", parse_mode=enums.ParseMode.HTML)),
    ("dice", message(34, "", media=raw.types.MessageMediaDice(value=3, emoticon="\U0001F3AF")), {}),
    ("outgoing_markup_kept", message(40, "mine", out=True, reply_markup=OWN_BUTTONS), {}),
    ("via_this_bot_markup_kept", message(41, "inline", via_bot_id=BOT_ID, reply_markup=OWN_BUTTONS), {}),
    ("reply_keyboard", message(42, "k", reply_markup=raw.types.ReplyKeyboardMarkup(
        rows=[raw.types.KeyboardButtonRow(buttons=[
            raw.types.KeyboardButton(text="w", type=raw.types.ButtonTypeSimpleWebView(url="https://w.x/")),
            raw.types.KeyboardButton(text="plain", type=raw.types.ButtonTypeDefault())])],
        resize=True, placeholder="p")), {}),
    ("markup_set", message(43, "s", reply_markup=OTHER_BOT_BUTTONS),
     dict(reply_markup=types.InlineKeyboardMarkup([[types.InlineKeyboardButton("a", callback_data="d")]]))),
    # A preview the sender chose (another address, a size): a link preview, as TDLib.
    ("text_manual_preview", message(50, "see https://x.y", media=raw.types.MessageMediaWebPage(
        webpage=raw.types.WebPage(id=2, url="https://other.z", display_url="other.z", hash=0), manual=True)),
     dict(reply_to_message_id=42)),
    ("text_large_preview", message(51, "see https://x.y", invert_media=True, media=raw.types.MessageMediaWebPage(
        webpage=raw.types.WebPage(id=1, url="https://x.y", display_url="x.y", hash=0), force_large_media=True)),
     {}),
    ("text_found_mention", message(61, "hi C", entities=[
        raw.types.MessageEntityMentionName(offset=3, length=1, user_id=999)]), {}),
    ("text_small_preview", message(62, "see https://x.y", media=raw.types.MessageMediaWebPage(
        webpage=raw.types.WebPage(id=1, url="https://x.y", display_url="x.y", hash=0), force_small_media=True)), {}),
    ("text_small_pending_preview", message(52, "see https://x.y", media=raw.types.MessageMediaWebPage(
        webpage=raw.types.WebPagePending(id=1, url="https://x.y", date=DATE), force_small_media=True)), {}),
    ("caption_unreachable_mention", message(53, "a b c", entities=[
        raw.types.MessageEntityMentionName(offset=0, length=1, user_id=777),
        raw.types.MessageEntityMentionName(offset=2, length=1, user_id=888),
        raw.types.MessageEntityMentionName(offset=4, length=1, user_id=998)],
        media=raw.types.MessageMediaPhoto(photo=PHOTO)), {}),
    ("poll", message(54, "about", entities=[raw.types.MessageEntityItalic(offset=0, length=5)],
                     media=raw.types.MessageMediaPoll(poll=POLL, results=raw.types.PollResults())),
     dict(disable_notification=True)),
    ("poll_new_description", message(55, "about", media=raw.types.MessageMediaPoll(
        poll=POLL, results=raw.types.PollResults())), dict(caption="<b>new</b>", parse_mode=enums.ParseMode.HTML)),
    ("quiz", message(56, "", media=raw.types.MessageMediaPoll(poll=QUIZ, results=raw.types.PollResults(
        results=[raw.types.PollAnswerVoters(option=b"1", correct=True)], solution="because",
        solution_entities=[raw.types.MessageEntityBold(offset=0, length=3)]))), {}),
    ("quiz_without_answer", message(57, "", media=raw.types.MessageMediaPoll(
        poll=QUIZ, results=raw.types.PollResults())), {}),
    ("game", message(58, "", media=raw.types.MessageMediaGame(game=raw.types.Game(
        id=5, access_hash=6, short_name="tetris", title="T", description="d", photo=PHOTO))),
     dict(reply_to_message_id=42, protect_content=True)),
    ("web_page_only", message(59, "", invert_media=True, media=raw.types.MessageMediaWebPage(
        webpage=raw.types.WebPage(id=1, url="https://x.y", display_url="x.y", hash=0), force_small_media=True)),
     {}),
    ("story", message(60, "", media=raw.types.MessageMediaStory(peer=raw.types.PeerUser(user_id=777), id=5)),
     dict(reply_to_message_id=42, schedule_date=datetime.fromtimestamp(DATE + 60, timezone.utc))),
]


def wire(obj):
    """The object as Telegram's answer makes it (absent vectors are empty lists)."""
    return TLObject.read(BytesIO(obj.write()))


async def main():
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    await client.storage.open()
    await client.storage.update_peers([(777, 5439, "user", None, None)])
    await client.storage.is_bot(True)
    client.is_connected = True
    client.me = types.User(id=BOT_ID, is_bot=True, is_self=True, first_name="Test bot")
    captured = []
    current = {}

    real_resolve_peer = client.resolve_peer

    async def resolve_peer(peer_id):
        if peer_id in ("me", "self", BOT_ID):
            return raw.types.InputPeerSelf()
        if peer_id == 777:
            return raw.types.InputPeerUser(user_id=777, access_hash=5439)
        # The users users.getUsers found, from the storage.
        return await real_resolve_peer(peer_id)

    async def invoke(query, *args, **kwargs):
        if isinstance(query, raw.functions.messages.GetMessages):
            return wire(current["answer"])
        if isinstance(query, raw.functions.users.GetUsers):
            # Telegram knows users 997-999 only.
            return [FOUND[u.user_id] for u in query.id if u.user_id in FOUND]
        captured.append(query)
        update = [raw.types.UpdateNewMessage(message=raw.types.MessageEmpty(id=1), pts=0, pts_count=0)]
        return raw.types.Updates(updates=update, users=[], chats=[], date=0, seq=0)

    client.resolve_peer = resolve_peer
    client.invoke = invoke

    vectors = []
    for name, msg, kwargs in CASES:
        kwargs = dict(kwargs)
        chat = kwargs.pop("chat", "me")
        method = kwargs.pop("method", "copy_message")
        current["answer"] = raw.types.messages.Messages(messages=[msg], chats=[], users=[USER, BOT, *MIN_FOUND],
                                                        topics=[])
        captured.clear()
        if method == "copy":
            parsed = await client.get_messages(777, msg.id, replies=0)
            await asyncio.wait_for(parsed.copy(chat, **kwargs), 10)
        else:
            await asyncio.wait_for(client.copy_message(chat, 777, msg.id, **kwargs), 10)
        (query,) = captured
        query.random_id = 0
        vectors.append({"name": name, "method": method, "message_id": msg.id, "answer": current["answer"].write().hex(),
                        "request": query.write().hex()})
    data = {"cases": vectors}
    OUT.write_text(json.dumps(data, indent=1) + "\n")
    print(f"{OUT}: {len(vectors)} requests")


if __name__ == "__main__":
    asyncio.run(main())
