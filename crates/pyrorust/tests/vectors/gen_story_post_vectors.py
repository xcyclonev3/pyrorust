#!/usr/bin/env python3
"""Golden requests of pyrofork's send_story, edit_story and forward_story:
every request, the answers given to them and the story pyrofork reads from
the answer, field by field (gen_story_vectors.py's description).

pyrofork's Client runs offline as gen_story_vectors.py's. Uploads are left
out (their file ids are random): tests/story_posts.rs checks them field by
field. Where pyrofork fails (D135), the generator records what pyrorust
does:
- send_story with a video file id downloads the video and uploads it again
  under a random name: the file id is sent, as edit_story does.
- edit_story with allowed or denied users and no privacy appends them to
  rules it doesn't have (AttributeError): the rules are the users'.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_story_post_vectors.py
"""
import asyncio
import json
import sys
from io import BytesIO
from pathlib import Path

from pyrogram import Client, enums, raw, types, utils
from pyrogram.file_id import FileId, FileType, ThumbnailSource
from pyrogram.raw.core import TLObject

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gen_story_vectors as g  # noqa: E402

OUT = Path(__file__).resolve().parent / "pyrofork_story_posts.json"
r = raw.types

PHOTO_ID = FileId(
    file_type=FileType.PHOTO, dc_id=2, file_reference=b"ref", media_id=111, access_hash=222,
    volume_id=0, thumbnail_source=ThumbnailSource.THUMBNAIL,
    thumbnail_file_type=FileType.PHOTO, thumbnail_size="y", local_id=0,
).encode()
VIDEO_ID = FileId(file_type=FileType.VIDEO, dc_id=4, file_reference=b"vref", media_id=333, access_hash=444).encode()
AUDIO_ID = FileId(file_type=FileType.AUDIO, dc_id=2, file_reference=b"a", media_id=777, access_hash=888).encode()
ANIMATION_ID = FileId(file_type=FileType.ANIMATION, dc_id=2, file_reference=b"g", media_id=999,
                      access_hash=1000).encode()


def posted(story=g.FULL, peer=r.PeerUser(user_id=8)):
    return r.Updates(updates=[r.UpdateStory(peer=peer, story=story)], users=[g.BOB], chats=[g.CHAN], date=g.DATE,
                     seq=0)


