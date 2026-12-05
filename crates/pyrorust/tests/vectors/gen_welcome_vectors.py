#!/usr/bin/env python3
"""Golden requests of pyrofork's welcome messages: add_chat_welcome_message,
edit_chat_welcome_message (texts, media uploaded as rich message media are,
live photos, rich messages), delete_chat_welcome_message,
delete_all_chat_welcome_messages and get_chat_welcome_messages (the messages
parsed as WelcomeMessage). Every request in order, uploads included, the
answers given to them and what pyrofork returns or raises.

pyrofork's Client runs offline as a bot: the chat is the supergroup
-1001234567890 (inputPeerChannel(1234567890, 99)), save_file answers a fixed
inputFile (id 2 for thumbnails, else 1; name "f"),
messages.uploadMedia answers photo / document 9000 + n, random ids are 0.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_welcome_vectors.py
"""
import asyncio
import json
import os
import tempfile
from io import BytesIO
from pathlib import Path

from pyrogram import Client, enums, raw, types
from pyrogram.file_id import FileId, FileType, ThumbnailSource
from pyrogram.raw.core import TLObject

OUT = Path(__file__).resolve().parent / "pyrofork_welcome.json"
ME_ID = 5000000001
CHAT = -1001234567890
PHOTO_FILE_ID = FileId(
    file_type=FileType.PHOTO, dc_id=2, file_reference=b"ref", media_id=111, access_hash=222,
    volume_id=0, thumbnail_source=ThumbnailSource.THUMBNAIL,
    thumbnail_file_type=FileType.PHOTO, thumbnail_size="y", local_id=0,
).encode()
VIDEO_FILE_ID = FileId(file_type=FileType.VIDEO, dc_id=2, file_reference=b"v", media_id=333, access_hash=444).encode()
r = raw.types


def updates():
    return r.Updates(updates=[], users=[], chats=[], date=1, seq=0)


def ephemeral(msg_id, text="", **fields):
    return r.EphemeralMessage(id=msg_id, from_id=r.PeerUser(user_id=ME_ID), receiver_id=0, date=1, message=text,
                              welcome_template=True, **fields)


PHOTO = r.Photo(id=100, access_hash=101, file_reference=b"p", date=1, dc_id=2,
                sizes=[r.PhotoSize(type="y", w=800, h=600, size=1000)])
WELCOME = r.ephemeral.WelcomeMessages(hash=5, messages=[
    ephemeral(1, "hello there", entities=[r.MessageEntityBold(offset=0, length=5)], invert_media=True),
    ephemeral(2, "cap", entities=[r.MessageEntityItalic(offset=0, length=3)],
              media=r.MessageMediaPhoto(photo=PHOTO, spoiler=True)),
    ephemeral(3, rich_message=r.RichMessage(blocks=[r.PageBlockParagraph(text=r.TextPlain(text="rich"))], photos=[],
                                            documents=[])),
    ephemeral(4, "doc", media=r.MessageMediaDocument(document=r.Document(
        id=200, access_hash=201, file_reference=b"d", date=1, mime_type="application/pdf", size=10, dc_id=2,
        attributes=[r.DocumentAttributeFilename(file_name="a.pdf")]))),
    ephemeral(5, "see https://x.org", media=r.MessageMediaWebPage(webpage=r.WebPageEmpty(id=1, url="https://x.org")),
              reply_markup=r.ReplyInlineMarkup(rows=[r.KeyboardInlineButtonRow(buttons=[
                  r.KeyboardInlineButton(text="k", type=r.InlineButtonTypeUrl(url="https://k.org"))])])),
])


