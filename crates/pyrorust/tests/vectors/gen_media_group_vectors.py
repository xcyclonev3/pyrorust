#!/usr/bin/env python3
"""Golden requests of pyrofork's get_media_group, copy_media_group and
forward_media_group.

pyrofork's Client runs offline as a bot (id 5000000001, "me"). User 777
(inputPeerUser(777, 5439)) and channel -1000000001234 (inputPeerChannel(1234,
8638)) are in the storage; messages.getMessages / channels.getMessages answer
the chat's messages ("answers"), with media groups 99 (19-21 in the private
chat, sent out of order), 100 and 101, and 7 (4-5 in the channel). Every
request is recorded, with random ids set to 0; the Rust test serves the same
answers and compares the bytes, and the ids of get_media_group's messages.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_media_group_vectors.py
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

OUT = Path(__file__).resolve().parent / "pyrofork_media_group.json"
BOT_ID = 5_000_000_001
DATE = 1_700_000_000
USER = raw.types.User(id=777, access_hash=5439, first_name="U")
BOT = raw.types.User(id=BOT_ID, access_hash=1, first_name="Test bot", username="TestBot", bot=True,
                     bot_info_version=1, is_self=True)
CHANNEL = raw.types.Channel(id=1234, access_hash=8638, title="c", photo=raw.types.ChatPhotoEmpty(), date=DATE,
                            broadcast=True)
PHOTO = raw.types.Photo(id=111, access_hash=222, file_reference=b"ref", date=DATE, dc_id=2,
                        sizes=[raw.types.PhotoSize(type="y", w=1280, h=960, size=70000)])


def document(doc_id, mime, *attributes):
    return raw.types.Document(id=doc_id, access_hash=-doc_id, file_reference=b"\x01", date=DATE, mime_type=mime,
                              size=1000, dc_id=4, attributes=list(attributes))


def media_document(doc_id, mime, *attributes, **flags):
    return raw.types.MessageMediaDocument(document=document(doc_id, mime, *attributes), **flags)


LIVE = document(902, "video/mp4", raw.types.DocumentAttributeVideo(duration=2.5, w=10, h=20))
VIDEO = media_document(901, "video/mp4", raw.types.DocumentAttributeVideo(duration=3, w=640, h=480))
PDF = media_document(900, "application/pdf", raw.types.DocumentAttributeFilename(file_name="a.pdf"))
ANIMATION = media_document(903, "video/mp4", raw.types.DocumentAttributeVideo(duration=1, w=64, h=48),
                           raw.types.DocumentAttributeAnimated())
AUDIO = media_document(904, "audio/mpeg", raw.types.DocumentAttributeAudio(duration=60, title="t", performer="p"))


def private(msg_id, text="", **fields):
    return raw.types.Message(id=msg_id, peer_id=raw.types.PeerUser(user_id=777), date=DATE, message=text, **fields)


def post(msg_id, text="", **fields):
    return raw.types.Message(id=msg_id, peer_id=raw.types.PeerChannel(channel_id=1234), date=DATE, message=text,
                             post=True, **fields)


PRIVATE = [
    private(18, "x"),
    private(21, "c", media=raw.types.MessageMediaPhoto(photo=PHOTO, live_photo=True, video=LIVE), grouped_id=99),
    private(19, "a b", entities=[raw.types.MessageEntityBold(offset=0, length=1),
                                 raw.types.MessageEntityMentionName(offset=2, length=1, user_id=777)],
            media=raw.types.MessageMediaPhoto(photo=PHOTO, spoiler=True), grouped_id=99),
    private(20, "", media=raw.types.MessageMediaDocument(document=VIDEO.document, spoiler=False, video=True),
            grouped_id=99, invert_media=True),
    private(22, "d", media=PDF, grouped_id=100),
    private(23, "e", media=AUDIO, grouped_id=100),
    private(30, "", media=ANIMATION, grouped_id=101),
    private(31, "", media=raw.types.MessageMediaPhoto(photo=PHOTO), grouped_id=101),
]
CHANNEL_POSTS = [
    post(4, "p", media=raw.types.MessageMediaPhoto(photo=PHOTO), grouped_id=7),
    post(5, "q", media=PDF, grouped_id=7),
    post(6, "r"),
]
ANSWERS = {
    "private": raw.types.messages.Messages(messages=PRIVATE, chats=[], users=[USER, BOT], topics=[]),
    "channel": raw.types.messages.ChannelMessages(pts=1, count=3, messages=CHANNEL_POSTS, chats=[CHANNEL],
                                                  users=[], topics=[]),
}
WHEN = datetime.fromtimestamp(DATE + 60, timezone.utc)
CHANNEL_ID = -1000000001234

# (name, method, args, kwargs)
CASES = [
    ("get_private", "get_media_group", (777, 20), {}),
    ("get_channel", "get_media_group", (CHANNEL_ID, 5), {}),
    ("copy_kept", "copy_media_group", ("me", 777, 19), {}),
    ("copy_first_caption", "copy_media_group", ("me", 777, 20), dict(
        captions="<b>x</b> **y**", parse_mode=enums.ParseMode.HTML, has_spoilers=True, reply_to_message_id=42,
        quote_text="<i>q</i>", quote_offset=2, schedule_date=WHEN, protect_content=True, allow_paid_broadcast=True,
        message_effect_id=5, message_thread_id=7, disable_notification=True, invert_media=False, send_as="me")),
    ("copy_each_caption", "copy_media_group", (777, 777, 21), dict(
        captions=[None, "**new**"], has_spoilers=[False], reply_to_chat_id=777, reply_to_message_id=3)),
    ("copy_story_reply", "copy_media_group", (777, CHANNEL_ID, 4), dict(reply_to_story_id=8, invert_media=True)),
    ("copy_documents", "copy_media_group", ("me", 777, 23), {}),
    ("forward", "forward_media_group", ("me", 777, 19), dict(
        message_thread_id=7, disable_notification=True, schedule_date=WHEN, hide_sender_name=True,
        hide_captions=True, protect_content=True)),
    ("forward_channel", "forward_media_group", (777, CHANNEL_ID, 4), {}),
]


def wire(obj):
    """The object as Telegram's answer makes it (absent vectors are empty lists)."""
    return TLObject.read(BytesIO(obj.write()))


