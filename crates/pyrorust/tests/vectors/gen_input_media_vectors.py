#!/usr/bin/env python3
"""Golden requests of pyrofork's send_media_group, edit_message_media,
edit_message_caption, of send_photo / send_cached_media with a live video, of
send_video with a cover and of the edit_inline_* methods (on an inline message
of data center 2, the session's own: no other session is started):
every messages.uploadMedia they make, in order, then the
messages.sendMultiMedia / messages.editMessage / messages.sendMedia request.

pyrofork's Client runs offline: resolve_peer answers inputPeerSelf, save_file
answers a fixed inputFile (id 2 for "thumb.jpg", 3 for "live.mp4", 4 for
"cover.jpg" and "c.jpg", 1 otherwise;
name "f", no md5), and invoke records the request. The n-th uploadMedia of a
case (from 1) answers a photo or document with id 9000 + n, access hash 10 * n
and file reference b"ref<n>". random_id is set to 0. MediaInfo reports an
audio track, so videos stay videos (pyrorust does not read the file, D54).
The Rust test answers and normalises its requests the same way.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_input_media_vectors.py
"""
import asyncio
import io
import json
import os
import tempfile
from datetime import datetime, timezone
from pathlib import Path
from types import SimpleNamespace

from pyrogram import Client, enums, raw, types, utils
from pyrogram.file_id import FileId, FileType, ThumbnailSource
from pyrogram.methods.messages import send_media_group

OUT = Path(__file__).resolve().parent / "pyrofork_input_media.json"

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
AUDIO_ID = FileId(
    file_type=FileType.AUDIO, dc_id=2, file_reference=b"a", media_id=777, access_hash=888,
).encode()
ANIMATION_ID = FileId(
    file_type=FileType.ANIMATION, dc_id=2, file_reference=b"g", media_id=999, access_hash=1000,
).encode()

FILE_IDS = {"thumb.jpg": 2, "live.mp4": 3, "cover.jpg": 4, "c.jpg": 4}