async def main():
    workdir = Path(tempfile.mkdtemp())
    for name in ("photo.jpg", "clip.mp4", "song.mp3", "report.pdf", "anim.gif", "thumb.jpg"):
        (workdir / name).write_bytes(b"x")

    def p(name):
        return str(workdir / name)

    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    await client.storage.open()
    await client.storage.dc_id(2)
    await client.storage.user_id(ME_ID)
    await client.storage.is_bot(True)
    client.me = types.User(id=ME_ID, is_bot=True, first_name="Test bot")
    client.rnd_id = lambda: 0
    captured, answers, queue = [], [], []

    async def resolve_peer(peer_id):
        if peer_id == CHAT:
            return r.InputPeerChannel(channel_id=1234567890, access_hash=99)
        if peer_id in ("me", "self", ME_ID):
            return r.InputPeerSelf()
        return r.InputPeerUser(user_id=peer_id, access_hash=7 * peer_id)

    async def save_file(path, file_id=None, file_part=0, progress=None, progress_args=()):
        if path is None:
            return None
        name = os.path.basename(getattr(path, "name", None) or str(path))
        return r.InputFile(id=2 if name == "thumb.jpg" else 1, parts=1, name="f", md5_checksum="")

    async def invoke(query, *args, **kwargs):
        captured.append(query)
        if isinstance(query, raw.functions.messages.UploadMedia):
            n = sum(isinstance(q, raw.functions.messages.UploadMedia) for q in captured)
            if isinstance(query.media, (r.InputMediaUploadedPhoto, r.InputMediaPhotoExternal)):
                answer = r.MessageMediaPhoto(photo=r.Photo(
                    id=9000 + n, access_hash=10 * n, file_reference=f"ref{n}".encode(), date=0, sizes=[], dc_id=2))
            else:
                answer = r.MessageMediaDocument(document=r.Document(
                    id=9000 + n, access_hash=10 * n, file_reference=f"ref{n}".encode(), date=0,
                    mime_type="video/mp4", size=1, dc_id=2, attributes=[]))
        else:
            answer = queue.pop(0)
        if isinstance(answer, bool):
            answers.append("b5757299" if answer else "379779bc")
            return answer
        answers.append(answer.write().hex())
        return TLObject.read(BytesIO(answer.write()))

    client.resolve_peer = resolve_peer
    client.save_file = save_file
    client.invoke = invoke
    add, edit = client.add_chat_welcome_message, client.edit_chat_welcome_message
    rich = types.InputRichMessage(types.RichMessageSourceBlocks([
        types.InputPageBlockParagraph(types.RichTextMentionName("Bob", user_id=8)),
        types.InputPageBlockPhoto(p("photo.jpg"))]))
    bold = [types.MessageEntity(type=enums.MessageEntityType.BOLD, offset=0, length=2)]

    cases = [
        ("text", lambda: add(CHAT, text="**hi** <i>you</i>"), [updates()]),
        ("text entities", lambda: add(CHAT, text="hi you", entities=bold, invert_media=True), [updates()]),
        ("text plain", lambda: add(CHAT, text="**x**", parse_mode=enums.ParseMode.DISABLED), [updates()]),
        ("empty text", lambda: add(CHAT, text=""), [updates()]),
        ("photo", lambda: add(CHAT, media=types.InputMediaPhoto(p("photo.jpg"), caption="<b>c</b> **d**",
                                                                has_spoiler=True)), [updates()]),
        ("photo url", lambda: add(CHAT, media=types.InputMediaPhoto("https://e.org/p.jpg")), [updates()]),
        ("photo id", lambda: add(CHAT, media=types.InputMediaPhoto(PHOTO_FILE_ID, caption="x", caption_entities=bold,
                                                                   parse_mode=enums.ParseMode.HTML)), [updates()]),
        ("live photo", lambda: add(CHAT, media=types.InputMediaPhoto(p("photo.jpg"), live_video=p("clip.mp4"))),
         [updates()]),
        ("live photo id", lambda: add(CHAT, media=types.InputMediaPhoto(PHOTO_FILE_ID, live_video=VIDEO_FILE_ID)),
         [updates()]),
        ("video", lambda: add(CHAT, media=types.InputMediaVideo(p("clip.mp4"), thumb=p("thumb.jpg"), width=1,
                                                                height=2, duration=3, supports_streaming=True,
                                                                has_spoiler=True, caption="v")), [updates()]),
        ("animation", lambda: add(CHAT, media=types.InputMediaAnimation(p("anim.gif"))), [updates()]),
        ("audio", lambda: add(CHAT, media=types.InputMediaAudio(p("song.mp3"), performer="P", title="T",
                                                                duration=4)), [updates()]),
        ("document", lambda: add(CHAT, media=types.InputMediaDocument(p("report.pdf"), caption="**d**")),
         [updates()]),
        ("document id", lambda: add(CHAT, media=types.InputMediaDocument(VIDEO_FILE_ID)), [updates()]),
        ("photo id as document", lambda: add(CHAT, media=types.InputMediaDocument(PHOTO_FILE_ID)), []),
        ("rich", lambda: add(CHAT, rich_message=rich, invert_media=True), [updates()]),
        ("nothing", lambda: add(CHAT), []),
        ("text and rich", lambda: add(CHAT, text="x", rich_message=rich), []),
        ("edit text", lambda: edit(CHAT, 3, text="**new**"), [updates()]),
        ("edit photo", lambda: edit(CHAT, 3, media=types.InputMediaPhoto(p("photo.jpg"), caption="c"),
                                    invert_media=True), [updates()]),
        ("edit rich", lambda: edit(CHAT, 3, rich_message=rich), [updates()]),
        ("edit nothing", lambda: edit(CHAT, 3), []),
        ("edit media and text", lambda: edit(CHAT, 3, text="x", media=types.InputMediaPhoto(PHOTO_FILE_ID)), []),
        ("delete", lambda: client.delete_chat_welcome_message(CHAT, 3), [True]),
        ("delete refused", lambda: client.delete_chat_welcome_message(CHAT, 4), [False]),
        ("delete all", lambda: client.delete_all_chat_welcome_messages(CHAT), [True]),
        ("get", lambda: client.get_chat_welcome_messages(CHAT), [WELCOME]),
        ("get not modified", lambda: client.get_chat_welcome_messages(CHAT), [r.ephemeral.WelcomeMessagesNotModified()]),
    ]

    def described(result):
        if isinstance(result, bool):
            return {"value": result}
        return {"messages": [[
            m.id, m.text, [[e.type.name, e.offset, e.length] for e in m.entities or []], m.caption,
            [[e.type.name, e.offset, e.length] for e in m.caption_entities or []],
            m.media.name if m.media else None, bool(m.has_media_spoiler), bool(m.invert_media),
            m.photo.file_id if m.photo else None, m.document.file_name if m.document else None,
            m.web_page_preview is not None,
            [type(b).__name__ for b in m.rich_message.blocks] if m.rich_message else None,
        ] for m in result]}

    out = []
    for name, call, answer_queue in cases:
        captured.clear()
        answers.clear()
        queue[:] = answer_queue
        case = {"case": name}
        try:
            case.update(described(await call()))
        except ValueError:
            case["error"] = "ValueError"
        assert not queue, name
        case["requests"] = [q.write().hex() for q in captured]
        case["answers"] = list(answers)
        out.append(case)

    OUT.write_text(json.dumps({"files": {"photo": PHOTO_FILE_ID, "video": VIDEO_FILE_ID}, "cases": out}, indent=1,
                              ensure_ascii=False) + "\n")
    print(f"{len(out)} cases -> {OUT}")


if __name__ == "__main__":
    asyncio.run(main())
