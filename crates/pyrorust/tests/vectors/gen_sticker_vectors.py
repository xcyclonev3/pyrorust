#!/usr/bin/env python3
"""Golden requests of pyrofork's sticker set methods that take stickers by
file id (no upload): every request, the answers given to them and what
pyrofork returns or raises.

pyrofork's Client runs offline as a user: resolve_peer answers
inputPeerChannel(400, 4) for -1000000000400 and inputPeerUser(id, 7 * id) for
anything else.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_sticker_vectors.py
"""
import asyncio
import json
from io import BytesIO
from pathlib import Path

from pyrogram import Client, enums, errors, raw, types
from pyrogram.file_id import FileId, FileType
from pyrogram.raw.core import TLObject

OUT = Path(__file__).resolve().parent / "pyrofork_stickers.json"
ME_ID = 5000000001
DATE = 1_700_000_000
CHANNEL = -1000000000400
r = raw.types

STICKER_ID = FileId(file_type=FileType.STICKER, dc_id=2, media_id=300, access_hash=900, file_reference=b"fr").encode()
DOCUMENT_ID = FileId(file_type=FileType.DOCUMENT, dc_id=2, media_id=301, access_hash=903, file_reference=b"").encode()


def photo_file_id():
    from pyrogram.file_id import ThumbnailSource
    return FileId(file_type=FileType.PHOTO, dc_id=2, media_id=302, access_hash=906, file_reference=b"fr",
                  volume_id=0, thumbnail_source=ThumbnailSource.THUMBNAIL, thumbnail_file_type=FileType.PHOTO,
                  thumbnail_size="x", local_id=0).encode()


def sticker_set(set_id=70, masks=False, emojis=False, count=3):
    return r.StickerSet(id=set_id, access_hash=set_id * 5, title=f"Set {set_id}", short_name=f"set{set_id}",
                        count=count, hash=0, masks=masks, emojis=emojis)


def answer(**kwargs):
    return r.messages.StickerSet(set=sticker_set(**kwargs), packs=[], keywords=[], documents=[])


def document(doc_id, mime, *attributes):
    return r.Document(id=doc_id, access_hash=doc_id * 3, file_reference=b"fr", date=DATE, mime_type=mime,
                      size=1234, dc_id=2, attributes=list(attributes))


ICONS_SET = r.StickerSet(id=90, access_hash=91, title="Topic icons", short_name="TopicIcons", count=2, hash=0,
                         emojis=True)
ICON_REF = r.InputStickerSetID(id=90, access_hash=91)
ICONS = r.messages.StickerSet(set=ICONS_SET, packs=[], keywords=[], documents=[
    document(500, "application/x-tgsticker", r.DocumentAttributeImageSize(w=100, h=100),
             r.DocumentAttributeCustomEmoji(alt="📰", stickerset=ICON_REF)),
    document(501, "application/x-tgsticker",
             r.DocumentAttributeCustomEmoji(alt="💡", stickerset=ICON_REF, text_color=True),
             r.DocumentAttributeFilename(file_name="i.tgs")),
    document(502, "image/webp", r.DocumentAttributeSticker(alt="🔥", stickerset=ICON_REF)),
])


