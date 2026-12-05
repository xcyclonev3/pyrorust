#!/usr/bin/env python3
"""Golden parses of pyrofork's Poll._parse (a message's MessageMediaPoll, with
its users and chats) and Poll._parse_update (updateMessagePoll): each raw
object and the fields pyrofork gives, options and their media included. The
Rust test parses the same bytes with Message::from_raw and Update::parse.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_poll_vectors.py
"""
import asyncio
import json
from io import BytesIO
from pathlib import Path

import pyrogram
from pyrogram import raw, types
from pyrogram.raw.core import TLObject

OUT = Path(__file__).resolve().parent / "pyrofork_polls.json"

DATE = 1_700_000_000
ALICE = raw.types.User(id=7, access_hash=49, first_name="Alice", username="alice")
BOB = raw.types.User(id=8, access_hash=56, first_name="Bob")
GROUP = raw.types.Chat(id=300, title="Group", photo=raw.types.ChatPhotoEmpty(),
                       participants_count=3, date=DATE, version=1)
CHANNEL = raw.types.Channel(id=400, access_hash=4, title="News",
                            photo=raw.types.ChatPhotoEmpty(), date=DATE, broadcast=True)

SIZES = [raw.types.PhotoSize(type="m", w=320, h=240, size=9000)]
PHOTO = raw.types.Photo(id=555, access_hash=-77, file_reference=b"ref", date=DATE, sizes=SIZES,
                        dc_id=4)


def doc(id, mime, *attributes):
    return raw.types.Document(id=id, access_hash=id * 3, file_reference=b"f", date=DATE,
                              mime_type=mime, size=1234, dc_id=2, attributes=list(attributes))


def video_attr(**kw):
    return raw.types.DocumentAttributeVideo(duration=3.5, w=640, h=480, **kw)


MEDIA = {
    "photo": raw.types.MessageMediaPhoto(photo=PHOTO, ttl_seconds=30),
    "geo": raw.types.MessageMediaGeo(geo=raw.types.GeoPoint(long=2.5, lat=-1.25, access_hash=3)),
    "venue": raw.types.MessageMediaVenue(
        geo=raw.types.GeoPoint(long=1.0, lat=2.0, access_hash=3), title="Cafe", address="Main St",
        provider="foursquare", venue_id="v1", venue_type="food"),
    "animation": raw.types.MessageMediaDocument(document=doc(
        11, "video/mp4", raw.types.DocumentAttributeAnimated(), video_attr())),
    "sticker": raw.types.MessageMediaDocument(document=doc(
        12, "image/webp", raw.types.DocumentAttributeSticker(
            alt="x", stickerset=raw.types.InputStickerSetEmpty()))),
    "video": raw.types.MessageMediaDocument(document=doc(
        13, "video/mp4", video_attr(supports_streaming=True),
        raw.types.DocumentAttributeFilename(file_name="v.mp4"))),
    "round video": raw.types.MessageMediaDocument(document=doc(
        14, "video/mp4", video_attr(round_message=True))),
    "voice": raw.types.MessageMediaDocument(document=doc(
        15, "audio/ogg", raw.types.DocumentAttributeAudio(duration=4, voice=True))),
    "audio": raw.types.MessageMediaDocument(document=doc(
        16, "audio/mpeg", raw.types.DocumentAttributeAudio(duration=200, title="Song"))),
    "document": raw.types.MessageMediaDocument(document=doc(
        17, "application/pdf", raw.types.DocumentAttributeFilename(file_name="a.pdf"))),
    "no document": raw.types.MessageMediaDocument(),
    "contact": raw.types.MessageMediaContact(phone_number="1", first_name="C", last_name="",
                                             vcard="", user_id=0),
}


def wire(obj):
    return TLObject.read(BytesIO(obj.write()))


def ts(dt):
    return None if dt is None else int(dt.timestamp())


def entities(es):
    return None if es is None else [[e.type.name, e.offset, e.length] for e in es]


