#!/usr/bin/env python3
"""Golden vectors for Message parsing, made by pyrofork's types.Message._parse.

Run from the pyrorust repo with pyrofork installed:
    .venv/bin/python crates/pyrorust/tests/vectors/gen_message_vectors.py \\
        | gzip -9n > crates/pyrorust/tests/vectors/pyrofork_messages.jsonl.gz

Every MessageMedia and MessageAction constructor (both golden modes of
crates/pyrorust-tl/tests/vectors), documents with each kind of attribute,
and the golden message constructors themselves are parsed offline
(replies=0, as tests/test_layer_roundtrip.py does). One JSON object per
line: the raw message (hex) and the parsed fields; "error" when pyrofork
itself fails on the input.
"""

import asyncio
import gzip
import json
import logging
import pathlib
from io import BytesIO

import pyrogram
from pyrogram import raw, types
from pyrogram.raw.core import TLObject

logging.disable(logging.CRITICAL)

GOLDEN = pathlib.Path(__file__).resolve().parents[3] / "pyrorust-tl/tests/vectors/pyrofork_combinators.txt.gz"
golden = {}
for line in gzip.open(GOLDEN, "rt"):
    name, mode, data = line.split()
    golden[(name, mode)] = bytes.fromhex(data)


def read(data):
    return TLObject.read(BytesIO(data))


RAW_USER = raw.types.User(id=7, access_hash=2, first_name="A", username="a7")
PEER = raw.types.PeerUser(user_id=7)


def name_of(value):
    return getattr(value, "name", None) if value is not None else None


def parse(message, chats=()):
    data = message.write()
    out = {"raw": data.hex(), "chats": [c.write().hex() for c in chats]}
    client = pyrogram.Client("vectors", api_id=1, api_hash="x", in_memory=True)
    client.me = None
    try:
        parsed = asyncio.run(types.Message._parse(
            client, read(data), {7: read(RAW_USER.write())}, {c.id: read(c.write()) for c in chats}, replies=0
        ))
    except Exception as e:  # pyrofork fails on this input
        out["error"] = type(e).__name__
        return out
    out.update(
        id=parsed.id,
        empty=bool(parsed.empty),
        media=name_of(parsed.media),
        service=name_of(parsed.service),
        text=None if parsed.text is None else str(parsed.text),
        caption=None if parsed.caption is None else str(parsed.caption),
        outgoing=bool(parsed.outgoing),
        mentioned=bool(parsed.mentioned),
        from_user=getattr(parsed.from_user, "id", None),
        chat=getattr(parsed.chat, "id", None),
        reply_to_message_id=parsed.reply_to_message_id,
        has_media_spoiler=parsed.has_media_spoiler,
        invert_media=parsed.invert_media,
        media_group_id=parsed.media_group_id,
        via_bot=getattr(parsed.via_bot, "id", None),
        sender_business_bot=getattr(parsed.sender_business_bot, "id", None),
        views=parsed.views,
        forwards=parsed.forwards,
        author_signature=parsed.author_signature,
        has_protected_content=parsed.has_protected_content,
        scheduled=parsed.scheduled,
        from_scheduled=parsed.from_scheduled,
        edit_date=None if parsed.edit_date is None else int(parsed.edit_date.timestamp()),
        forwarded=parsed.forward_origin is not None if hasattr(parsed, "forward_origin") else None,
        sender_chat=getattr(parsed.sender_chat, "id", None),
        message_thread_id=parsed.message_thread_id,
        is_topic_message=parsed.is_topic_message,
        reply_to_top_message_id=parsed.reply_to_top_message_id,
        reply_markup=type(parsed.reply_markup).__name__ if parsed.reply_markup is not None else None,
        media_object=media_object(parsed),
    )
    return out


MEDIA_FIELDS = ("file_id", "file_unique_id", "width", "height", "length", "duration", "file_size", "file_name",
                "mime_type", "performer", "title", "supports_streaming", "is_animated", "is_video", "emoji",
                "custom_emoji_id", "phone_number", "first_name", "last_name", "vcard", "user_id", "longitude",
                "latitude", "address", "foursquare_id", "value", "date")


