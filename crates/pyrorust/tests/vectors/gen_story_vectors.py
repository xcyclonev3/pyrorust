#!/usr/bin/env python3
"""Golden requests of pyrofork's story methods (get_stories,
get_peer_stories, get_all_stories, get_stories_history,
get_story_album_stories, export_story_link, delete_stories) and of its
story updates: every request, the answers given to them and the stories
pyrofork reads, field by field.

pyrofork's Client runs offline: resolve_peer answers inputPeerSelf for
"me", inputPeerChannel(id, id // 100) for a channel -100<id> and
inputPeerUser(id, 7 * id) for a user id; client.me is the test client's
bot.

Where pyrofork fails (D134), the generator records what pyrorust does:
- StoryViews reads a `view_count` the raw views don't have (always None):
  the views' views_count is read.
- A skipped or deleted story of a channel asks get_chat for the bare
  channel id (a user's id) and, for an inputPeerChannel, reads a user_id it
  doesn't have: the channel's chat id is asked for.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_story_vectors.py
"""
import asyncio
import json
from io import BytesIO
from pathlib import Path

from pyrogram import Client, errors, raw, types, utils
from pyrogram.raw.core import TLObject

OUT = Path(__file__).resolve().parent / "pyrofork_stories.json"
BOT_ID = 5000000001
DATE = 1_700_000_000
CHANNEL = -1000000000400
r = raw.types

BOB = r.User(id=8, access_hash=56, first_name="Bob", username="bob")
CID = r.User(id=9, access_hash=63, first_name="Cid")
CHAN = r.Channel(id=400, access_hash=4, title="Stories", photo=r.ChatPhotoEmpty(), date=DATE, broadcast=True)
OTHER = r.Channel(id=500, access_hash=5, title="Other", photo=r.ChatPhotoEmpty(), date=DATE, megagroup=True)

# D134: the views' count, as pyrofork means to read it.
r.StoryViews.view_count = property(lambda v: v.views_count)


def raw_photo(id=11):
    return r.Photo(id=id, access_hash=id + 1, file_reference=b"ref", date=DATE,
                   sizes=[r.PhotoSize(type="x", w=800, h=600, size=1000)], dc_id=2)


def raw_document(id=21, *attributes, mime="video/mp4"):
    return r.Document(id=id, access_hash=id + 1, file_reference=b"vref", date=DATE, mime_type=mime, size=5000,
                      dc_id=2, attributes=list(attributes))


VIDEO = r.MessageMediaDocument(document=raw_document(
    21, r.DocumentAttributeVideo(duration=3.5, w=640, h=480, supports_streaming=True),
    r.DocumentAttributeFilename(file_name="v.mp4")), ttl_seconds=6)
ANIMATION = r.MessageMediaDocument(document=raw_document(
    23, r.DocumentAttributeAnimated(), r.DocumentAttributeVideo(duration=2, w=320, h=240)))
BARE_ANIMATION = r.MessageMediaDocument(document=raw_document(24, r.DocumentAttributeAnimated()))
FILE = r.MessageMediaDocument(document=raw_document(25, r.DocumentAttributeFilename(file_name="f.bin")))
MUSIC = raw_document(26, r.DocumentAttributeAudio(duration=120, performer="Band", title="Song"),
                     r.DocumentAttributeFilename(file_name="song.mp3"), mime="audio/mpeg")
BARE_MUSIC = raw_document(27, mime="audio/mpeg")
COORDS = r.MediaAreaCoordinates(x=10.5, y=20.25, w=30.0, h=40.0, rotation=5.0, radius=2.0)


def item(id=1, media=None, **kwargs):
    return r.StoryItem(id=id, date=DATE, expire_date=DATE + 86400,
                       media=media or r.MessageMediaPhoto(photo=raw_photo(), ttl_seconds=5), **kwargs)