def media(m):
    if m is None:
        return None
    name = type(m).__name__
    if name == "Photo":
        return [name, m.file_id, m.file_unique_id, m.ttl_seconds]
    if name == "Location":
        return [name, m.longitude, m.latitude]
    if name == "Venue":
        return [name, m.title, m.address]
    return [name, m.file_id, m.file_unique_id]


def chat(c):
    return None if c is None else [c.id, c.type.name]


def option(o):
    return {
        "text": o.text, "voter_count": o.voter_count,
        "data": None if o.data is None else o.data.hex(), "entities": entities(o.entities),
        "media": media(o.media), "author": chat(o.author), "addition_date": ts(o.addition_date),
    }


def poll_fields(p):
    return {
        "id": int(p.id), "question": p.question, "options": [option(o) for o in p.options],
        "question_entities": entities(p.question_entities),
        "total_voter_count": p.total_voter_count, "is_closed": p.is_closed,
        "is_anonymous": p.is_anonymous, "type": p.type.name if p.type else None,
        "allows_multiple_answers": p.allows_multiple_answers,
        "chosen_option_id": p.chosen_option_id, "correct_option_id": p.correct_option_id,
        "explanation": p.explanation, "explanation_entities": entities(p.explanation_entities),
        "open_period": p.open_period, "close_date": ts(p.close_date),
        # pyrofork keeps a None for a voter missing from the users (D68).
        "recent_voters": None if p.recent_voters is None else [
            None if u is None else u.id for u in p.recent_voters],
        "media": media(p.media), "correct_option_ids": p.correct_option_ids,
        "explanation_media": media(p.explanation_media), "allows_revoting": p.allows_revoting,
        "allows_adding_options": p.allows_adding_options, "shuffle_options": p.shuffle_options,
        "hide_results_until_closes": p.hide_results_until_closes,
        "members_only": p.members_only, "country_codes": p.country_codes,
        "is_creator": p.is_creator, "has_unread_votes": p.has_unread_votes,
        "can_view_statistics": p.can_view_statistics,
    }


def text(t, *es):
    return raw.types.TextWithEntities(text=t, entities=list(es))


def answer(t, option, **kw):
    return raw.types.PollAnswer(text=text(t), option=option, **kw)


def voters(option, **kw):
    return raw.types.PollAnswerVoters(option=option, **kw)


def poll(answers, **kw):
    return raw.types.Poll(id=-9001, question=text("Which?", raw.types.MessageEntityBold(
        offset=0, length=5)), answers=answers, hash=0, **kw)


client = pyrogram.Client("vectors", api_id=1, api_hash="x", in_memory=True)
cases = []


async def add_media(name, media_poll, users=(ALICE, BOB), chats=(GROUP, CHANNEL)):
    u = {x.id: wire(x) for x in users}
    c = {x.id: wire(x) for x in chats}
    parsed = await types.Poll._parse(client, wire(media_poll), u, c)
    cases.append({"case": name, "kind": "media", "raw": media_poll.write().hex(),
                  "users": [x.write().hex() for x in users],
                  "chats": [x.write().hex() for x in chats], "poll": poll_fields(parsed)})


async def add_update(name, update, users=(ALICE, BOB)):
    u = {x.id: wire(x) for x in users}
    parsed = await types.Poll._parse_update(client, wire(update), u)
    cases.append({"case": name, "kind": "update", "raw": update.write().hex(),
                  "users": [x.write().hex() for x in users], "chats": [],
                  "poll": poll_fields(parsed)})


ABC = [answer("A", b"0"), answer("B", b"1"), answer("C", b"2")]


