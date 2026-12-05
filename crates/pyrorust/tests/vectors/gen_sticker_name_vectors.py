#!/usr/bin/env python3
"""Golden set names of stickers of pyrofork (`Sticker.set_name`,
`Sticker._get_sticker_set_name`): read with messages.getStickerSet where a
sticker is parsed (messages of updates and answers, their replied message of
another chat, guest queries, polls, gifts, effects, custom emojis, topic
icons), kept in
`Sticker.cache` (250 names, the oldest 50 dropped past it), none for an
invalid set (not kept). The steps run in order on one client. Each step: the
raw update or answers, the names of the stickers parsed and the requests.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_sticker_name_vectors.py
"""
import asyncio
import json
import struct
from io import BytesIO
from pathlib import Path

from pyrogram import Client, raw, types
from pyrogram.errors import StickersetInvalid

OUT = Path(__file__).resolve().parent / "pyrofork_sticker_names.json"
r = raw.types

ME_ID = 1
CHANNEL_ID = 500
CHAT = -1000000000500
CHANNEL = r.Channel(id=CHANNEL_ID, access_hash=5, title="Group", photo=r.ChatPhotoEmpty(), date=1, megagroup=True)
USER = r.User(id=7, access_hash=2, first_name="A")
PEER = r.PeerChannel(channel_id=CHANNEL_ID)


def rt(o):
    """The object as read from its bytes (lists set, as Telegram's)."""
    return raw.core.TLObject.read(BytesIO(o.write()))


def sticker(doc_id, set_id=None, emoji=False):
    stickerset = r.InputStickerSetEmpty() if set_id is None else r.InputStickerSetID(id=set_id,
                                                                                    access_hash=set_id + 1)
    attribute = (r.DocumentAttributeCustomEmoji(alt="😀", stickerset=stickerset) if emoji
                 else r.DocumentAttributeSticker(alt="😀", stickerset=stickerset))
    return r.Document(id=doc_id, access_hash=doc_id * 3, file_reference=b"fr", date=1, mime_type="image/webp",
                      size=10, dc_id=2, attributes=[attribute, r.DocumentAttributeImageSize(w=512, h=512)])


def media(doc):
    return r.MessageMediaDocument(document=doc)


def sticker_set(set_id):
    return r.messages.StickerSet(
        set=r.StickerSet(id=set_id, access_hash=set_id + 1, title="Set", short_name=f"set{set_id}", count=1,
                         hash=0),
        packs=[], keywords=[], documents=[])


def text(t):
    return r.TextWithEntities(text=t, entities=[])


def poll(options, attached=None, solution=None):
    answers = [r.PollAnswer(text=text(f"o{i}"), option=bytes([i]), media=m) for i, m in enumerate(options)]
    return r.MessageMediaPoll(
        poll=r.Poll(id=1, question=text("Q"), answers=answers, hash=0),
        results=r.PollResults(solution_media=solution),
        attached_media=attached)


def message(id, media=None, reply_to=None):
    return r.Message(id=id, peer_id=PEER, from_id=r.PeerUser(user_id=7), date=1, message="", media=media,
                     reply_to=reply_to)


def gift_message(id, doc):
    gift = r.StarGift(id=9, sticker=doc, stars=10, convert_stars=5)
    return r.MessageService(id=id, peer_id=PEER, from_id=r.PeerUser(user_id=7), date=1,
                            action=r.MessageActionStarGift(gift=gift))


def external(doc):
    return r.MessageReplyHeader(reply_from=r.MessageFwdHeader(date=1, from_id=r.PeerUser(user_id=7)),
                                reply_media=media(doc))


def channel_messages(messages):
    return r.messages.ChannelMessages(pts=1, count=len(messages), messages=messages, topics=[], chats=[CHANNEL],
                                      users=[USER])


def documents(docs):
    """A Vector<Document> answer."""
    return struct.pack("<Ii", 0x1cb5c415, len(docs)) + b"".join(d.write() for d in docs)


def names_of_poll(p):
    medias = [o.media for o in p.options] + [p.media, p.explanation_media]
    return [m.set_name for m in medias if isinstance(m, types.Sticker)]


def names_of_message(m):
    names = []
    if m.sticker:
        names.append(m.sticker.set_name)
    if m.external_reply and m.external_reply.sticker:
        names.append(m.external_reply.sticker.set_name)
    if m.poll:
        names += names_of_poll(m.poll)
    if m.gift and m.gift.sticker:
        names.append(m.gift.sticker.set_name)
    return names


