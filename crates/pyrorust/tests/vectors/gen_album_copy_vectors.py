#!/usr/bin/env python3
"""Golden copies of albums, the copy_media_group scenarios of pyrofork
tests/test_feature_media.py: every kind of formatting of an original
caption, its UTF-16 offsets, text mentions known, unreachable (refused,
missing from the answer) or asked for at once, errors that are not hidden,
original captions not parsed, new captions replacing them and following the
parse mode, and the caption position. pyrofork's real Client.invoke,
resolve_peer and storage, with only Session.send answering as Telegram
would: the album from channels.getMessages, users.getUsers as each case
says, and empty updates for messages.sendMultiMedia. Every request (random
ids set to 0), every answer (an error as [code, message]) and the outcome.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_album_copy_vectors.py
"""
import asyncio
import json
import logging
from io import BytesIO
from pathlib import Path

import pyrogram
from pyrogram import enums, errors, raw, types
from pyrogram.raw.core import TLObject
from pyrogram.session import Session

logging.disable(logging.CRITICAL)

OUT = Path(__file__).resolve().parent / "pyrofork_album_copy.json"
AUTH_KEY = bytes(range(256))
SELF = 5_000_000_001  # pyrorust tests/common BOT_ID
CHAT = -1000000000123
r = raw.types


def wire(obj):
    return TLObject.read(BytesIO(obj.write()))


CHANNEL = r.Channel(id=123, access_hash=1230, title="c123", photo=r.ChatPhotoEmpty(), date=0, megagroup=True)
BOB = r.User(id=7, access_hash=70, first_name="Bob")
# What a message brings along of a user the storage doesn't know.
MIN_BOB = r.User(id=7, access_hash=1, first_name="Bob", min=True)
MIN_EIGHT = r.User(id=8, access_hash=1, first_name="E", min=True)


def photo(photo_id):
    return r.Photo(id=photo_id, access_hash=photo_id * 2, file_reference=b"ref", date=1, dc_id=2,
                   sizes=[r.PhotoSize(type="y", w=1280, h=960, size=70000)])


def album(*items, above=()):
    """Photos of group 55 with these (caption, entities), the ones in `above` with the caption above."""
    return [r.Message(id=i, peer_id=r.PeerChannel(channel_id=123), date=1, message=caption,
                      entities=entities, media=r.MessageMediaPhoto(photo=photo(2000 + i)), grouped_id=55,
                      invert_media=i in above or None)
            for i, (caption, entities) in enumerate(items, start=1)]


ENTITY_FIELDS = {
    enums.MessageEntityType.PRE: {"language": "python"},
    enums.MessageEntityType.BLOCKQUOTE: {"collapsed": True},
    enums.MessageEntityType.TEXT_LINK: {"url": "https://example.com"},
    enums.MessageEntityType.CUSTOM_EMOJI: {"document_id": 42},
    enums.MessageEntityType.FORMATTED_DATE: {"date": 1, "relative": True},
    enums.MessageEntityType.DIFF_REPLACE: {"old_text": "old"},
}
EVERY_KIND = [t.value(offset=0, length=7, **ENTITY_FIELDS.get(t, {}))
              for t in enums.MessageEntityType if t is not enums.MessageEntityType.TEXT_MENTION]
ITALIC = [r.MessageEntityItalic(offset=0, length=8)]
PLAIN_CAPTIONS = [
    "",
    "None",
    "**not bold** <b>not html</b>",
    "[hidden link](https://example.com)",
    '<a href="https://example.com">hidden link</a>',
    '<a href="tg://user?id=999">mention</a>',
    '<emoji id="42">😀</emoji>',
]
NEW_CAPTION = "<b>new</b> **x**"


def mention(user_id, offset=0, length=4):
    return r.MessageEntityMentionName(offset=offset, length=length, user_id=user_id)


def known_even(query):
    """Telegram knows the even users only."""
    return [r.User(id=u.user_id, access_hash=1, first_name="m") if u.user_id % 2 == 0 else r.UserEmpty(id=u.user_id)
            for u in query.id]


def many(user_ids):
    entities = [mention(user_id, offset=i, length=1) for i, user_id in enumerate(user_ids)]
    users = [r.User(id=user_id, access_hash=1, first_name="m", min=True) for user_id in sorted(set(user_ids))]
    return album(("x" * len(user_ids), entities)), users


class Telegram:
    def __init__(self, messages, users=(), get_users=None):
        self.messages = messages
        self.users = list(users)
        self.get_users = get_users
        self.requests = []
        self.answers = []

    def answer(self, query):
        if isinstance(query, raw.functions.channels.GetMessages):
            return r.messages.ChannelMessages(pts=1, count=len(self.messages), messages=self.messages,
                                              chats=[CHANNEL], users=self.users, topics=[])
        if isinstance(query, raw.functions.users.GetUsers):
            if isinstance(self.get_users, Exception):
                raise self.get_users
            return self.get_users(query) if callable(self.get_users) else list(self.get_users or [])
        assert isinstance(query, raw.functions.messages.SendMultiMedia), query
        return r.Updates(updates=[], users=[], chats=[], date=0, seq=0)

    async def send(self, query, *args, **kwargs):
        recorded = TLObject.read(BytesIO(query.write()))
        for media in getattr(recorded, "multi_media", None) or []:
            media.random_id = 0
        self.requests.append(recorded.write().hex())
        try:
            answer = self.answer(query)
        except errors.RPCError as e:
            message = f"{e.ID.replace('_X', '')}_{e.value}" if e.value else e.ID
            self.answers.append([e.CODE, message])
            raise
        data = bytes(raw.core.Vector(answer)) if isinstance(answer, list) else answer.write()
        self.answers.append(data.hex())
        return TLObject.read(BytesIO(data))


