#!/usr/bin/env python3
"""Golden requests of pyrofork's poll methods (send_poll, vote_poll, stop_poll,
add_poll_option, delete_poll_option, get_poll_vote_statistics,
get_unread_poll_votes, read_all_chat_poll_votes): every request each call
makes, in order, and what it returns.

pyrofork's Client runs offline, as the Rust test's fake server answers:
- resolve_peer answers inputPeerSelf; the account is the bot 5000000001.
- save_file answers a fixed inputFile: id 2 for "thumb.jpg", 3 for
  "live.mp4", 1 otherwise; name "f", no md5.
- The n-th uploadMedia of a case (from 1) answers a photo (for a photo) or a
  document with id 9000 + n, access hash 10 * n and file reference b"ref<n>".
- messages.getMessages answers message 5 of the account's own chat with the
  poll POLL; sendVote and the poll's editMessage answer updateMessagePoll with
  POLL and RESULTS.
- getUnreadPollVotes answers messages 9 and 8 once, then none;
  readPollVotes answers an offset of 5 once, then 0.
random ids and the new poll's id are set to 0. Each case keeps its answers, in
order, for the Rust test's fake server.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_poll_method_vectors.py
"""
import asyncio
import json
import os
import tempfile
from io import BytesIO
from pathlib import Path

from pyrogram import Client, enums, raw, types
from pyrogram.file_id import FileId, FileType, ThumbnailSource

OUT = Path(__file__).resolve().parent / "pyrofork_poll_methods.json"

BOT_ID = 5000000001
BC = "bc1"
PHOTO_ID = FileId(
    file_type=FileType.PHOTO, dc_id=2, file_reference=b"ref", media_id=111, access_hash=222,
    volume_id=0, thumbnail_source=ThumbnailSource.THUMBNAIL,
    thumbnail_file_type=FileType.PHOTO, thumbnail_size="y", local_id=0,
).encode()
FILE_IDS = {"thumb.jpg": 2, "live.mp4": 3}

POLL = raw.types.Poll(
    id=-9001, question=raw.types.TextWithEntities(text="Which?", entities=[]), hash=0,
    answers=[raw.types.PollAnswer(text=raw.types.TextWithEntities(text=t, entities=[]), option=o)
             for t, o in (("A", b"0"), ("B", b"1"), ("C", b"2"))])
RESULTS = raw.types.PollResults(
    results=[raw.types.PollAnswerVoters(option=b"1", chosen=True, voters=4)], total_voters=4)


def inner(query):
    return query.query if isinstance(query, raw.functions.InvokeWithBusinessConnection) else query


def message(id, media=None):
    return raw.types.Message(id=id, peer_id=raw.types.PeerUser(user_id=BOT_ID), date=1, message="",
                             media=media)