FULL = item(1, pinned=True, public=True, close_friends=True, noforwards=True, edited=True, contacts=True,
            selected_contacts=True, caption="Hi there", entities=[r.MessageEntityBold(offset=0, length=2)],
            privacy=[r.PrivacyValueAllowUsers(users=[8, 9]), r.PrivacyValueAllowAll(),
                     r.PrivacyValueDisallowUsers(users=[10])],
            views=r.StoryViews(views_count=5, recent_viewers=[8, 9], forwards_count=1))
SKIPPED = r.StoryItemSkipped(id=2, date=DATE, expire_date=DATE + 100, close_friends=True)
DELETED = r.StoryItemDeleted(id=3)
CHANNEL_STORY = item(4, VIDEO, from_id=r.PeerChannel(channel_id=500),
                     fwd_from=r.StoryFwdHeader(from_peer=r.PeerChannel(channel_id=500), story_id=3, modified=True),
                     media_areas=[r.MediaAreaChannelPost(coordinates=COORDS, channel_id=500, msg_id=7),
                                  r.MediaAreaGeoPoint(coordinates=COORDS, geo=r.GeoPointEmpty())],
                     privacy=[r.PrivacyValueAllowCloseFriends()], music=MUSIC, views=r.StoryViews(views_count=0))
SELF_STORY = item(5, ANIMATION, from_id=r.PeerUser(user_id=9),
                  fwd_from=r.StoryFwdHeader(from_peer=r.PeerUser(user_id=8), from_name="Bob"),
                  privacy=[r.PrivacyValueAllowContacts(), r.PrivacyValueDisallowAll()], music=BARE_MUSIC)
NAMED_FORWARD = item(6, FILE, fwd_from=r.StoryFwdHeader(from_name="Someone"),
                     privacy=[r.PrivacyValueDisallowContacts()], media_areas=[])
BARE = item(7, BARE_ANIMATION, from_id=r.PeerChat(chat_id=600))
EMPTY_PHOTO = item(8, r.MessageMediaPhoto(), privacy=[r.PrivacyValueAllowChatParticipants(chats=[1])])
# Flags that differ from one another, no expiry date, two video attributes
# (the last one wins), entities sent empty and contacts only.
FLAGS = r.StoryItem(id=10, date=DATE, expire_date=0, noforwards=True, pinned=True, contacts=True, entities=[],
                    media=r.MessageMediaDocument(document=raw_document(
                        28, r.DocumentAttributeVideo(duration=1, w=10, h=20),
                        r.DocumentAttributeVideo(duration=2, w=30, h=40))),
                    privacy=[r.PrivacyValueAllowContacts()])
OPPOSITE = r.StoryItem(id=11, date=DATE, expire_date=DATE, edited=True, public=True, selected_contacts=True,
                       media=r.MessageMediaPhoto(photo=raw_photo()))
GEO = item(9, r.MessageMediaGeo(geo=r.GeoPointEmpty()), privacy=[r.PrivacyValueAllowBots()])


def stories(*items, count=None):
    return r.stories.Stories(count=len(items) if count is None else count, stories=list(items), chats=[CHAN, OTHER],
                             users=[BOB, CID])


def channel_full(id=400):
    return r.messages.ChatFull(full_chat=r.ChannelFull(
        id=id, about="", read_inbox_max_id=0, read_outbox_max_id=0, unread_count=0, chat_photo=r.PhotoEmpty(id=0),
        notify_settings=r.PeerNotifySettings(), bot_info=[], pts=1), chats=[CHAN if id == 400 else OTHER], users=[])


def vector(items):
    return (0x1CB5C415.to_bytes(4, "little") + len(items).to_bytes(4, "little") + b"".join(items)).hex()


def chats(chat=CHAN):
    return r.messages.Chats(chats=[chat])


def ts(d):
    return d and int(d.timestamp())


def user(u):
    return u and [u.id, u.first_name]


def chat(c):
    return c and [c.id, c.type.name, c.title]