def media_object(parsed):
    for name in ("photo", "document", "video", "audio", "voice", "animation", "video_note", "sticker", "contact",
                 "location", "venue", "dice"):
        obj = getattr(parsed, name, None)
        if obj is None:
            continue
        out = {"kind": name}
        for field in MEDIA_FIELDS:
            value = getattr(obj, field, None)
            if value is None:
                continue
            if hasattr(value, "timestamp"):
                value = int(value.timestamp())
            out[field] = value
        if name == "venue":
            out["location"] = [obj.location.longitude, obj.location.latitude] if obj.location else None
        if name == "dice":
            out["emoji"] = obj.emoji
        live = getattr(obj, "live_video", None) if name == "photo" else None
        if live is not None:
            # Video.duration is a float and supports_streaming a bool in pyrorust
            # (None is False, as for the other flags).
            out["live_video"] = [live.file_id, live.file_unique_id, live.width, live.height,
                                 float(live.duration), live.file_name, bool(live.supports_streaming)]
        thumbs = getattr(obj, "thumbs", None)
        if thumbs:
            out["thumbs"] = [[t.file_id, t.file_unique_id, t.width, t.height, t.file_size] for t in thumbs]
        return out
    return None


def emit(case, message, chats=()):
    row = {"case": case}
    row.update(parse(message, chats))
    print(json.dumps(row, sort_keys=True))


def plain(**kwargs):
    return raw.types.Message(id=1, peer_id=PEER, from_id=PEER, date=1, message="body", **kwargs)


# Every media constructor
for (name, mode), data in sorted(golden.items()):
    if name.startswith("types.messageMedia") and mode in ("set", "unset"):
        emit(f"{name} {mode}", plain(media=read(data)))

# Every service action
for (name, mode), data in sorted(golden.items()):
    if name.startswith("types.messageAction") and mode in ("set", "unset"):
        emit(f"{name} {mode}", raw.types.MessageService(id=1, peer_id=PEER, from_id=PEER, date=1, action=read(data)))


def document(*attributes):
    return raw.types.MessageMediaDocument(document=raw.types.Document(
        id=1, access_hash=2, file_reference=b"r", date=1, mime_type="application/octet-stream", size=10,
        dc_id=2, attributes=list(attributes),
    ))


VIDEO = dict(duration=1.0, w=2, h=3)
for case, media in [
    ("document plain", document()),
    ("document filename", document(raw.types.DocumentAttributeFilename(file_name="a.bin"))),
    ("document animated", document(raw.types.DocumentAttributeAnimated(), raw.types.DocumentAttributeVideo(**VIDEO))),
    ("document sticker", document(raw.types.DocumentAttributeSticker(alt="x", stickerset=raw.types.InputStickerSetEmpty()))),
    ("document video", document(raw.types.DocumentAttributeVideo(**VIDEO))),
    ("document video note", document(raw.types.DocumentAttributeVideo(round_message=True, **VIDEO))),
    ("document audio", document(raw.types.DocumentAttributeAudio(duration=3))),
    ("document voice", document(raw.types.DocumentAttributeAudio(duration=3, voice=True))),
    ("document empty", raw.types.MessageMediaDocument(document=raw.types.DocumentEmpty(id=1))),
    ("document none", raw.types.MessageMediaDocument()),
    ("photo spoiler", raw.types.MessageMediaPhoto(photo=raw.types.PhotoEmpty(id=1), spoiler=True)),
]:
    emit(case, plain(media=media))