async def main():
    workdir = Path(tempfile.mkdtemp())
    names = ["photo.jpg", "photo2.png", "thumb.jpg", "live.mp4", "clip.mkv", "clip2.mp4",
             "song.mp3", "report.pdf", "data.unknownext", "noext", "anim.gif", "cover.jpg"]
    for name in names:
        (workdir / name).write_bytes(b"x")

    def p(name):
        return str(workdir / name)

    def mem(name):
        b = io.BytesIO(b"x")
        b.name = name
        return b

    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    await client.storage.open()
    await client.storage.dc_id(2)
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
        if isinstance(query, raw.functions.messages.UploadMedia):
            n = sum(isinstance(q, raw.functions.messages.UploadMedia) for q in captured)
            photo = isinstance(query.media, (raw.types.InputMediaUploadedPhoto,
                                             raw.types.InputMediaPhotoExternal))
            if photo:
                return raw.types.MessageMediaPhoto(photo=raw.types.Photo(
                    id=9000 + n, access_hash=10 * n, file_reference=f"ref{n}".encode(),
                    date=0, sizes=[], dc_id=2))
            return raw.types.MessageMediaDocument(document=raw.types.Document(
                id=9000 + n, access_hash=10 * n, file_reference=f"ref{n}".encode(),
                date=0, mime_type="video/mp4", size=1, dc_id=2, attributes=[]))
        if isinstance(query, raw.functions.messages.SendMultiMedia):
            update = [raw.types.UpdateNewMessage(message=raw.types.MessageEmpty(id=i + 1),
                                                 pts=0, pts_count=0)
                      for i in range(len(query.multi_media))]
        elif isinstance(query, raw.functions.messages.SendMedia):
            update = [raw.types.UpdateNewMessage(message=raw.types.MessageEmpty(id=1),
                                                 pts=0, pts_count=0)]
        elif isinstance(query, raw.functions.messages.EditInlineBotMessage):
            return True
        else:
            update = [raw.types.UpdateEditMessage(message=raw.types.MessageEmpty(id=1),
                                                  pts=0, pts_count=0)]
        return raw.types.Updates(updates=update, users=[], chats=[], date=0, seq=0)

    client.resolve_peer = resolve_peer
    client.save_file = save_file
    client.invoke = invoke
    send_media_group.MediaInfo.parse = staticmethod(
        lambda _: SimpleNamespace(tracks=[SimpleNamespace(track_type="Audio")]))

    when = datetime.fromtimestamp(1_700_000_000, timezone.utc)
    keyboard = types.InlineKeyboardMarkup(
        [[types.InlineKeyboardButton("b", callback_data="d")]])
    group = client.send_media_group
    edit = client.edit_message_media
    inline = client.edit_inline_media
    inline_id = utils.pack_inline_message_id(raw.types.InputBotInlineMessageID64(
        dc_id=2, owner_id=5000000001, id=77, access_hash=-5))
    cases = [
        ("group_photos", group("me", [
            types.InputMediaPhoto(p("photo.jpg"), caption="**a** <i>b</i>", has_spoiler=True),
            types.InputMediaPhoto(p("photo2.png")),
        ], disable_notification=True, reply_to_message_id=42, schedule_date=when,
            protect_content=True, allow_paid_broadcast=True, message_effect_id=99,
            invert_media=True)),
        ("group_photo_url_file_id", group("me", [
            types.InputMediaPhoto("https://example.com/a.jpg", has_spoiler=True,
                                  caption="<b>x</b>", parse_mode=enums.ParseMode.HTML),
            types.InputMediaPhoto(PHOTO_ID, caption="*y*", parse_mode=enums.ParseMode.DISABLED),
        ])),
        ("group_videos", group("me", [
            types.InputMediaVideo(p("clip.mkv"), thumb=p("thumb.jpg"), caption="v", width=640,
                                  height=360, duration=12, file_name="renamed.mp4",
                                  supports_streaming=False, has_spoiler=True),
            types.InputMediaVideo(p("clip2.mp4")),
            types.InputMediaVideo(mem("mem.mp4"), thumb=p("thumb.jpg"), duration=3),
        ])),
        ("group_video_url_file_id", group("me", [
            types.InputMediaVideo("https://example.com/v.mp4", has_spoiler=True),
            types.InputMediaVideo(VIDEO_ID),
        ])),
        ("group_audios", group("me", [
            types.InputMediaAudio(p("song.mp3"), thumb=p("thumb.jpg"), duration=200,
                                  performer="P", title="T", file_name="s.mp3"),
            types.InputMediaAudio(p("noext")),
            types.InputMediaAudio(mem("mem.ogg")),
            types.InputMediaAudio("https://example.com/a.mp3"),
            types.InputMediaAudio(AUDIO_ID),
        ])),
        ("group_documents", group("me", [
            types.InputMediaDocument(p("report.pdf"), thumb=p("thumb.jpg"), caption="d",
                                     file_name="renamed.zip"),
            types.InputMediaDocument(p("data.unknownext")),
            types.InputMediaDocument(mem("mem.txt")),
            types.InputMediaDocument("https://example.com/a.pdf"),
            types.InputMediaDocument(DOCUMENT_ID),
        ])),
        ("group_live_photos", group("me", [
            types.InputMediaPhoto(p("photo.jpg"), live_video=p("live.mp4")),
            types.InputMediaPhoto(PHOTO_ID, live_video=VIDEO_ID),
            types.InputMediaPhoto("https://example.com/a.jpg",
                                  live_video="https://example.com/l.mp4"),
        ])),
        ("edit_photo_upload", edit("me", 5, types.InputMediaPhoto(
            p("photo.jpg"), caption="new **c**", has_spoiler=True),
            reply_markup=keyboard, invert_media=True)),
        ("edit_photo_url", edit("me", 5, types.InputMediaPhoto(
            "https://example.com/a.jpg", has_spoiler=True))),
        ("edit_photo_file_id_keep_caption", edit("me", 5, types.InputMediaPhoto(
            PHOTO_ID, caption=None))),
        ("edit_photo_live", edit("me", 5, types.InputMediaPhoto(
            "https://example.com/a.jpg", live_video=p("live.mp4"), has_spoiler=True))),
        ("edit_video_upload", edit("me", 5, types.InputMediaVideo(
            p("clip.mkv"), thumb=p("thumb.jpg"), width=640, height=360, duration=12,
            supports_streaming=False, has_spoiler=True), file_name="renamed.mp4")),
        ("edit_video_defaults", edit("me", 5, types.InputMediaVideo(p("clip2.mp4")))),
        ("edit_video_url", edit("me", 5, types.InputMediaVideo(
            "https://example.com/v.mp4", has_spoiler=True))),
        ("edit_video_file_id", edit("me", 5, types.InputMediaVideo(VIDEO_ID))),
        ("edit_audio_upload", edit("me", 5, types.InputMediaAudio(
            p("song.mp3"), thumb=p("thumb.jpg"), duration=200, performer="P", title="T"))),
        ("edit_audio_noext", edit("me", 5, types.InputMediaAudio(p("noext")))),
        ("edit_audio_url", edit("me", 5, types.InputMediaAudio("https://example.com/a.mp3"))),
        ("edit_audio_file_id", edit("me", 5, types.InputMediaAudio(AUDIO_ID))),
        ("edit_animation_upload", edit("me", 5, types.InputMediaAnimation(
            p("anim.gif"), thumb=p("thumb.jpg"), width=10, height=20, duration=3,
            has_spoiler=True, caption="g"))),
        ("edit_animation_url", edit("me", 5, types.InputMediaAnimation(
            "https://example.com/g.mp4", has_spoiler=True))),
        ("edit_animation_file_id", edit("me", 5, types.InputMediaAnimation(ANIMATION_ID))),
        ("edit_document_upload", edit("me", 5, types.InputMediaDocument(
            p("report.pdf"), thumb=p("thumb.jpg")), file_name="renamed.zip")),
        ("edit_document_unknown", edit("me", 5, types.InputMediaDocument(p("data.unknownext")))),
        ("edit_document_url", edit("me", 5, types.InputMediaDocument("https://example.com/a.pdf"))),
        ("edit_document_file_id", edit("me", 5, types.InputMediaDocument(DOCUMENT_ID))),
        ("edit_caption", client.edit_message_caption(
            "me", 5, "**c**", invert_media=True, reply_markup=keyboard)),
        ("edit_caption_entities", client.edit_message_caption(
            "me", 5, "plain", caption_entities=[types.MessageEntity(
                type=enums.MessageEntityType.ITALIC, offset=0, length=5)])),
        ("photo_live_file_ids", client.send_photo(
            "me", PHOTO_ID, has_spoiler=True, caption="c", live_video=VIDEO_ID)),
        ("photo_live_upload", client.send_photo(
            "me", p("photo.jpg"), ttl_seconds=10, live_video=p("live.mp4"))),
        ("photo_live_url", client.send_photo(
            "me", "https://example.com/a.jpg", ttl_seconds=10,
            live_video="https://example.com/l.mp4")),
        ("photo_live_bytes", client.send_photo(
            "me", mem("mem.jpg"), view_once=True, live_video=mem("mem.mov"))),
        ("cached_live", client.send_cached_media(
            "me", PHOTO_ID, has_spoiler=True, live_video=VIDEO_ID)),
        ("video_cover_path", client.send_video(
            "me", p("clip.mkv"), cover=p("cover.jpg"), start_timestamp=5, thumb=p("thumb.jpg"),
            duration=4)),
        ("video_cover_url", client.send_video(
            "me", "https://example.com/v.mp4", cover="https://example.com/c.jpg",
            has_spoiler=True, start_timestamp=1)),
        ("video_cover_file_id", client.send_video("me", p("clip2.mp4"), cover=PHOTO_ID)),
        ("video_cover_bytes", client.send_video("me", mem("mem.mp4"), cover=mem("c.jpg"))),
        ("inline_photo_upload", inline(inline_id, types.InputMediaPhoto(
            p("photo.jpg"), caption="new **c**", has_spoiler=True), reply_markup=keyboard)),
        ("inline_photo_bytes_live", inline(inline_id, types.InputMediaPhoto(
            mem("mem.jpg"), live_video=p("live.mp4")))),
        ("inline_photo_url", inline(inline_id, types.InputMediaPhoto(
            "https://example.com/a.jpg", has_spoiler=True, caption="<b>u</b>",
            parse_mode=enums.ParseMode.HTML))),
        ("inline_photo_file_id", inline(inline_id, types.InputMediaPhoto(PHOTO_ID))),
        ("inline_photo_file_id_live", inline(inline_id, types.InputMediaPhoto(PHOTO_ID, live_video=VIDEO_ID))),
        ("inline_video_upload", inline(inline_id, types.InputMediaVideo(
            p("clip.mkv"), thumb=p("thumb.jpg"), width=640, height=360, duration=12,
            supports_streaming=False, has_spoiler=True))),
        ("inline_video_bytes", inline(inline_id, types.InputMediaVideo(mem("mem.mov")))),
        ("inline_video_url", inline(inline_id, types.InputMediaVideo(
            "https://example.com/v.mp4", has_spoiler=True))),
        ("inline_audio_upload", inline(inline_id, types.InputMediaAudio(
            p("song.mp3"), thumb=p("thumb.jpg"), duration=200, performer="P", title="T"))),
        ("inline_audio_url", inline(inline_id, types.InputMediaAudio("https://example.com/a.mp3"))),
        ("inline_animation_upload", inline(inline_id, types.InputMediaAnimation(
            p("anim.gif"), thumb=p("thumb.jpg"), width=10, height=20, duration=3,
            has_spoiler=True, caption="g"))),
        ("inline_animation_file_id", inline(inline_id, types.InputMediaAnimation(ANIMATION_ID))),
        ("inline_document_upload", inline(inline_id, types.InputMediaDocument(
            p("report.pdf"), thumb=p("thumb.jpg")))),
        ("inline_document_bytes", inline(inline_id, types.InputMediaDocument(mem("mem.pdf")))),
        ("inline_document_url", inline(inline_id, types.InputMediaDocument("https://example.com/a.pdf"))),
        ("inline_text", client.edit_inline_text(
            inline_id, "**t** x", disable_web_page_preview=True, invert_media=True,
            reply_markup=keyboard)),
        ("inline_text_html", client.edit_inline_text(
            inline_id, "<b>t</b>", parse_mode=enums.ParseMode.HTML)),
        ("inline_caption", client.edit_inline_caption(inline_id, "**c**", invert_media=True)),
        ("inline_reply_markup", client.edit_inline_reply_markup(inline_id, keyboard)),
        ("inline_reply_markup_removed", client.edit_inline_reply_markup(inline_id)),
    ]
    vectors = []
    for name, call in cases:
        captured.clear()
        await asyncio.wait_for(call, 10)
        *uploads, final = captured
        assert all(isinstance(q, raw.functions.messages.UploadMedia) for q in uploads), uploads
        if isinstance(final, raw.functions.messages.SendMultiMedia):
            for single in final.multi_media:
                single.random_id = 0
        elif isinstance(final, raw.functions.messages.SendMedia):
            final.random_id = 0
        else:
            assert isinstance(final, (raw.functions.messages.EditMessage,
                                      raw.functions.messages.EditInlineBotMessage)), final
        vectors.append({
            "name": name,
            "uploads": [q.write().hex() for q in uploads],
            "request": final.write().hex(),
        })
    data = {
        "file_ids": {"photo": PHOTO_ID, "video": VIDEO_ID, "document": DOCUMENT_ID,
                     "audio": AUDIO_ID, "animation": ANIMATION_ID},
        "inline_message_id": inline_id,
        "cases": vectors,
    }
    OUT.write_text(json.dumps(data, indent=1) + "\n")
    print(f"{OUT}: {len(vectors)} cases")


if __name__ == "__main__":
    asyncio.run(main())