def run(telegram, peers, kwargs):
    async def main():
        client = pyrogram.Client("albums", api_id=1, api_hash="x", in_memory=True)
        await client.storage.open()
        await client.storage.is_bot(True)
        await client.storage.user_id(SELF)
        client.is_connected = True
        client.me = types.User(id=SELF, is_self=True, is_bot=True)
        session = Session(client, 2, AUTH_KEY, False)
        session.is_started.set()
        session.send = telegram.send
        client.session = session
        await client.fetch_peers(list(peers))
        try:
            await client.copy_media_group(CHAT, CHAT, 1, **kwargs)
            return "ok"
        except errors.RPCError as e:
            return ["error", e.CODE]
        finally:
            await client.storage.close()

    return asyncio.run(main())


PEERS = [CHANNEL, BOB]
CASES = [
    ("every kind of formatting", album(("caption", EVERY_KIND)), PEERS, {}, {}),
    ("entity offsets", album(("😀 bold link", [r.MessageEntityBold(offset=3, length=4),
                                               r.MessageEntityTextUrl(offset=8, length=4,
                                                                      url="https://example.com")])), PEERS, {}, {}),
    ("text mention", album(("user", [mention(7)])), PEERS, {"users": [BOB]}, {}),
    ("mention refused", album(("user", [r.MessageEntityBold(offset=0, length=4), mention(7)])), [CHANNEL],
     {"users": [MIN_BOB], "get_users": errors.PeerIdInvalid()}, {}),
    ("mention user refused", album(("user", [r.MessageEntityBold(offset=0, length=4), mention(7)])), [CHANNEL],
     {"users": [MIN_BOB], "get_users": errors.UserIdInvalid()}, {}),
    ("mention missing", album(("user", [r.MessageEntityBold(offset=0, length=4), mention(8)])), PEERS,
     {"users": [MIN_EIGHT], "get_users": []}, {}),
    ("mention flood wait", album(("user", [mention(7)])), [CHANNEL],
     {"users": [MIN_BOB], "get_users": errors.FloodWait(value=3600)}, {}),
    ("many mentions of one user", *many([1000] * 100)[:1], PEERS, {"users": many([1000] * 100)[1],
                                                                  "get_users": known_even}, {}),
    ("many mentions of different users", *many(list(range(1000, 1100)))[:1], PEERS,
     {"users": many(list(range(1000, 1100)))[1], "get_users": known_even}, {}),
    ("plain captions", album(*[(c, None) for c in PLAIN_CAPTIONS]), PEERS, {}, {}),
    ("plain captions html", album(*[(c, None) for c in PLAIN_CAPTIONS]), PEERS, {},
     {"parse_mode": enums.ParseMode.HTML}),
    ("new captions each", album(*[("original", ITALIC)] * 3), PEERS, {}, {"captions": ["**new**", None, ""]}),
    ("new caption of the first", album(*[("original", ITALIC)] * 3), PEERS, {}, {"captions": ["**new**"]}),
    ("new caption", album(*[("original", ITALIC)] * 3), PEERS, {}, {"captions": "**new**"}),
    ("empty caption", album(*[("original", ITALIC)] * 3), PEERS, {}, {"captions": ""}),
    ("caption below", album(("first", None), ("second", None)), PEERS, {}, {}),
    ("caption above one", album(("first", None), ("second", None), above=[2]), PEERS, {}, {}),
    ("caption above asked", album(("first", None), ("second", None)), PEERS, {}, {"invert_media": True}),
    ("caption below asked", album(("first", None), ("second", None), above=[1, 2]), PEERS, {},
     {"invert_media": False}),
] + [
    (f"new caption {mode.name.lower()}{' list' if as_list else ''}", album(("original", None)), PEERS, {},
     {"captions": [NEW_CAPTION] if as_list else NEW_CAPTION, "parse_mode": mode})
    for mode in (enums.ParseMode.DISABLED, enums.ParseMode.HTML, enums.ParseMode.MARKDOWN)
    for as_list in (False, True)
]


def described(kwargs):
    out = dict(kwargs)
    if "parse_mode" in out:
        out["parse_mode"] = out["parse_mode"].name
    return out


def main():
    cases = []
    for name, messages, peers, telegram_kwargs, kwargs in CASES:
        telegram = Telegram(messages, **telegram_kwargs)
        got = run(telegram, peers, kwargs)
        cases.append({"case": name, "peers": [p.write().hex() for p in peers], "options": described(kwargs),
                      "got": got, "requests": telegram.requests, "answers": telegram.answers})
    OUT.write_text(json.dumps({"cases": cases}, indent=1, ensure_ascii=False) + "\n")
    print(f"{len(cases)} cases -> {OUT}")


if __name__ == "__main__":
    main()