# Messages without media, in several shapes
emit("text", plain())
emit("empty text", raw.types.Message(id=2, peer_id=PEER, from_id=PEER, date=1, message=""))
emit("outgoing mentioned silent", raw.types.Message(
    id=3, peer_id=PEER, date=5, message="hi", out=True, mentioned=True, silent=True, edit_date=9,
    reply_to=raw.types.MessageReplyHeader(reply_to_msg_id=2),
))
emit("no from_id", raw.types.Message(id=4, peer_id=PEER, date=1, message="hi"))
emit("rich", raw.types.Message(
    id=10, peer_id=PEER, from_id=PEER, date=1, message="rich", views=5, forwards=6, post_author="sig",
    grouped_id=777, via_bot_id=7, noforwards=True, from_scheduled=True, edit_hide=True, edit_date=4,
    fwd_from=raw.types.MessageFwdHeader(date=3, from_name="someone"),
    reply_markup=raw.types.ReplyInlineMarkup(rows=[]),
))
emit("via business bot", raw.types.Message(
    id=19, peer_id=PEER, from_id=PEER, date=1, message="hi", out=True, via_business_bot_id=7,
))
emit("via unknown business bot", raw.types.Message(
    id=19, peer_id=PEER, from_id=PEER, date=1, message="hi", out=True, via_business_bot_id=8,
))
emit("rich media", raw.types.Message(
    id=11, peer_id=PEER, from_id=PEER, date=1, message="album", grouped_id=12,
    media=raw.types.MessageMediaPhoto(photo=raw.types.PhotoEmpty(id=1), spoiler=True),
))
emit("game score reply", raw.types.MessageService(
    id=12, peer_id=PEER, from_id=PEER, date=1, action=raw.types.MessageActionGameScore(game_id=1, score=2),
    reply_to=raw.types.MessageReplyHeader(reply_to_msg_id=9),
))
emit("topic hidden", raw.types.MessageService(
    id=13, peer_id=PEER, from_id=PEER, date=1, action=raw.types.MessageActionTopicEdit(hidden=True),
))
emit("topic unhidden", raw.types.MessageService(
    id=14, peer_id=PEER, from_id=PEER, date=1, action=raw.types.MessageActionTopicEdit(hidden=False),
))
emit("topic closed", raw.types.MessageService(
    id=15, peer_id=PEER, from_id=PEER, date=1, action=raw.types.MessageActionTopicEdit(closed=True),
))
emit("topic empty title", raw.types.MessageService(
    id=16, peer_id=PEER, from_id=PEER, date=1, action=raw.types.MessageActionTopicEdit(title="", closed=True),
))
emit("no forwards request", raw.types.MessageService(
    id=17, peer_id=PEER, from_id=PEER, date=1,
    action=raw.types.MessageActionNoForwardsRequest(prev_value=True, new_value=False),
))
emit("group call ended", raw.types.MessageService(
    id=18, peer_id=PEER, from_id=PEER, date=1,
    action=raw.types.MessageActionGroupCall(call=raw.types.InputGroupCall(id=1, access_hash=2), duration=0),
))
emit("web page", plain(media=raw.types.MessageMediaWebPage(webpage=raw.types.WebPageEmpty(id=1))))
emit("web page pending", plain(media=raw.types.MessageMediaWebPage(webpage=raw.types.WebPagePending(id=1, date=1))))
for name in ("types.message", "types.messageService", "types.messageEmpty"):
    for mode in ("set", "unset"):
        emit(f"{name} {mode}", read(golden[(name, mode)]))

# Channels, groups and topics
CHANNEL = raw.types.Channel(id=123, access_hash=1, title="news", photo=raw.types.ChatPhotoEmpty(), date=0, broadcast=True)
GROUP = raw.types.Channel(id=124, access_hash=1, title="group", photo=raw.types.ChatPhotoEmpty(), date=0, megagroup=True)
FORUM = raw.types.Channel(
    id=125, access_hash=1, title="forum", photo=raw.types.ChatPhotoEmpty(), date=0, megagroup=True, forum=True
)
IN_CHANNEL = raw.types.PeerChannel(channel_id=123)
IN_GROUP = raw.types.PeerChannel(channel_id=124)
IN_FORUM = raw.types.PeerChannel(channel_id=125)
emit("channel post", raw.types.Message(id=20, peer_id=IN_CHANNEL, date=1, message="post", post=True, views=3, forwards=0), [CHANNEL])
emit("channel post signed", raw.types.Message(
    id=21, peer_id=IN_CHANNEL, from_id=IN_CHANNEL, date=1, message="post", post_author="me"), [CHANNEL])
