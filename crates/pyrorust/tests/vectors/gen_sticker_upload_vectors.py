#!/usr/bin/env python3
"""Golden requests of pyrofork's sticker methods that upload files:
upload_sticker_file, replace_sticker_in_set, set_sticker_set_thumbnail,
add_sticker_to_set and create_sticker_set. Every request, the answers given
to them and what pyrofork returns or raises.

pyrofork's Client runs offline as a user (as a bot in the "bot" cases):
resolve_peer answers inputPeerSelf for "me" and inputPeerUser(id, 7 * id) for
a user id, save_file answers a fixed inputFile (id 1, name "f"). The files are
s.webp, a.tgs, v.webm and x.png in a temporary directory: the Rust test makes
the same.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_sticker_upload_vectors.py
"""
import asyncio
import json
import os
import tempfile
from io import BytesIO
from pathlib import Path

from pyrogram import Client, enums, errors, raw, types
from pyrogram.file_id import FileId, FileType, ThumbnailSource
from pyrogram.raw.core import TLObject

OUT = Path(__file__).resolve().parent / "pyrofork_sticker_uploads.json"
ME_ID = 5000000001
DATE = 1_700_000_000
r = raw.types

STICKER_ID = FileId(file_type=FileType.STICKER, dc_id=2, media_id=300, access_hash=900, file_reference=b"fr").encode()
DOCUMENT_ID = FileId(file_type=FileType.DOCUMENT, dc_id=2, media_id=301, access_hash=903, file_reference=b"").encode()
PHOTO_ID = FileId(file_type=FileType.PHOTO, dc_id=2, media_id=302, access_hash=906, file_reference=b"fr",
                  volume_id=0, thumbnail_source=ThumbnailSource.THUMBNAIL, thumbnail_file_type=FileType.PHOTO,
                  thumbnail_size="x", local_id=0).encode()
ME = r.User(id=ME_ID, access_hash=1, first_name="Me", is_self=True)


def sticker_set(set_id=70, masks=False):
    return r.messages.StickerSet(
        set=r.StickerSet(id=set_id, access_hash=set_id * 5, title=f"Set {set_id}", short_name=f"set{set_id}",
                         count=1, hash=0, masks=masks), packs=[], keywords=[], documents=[])


def document(doc_id, mime, *attributes):
    return r.Document(id=doc_id, access_hash=doc_id * 3, file_reference=b"fr", date=DATE, mime_type=mime,
                      size=1234, dc_id=2, attributes=list(attributes))


def uploaded(doc_id=600, mime="image/png", name="sticker.png"):
    return r.MessageMediaDocument(document=document(doc_id, mime, r.DocumentAttributeFilename(file_name=name)))


def sent(doc_id=610, name="s.webp", peer=ME_ID):
    return r.Updates(updates=[
        r.UpdateMessageID(id=55, random_id=1),
        r.UpdateNewMessage(message=r.Message(
            id=55, peer_id=r.PeerUser(user_id=peer), from_id=r.PeerUser(user_id=ME_ID), out=True, date=DATE,
            message="", media=r.MessageMediaDocument(document=document(
                doc_id, "image/webp", r.DocumentAttributeFilename(file_name=name)))), pts=1, pts_count=1)],
        users=[ME, r.User(id=8, access_hash=56, first_name="Bob")], chats=[], date=DATE, seq=0)


DELETED = r.messages.AffectedMessages(pts=2, pts_count=1)