async def main():
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    await client.storage.open()
    await client.storage.dc_id(2)
    await client.storage.user_id(ME_ID)
    await client.storage.is_bot(False)
    client.me = types.User(id=ME_ID, first_name="Me")
    captured, answers, queue = [], [], []

    async def resolve_peer(peer_id):
        if peer_id == CHANNEL:
            return r.InputPeerChannel(channel_id=400, access_hash=4)
        return r.InputPeerUser(user_id=peer_id, access_hash=7 * peer_id)

    async def invoke(query, *args, **kwargs):
        captured.append(query)
        answer = queue.pop(0)
        if isinstance(answer, errors.RPCError):
            answers.append(f"error:{answer.CODE}:{answer.ID}")
            raise answer
        if isinstance(answer, bool):
            answers.append("b5757299" if answer else "379779bc")
            return answer
        answers.append(answer.write().hex())
        return TLObject.read(BytesIO(answer.write()))

    client.resolve_peer = resolve_peer
    client.invoke = invoke
    mask = types.MaskPosition(point=enums.MaskPoint.EYES, x_shift=0.5, y_shift=-1.0, scale=2.0)

    cases = [
        ("get set", lambda: client.get_sticker_set("set70"), [answer()]),
        ("get set masks", lambda: client.get_sticker_set("set71"), [answer(set_id=71, masks=True, count=0)]),
        ("get set emojis", lambda: client.get_sticker_set("set72"), [answer(set_id=72, emojis=True)]),
        ("delete set", lambda: client.delete_sticker_set("set70"), [True]),
        ("delete set false", lambda: client.delete_sticker_set("set70"), [False]),
        ("icon stickers", lambda: client.get_forum_topic_icon_stickers(), [ICONS]),
        ("chat set", lambda: client.set_chat_sticker_set(CHANNEL, "set70"), [True]),
        ("chat set not supergroup", lambda: client.set_chat_sticker_set(8, "set70"), []),
        ("delete chat set", lambda: client.delete_chat_sticker_set(CHANNEL), [True]),
        ("delete chat set not supergroup", lambda: client.delete_chat_sticker_set(8), []),
        ("title", lambda: client.set_sticker_set_title("set70", "New title"), [answer()]),
        ("emoji list", lambda: client.set_sticker_emoji_list(STICKER_ID, ["😀", "👍"]), [answer()]),
        ("emoji list document", lambda: client.set_sticker_emoji_list(DOCUMENT_ID, ["😀"]), [answer()]),
        ("emoji list empty", lambda: client.set_sticker_emoji_list(STICKER_ID, []), []),
        ("emoji list empty strings", lambda: client.set_sticker_emoji_list(STICKER_ID, ["", ""]), []),
        ("emoji list photo", lambda: client.set_sticker_emoji_list(photo_file_id(), ["😀"]), []),
        ("emoji list bad id", lambda: client.set_sticker_emoji_list("nope", ["😀"]), []),
        ("keywords", lambda: client.set_sticker_keywords(STICKER_ID, ["a,b", "c\nd", "e"]), [answer()]),
        ("keywords none", lambda: client.set_sticker_keywords(STICKER_ID), [answer()]),
        ("position", lambda: client.set_sticker_position_in_set(STICKER_ID, 3), [answer()]),
        ("position zero", lambda: client.set_sticker_position_in_set(STICKER_ID, 0), [answer()]),
        ("position negative", lambda: client.set_sticker_position_in_set(STICKER_ID, -1), []),
        ("delete from set", lambda: client.delete_sticker_from_set(STICKER_ID), [answer(count=2)]),
        ("custom emoji thumb", lambda: client.set_custom_emoji_sticker_set_thumbnail("set72", 77),
         [answer(set_id=72, emojis=True)]),
        ("custom emoji thumb none", lambda: client.set_custom_emoji_sticker_set_thumbnail("set72"),
         [answer(set_id=72, emojis=True)]),
        ("mask position", lambda: client.set_sticker_mask_position(STICKER_ID, mask), [answer(masks=True)]),
        ("mask position none", lambda: client.set_sticker_mask_position(STICKER_ID), [answer(masks=True)]),
        ("error", lambda: client.get_sticker_set("gone"), [errors.StickersetInvalid()]),
    ]

    def sticker(s):
        return [s.file_id, s.file_unique_id, s.width, s.height, s.is_animated, s.is_video, s.emoji,
                s.custom_emoji_id, s.needs_repainting, s.file_name, s.file_size, s.mime_type]

    def described(result):
        if isinstance(result, bool):
            return {"value": result}
        if isinstance(result, types.StickerSet):
            return {"set": [result.id, result.title, result.short_name, result.count, result.masks,
                            result.emojis]}
        return {"stickers": [sticker(s) for s in result]}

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
        except errors.RPCError as e:
            case["error"] = e.ID
        assert not queue, name
        case["requests"] = [q.write().hex() for q in captured]
        case["answers"] = list(answers)
        out.append(case)

    OUT.write_text(json.dumps({"cases": out}, indent=1) + "\n")
    print(f"{len(out)} cases -> {OUT}")


if __name__ == "__main__":
    asyncio.run(main())
