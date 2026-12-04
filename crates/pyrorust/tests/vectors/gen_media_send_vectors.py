#!/usr/bin/env python3
"""Golden messages.sendMedia requests of pyrofork's send_photo, send_document,
send_video, send_audio, send_voice, send_animation, send_video_note,
send_sticker and send_cached_media.

pyrofork's Client runs offline: resolve_peer answers inputPeerSelf,
save_file answers a fixed inputFile (id 1, or 2 for thumbnails, name "f",
no md5) and invoke records the request. random_id is set to 0. The Rust test
normalises its requests the same way and compares the bytes.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_media_send_vectors.py
"""
import asyncio
import json
import os
import tempfile
from datetime import datetime, timezone
from pathlib import Path

from pyrogram import Client, raw
from pyrogram.file_id import FileId, FileType, ThumbnailSource

OUT = Path(__file__).resolve().parent / "pyrofork_media_send.json"

PHOTO_ID = FileId(
    file_type=FileType.PHOTO, dc_id=2, file_reference=b"ref", media_id=111, access_hash=222,
    volume_id=0, thumbnail_source=ThumbnailSource.THUMBNAIL,
    thumbnail_file_type=FileType.PHOTO, thumbnail_size="y", local_id=0,
).encode()
VIDEO_ID = FileId(
    file_type=FileType.VIDEO, dc_id=4, file_reference=b"vref", media_id=333, access_hash=444,
).encode()
DOCUMENT_ID = FileId(
    file_type=FileType.DOCUMENT, dc_id=1, file_reference=b"", media_id=555, access_hash=666,
).encode()
STICKER_ID = FileId(
    file_type=FileType.STICKER, dc_id=2, file_reference=b"s", media_id=777, access_hash=888,
).encode()


async def main():
    workdir = Path(tempfile.mkdtemp())
    names = ["photo.jpg", "report.pdf", "thumb.jpg", "clip.mkv", "song.mp3", "note.ogg",
             "anim.gif", "round.mp4", "s.webp", "data.unknownext", "noext"]
    for name in names:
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
        return raw.types.InputFile(
            id=2 if os.path.basename(str(path)) == "thumb.jpg" else 1,
            parts=1, name="f", md5_checksum="",
        )

    async def invoke(query, *args, **kwargs):
        captured.append(query)
        # pyrofork loops until the answer has the new message.
        update = raw.types.UpdateNewMessage(message=raw.types.MessageEmpty(id=1), pts=0, pts_count=0)
        return raw.types.Updates(updates=[update], users=[], chats=[], date=0, seq=0)

    client.resolve_peer = resolve_peer
    client.save_file = save_file
    client.invoke = invoke

    when = datetime.fromtimestamp(1_700_000_000, timezone.utc)
    cases = [
        ("photo_upload", client.send_photo("me", p("photo.jpg"), caption="**hi** <i>x</i>",
                                           has_spoiler=True, ttl_seconds=10)),
        ("photo_view_once", client.send_photo("me", p("photo.jpg"), view_once=True, ttl_seconds=10)),
        ("photo_url", client.send_photo("me", "https://example.com/a.jpg", has_spoiler=True)),
        ("photo_file_id", client.send_photo("me", PHOTO_ID, ttl_seconds=7)),
        ("document_upload", client.send_document(
            "me", p("report.pdf"), thumb=p("thumb.jpg"), caption="doc", file_name="renamed.zip",
            force_document=True, disable_notification=True, protect_content=True,
            reply_to_message_id=42, schedule_date=when, message_effect_id=99,
            allow_paid_broadcast=True)),
        ("document_default_mime", client.send_document("me", p("data.unknownext"))),
        ("document_url", client.send_document("me", "https://example.com/a.pdf")),
        ("document_file_id", client.send_document("me", DOCUMENT_ID)),
        ("video_upload", client.send_video(
            "me", p("clip.mkv"), duration=12, width=640, height=360, thumb=p("thumb.jpg"),
            has_spoiler=True, ttl_seconds=5, start_timestamp=3, invert_media=True)),
        ("video_view_once", client.send_video("me", p("clip.mkv"), view_once=True,
                                              supports_streaming=False)),
        ("video_url", client.send_video("me", "https://example.com/v.mp4", has_spoiler=True,
                                        start_timestamp=2)),
        ("video_file_id", client.send_video("me", VIDEO_ID, ttl_seconds=3)),
        ("audio_upload", client.send_audio("me", p("song.mp3"), duration=200, performer="P",
                                           title="T", thumb=p("thumb.jpg"))),
        ("audio_noext", client.send_audio("me", p("noext"))),
        ("voice_upload", client.send_voice("me", p("note.ogg"), duration=7, caption="v")),
        ("voice_noext", client.send_voice("me", p("noext"))),
        ("animation_upload", client.send_animation("me", p("anim.gif"), duration=3, width=10,
                                                   height=20, has_spoiler=True,
                                                   thumb=p("thumb.jpg"))),
        ("video_note_upload", client.send_video_note("me", p("round.mp4"), duration=4,
                                                     length=240, thumb=p("thumb.jpg"),
                                                     ttl_seconds=9)),
        ("sticker_upload", client.send_sticker("me", p("s.webp"), emoji="\U0001F600")),
        ("sticker_file_id", client.send_sticker("me", STICKER_ID)),
        ("video_defaults", client.send_video("me", p("clip.mkv"))),
        ("video_note_defaults", client.send_video_note("me", p("round.mp4"))),
        ("cached_photo", client.send_cached_media("me", PHOTO_ID, caption="c", has_spoiler=True)),
        ("cached_video", client.send_cached_media("me", VIDEO_ID)),
    ]
    vectors = []
    for name, call in cases:
        captured.clear()
        await asyncio.wait_for(call, 10)
        (query,) = captured
        assert isinstance(query, raw.functions.messages.SendMedia), query
        query.random_id = 0
        vectors.append({"name": name, "request": query.write().hex()})
    data = {
        "file_ids": {"photo": PHOTO_ID, "video": VIDEO_ID, "document": DOCUMENT_ID,
                     "sticker": STICKER_ID},
        "cases": vectors,
    }
    OUT.write_text(json.dumps(data, indent=1) + "\n")
    print(f"{OUT}: {len(vectors)} requests")


if __name__ == "__main__":
    asyncio.run(main())
