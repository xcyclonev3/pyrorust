#!/usr/bin/env python3
"""Golden requests of pyrofork's send_game, set_game_score and
get_game_high_scores: every request, the answers given to them and what
pyrofork returns (Message.game and GameHighScore included).

pyrofork's Client runs offline as a bot: -1001234567890 is the supergroup
inputPeerChannel(1234567890, 99), users are inputPeerUser(id, 7 * id).
random_id is replaced by 0 in the requests.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_game_vectors.py
"""
import asyncio
import json
from datetime import datetime
from io import BytesIO
from pathlib import Path

from pyrogram import Client, enums, raw, types
from pyrogram.raw.core import TLObject

OUT = Path(__file__).resolve().parent / "pyrofork_games.json"
ME_ID = 5000000001
SUPERGROUP = -1001234567890
r = raw.types
CHANNEL = r.Channel(id=1234567890, access_hash=99, title="Group", photo=r.ChatPhotoEmpty(), date=0, megagroup=True)
PHOTO = r.Photo(id=5, access_hash=6, file_reference=b"p", date=1, dc_id=2,
                sizes=[r.PhotoSize(type="x", w=640, h=360, size=99)])
GIF = r.Document(id=8, access_hash=9, file_reference=b"g", date=1, mime_type="video/mp4", size=1000, dc_id=2,
                 attributes=[r.DocumentAttributeVideo(duration=2.5, w=320, h=180),
                             r.DocumentAttributeFilename(file_name="old.mp4"),
                             r.DocumentAttributeAnimated(),
                             r.DocumentAttributeFilename(file_name="intro.mp4")])


def game(**kw):
    fields = dict(id=11, access_hash=12, short_name="tetris", title="Tetris", description="Blocks", photo=PHOTO)
    fields.update(kw)
    return r.MessageMediaGame(game=r.Game(**fields))


def message(msg_id, media, **kw):
    return r.Message(id=msg_id, peer_id=r.PeerChannel(channel_id=1234567890), date=1700000000, message="",
                     media=media, out=True, **kw)


def updates(*items):
    return r.Updates(updates=list(items), users=[], chats=[CHANNEL], date=1, seq=0)


async def main():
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
        return r.InputPeerUser(user_id=peer_id, access_hash=7 * peer_id)

    async def invoke(query, *args, **kwargs):
        if hasattr(query, "random_id"):
            query.random_id = 0
        captured.append(query)
        answer = queue.pop(0)
        answers.append(answer.write().hex())
        return TLObject.read(BytesIO(answer.write()))

    client.resolve_peer = resolve_peer
    client.invoke = invoke
    keyboard = types.InlineKeyboardMarkup([[types.InlineKeyboardButton("Play", callback_data="play")]])

    cases = [
        ("send", lambda: client.send_game(SUPERGROUP, "tetris"), [updates(
            r.UpdateNewChannelMessage(message=message(40, game(document=GIF)), pts=1, pts_count=1))]),
        ("send every option", lambda: client.send_game(
            SUPERGROUP, "snake", disable_notification=True, message_thread_id=3, reply_to_message_id=4,
            protect_content=True, allow_paid_broadcast=True, message_effect_id=77, reply_markup=keyboard,
            reply_to_chat_id=SUPERGROUP, quote_text="q", parse_mode=enums.ParseMode.MARKDOWN,
            schedule_date=datetime.fromtimestamp(1800000000)),
         [updates(r.UpdateNewScheduledMessage(message=message(41, game(photo=r.PhotoEmpty(id=0)),
                                                               from_scheduled=True)))]),
        ("send no message", lambda: client.send_game(SUPERGROUP, "tetris"), [updates()]),
        ("score", lambda: client.set_game_score(7, 100, chat_id=SUPERGROUP, message_id=40), [updates(
            r.UpdateEditChannelMessage(message=message(40, game(), edit_date=1700000001), pts=2, pts_count=1))]),
        ("forced score", lambda: client.set_game_score(9, 5, force=True, disable_edit_message=True,
                                                       chat_id=SUPERGROUP, message_id=40), [updates()]),
        ("high scores", lambda: client.get_game_high_scores(7, SUPERGROUP, 40), [r.messages.HighScores(
            scores=[r.HighScore(pos=1, user_id=7, score=300), r.HighScore(pos=2, user_id=8, score=100),
                    r.HighScore(pos=3, user_id=13, score=1)],
            users=[r.User(id=7, access_hash=49, first_name="Ann"), r.UserEmpty(id=13)])]),
        ("no high scores", lambda: client.get_game_high_scores(9, SUPERGROUP, 41),
         [r.messages.HighScores(scores=[], users=[])]),
    ]

    def described_game(g):
        if g is None:
            return None
        a = g.animation
        return [g.id, g.title, g.short_name, g.description, g.photo.file_id if g.photo else None,
                [a.file_id, a.file_unique_id, a.file_name, a.width, a.height, a.duration, a.mime_type] if a else None]

    def described(result):
        if result is None:
            return {"message": None}
        if result is True:
            return {"value": True}
        if isinstance(result, types.Message):
            return {"message": [result.id, result.chat.id, result.media.name if result.media else None,
                                result.scheduled, described_game(result.game)]}
        return {"scores": [[s.user.id if s.user else None, s.user.first_name if s.user else None, s.score,
                            s.position] for s in result]}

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