INVALID = "STICKERSET_INVALID"


async def main():
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    await client.storage.open()
    await client.storage.dc_id(2)
    await client.storage.user_id(ME_ID)
    await client.storage.is_bot(True)
    client.me = types.User(id=ME_ID, is_bot=True, first_name="Test bot")
    captured, queue = [], []

    async def resolve_peer(peer_id):
        return r.InputPeerChannel(channel_id=CHANNEL_ID, access_hash=5)

    def vector(data):
        b = BytesIO(data[8:])
        return [raw.core.TLObject.read(b) for _ in range(struct.unpack("<i", data[4:8])[0])]

    async def invoke(query, *args, **kwargs):
        captured.append(query)
        reply = queue.pop(0)
        if reply == INVALID:
            raise StickersetInvalid()
        return vector(reply) if isinstance(reply, bytes) else rt(reply)

    client.resolve_peer = resolve_peer
    client.invoke = invoke
    users = {USER.id: USER}
    chats = {CHANNEL.id: CHANNEL}
    parsers = client.dispatcher.update_parsers

    async def update(u):
        parsed, _ = await parsers[type(u)](rt(u), {k: rt(v) for k, v in users.items()},
                                           {k: rt(v) for k, v in chats.items()})
        return parsed

    icons = r.messages.StickerSet(
        set=r.StickerSet(id=90, access_hash=91, title="Icons", short_name="TopicIcons", count=2, hash=0),
        packs=[], keywords=[], documents=[sticker(901, 90, emoji=True), sticker(902, 95, emoji=True)])
    effects = r.messages.AvailableEffects(hash=0, effects=[
        r.AvailableEffect(id=1, emoticon="🔥", effect_sticker_id=911),
        r.AvailableEffect(id=2, emoticon="👍", effect_sticker_id=912)],
        documents=[sticker(911, 96), sticker(912, 70)])
    gifts = r.payments.StarGifts(hash=0, gifts=[r.StarGift(id=1, sticker=sticker(921, 97), stars=1, convert_stars=1)],
                                 chats=[], users=[])
    saved = r.payments.SavedStarGifts(count=2, gifts=[
        r.SavedStarGift(date=1, gift=r.StarGift(id=2, sticker=sticker(941, 86), stars=1, convert_stars=1)),
        r.SavedStarGift(date=1, gift=r.StarGift(id=3, sticker=sticker(942, 87), stars=1, convert_stars=1))],
        chats=[], users=[], next_offset=None)
    rarity = r.StarGiftAttributeRarity(permille=10)
    unique = r.payments.UniqueStarGift(gift=r.StarGiftUnique(
        id=4, gift_id=5, title="G", slug="g-1", num=1, availability_issued=1, availability_total=2, attributes=[
            r.StarGiftAttributeModel(name="M", document=sticker(951, 88), rarity=rarity),
            r.StarGiftAttributePattern(name="P", document=sticker(952, 89), rarity=rarity)]), chats=[], users=[])
    many = [sticker(1000 + i, 1000 + i, emoji=True) for i in range(227)]

    def new_message(m):
        return r.UpdateNewChannelMessage(message=m, pts=1, pts_count=1)

    steps = [
        # Updates: the name read once, kept.
        ("update", "sticker", new_message(message(10, media(sticker(1, 70)))), [sticker_set(70)]),
        ("update", "kept", new_message(message(11, media(sticker(2, 70)))), []),
        ("update", "no set", new_message(message(12, media(sticker(3)))), []),
        ("update", "invalid set", new_message(message(13, media(sticker(4, 71)))), [INVALID]),
        ("update", "an invalid set is read again", new_message(message(14, media(sticker(5, 71)))), [INVALID]),
        ("update", "before the reply", new_message(message(15, media(sticker(6, 72)), r.MessageReplyHeader(
            reply_to_msg_id=40))), [sticker_set(72), channel_messages([message(40)])]),
        ("update", "replied message of another chat", new_message(message(16, reply_to=external(sticker(7, 73)))),
         [sticker_set(73)]),
        ("update", "sticker and replied message of another chat",
         new_message(message(17, media(sticker(8, 74)), external(sticker(9, 75)))), [sticker_set(74), sticker_set(75)]),
        ("update", "poll", new_message(message(18, poll([media(sticker(20, 76)), None], media(sticker(21, 77)),
                                                         media(sticker(22, 78))))),
         [sticker_set(76), sticker_set(77), sticker_set(78)]),
        ("update", "gift", new_message(gift_message(19, sticker(23, 79))), [sticker_set(79)]),
        ("update", "poll update", r.UpdateMessagePoll(poll_id=1, results=r.PollResults(), poll=poll(
            [media(sticker(24, 80)), media(sticker(25, 79))]).poll), [sticker_set(80)]),
        # A guest query: its reference messages, then its message.
        ("update", "guest query", r.UpdateBotGuestChatQuery(
            query_id=1, message=message(41, media(sticker(31, 84))), qts=1,
            reference_messages=[message(42, media(sticker(32, 85)))]), [sticker_set(85), sticker_set(84)]),
        # Answers: the names of each message in order.
        ("answer", "answer", [message(30, media(sticker(26, 81)), external(sticker(27, 82))),
                              message(31, reply_to=external(sticker(35, 98)))],
         [sticker_set(81), sticker_set(82), sticker_set(98)]),
        # Methods.
        ("emoji", "custom emoji", [sticker(28, 83, emoji=True), sticker(29, 70, emoji=True)], [sticker_set(83)]),
        ("icons", "topic icons", icons, [sticker_set(95)]),
        ("effects", "effects", effects, [sticker_set(96)]),
        ("gifts", "gifts", gifts, [sticker_set(97)]),
        # The whole page is parsed before it is cut to the limit.
        ("chat gifts", "chat gifts", saved, [sticker_set(86), sticker_set(87)]),
        ("upgraded", "upgraded gift attributes", unique, [sticker_set(88), sticker_set(89)]),
        # 24 names kept, then 227 more: the 251st name drops the oldest 50
        # (the 24, and the first 26 of these).
        ("emoji", "many", many, [sticker_set(1000 + i) for i in range(227)]),
        ("emoji", "the oldest are dropped", [many[25], many[26], sticker(30, 70, emoji=True)],
         [sticker_set(1025), sticker_set(70)]),
    ]
    out = {"steps": []}
    for kind, name, value, replies in steps:
        if name == "many":
            assert len(types.Sticker.cache) == 24, len(types.Sticker.cache)
        captured.clear()
        step = {"kind": kind, "case": name}
        queue[:] = []
        if kind == "update":
            step["update"] = value.write().hex()
        else:
            first = {"answer": lambda: channel_messages(value), "emoji": lambda: documents(value)}.get(
                kind, lambda: value)()
            queue.append(first)
            step["answer"] = first.hex() if isinstance(first, bytes) else first.write().hex()
        queue += replies
        if kind == "update":
            parsed = await update(value)
            if isinstance(parsed, types.Poll):
                names = names_of_poll(parsed)
            elif isinstance(parsed, types.GuestQuery):
                names = [n for m in parsed.reference_messages + [parsed.message] for n in names_of_message(m)]
            else:
                names = names_of_message(parsed)
        elif kind == "answer":
            step["ids"] = [m.id for m in value]
            names = [n for m in await client.get_messages(CHAT, step["ids"], replies=0) for n in names_of_message(m)]
        elif kind == "emoji":
            step["ids"] = [d.id for d in value]
            names = [s.set_name for s in await client.get_custom_emoji_stickers(step["ids"])]
        elif kind == "icons":
            names = [s.set_name for s in await client.get_forum_topic_icon_stickers()]
        elif kind == "effects":
            names = [e.sticker.set_name for e in await client.get_available_effects() if e.sticker]
        elif kind == "gifts":
            names = [g.sticker.set_name for g in await client.get_available_gifts()]
        elif kind == "chat gifts":
            names = [g.sticker.set_name async for g in client.get_chat_gifts(CHAT, limit=1)]
        else:
            g = await client.get_upgraded_gift("g-1")
            names = [a.sticker.set_name for a in g.attributes if a.sticker]
        assert not queue, name
        step["answers"] = [a if a == INVALID else a.write().hex() for a in replies]
        step["names"] = names
        step["requests"] = [q.write().hex() for q in captured]
        out["steps"].append(step)
    out["users"] = [USER.write().hex()]
    out["chats"] = [CHANNEL.write().hex()]

    OUT.write_text(json.dumps(out, indent=1, ensure_ascii=False) + "\n")
    print(f"{len(out['steps'])} steps -> {OUT}")


if __name__ == "__main__":
    asyncio.run(main())