async def main():
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    await client.storage.open()
    await client.storage.dc_id(2)
    await client.storage.user_id(g.BOT_ID)
    await client.storage.is_bot(True)
    client.me = types.User(id=g.BOT_ID, first_name="Test bot", is_bot=True)
    captured, answers, queue = [], [], []

    async def resolve_peer(peer_id):
        if peer_id in ("me", "self"):
            return r.InputPeerSelf()
        peer_id = int(peer_id)
        if peer_id <= -1000000000000:
            channel_id = -peer_id - 1000000000000
            return r.InputPeerChannel(channel_id=channel_id, access_hash=channel_id // 100)
        return r.InputPeerUser(user_id=peer_id, access_hash=7 * peer_id)

    async def invoke(query, *args, **kwargs):
        captured.append(query)
        answer = queue.pop(0)
        if isinstance(answer, list):
            answers.append(g.vector([u.write() for u in answer]))
            return [TLObject.read(BytesIO(u.write())) for u in answer]
        answers.append(answer.write().hex())
        return TLObject.read(BytesIO(answer.write()))

    client.resolve_peer = resolve_peer
    client.invoke = invoke
    client.rnd_id = lambda: 0
    g.deviations(client)

    # D135: a video file id is sent as it is, not downloaded and uploaded.
    async def download_media(media, in_memory=False):
        return media

    async def upload_video(file_name, video):
        return utils.get_input_media_from_file_id(video, FileType.VIDEO)

    client.download_media = download_media
    client._upload_video = upload_video

    privacy = enums.StoriesPrivacyRules
    coords = types.MediaAreaCoordinates
    area = types.InputMediaAreaChannelPost
    cases = [
        ("photo file id", lambda: client.send_story(photo=PHOTO_ID), [posted(), [g.BOB]]),
        ("photo url", lambda: client.send_story(8, photo="https://example.com/p.jpg", caption="Hi"),
         [posted(), [g.BOB]]),
        ("video url", lambda: client.send_story(g.CHANNEL, video="https://example.com/v.mp4"),
         [posted(peer=r.PeerChannel(channel_id=400)), g.chats()]),
        ("everything", lambda: client.send_story(
            g.CHANNEL, privacy=privacy.CLOSE_FRIENDS, allowed_users=[8, 9], denied_users=[10], photo=PHOTO_ID,
            pinned=True, protect_content=True, caption="**Hi** there", period=86400,
            media_areas=[area(coords(x=10.5, y=20.25, width=30.0, height=40.0, rotation=5.0), g.CHANNEL, 7),
                         area(coords(), -1000000000500, 8)],
            music=AUDIO_ID), [posted(), [g.BOB]]),
        ("entities", lambda: client.send_story(photo=PHOTO_ID, caption="Hi there", privacy=privacy.CONTACTS,
                                               caption_entities=[types.MessageEntity(
                                                   type=enums.MessageEntityType.ITALIC, offset=0, length=2)]),
         [posted(), [g.BOB]]),
        ("privacy", lambda: client.send_story(photo=PHOTO_ID, privacy=privacy.NO_CONTACTS, denied_users=[9]),
         [posted(), [g.BOB]]),
        ("private", lambda: client.send_story(photo=PHOTO_ID, privacy=privacy.PRIVATE, pinned=False),
         [posted(), [g.BOB]]),
        ("forward", lambda: client.forward_story(g.CHANNEL, 5), [posted(), [g.BOB]]),
        ("forward with caption", lambda: client.forward_story(
            8, 6, 9, privacy=privacy.CONTACTS, caption="Mine", pinned=True, protect_content=True, period=3600),
         [posted(), [g.BOB]]),
        ("forward over media", lambda: client.send_story(photo=PHOTO_ID, forward_from_chat_id=8,
                                                         forward_from_story_id=2), [posted(), [g.BOB]]),
        ("photo and video", lambda: client.send_story(photo=PHOTO_ID, video=VIDEO_ID), [posted(), [g.BOB]]),
        ("entities without caption", lambda: client.send_story(photo=PHOTO_ID, caption_entities=[types.MessageEntity(
            type=enums.MessageEntityType.BOLD, offset=0, length=1)]), [posted(), [g.BOB]]),
        ("music not audio", lambda: client.send_story(photo=PHOTO_ID, music=VIDEO_ID), []),
        ("nothing", lambda: client.send_story(8), []),
        ("forward without story", lambda: client.send_story(8, forward_from_chat_id=9), []),
        ("video file id", lambda: client.send_story(video=VIDEO_ID, file_name="v.mp4"), [posted(), [g.BOB]]),
        ("edit caption", lambda: client.edit_story(5, caption="New **caption**"), [posted(), [g.BOB]]),
        ("edit empty caption", lambda: client.edit_story(5, 8, caption=""), [posted(), [g.BOB]]),
        ("edit privacy", lambda: client.edit_story(5, privacy=privacy.CONTACTS, allowed_users=[8], denied_users=[9]),
         [posted(), [g.BOB]]),
        ("edit animation", lambda: client.edit_story(5, animation=ANIMATION_ID, photo=PHOTO_ID),
         [posted(), [g.BOB]]),
        ("edit animation url", lambda: client.edit_story(5, animation="https://example.com/a.mp4"),
         [posted(), [g.BOB]]),
        ("edit photo url", lambda: client.edit_story(5, photo="https://example.com/p.jpg", video=VIDEO_ID),
         [posted(), [g.BOB]]),
        ("edit video", lambda: client.edit_story(5, g.CHANNEL, video=VIDEO_ID, music=AUDIO_ID,
                                                 media_areas=[area(coords(x=1.0), -1000000000500, 2)]),
         [posted(g.DELETED, r.PeerChannel(channel_id=400)), g.channel_full()]),
        ("edit video url", lambda: client.edit_story(5, video="https://example.com/v.mp4", media_areas=[]),
         [posted(), [g.BOB]]),
        ("edit nothing", lambda: client.edit_story(5), [posted(), [g.BOB]]),
    ]

    out = []
    for name, call, answer_queue in cases:
        captured.clear()
        answers.clear()
        queue[:] = answer_queue
        case = {"case": name}
        try:
            case["story"] = g.story(await call())
        except ValueError as e:
            case["error"] = type(e).__name__
        assert not queue, name
        case["requests"] = [q.write().hex() for q in captured]
        case["answers"] = list(answers)
        out.append(case)

    file_ids = {"photo": PHOTO_ID, "video": VIDEO_ID, "audio": AUDIO_ID, "animation": ANIMATION_ID}
    OUT.write_text(json.dumps({"file_ids": file_ids, "cases": out}, indent=1, ensure_ascii=False) + "\n")
    print(f"{len(out)} cases -> {OUT}")


if __name__ == "__main__":
    asyncio.run(main())