def media(m):
    return m and [type(m).__name__, m.file_id, m.file_unique_id, getattr(m, "width", None),
                  getattr(m, "height", None), getattr(m, "duration", None), getattr(m, "file_name", None),
                  getattr(m, "ttl_seconds", None)]


def area(a):
    c = a and a.coordinates
    return a and [[c.x, c.y, c.width, c.height, c.rotation], chat(a.chat), a.message_id]


def story(s):
    kind = type(s).__name__
    if kind == "StoryDeleted":
        return [kind, s.id, user(s.from_user), chat(s.sender_chat)]
    if kind == "StorySkipped":
        return [kind, s.id, user(s.from_user), chat(s.sender_chat), ts(s.date), ts(s.expire_date),
                s.close_friends]
    f = s.forward_from
    m = s.music
    return [kind, s.id, user(s.from_user), chat(s.sender_chat), ts(s.date), ts(s.expire_date),
            s.media and s.media.name, s.has_protected_content, media(s.photo), media(s.video),
            media(s.animation), s.edited, s.pinned, s.public, s.close_friends, s.contacts, s.selected_contacts,
            s.caption, s.caption_entities and [[e.type.name, e.offset, e.length] for e in s.caption_entities],
            [s.views.view_count, s.views.recent_viewers], s.privacy and s.privacy.name,
            f and [user(f.user), f.sender_name, chat(f.chat), f.story_id, f.is_modified],
            s.allowed_users, s.denied_users, s.media_areas and [area(a) for a in s.media_areas],
            m and [m.file_id, m.duration, m.performer, m.title, m.file_name]]


def deviations(client):
    """D134: a skipped or deleted channel story asks for the channel's chat."""
    get_chat = client.get_chat

    async def channel_chat(chat_id):
        return await get_chat(utils.get_channel_id(chat_id) if 0 < chat_id < 1000000000 else chat_id)

    client.get_chat = channel_chat
    for kind in (types.StorySkipped, types.StoryDeleted):
        def patched(parse):
            async def _parse(c, story, peer):
                if isinstance(peer, r.InputPeerChannel):
                    peer = r.PeerChannel(channel_id=peer.channel_id)
                return await parse(c, story, peer)
            return staticmethod(_parse)
        kind._parse = patched(kind._parse)