async def main():
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    await client.storage.open()
    await client.storage.dc_id(2)
    await client.storage.user_id(ME_ID)
    await client.storage.is_bot(False)
    client.me = types.User(id=ME_ID, first_name="Me", is_bot=False)
    captured, answers, queue = [], [], []

    async def resolve_peer(peer_id):
        if peer_id in ("me", "self"):
            return r.InputPeerSelf()
        return r.InputPeerUser(user_id=peer_id, access_hash=7 * peer_id)

    async def save_file(path, file_id=None, file_part=0, progress=None, progress_args=()):
        if path is None:
            return None
        return r.InputFile(id=1, parts=1, name="f", md5_checksum="")

    async def invoke(query, *args, **kwargs):
        captured.append(query)
        answer = queue.pop(0)
        if isinstance(answer, errors.RPCError):
            answers.append(f"error:{answer.CODE}:{answer.ID}")
            raise answer
        answers.append(answer.write().hex())
        return TLObject.read(BytesIO(answer.write()))

    client.resolve_peer = resolve_peer
    client.save_file = save_file
    client.invoke = invoke

    def as_bot(call):
        async def run():
            client.me.is_bot = True
            try:
                return await call()
            finally:
                client.me.is_bot = False
        return run

    folder = tempfile.mkdtemp()
    for name in ("s.webp", "a.tgs", "v.webm", "x.png"):
        Path(folder, name).write_bytes(b"data")

    def path(name):
        return os.path.join(folder, name)

    def named(name):
        f = BytesIO(b"data")
        f.name = name
        return f

    mask = types.MaskPosition(point=enums.MaskPoint.CHIN, x_shift=0.0, y_shift=0.25, scale=1.0)
    upload = client.upload_sticker_file
    replace = client.replace_sticker_in_set
    thumbnail = client.set_sticker_set_thumbnail
    add = client.add_sticker_to_set
    create = client.create_sticker_set
    cases = [
        ("upload static", lambda: upload(path("s.webp")), [uploaded()]),
        ("upload animated", lambda: upload(path("a.tgs")), [uploaded(601, "application/x-tgsticker", "a.tgs")]),
        ("upload video", lambda: upload(path("v.webm")), [uploaded(602, "video/webm", "sticker.webm")]),
        ("upload format given", lambda: upload(path("x.png"), sticker_format=enums.StickerFormat.VIDEO),
         [uploaded(603, "video/webm", "sticker.webm")]),
        ("upload format static", lambda: upload(path("a.tgs"), sticker_format=enums.StickerFormat.STATIC),
         [uploaded(604)]),
        ("upload bytes", lambda: upload(named("b.tgs")), [uploaded(605, "application/x-tgsticker", "b.tgs")]),
        ("upload url", lambda: upload("https://example.com/s.webp"), [uploaded(606)]),
        ("upload url animated", lambda: upload("https://example.com/a.tgs"), []),
        ("upload url video given", lambda: upload("https://example.com/s.png", sticker_format=enums.StickerFormat.VIDEO),
         []),
        ("upload user", lambda: upload(path("s.webp"), user_id=8), [uploaded(607)]),
        ("upload file id", lambda: upload(STICKER_ID), []),
        ("upload missing", lambda: upload(path("missing.webp")), []),
        ("upload not taken", lambda: upload(path("s.webp")), [r.MessageMediaEmpty()]),
        ("upload bot", as_bot(lambda: upload(path("s.webp"))), []),
        ("upload bot user", as_bot(lambda: upload(path("s.webp"), user_id=8)), [uploaded(608)]),
        ("replace file id", lambda: replace(STICKER_ID, DOCUMENT_ID, emoji="😀", keywords=["a,b", "c"],
                                            mask_position=mask), [sticker_set(masks=True)]),
        ("replace upload", lambda: replace(STICKER_ID, path("a.tgs")),
         [uploaded(620, "application/x-tgsticker", "a.tgs"), sticker_set()]),
        ("replace no emoji", lambda: replace(STICKER_ID, DOCUMENT_ID, emoji=""), []),
        ("replace bad old", lambda: replace(PHOTO_ID, DOCUMENT_ID), []),
        ("thumb none", lambda: thumbnail("set70"), [sticker_set()]),
        ("thumb file id", lambda: thumbnail("set70", STICKER_ID), [sticker_set()]),
        ("thumb animated", lambda: thumbnail("set70", path("a.tgs")),
         [uploaded(630, "application/x-tgsticker", "a.tgs"), sticker_set()]),
        ("thumb static user", lambda: thumbnail("set70", path("s.webp"), user_id=8), [uploaded(631), sticker_set()]),
        ("add file id", lambda: add("set70", STICKER_ID), [sticker_set()]),
        ("add photo file id", lambda: add("set70", PHOTO_ID, emoji="😀"), [sticker_set()]),
        ("add upload", lambda: add("set70", path("s.webp")), [sent(), DELETED, sticker_set()]),
        ("add upload user", lambda: add("set70", path("s.webp"), user_id=8, emoji="👍"),
         [sent(611, peer=8), DELETED, sticker_set()]),
        ("add bot file id", as_bot(lambda: add("set70", STICKER_ID)), []),
        ("add bot user", as_bot(lambda: add("set70", STICKER_ID, user_id=8)), [sticker_set()]),
        ("add bot upload", as_bot(lambda: add("set70", path("s.webp"))), []),
        ("create file id", lambda: create("Title", "set70", STICKER_ID), [sticker_set()]),
        ("create masks", lambda: create("Title", "set71", STICKER_ID, emoji="😀", masks=True),
         [sticker_set(71, masks=True)]),
        ("create user", lambda: create("Title", "set70", DOCUMENT_ID, user_id=8), [sticker_set()]),
        ("create upload", lambda: create("Title", "set70", path("s.webp")), [sent(), DELETED, sticker_set()]),
        ("create bot", as_bot(lambda: create("Title", "set70", STICKER_ID)), []),
        ("create bot user", as_bot(lambda: create("Title", "set70", STICKER_ID, user_id=8)), [sticker_set()]),
    ]

    def described(result):
        if isinstance(result, types.StickerSet):
            return {"set": [result.id, result.title, result.short_name, result.count, result.masks,
                            result.emojis]}
        return {"document": [result.file_id, result.file_unique_id, result.file_name, result.mime_type,
                             result.file_size]}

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

    OUT.write_text(json.dumps({"cases": out}, indent=1, ensure_ascii=False) + "\n")
    print(f"{len(out)} cases -> {OUT}")


if __name__ == "__main__":
    asyncio.run(main())