async def main():
    await add_media("regular", raw.types.MessageMediaPoll(
        poll=poll(ABC),
        results=raw.types.PollResults(
            # Out of the answers' order: pyrofork matches by option bytes.
            results=[voters(b"2", voters=5), voters(b"0", chosen=True, voters=1)],
            total_voters=6,
            recent_voters=[raw.types.PeerUser(user_id=7), raw.types.PeerChannel(channel_id=400),
                           raw.types.PeerUser(user_id=999), raw.types.PeerUser(user_id=8)])))
    await add_media("quiz with everything", raw.types.MessageMediaPoll(
        poll=poll(ABC, closed=True, public_voters=True, multiple_choice=True, quiz=True,
                  open_answers=True, revoting_disabled=True, shuffle_answers=True,
                  hide_results_until_close=True, creator=True, subscribers_only=True,
                  close_period=60, close_date=DATE + 60, countries_iso2=["ID", "US"]),
        results=raw.types.PollResults(
            has_unread_votes=True, can_view_stats=True,
            results=[voters(b"0", correct=True, voters=2), voters(b"1", chosen=True, voters=0),
                     voters(b"2", correct=True, chosen=True)],
            total_voters=2, solution="Because", solution_entities=[
                raw.types.MessageEntityItalic(offset=0, length=7)],
            solution_media=MEDIA["photo"]),
        attached_media=MEDIA["document"]))
    await add_media("empty results", raw.types.MessageMediaPoll(
        poll=poll(ABC, close_date=0, countries_iso2=[]), results=raw.types.PollResults()))
    await add_media("open answers", raw.types.MessageMediaPoll(
        poll=poll([
            answer("by user", b"u", added_by=raw.types.PeerUser(user_id=7), date=DATE + 1),
            answer("by channel", b"c", added_by=raw.types.PeerChannel(channel_id=400), date=0),
            answer("by group", b"g", added_by=raw.types.PeerChat(chat_id=300), date=DATE),
            answer("by stranger", b"s", added_by=raw.types.PeerUser(user_id=999), date=DATE),
            raw.types.PollAnswer(text=text("styled", raw.types.MessageEntityCode(
                offset=1, length=2)), option=b"e"),
        ], open_answers=True),
        results=raw.types.PollResults(results=[voters(b"g", voters=3)], total_voters=3)))
    # A channel with the raw id of a user: the peer's type picks the author.
    twin = raw.types.Channel(id=7, access_hash=1, title="Twin", photo=raw.types.ChatPhotoEmpty(), date=0)
    await add_media("same raw id", raw.types.MessageMediaPoll(
        poll=poll([answer("by twin", b"t", added_by=raw.types.PeerChannel(channel_id=7), date=DATE),
                   answer("by user", b"u", added_by=raw.types.PeerUser(user_id=7), date=DATE)],
                  open_answers=True),
        results=raw.types.PollResults()), chats=(GROUP, CHANNEL, twin))
    await add_media("option media", raw.types.MessageMediaPoll(
        poll=poll([answer(name, bytes([i]), media=m) for i, (name, m) in enumerate(MEDIA.items())]),
        results=raw.types.PollResults(results=[], total_voters=0)))
    for name in ("photo", "geo", "round video", "sticker"):
        await add_media("attached " + name, raw.types.MessageMediaPoll(
            poll=poll(ABC), results=raw.types.PollResults(), attached_media=MEDIA[name]))
    await add_update("update with poll", raw.types.UpdateMessagePoll(
        poll_id=-9001,
        poll=poll([answer("by channel", b"c", added_by=raw.types.PeerChannel(channel_id=400),
                          date=DATE)]),
        results=raw.types.PollResults(results=[voters(b"c", voters=1, chosen=True)],
                                      total_voters=1)))
    await add_update("update results only", raw.types.UpdateMessagePoll(
        poll_id=42, results=raw.types.PollResults(
            results=[voters(b"x", voters=4, correct=True), voters(b"y", chosen=True),
                     voters(b"z", voters=2, correct=True)],
            total_voters=6, recent_voters=[raw.types.PeerUser(user_id=8)])))
    await add_update("update no results", raw.types.UpdateMessagePoll(
        poll_id=43, results=raw.types.PollResults(min=True)))
    OUT.write_text(json.dumps(cases, indent=1) + "\n")


asyncio.run(main())