async def main():
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    await client.storage.open()
    await client.storage.dc_id(2)
    await client.storage.user_id(BOT_ID)
    await client.storage.is_bot(True)
    client.me = types.User(id=BOT_ID, first_name="Test bot", is_bot=True)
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
        if isinstance(answer, errors.RPCError):
            answers.append(f"error:{answer.CODE}:{answer.ID}")
            raise answer
        if isinstance(answer, list) and answer and isinstance(answer[0], int):
            answers.append(vector([i.to_bytes(4, "little", signed=True) for i in answer]))
            return answer
        if isinstance(answer, list):
            answers.append(vector([u.write() for u in answer]))
            return [TLObject.read(BytesIO(u.write())) for u in answer]
        answers.append(answer.write().hex())
        return TLObject.read(BytesIO(answer.write()))

    client.resolve_peer = resolve_peer
    client.invoke = invoke

    deviations(client)

    async def collect(gen):
        return [x async for x in gen]

    async def one(x):
        x = await x
        return [] if x is None else [x]

    updates = {}

    def update(name, peer, story):
        updates[name] = r.UpdateStory(peer=peer, story=story).write().hex()
        return name, lambda: one(types.Story._parse(client, story, peer))

    error = errors.BadRequest("STORY_ID_INVALID")
    error.CODE, error.ID = 400, "STORY_ID_INVALID"
    cases = [
        ("user stories", lambda: client.get_stories(8, [1, 2, 3]),
         [stories(FULL, SKIPPED, DELETED), [BOB], [BOB], [BOB]]),
        ("one story", lambda: one(client.get_stories(8, 1)), [stories(FULL), [BOB]]),
        ("no story", lambda: one(client.get_stories(8, 1)), [stories()]),
        ("channel stories", lambda: client.get_stories(CHANNEL, (4, 2, 3)),
         [stories(CHANNEL_STORY, SKIPPED, DELETED), chats(), chats(OTHER), channel_full(500), chats(OTHER),
          channel_full(), channel_full()]),
        ("more stories", lambda: client.get_stories(9, [6, 7, 8, 9]),
         [stories(NAMED_FORWARD, BARE, EMPTY_PHOTO, GEO), [CID], [CID], chats(OTHER), [CID], [CID]]),
        ("flags", lambda: client.get_stories(8, [10, 11]), [stories(FLAGS, OPPOSITE), [BOB], [BOB]]),
        ("my story", lambda: client.get_stories("me", [11]), [stories(OPPOSITE)]),
        ("history", lambda: collect(client.get_stories_history()), [stories(SELF_STORY, SKIPPED, DELETED), [CID], [BOB]]),
        ("history of a chat", lambda: collect(client.get_stories_history(8, limit=5, offset_id=3)),
         [stories(DELETED), [BOB]]),
        ("peer stories", lambda: collect(client.get_peer_stories(8)),
         [r.stories.PeerStories(stories=r.PeerStories(peer=r.PeerUser(user_id=8), stories=[FULL], max_read_id=1),
                                chats=[], users=[BOB]), [BOB]]),
        ("all stories", lambda: collect(client.get_all_stories()),
         [r.stories.AllStories(count=2, state="s", peer_stories=[
             r.PeerStories(peer=r.PeerUser(user_id=8), stories=[FULL, DELETED]),
             r.PeerStories(peer=r.PeerChannel(channel_id=400), stories=[CHANNEL_STORY, SKIPPED])],
             chats=[CHAN], users=[BOB], stealth_mode=r.StoriesStealthMode()),
          [BOB], [BOB], chats(), chats(OTHER), channel_full(500), chats(OTHER), channel_full()]),
        ("album", lambda: collect(client.get_story_album_stories(8, 2, limit=-3, offset=1)),
         [stories(FULL, DELETED, count=10), [BOB], [BOB], stories(FULL, FULL, count=10), [BOB]]),
        ("album to the end", lambda: collect(client.get_story_album_stories(8, 2)),
         [stories(FULL, DELETED, count=2), [BOB], [BOB]]),
        ("album empty", lambda: collect(client.get_story_album_stories(CHANNEL, 3, offset=4)), [stories(count=9)]),
        ("export link", lambda: client.export_story_link(8, 5),
         [r.ExportedStoryLink(link="https://t.me/bob/s/5")]),
        ("delete", lambda: client.delete_stories([1, 2], 8), [[1, 2]]),
        ("delete one of mine", lambda: client.delete_stories(3), [[3]]),
        ("delete fails", lambda: client.delete_stories(4, CHANNEL), [error]),
        (*update("update", r.PeerUser(user_id=8), FULL), [[BOB]]),
        (*update("update of a channel", r.PeerChannel(channel_id=400), SKIPPED), [channel_full()]),
        (*update("update deleted", r.PeerUser(user_id=9), DELETED), [[CID]]),
    ]

    out = []
    for name, call, answer_queue in cases:
        captured.clear()
        answers.clear()
        queue[:] = answer_queue
        case = {"case": name}
        if name in updates:
            case["update"] = updates[name]
        result = await call()
        if isinstance(result, list):
            case["stories"] = [story(s) for s in result]
        elif isinstance(result, types.ExportedStoryLink):
            case["value"] = result.link
        else:
            case["value"] = result
        assert not queue, name
        case["requests"] = [q.write().hex() for q in captured]
        case["answers"] = list(answers)
        out.append(case)

    OUT.write_text(json.dumps({"cases": out}, indent=1, ensure_ascii=False) + "\n")
    print(f"{len(out)} cases -> {OUT}")


if __name__ == "__main__":
    asyncio.run(main())