async def main():
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    await client.storage.open()
    await client.storage.update_peers([(777, 5439, "user", None, None), (CHANNEL_ID, 8638, "channel", None, None)])
    await client.storage.is_bot(True)
    client.is_connected = True
    client.me = types.User(id=BOT_ID, is_bot=True, is_self=True, first_name="Test bot")
    captured = []

    async def resolve_peer(peer_id):
        if peer_id in ("me", "self", BOT_ID):
            return raw.types.InputPeerSelf()
        if peer_id == 777:
            return raw.types.InputPeerUser(user_id=777, access_hash=5439)
        if peer_id == CHANNEL_ID:
            return raw.types.InputPeerChannel(channel_id=1234, access_hash=8638)
        raise KeyError(peer_id)

    async def invoke(query, *args, **kwargs):
        captured.append(query)
        if isinstance(query, raw.functions.messages.GetMessages):
            return wire(ANSWERS["private"])
        if isinstance(query, raw.functions.channels.GetMessages):
            return wire(ANSWERS["channel"])
        if isinstance(query, raw.functions.users.GetUsers):
            return []
        count = len(getattr(query, "multi_media", None) or getattr(query, "id", None) or [None])
        update = [raw.types.UpdateNewMessage(message=raw.types.MessageEmpty(id=i + 1), pts=0, pts_count=0)
                  for i in range(count)]
        return raw.types.Updates(updates=update, users=[], chats=[], date=0, seq=0)

    client.resolve_peer = resolve_peer
    client.invoke = invoke

    vectors = []
    for name, method, args, kwargs in CASES:
        captured.clear()
        result = await asyncio.wait_for(getattr(client, method)(*args, **kwargs), 10)
        requests = []
        for query in captured:
            if isinstance(query, raw.functions.messages.SendMultiMedia):
                for single in query.multi_media:
                    single.random_id = 0
            elif isinstance(query, raw.functions.messages.ForwardMessages):
                query.random_id = [0] * len(query.random_id)
            requests.append(query.write().hex())
        case = {"name": name, "requests": requests}
        if method == "get_media_group":
            case["ids"] = [m.id for m in result]
        vectors.append(case)
    data = {"answers": {k: v.write().hex() for k, v in ANSWERS.items()}, "cases": vectors}
    OUT.write_text(json.dumps(data, indent=1) + "\n")
    print(f"{OUT}: {len(vectors)} cases")


if __name__ == "__main__":
    asyncio.run(main())
