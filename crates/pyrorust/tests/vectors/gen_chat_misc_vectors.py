#!/usr/bin/env python3
"""Golden requests of pyrofork's set_chat_photo, get_guard_bot_web_app_url,
process_chat_protected_content_disable_request and
get_chat_share_theme_backdrops: every request in order, the answers given to
them and what pyrofork returns or raises.

pyrofork's Client runs offline as a bot: -1001234567890 is the supergroup
inputPeerChannel(1234567890, 99), -45 the basic group inputPeerChat(45),
users are inputPeerUser(id, 7 * id), save_file answers a fixed inputFile
(id 2 for clip.mp4, else 1; name "f").

    .venv/bin/python crates/pyrorust/tests/vectors/gen_chat_misc_vectors.py
"""
import asyncio
import json
import os
import tempfile
from io import BytesIO
from pathlib import Path

from pyrogram import Client, raw, types
from pyrogram.file_id import FileId, FileType, ThumbnailSource
from pyrogram.raw.core import TLObject

OUT = Path(__file__).resolve().parent / "pyrofork_chat_misc.json"
ME_ID = 5000000001
SUPERGROUP = -1001234567890
GROUP = -45
PHOTO_FILE_ID = FileId(
    file_type=FileType.PHOTO, dc_id=2, file_reference=b"ref", media_id=111, access_hash=222,
    volume_id=0, thumbnail_source=ThumbnailSource.THUMBNAIL,
    thumbnail_file_type=FileType.PHOTO, thumbnail_size="y", local_id=0,
).encode()
VIDEO_FILE_ID = FileId(file_type=FileType.VIDEO, dc_id=2, file_reference=b"v", media_id=333, access_hash=444).encode()
r = raw.types
CHANNEL = r.Channel(id=1234567890, access_hash=99, title="Group", photo=r.ChatPhotoEmpty(), date=0, megagroup=True)


def updates(*items, chats=()):
    return r.Updates(updates=list(items), users=[], chats=list(chats), date=1, seq=0)


def edited_photo(msg_id):
    return r.UpdateNewChannelMessage(message=r.MessageService(
        id=msg_id, peer_id=r.PeerChannel(channel_id=1234567890), date=1700000000, out=True,
        action=r.MessageActionChatEditPhoto(photo=r.Photo(
            id=5, access_hash=6, file_reference=b"p", date=1, dc_id=2,
            sizes=[r.PhotoSize(type="a", w=160, h=160, size=10)]))), pts=1, pts_count=1)


async def main():
    workdir = Path(tempfile.mkdtemp())
    for name in ("photo.jpg", "clip.mp4"):
        (workdir / name).write_bytes(b"x")

    def p(name):
        return str(workdir / name)

    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    await client.storage.open()
    await client.storage.dc_id(2)
    await client.storage.user_id(ME_ID)
    await client.storage.is_bot(True)
    client.me = types.User(id=ME_ID, is_bot=True, first_name="Test bot")
    captured, answers, queue = [], [], []

    async def resolve_peer(peer_id):
        if peer_id == SUPERGROUP:
            return r.InputPeerChannel(channel_id=1234567890, access_hash=99)
        if peer_id == GROUP:
            return r.InputPeerChat(chat_id=45)
        return r.InputPeerUser(user_id=peer_id, access_hash=7 * peer_id)

    async def save_file(path, file_id=None, file_part=0, progress=None, progress_args=()):
        name = os.path.basename(getattr(path, "name", None) or str(path))
        return r.InputFile(id=2 if name == "clip.mp4" else 1, parts=1, name="f", md5_checksum="")

    async def invoke(query, *args, **kwargs):
        captured.append(query)
        answer = queue.pop(0)
        if isinstance(answer, bool):
            answers.append("b5757299" if answer else "379779bc")
            return answer
        answers.append(answer.write().hex())
        return TLObject.read(BytesIO(answer.write()))

    client.resolve_peer = resolve_peer
    client.save_file = save_file
    client.invoke = invoke
    photo = client.set_chat_photo

    cases = [
        ("photo", lambda: photo(SUPERGROUP, photo=p("photo.jpg")), [updates(edited_photo(30), chats=[CHANNEL])]),
        ("photo in a group", lambda: photo(GROUP, photo=p("photo.jpg"), video_start_ts=1.5), [updates()]),
        ("photo id", lambda: photo(SUPERGROUP, photo=PHOTO_FILE_ID), [updates()]),
        ("video id as photo", lambda: photo(SUPERGROUP, photo=VIDEO_FILE_ID), []),
        ("photo and video", lambda: photo(SUPERGROUP, photo=p("photo.jpg"), video=p("clip.mp4")), [updates()]),
        ("video", lambda: photo(SUPERGROUP, video=p("clip.mp4"), video_start_ts=2.25), [updates()]),
        ("video id", lambda: photo(SUPERGROUP, video=VIDEO_FILE_ID), []),
        ("emoji", lambda: photo(SUPERGROUP, emoji=5368324170671202286), [updates()]),
        ("emoji background", lambda: photo(GROUP, emoji=7, emoji_background=0x123456), [updates()]),
        ("emoji gradient", lambda: photo(SUPERGROUP, emoji=7, emoji_background=[1, 2, 3, 4]), [updates()]),
        ("nothing", lambda: photo(SUPERGROUP), []),
        ("user", lambda: photo(7, emoji=7), []),
        ("guard url", lambda: client.get_guard_bot_web_app_url(12), [r.WebViewResultUrl(url="https://g.org/a")]),
        ("guard url theme", lambda: client.get_guard_bot_web_app_url(
            -5, platform="android", theme_params={"text_color": "#000000", "bg_color": "#ffffff",
                                                  "é😀\n\"\\\t\x01": "\u2028"}),
         [r.WebViewResultUrl(url="https://g.org/b", fullsize=True, query_id=4)]),
        ("guard url empty theme", lambda: client.get_guard_bot_web_app_url(1, theme_params={}),
         [r.WebViewResultUrl(url="https://g.org/c")]),
        ("approve", lambda: client.process_chat_protected_content_disable_request(SUPERGROUP, 77, True), [updates()]),
        ("decline", lambda: client.process_chat_protected_content_disable_request(GROUP, 78, False), [updates()]),
        ("backdrops", lambda: client.get_chat_share_theme_backdrops(), [r.ShareThemeBackdrops(hash=3, backdrops=[
            r.ShareThemeBackdropOption(backdrop_id=1, name="Sea", center_color=0x112233, edge_color=0x445566,
                                       pattern_color=0x778899, text_color=0xFFFFFF),
            r.ShareThemeBackdropOption(backdrop_id=2, name="Sun", center_color=1, edge_color=2, pattern_color=3,
                                       text_color=4)])]),
        ("backdrops not modified", lambda: client.get_chat_share_theme_backdrops(),
         [r.ShareThemeBackdropsNotModified()]),
    ]

    def described(result):
        if isinstance(result, bool):
            return {"value": result}
        if isinstance(result, str):
            return {"url": result}
        if isinstance(result, types.Message):
            return {"message": [result.id, result.chat.id, result.service.name if result.service else None]}
        return {"backdrops": [[b.id, b.name, b.center_color, b.edge_color, b.pattern_color, b.text_color]
                              for b in result]}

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
