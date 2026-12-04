#!/usr/bin/env python3
"""Golden requests of pyrofork's send and edit methods with a
business_connection_id: every request each call makes, in order (the
messages.uploadMedia of `utils.get_business_media` and of live videos, then
the invokeWithBusinessConnection around the send or edit).

pyrofork's Client runs offline: resolve_peer answers inputPeerSelf, save_file
answers a fixed inputFile (id 2 for "thumb.jpg", 3 for "live.mp4", 1
otherwise; name "f", no md5), and invoke records the request. The n-th
uploadMedia of a case (from 1) answers a photo (for a photo to upload) or a
document with id 9000 + n, access hash 10 * n and file reference b"ref<n>".
random_id is set to 0. The Rust test (tests/business_sends.rs) answers and
normalises its requests the same way.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_business_vectors.py
"""
import asyncio
import json
import os
import tempfile
from pathlib import Path
from types import SimpleNamespace

from pyrogram import Client, raw, types
from pyrogram.file_id import FileId, FileType, ThumbnailSource
from pyrogram.methods.messages import send_media_group

OUT = Path(__file__).resolve().parent / "pyrofork_business.json"

PHOTO_ID = FileId(
    file_type=FileType.PHOTO, dc_id=2, file_reference=b"ref", media_id=111, access_hash=222,
    volume_id=0, thumbnail_source=ThumbnailSource.THUMBNAIL,
    thumbnail_file_type=FileType.PHOTO, thumbnail_size="y", local_id=0,
).encode()
STICKER_ID = FileId(
    file_type=FileType.STICKER, dc_id=2, file_reference=b"s", media_id=777, access_hash=888,
).encode()

FILE_IDS = {"thumb.jpg": 2, "live.mp4": 3}
BC = "bc1"


def inner(query):
    return query.query if isinstance(query, raw.functions.InvokeWithBusinessConnection) else query


async def main():
    workdir = Path(tempfile.mkdtemp())
    for name in ["photo.jpg", "thumb.jpg", "live.mp4", "report.pdf"]:
        (workdir / name).write_bytes(b"x")

    def p(name):
        return str(workdir / name)

    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    captured = []

    async def resolve_peer(peer_id):
        return raw.types.InputPeerSelf()

    async def save_file(path, file_id=None, file_part=0, progress=None, progress_args=()):
        if path is None:
            return None
        name = os.path.basename(getattr(path, "name", None) or str(path))
        return raw.types.InputFile(id=FILE_IDS.get(name, 1), parts=1, name="f", md5_checksum="")

    async def invoke(query, *args, **kwargs):
        captured.append(query)
        q = inner(query)
        if isinstance(q, raw.functions.messages.UploadMedia):
            n = sum(isinstance(c, raw.functions.messages.UploadMedia) for c in captured)
            if isinstance(q.media, (raw.types.InputMediaUploadedPhoto, raw.types.InputMediaPhotoExternal)):
                return raw.types.MessageMediaPhoto(photo=raw.types.Photo(
                    id=9000 + n, access_hash=10 * n, file_reference=f"ref{n}".encode(),
                    date=0, sizes=[], dc_id=2))
            return raw.types.MessageMediaDocument(document=raw.types.Document(
                id=9000 + n, access_hash=10 * n, file_reference=f"ref{n}".encode(),
                date=0, mime_type="video/mp4", size=1, dc_id=2, attributes=[]))
        message = raw.types.MessageEmpty(id=1)
        if isinstance(q, raw.functions.messages.EditMessage):
            update = [raw.types.UpdateEditMessage(message=message, pts=0, pts_count=0)]
        elif isinstance(q, raw.functions.messages.SendMultiMedia):
            update = [raw.types.UpdateBotNewBusinessMessage(connection_id=BC, message=message, qts=0)
                      for _ in q.multi_media]
        else:
            update = [raw.types.UpdateBotNewBusinessMessage(connection_id=BC, message=message, qts=0)]
        return raw.types.Updates(updates=update, users=[], chats=[], date=0, seq=0)

    client.resolve_peer = resolve_peer
    client.save_file = save_file
    client.invoke = invoke
    send_media_group.MediaInfo.parse = staticmethod(
        lambda _: SimpleNamespace(tracks=[SimpleNamespace(track_type="Audio")]))

    cases = [
        ("message", client.send_message(
            "me", "**hi** there", reply_to_message_id=3, disable_notification=True,
            business_connection_id=BC)),
        ("edit_text", client.edit_message_text("me", 5, "new **t**", business_connection_id=BC)),
        ("edit_caption", client.edit_message_caption("me", 5, "c", business_connection_id=BC)),
        ("photo_upload", client.send_photo(
            "me", p("photo.jpg"), caption="x", has_spoiler=True, ttl_seconds=10, business_connection_id=BC)),
        ("photo_url", client.send_photo("me", "https://example.com/a.jpg", business_connection_id=BC)),
        ("photo_file_id", client.send_photo("me", PHOTO_ID, business_connection_id=BC)),
        ("photo_live", client.send_photo("me", p("photo.jpg"), live_video=p("live.mp4"),
                                         business_connection_id=BC)),
        ("photo_url_live", client.send_photo("me", "https://example.com/a.jpg",
                                             live_video="https://example.com/l.mp4",
                                             business_connection_id=BC)),
        ("document_upload", client.send_document("me", p("report.pdf"), thumb=p("thumb.jpg"),
                                                 business_connection_id=BC)),
        ("video_url", client.send_video("me", "https://example.com/v.mp4", has_spoiler=True,
                                        business_connection_id=BC)),
        ("sticker_file_id", client.send_sticker("me", STICKER_ID, business_connection_id=BC)),
        ("dice", client.send_dice("me", "🎯", business_connection_id=BC)),
        ("contact", client.send_contact("me", "+1", "A", business_connection_id=BC)),
        ("location", client.send_location("me", latitude=1.5, longitude=2.5, business_connection_id=BC)),
        ("venue", client.send_venue("me", 1.5, 2.5, "T", "Addr", business_connection_id=BC)),
        ("group", client.send_media_group("me", [
            types.InputMediaPhoto(p("photo.jpg"), caption="a"),
            types.InputMediaVideo("https://example.com/v.mp4"),
            types.InputMediaPhoto(PHOTO_ID, live_video=p("live.mp4")),
        ], business_connection_id=BC)),
        ("edit_media", client.edit_message_media(
            "me", 5, types.InputMediaPhoto(p("photo.jpg"), caption="e"), business_connection_id=BC)),
        ("edit_media_live", client.edit_message_media(
            "me", 5, types.InputMediaPhoto(PHOTO_ID, live_video=p("live.mp4")), business_connection_id=BC)),
    ]

    data = []
    for name, call in cases:
        captured.clear()
        await call
        for query in captured:
            q = inner(query)
            if isinstance(q, raw.functions.messages.SendMultiMedia):
                for single in q.multi_media:
                    single.random_id = 0
            elif hasattr(q, "random_id"):
                q.random_id = 0
        data.append({"case": name, "requests": [q.write().hex() for q in captured]})

    out = {"connection_id": BC, "file_ids": {"photo": PHOTO_ID, "sticker": STICKER_ID}, "cases": data}
    OUT.write_text(json.dumps(out, indent=1) + "\n")


asyncio.run(main())