async def main():
    workdir = Path(tempfile.mkdtemp())
    for name in ["photo.jpg", "thumb.jpg", "live.mp4", "clip.mp4", "track", "report.pdf"]:
        (workdir / name).write_bytes(b"x")

    def p(name):
        return str(workdir / name)

    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    await client.storage.open()
    await client.storage.user_id(BOT_ID)
    client.me = types.User(id=BOT_ID, is_bot=True, first_name="Test bot")
    captured = []
    answers = []
    state = {}

    async def resolve_peer(peer_id):
        return raw.types.InputPeerSelf()

    async def save_file(path, file_id=None, file_part=0, progress=None, progress_args=()):
        if path is None:
            return None
        name = os.path.basename(getattr(path, "name", None) or str(path))
        return raw.types.InputFile(id=FILE_IDS.get(name, 1), parts=1, name="f", md5_checksum="")

    def updates(*list):
        return raw.types.Updates(updates=list, users=[], chats=[], date=0, seq=0)

    def answer_of(q):
        if isinstance(q, raw.functions.messages.UploadMedia):
            n = sum(isinstance(inner(c), raw.functions.messages.UploadMedia) for c in captured)
            if isinstance(q.media, (raw.types.InputMediaUploadedPhoto, raw.types.InputMediaPhotoExternal)):
                return raw.types.MessageMediaPhoto(photo=raw.types.Photo(
                    id=9000 + n, access_hash=10 * n, file_reference=f"ref{n}".encode(),
                    date=0, sizes=[], dc_id=2))
            return raw.types.MessageMediaDocument(document=raw.types.Document(
                id=9000 + n, access_hash=10 * n, file_reference=f"ref{n}".encode(),
                date=0, mime_type="video/mp4", size=1, dc_id=2, attributes=[]))
        if isinstance(q, raw.functions.messages.GetMessages):
            return raw.types.messages.Messages(
                messages=[message(5, raw.types.MessageMediaPoll(poll=POLL, results=RESULTS))],
                chats=[], users=[], topics=[])
        if isinstance(q, (raw.functions.messages.SendVote, raw.functions.messages.EditMessage)):
            return updates(raw.types.UpdateMessagePoll(poll_id=POLL.id, poll=POLL, results=RESULTS))
        if isinstance(q, raw.functions.messages.SendMedia):
            return updates(raw.types.UpdateNewMessage(message=message(77), pts=0, pts_count=0))
        if isinstance(q, raw.functions.stats.GetPollStats):
            return raw.types.stats.PollStats(votes_graph=raw.types.StatsGraph(
                json=raw.types.DataJSON(data='{"x":1}'), zoom_token="z"))
        if isinstance(q, raw.functions.messages.GetUnreadPollVotes):
            first = not state.get("unread")
            state["unread"] = True
            return raw.types.messages.Messages(
                messages=[message(9), message(8)] if first else [], chats=[], users=[], topics=[])
        if isinstance(q, raw.functions.messages.ReadPollVotes):
            first = not state.get("read")
            state["read"] = True
            return raw.types.messages.AffectedHistory(pts=1, pts_count=1, offset=5 if first else 0)
        return updates()

    async def invoke(query, *args, business_connection_id=None, **kwargs):
        if business_connection_id is not None:
            query = raw.functions.InvokeWithBusinessConnection(connection_id=business_connection_id,
                                                               query=query)
        captured.append(query)
        answer = answer_of(inner(query))
        answers.append(answer.write().hex())
        return raw.core.TLObject.read(BytesIO(answer.write()))

    client.resolve_peer = resolve_peer
    client.save_file = save_file
    client.invoke = invoke

    def opt(text, **kw):
        return types.PollOption(text=text, **kw)

    def described(result):
        if isinstance(result, types.Poll):
            return {"poll": [int(result.id), result.total_voter_count, result.chosen_option_id,
                             result.is_closed]}
        if isinstance(result, types.Message):
            return {"message": result.id}
        if isinstance(result, types.PollVoteStatistics):
            g = result.vote_graph
            return {"graph": [g.json_data, g.zoom_token]}
        if isinstance(result, list):
            return {"messages": [m.id for m in result]}
        return {"value": result}

    async def collect(gen):
        return [m async for m in gen]

    mem = BytesIO(b"x")
    mem.name = "mem.pdf"
    cases = [
        ("send basic", client.send_poll("me", "Q?", [opt("A"), opt("B")])),
        ("send quiz", client.send_poll(
            "me", "**Quiz**?", [opt("A"), opt("B"), opt("C")], type=enums.PollType.QUIZ,
            correct_option_id=1, explanation="**why** not", explanation_media=types.InputMediaPhoto(
                p("photo.jpg")), media=types.InputMediaPhoto("https://example.com/a.jpg"),
            description="see __this__", is_anonymous=False, allows_multiple_answers=True,
            open_period=60, close_date=None, is_closed=True, allow_adding_options=True,
            allows_revoting=False, shuffle_options=True, hide_results_until_closes=True,
            members_only=True, country_codes=["ID"], reply_to_message_id=3,
            disable_notification=True, protect_content=True, schedule_date=None,
            message_effect_id=42)),
        ("send quiz ids", client.send_poll(
            "me", "Q", [opt("A"), opt("B"), opt("C")], type=enums.PollType.QUIZ,
            correct_option_ids=[0, 2], correct_option_id=1, explanation="plain")),
        ("send regular drops quiz fields", client.send_poll(
            "me", "Q", [opt("A"), opt("B")], correct_option_ids=[1], explanation="e",
            explanation_media=types.InputMediaPhoto(p("photo.jpg")), allows_revoting=True)),
        ("send quiz empty explanation", client.send_poll(
            "me", "Q", [opt("A"), opt("B")], type=enums.PollType.QUIZ, correct_option_id=1,
            explanation="<b></b>", explanation_media=types.InputMediaPhoto(PHOTO_ID))),
        ("send option media", client.send_poll("me", "Q", [
            opt("photo", media=types.InputMediaPhoto(p("photo.jpg"))),
            opt("video", media=types.InputMediaVideo(
                p("clip.mp4"), thumb=p("thumb.jpg"), width=640, height=480, duration=5,
                file_name="custom.mp4", supports_streaming=True)),
            opt("animation", media=types.InputMediaAnimation(p("clip.mp4"), width=1, height=2,
                                                             duration=3)),
            opt("audio", media=types.InputMediaAudio(p("track"), duration=9, performer="P",
                                                     title="T")),
            opt("document", media=types.InputMediaDocument(mem)),
            opt("file id", media=types.InputMediaPhoto(PHOTO_ID)),
            opt("url", media=types.InputMediaDocument("https://example.com/r.pdf")),
            opt("live", media=types.InputMediaPhoto(p("photo.jpg"), live_video=p("live.mp4"))),
        ])),
        ("send entities", client.send_poll(
            "me", "<b>Q</b> **x**", [opt("**a**"), opt("b", entities=[
                types.MessageEntity(type=enums.MessageEntityType.ITALIC, offset=0, length=1)])],
            question_parse_mode=enums.ParseMode.HTML, description="d", description_entities=[
                types.MessageEntity(type=enums.MessageEntityType.BOLD, offset=0, length=1)])),
        ("send business", client.send_poll("me", "Q", [opt("A"), opt("B")],
                                           business_connection_id=BC)),
        ("vote one", client.vote_poll("me", 5, 1)),
        ("vote many", client.vote_poll("me", 5, [0, 2])),
        ("vote none", client.vote_poll("me", 5, [])),
        ("stop", client.stop_poll("me", 5)),
        ("stop markup business", client.stop_poll(
            "me", 5, reply_markup=types.InlineKeyboardMarkup(
                [[types.InlineKeyboardButton("x", callback_data="y")]]),
            business_connection_id=BC)),
        ("add option", client.add_poll_option(
            "me", 5, "new **opt**", media=types.InputMediaPhoto("https://example.com/a.jpg"))),
        ("add plain option", client.add_poll_option("me", 5, "plain")),
        ("delete option", client.delete_poll_option("me", 5, b"1")),
        ("statistics", client.get_poll_vote_statistics("me", 5)),
        ("statistics dark", client.get_poll_vote_statistics("me", 5, is_dark=True)),
        ("unread all", collect(client.get_unread_poll_votes("me"))),
        ("unread one", collect(client.get_unread_poll_votes("me", message_thread_id=7, limit=1))),
        ("read all", client.read_all_chat_poll_votes("me", message_thread_id=7)),
    ]

    data = []
    for name, call in cases:
        captured.clear()
        answers.clear()
        state.clear()
        result = await call
        for query in captured:
            q = inner(query)
            if hasattr(q, "random_id"):
                q.random_id = 0
            if isinstance(q, raw.functions.messages.SendMedia):
                q.media.poll.id = 0
        data.append({"case": name, **described(result),
                     "requests": [q.write().hex() for q in captured], "answers": list(answers)})

    OUT.write_text(json.dumps({"file_ids": {"photo": PHOTO_ID}, "cases": data}, indent=1) + "\n")


asyncio.run(main())