emit("group anonymous admin", raw.types.Message(
    id=22, peer_id=IN_GROUP, from_id=IN_GROUP, date=1, message="anon"), [GROUP])
emit("group user", raw.types.Message(id=23, peer_id=IN_GROUP, from_id=PEER, date=1, message="hi"), [GROUP])
emit("group as channel", raw.types.Message(
    id=24, peer_id=IN_GROUP, from_id=IN_CHANNEL, date=1, message="as channel"), [GROUP, CHANNEL])
emit("topic message", raw.types.Message(
    id=25, peer_id=IN_FORUM, from_id=PEER, date=1, message="in topic",
    reply_to=raw.types.MessageReplyHeader(forum_topic=True, reply_to_msg_id=5)), [FORUM])
emit("topic reply", raw.types.Message(
    id=26, peer_id=IN_FORUM, from_id=PEER, date=1, message="reply in topic",
    reply_to=raw.types.MessageReplyHeader(forum_topic=True, reply_to_msg_id=9, reply_to_top_id=5)), [FORUM])
emit("reply with top", raw.types.Message(
    id=27, peer_id=IN_GROUP, from_id=PEER, date=1, message="thread reply",
    reply_to=raw.types.MessageReplyHeader(reply_to_msg_id=9, reply_to_top_id=4)), [GROUP])
emit("reply to ephemeral", raw.types.Message(
    id=28, peer_id=PEER, from_id=PEER, date=1, message="eph",
    reply_to=raw.types.MessageReplyHeader(reply_to_msg_id=9, reply_to_ephemeral=True)))
emit("forwarded from channel", raw.types.Message(
    id=29, peer_id=IN_GROUP, date=1, message="fwd",
    fwd_from=raw.types.MessageFwdHeader(date=2, from_id=IN_CHANNEL, channel_post=7, post_author="a")),
    [GROUP, CHANNEL])
emit("forum without topic", raw.types.Message(id=30, peer_id=IN_FORUM, from_id=PEER, date=1, message="general"), [FORUM])
emit("service in channel", raw.types.MessageService(
    id=31, peer_id=IN_CHANNEL, date=1, action=raw.types.MessageActionChannelCreate(title="news")), [CHANNEL])
emit("reply keyboard", raw.types.Message(
    id=32, peer_id=PEER, from_id=PEER, date=1, message="kb",
    reply_markup=raw.types.ReplyKeyboardMarkup(rows=[raw.types.KeyboardButtonRow(buttons=[
        raw.types.KeyboardButton(text="a", type=raw.types.ButtonTypeDefault())])], resize=True)))
emit("force reply", raw.types.Message(
    id=33, peer_id=PEER, from_id=PEER, date=1, message="fr",
    reply_markup=raw.types.ReplyKeyboardForceReply(placeholder="p")))
emit("keyboard hide", raw.types.Message(
    id=34, peer_id=PEER, from_id=PEER, date=1, message="kh", reply_markup=raw.types.ReplyKeyboardHide()))

# Media objects with their file ids
SIZES = [
    raw.types.PhotoStrippedSize(type="i", bytes=b"x"),
    raw.types.PhotoSize(type="s", w=90, h=60, size=1000),
    raw.types.PhotoSize(type="m", w=320, h=240, size=9000),
    raw.types.PhotoSizeProgressive(type="y", w=1280, h=960, sizes=[1, 5000, 70000]),
]
PHOTO = raw.types.Photo(id=555, access_hash=-77, file_reference=b"ref", date=1700000000, sizes=SIZES, dc_id=4)
emit("photo object", plain(media=raw.types.MessageMediaPhoto(photo=PHOTO, ttl_seconds=10)))
LIVE = raw.types.Document(
    id=901, access_hash=55, file_reference=b"lv", date=1700000002, mime_type="video/mp4", size=4000, dc_id=4,
    attributes=[raw.types.DocumentAttributeVideo(duration=2.5, w=10, h=20, supports_streaming=True),
                raw.types.DocumentAttributeFilename(file_name="l.mp4")])
