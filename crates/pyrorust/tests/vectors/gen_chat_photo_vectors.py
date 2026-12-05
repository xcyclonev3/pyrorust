#!/usr/bin/env python3
"""Golden requests of pyrofork's get_chat_photos, get_chat_photos_count and
set_profile_photo (custom emoji photos): every request, the answers given
to them and what pyrofork returns.

pyrofork's Client runs offline as a user: resolve_peer answers
inputPeerChannel(400, 4) for -1000000000400 and inputPeerUser(id, 7 * id) for
a user id. A video's file name has a random number: only its start is kept.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_chat_photo_vectors.py
"""
import asyncio
import json
from io import BytesIO
from pathlib import Path

from pyrogram import Client, raw, types
from pyrogram.raw.core import TLObject

OUT = Path(__file__).resolve().parent / "pyrofork_chat_photos.json"
ME_ID = 5000000001
DATE = 1_700_000_000
CHANNEL = -1000000000400
r = raw.types

SUPER = r.Channel(id=400, access_hash=4, title="Super", photo=r.ChatPhotoEmpty(), date=DATE, megagroup=True)


def photo(photo_id, video=False):
    return r.Photo(id=photo_id, access_hash=photo_id * 3, file_reference=b"fr", date=DATE + photo_id, dc_id=2,
                   sizes=[r.PhotoSize(type="a", w=160, h=160, size=100),
                          r.PhotoSize(type="c", w=640, h=640, size=1000 + photo_id)],
                   video_sizes=[r.VideoSize(type="v", w=800, h=800, size=9000),
                                r.VideoSize(type="u", w=640, h=640, size=5000)] if video else None)


def full(chat_photo):
    return r.messages.ChatFull(full_chat=r.ChannelFull(
        id=400, about="", read_inbox_max_id=0, read_outbox_max_id=0, unread_count=0, chat_photo=chat_photo,
        notify_settings=r.PeerNotifySettings(), bot_info=[], pts=1), chats=[SUPER], users=[])


def photo_messages(*photos):
    return r.messages.ChannelMessages(pts=1, count=len(photos), topics=[], chats=[SUPER], users=[], messages=[
        r.MessageService(id=100 - i, peer_id=r.PeerChannel(channel_id=400), date=DATE,
                         action=r.MessageActionChatEditPhoto(photo=p)) for i, p in enumerate(photos)])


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
        if isinstance(answer, list):
            data = b"".join([bytes.fromhex("15c4b51c"), len(answer).to_bytes(4, "little")]
                            + [a.write() for a in answer])
            answers.append(data.hex())
            return answer
        answers.append(answer.write().hex())
        return TLObject.read(BytesIO(answer.write()))

    client.resolve_peer = resolve_peer
    client.invoke = invoke

    async def listed(chat_id, limit=0):
        return [p async for p in client.get_chat_photos(chat_id, limit)]

    no_photos = r.photos.Photos(photos=[], users=[])
    cases = [
        ("user", lambda: listed(8), [r.photos.PhotosSlice(count=3, photos=[photo(1, True), photo(2)], users=[]),
                                     no_photos]),
        ("user limit", lambda: listed(8, 2), [r.photos.Photos(photos=[photo(1, True), photo(2)], users=[])]),
        ("user pages", lambda: listed(9, 150), [r.photos.PhotosSlice(count=2, photos=[photo(3)], users=[]),
                                                r.photos.PhotosSlice(count=2, photos=[photo(4)], users=[]),
                                                no_photos]),
        ("channel", lambda: listed(CHANNEL, 5), [full(photo(10, True)), photo_messages(photo(11), photo(12))]),
        ("channel current first", lambda: listed(CHANNEL, 5), [full(photo(11)), photo_messages(photo(11), photo(12))]),
        ("channel no limit", lambda: listed(CHANNEL), [full(photo(10, True)), photo_messages(photo(11))]),
        ("channel current only", lambda: listed(CHANNEL, 3), [full(photo(10, True)), photo_messages()]),
        ("channel none", lambda: listed(CHANNEL, 3), [full(r.PhotoEmpty(id=0)), photo_messages()]),
        ("count channel", lambda: client.get_chat_photos_count(CHANNEL), [[r.messages.SearchCounter(
            filter=r.InputMessagesFilterChatPhotos(), count=7)]]),
        ("count user slice", lambda: client.get_chat_photos_count(8), [r.photos.PhotosSlice(
            count=12, photos=[photo(1)], users=[])]),
        ("count user", lambda: client.get_chat_photos_count(8), [r.photos.Photos(photos=[photo(1)], users=[])]),
        ("emoji", lambda: client.set_profile_photo(emoji=55), [r.photos.Photo(photo=photo(5), users=[])]),
        ("emoji background", lambda: client.set_profile_photo(emoji=55, emoji_background=0x112233),
         [r.photos.Photo(photo=photo(5), users=[])]),
        ("emoji backgrounds", lambda: client.set_profile_photo(emoji=56, emoji_background=[1, 2, 3]),
         [r.photos.Photo(photo=photo(5), users=[])]),
        ("nothing", lambda: client.set_profile_photo(emoji=0), [r.photos.Photo(photo=photo(5), users=[])]),
    ]

    def item(p):
        if isinstance(p, types.Photo):
            return ["PHOTO", p.file_id, p.file_unique_id, p.width, p.height, p.file_size,
                    int(p.date.timestamp())]
        name = p.file_name
        return ["ANIMATION", p.file_id, p.file_unique_id, p.width, p.height, p.file_size, int(p.date.timestamp()),
                name[:name.rindex("_") + 1], name[-4:], p.mime_type]

    def described(result):
        if isinstance(result, bool):
            return {"value": result}
        if isinstance(result, int):
            return {"count": result}
        return {"photos": [item(p) for p in result]}

    out = []
    for name, call, answer_queue in cases:
        captured.clear()
        answers.clear()
        queue[:] = answer_queue
        case = {"case": name}
        case.update(described(await call()))
        assert not queue, name
        case["requests"] = [q.write().hex() for q in captured]
        case["answers"] = list(answers)
        out.append(case)

    OUT.write_text(json.dumps({"cases": out}, indent=1) + "\n")
    print(f"{len(out)} cases -> {OUT}")


if __name__ == "__main__":
    asyncio.run(main())