emit("live photo", plain(media=raw.types.MessageMediaPhoto(photo=PHOTO, live_photo=True, video=LIVE)))
emit("live photo without video attribute", plain(media=raw.types.MessageMediaPhoto(
    photo=PHOTO, live_photo=True, video=raw.types.Document(
        id=902, access_hash=56, file_reference=b"", date=1, mime_type="video/mp4", size=1, dc_id=2, attributes=[]))))
emit("caption above media", plain(media=raw.types.MessageMediaPhoto(photo=PHOTO), invert_media=True))
emit("photo only previews", plain(media=raw.types.MessageMediaPhoto(
    photo=raw.types.Photo(id=556, access_hash=1, file_reference=b"", date=1, sizes=[SIZES[0]], dc_id=2))))


def doc(*attributes, mime="application/octet-stream", thumbs=True):
    return raw.types.MessageMediaDocument(document=raw.types.Document(
        id=900, access_hash=-123456789, file_reference=b"\x01\x02", date=1700000001, mime_type=mime, size=123456,
        dc_id=5, attributes=list(attributes), thumbs=[SIZES[1], SIZES[0]] if thumbs else None,
    ))


FN = raw.types.DocumentAttributeFilename(file_name="clip.mp4")
VIDEO_ATTR = raw.types.DocumentAttributeVideo(duration=12.7, w=640, h=360, supports_streaming=True)
for case, media in [
    ("document object", doc(raw.types.DocumentAttributeFilename(file_name="a.pdf"), mime="application/pdf")),
    ("video object", doc(VIDEO_ATTR, FN, mime="video/mp4")),
    ("video note object", doc(raw.types.DocumentAttributeVideo(duration=5, w=240, h=240, round_message=True),
                              mime="video/mp4", thumbs=False)),
    ("animation object", doc(raw.types.DocumentAttributeAnimated(), VIDEO_ATTR, mime="video/mp4")),
    ("animation without video", doc(raw.types.DocumentAttributeAnimated(), mime="image/gif")),
    ("audio object", doc(raw.types.DocumentAttributeAudio(duration=200, title="Song", performer="Band"), FN,
                         mime="audio/mpeg")),
    ("voice object", doc(raw.types.DocumentAttributeAudio(duration=3, voice=True, waveform=b"\x00\x10"),
                         mime="audio/ogg")),
    ("sticker object", doc(raw.types.DocumentAttributeSticker(alt="😀", stickerset=raw.types.InputStickerSetEmpty()),
                           raw.types.DocumentAttributeImageSize(w=512, h=500), mime="image/webp")),
    ("animated sticker", doc(raw.types.DocumentAttributeSticker(alt="", stickerset=raw.types.InputStickerSetEmpty()),
                             mime="application/x-tgsticker")),
    ("contact object", raw.types.MessageMediaContact(phone_number="+15550000", first_name="Ann", last_name="",
                                                     vcard="", user_id=7)),
    ("location object", raw.types.MessageMediaGeo(geo=raw.types.GeoPoint(long=106.8, lat=-6.2, access_hash=1,
                                                                        accuracy_radius=30))),
    ("venue object", raw.types.MessageMediaVenue(geo=raw.types.GeoPoint(long=1.5, lat=2.5, access_hash=1),
                                                 title="Cafe", address="Street 1", provider="foursquare",
                                                 venue_id="abc", venue_type="food")),
    ("dice object", raw.types.MessageMediaDice(value=6, emoticon="🎲")),
]:
    emit(case, plain(media=media))
