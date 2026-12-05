#!/usr/bin/env python3
"""Golden requests of pyrofork's edit_message_reply_markup,
edit_message_live_location and stop_message_live_location: every request,
the answers given to them and what pyrofork returns or raises.

pyrofork's Client runs offline as a bot: resolve_peer answers
inputPeerChannel(400, 4) for -1000000000400 and inputPeerUser(id, 7 * id) for
a user id.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_message_edit_vectors.py
"""
import asyncio
import json
from io import BytesIO
from pathlib import Path

from pyrogram import Client, raw, types, utils
from pyrogram.raw.core import TLObject

OUT = Path(__file__).resolve().parent / "pyrofork_message_edit.json"
ME_ID = 5000000001
DATE = 1_700_000_000
SUPERGROUP = -1000000000400
r = raw.types

BOB = r.User(id=8, access_hash=56, first_name="Bob")
SUPER = r.Channel(id=400, access_hash=4, title="Super", photo=r.ChatPhotoEmpty(), date=DATE, megagroup=True)
INLINE_ID = utils.pack_inline_message_id(r.InputBotInlineMessageID(dc_id=2, id=77, access_hash=88))


def peer(chat_id):
    if chat_id > 0:
        return r.PeerUser(user_id=chat_id)
    return r.PeerChannel(channel_id=-1000000000000 - chat_id)


def message(chat_id, msg_id, message="", **kw):
    return r.Message(id=msg_id, peer_id=peer(chat_id), date=DATE, message=message, out=True, edit_date=DATE + 1,
                     from_id=r.PeerUser(user_id=ME_ID) if chat_id < 0 else None, **kw)


def live(chat_id, msg_id, **kw):
    return message(chat_id, msg_id, media=r.MessageMediaGeoLive(
        geo=r.GeoPoint(long=2.5, lat=1.5, access_hash=0), period=60), **kw)


def updates(*items):
    return r.Updates(updates=list(items), users=[BOB], chats=[SUPER], date=DATE, seq=0)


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
            return r.InputPeerChannel(channel_id=400, access_hash=4)
        return r.InputPeerUser(user_id=peer_id, access_hash=7 * peer_id)

    async def invoke(query, *args, **kwargs):
        captured.append(query)
        answer = queue.pop(0)
        if isinstance(answer, bool):
            answers.append("b5757299" if answer else "379779bc")
            return answer
        answers.append(answer.write().hex())
        return TLObject.read(BytesIO(answer.write()))

    class Session:
        async def invoke(self, query, *args, **kwargs):
            return await invoke(query)

    async def get_session(client, dc_id):
        assert dc_id == 2
        return Session()

    import pyrogram.methods.messages.raw_media_edit as raw_media_edit
    raw_media_edit.get_session = get_session
    client.resolve_peer = resolve_peer
    client.invoke = invoke
    keyboard = types.InlineKeyboardMarkup([[types.InlineKeyboardButton("Go", callback_data="go")]])
    raw_keyboard = r.ReplyInlineMarkup(rows=[r.KeyboardInlineButtonRow(buttons=[
        r.KeyboardInlineButton(text="Go", type=r.InlineButtonTypeCallback(data=b"go"))])])
    edited = updates(r.UpdateEditMessage(message=message(8, 40, message="hi", reply_markup=raw_keyboard),
                                         pts=1, pts_count=1))
    replied = r.messages.Messages(messages=[r.Message(id=39, peer_id=peer(8), date=DATE, message="earlier")],
                                  topics=[], chats=[], users=[BOB])

    cases = [
        ("reply markup", lambda: client.edit_message_reply_markup(8, 40, keyboard), [edited]),
        ("remove reply markup", lambda: client.edit_message_reply_markup(SUPERGROUP, 41), [updates(
            r.UpdateEditChannelMessage(message=message(SUPERGROUP, 41, message="x"), pts=1, pts_count=1))]),
        ("reply markup no message", lambda: client.edit_message_reply_markup(8, 40), [updates()]),
        ("reply markup with a reply", lambda: client.edit_message_reply_markup(8, 42, keyboard), [updates(
            r.UpdateEditMessage(message=message(8, 42, message="re", reply_to=r.MessageReplyHeader(
                reply_to_msg_id=39)), pts=1, pts_count=1)), replied]),
        ("reply markup business", lambda: client.edit_message_reply_markup(
            8, 40, keyboard, business_connection_id="bc1"), [edited]),
        ("live location", lambda: client.edit_message_live_location(
            1.5, 2.5, 8, 40, live_period=0, horizontal_accuracy=3.2, heading=0, proximity_alert_radius=50,
            reply_markup=keyboard), [updates(r.UpdateEditMessage(message=live(8, 40), pts=1, pts_count=1))]),
        ("live location period and heading", lambda: client.edit_message_live_location(
            -1.25, 100.75, SUPERGROUP, 41, live_period=120, heading=90, horizontal_accuracy=-1),
         [updates(r.UpdateEditChannelMessage(message=live(SUPERGROUP, 41), pts=1, pts_count=1))]),
        ("live location rounded accuracy", lambda: client.edit_message_live_location(1.5, 2.5, SUPERGROUP, 41, horizontal_accuracy=0.4),
         [updates(r.UpdateEditChannelMessage(message=live(SUPERGROUP, 41), pts=1, pts_count=1))]),
        ("live location zeros", lambda: client.edit_message_live_location(1.5, 2.5, SUPERGROUP, 41, horizontal_accuracy=0, heading=0, live_period=0),
         [updates(r.UpdateEditChannelMessage(message=live(SUPERGROUP, 41), pts=1, pts_count=1))]),
        ("live location forever", lambda: client.edit_message_live_location(1.5, 2.5, SUPERGROUP, 41, live_period=0x7FFFFFFF),
         [updates(r.UpdateEditChannelMessage(message=live(SUPERGROUP, 41), pts=1, pts_count=1))]),
        ("live location no alerts", lambda: client.edit_message_live_location(1.5, 2.5, SUPERGROUP, 41, proximity_alert_radius=0),
         [updates(r.UpdateEditChannelMessage(message=live(SUPERGROUP, 41), pts=1, pts_count=1))]),
        ("live location business", lambda: client.edit_message_live_location(
            1.5, 2.5, 8, 40, business_connection_id="bc1"), [updates(r.UpdateBotEditBusinessMessage(
                connection_id="bc1", message=live(8, 40), qts=1))]),
        ("live location no message", lambda: client.edit_message_live_location(1.5, 2.5, 8, 40), [updates()]),
        ("stop live location", lambda: client.stop_message_live_location(8, 40), [updates(
            r.UpdateEditMessage(message=live(8, 40), pts=1, pts_count=1))]),
        ("stop live location with keyboard", lambda: client.stop_message_live_location(
            SUPERGROUP, 41, reply_markup=keyboard, business_connection_id="bc1"), [updates(
                r.UpdateBotEditBusinessMessage(connection_id="bc1", message=live(SUPERGROUP, 41), qts=1))]),
        ("inline live location", lambda: client.edit_message_live_location(
            1.5, 2.5, inline_message_id=INLINE_ID, live_period=60, horizontal_accuracy=1500.5,
            reply_markup=keyboard), [True]),
        ("stop inline live location", lambda: client.stop_message_live_location(
            inline_message_id=INLINE_ID), [True]),
        ("inline with business", lambda: client.stop_message_live_location(
            inline_message_id=INLINE_ID, business_connection_id="bc1"), []),
    ]

    def described(result):
        if result is None:
            return {"message": None}
        if result is True:
            return {"value": True}
        m = result
        return {"message": [m.id, m.chat.id, m.text, m.business_connection_id,
                            m.location and [m.location.latitude, m.location.longitude],
                            m.reply_to_message and [m.reply_to_message.id, m.reply_to_message.text],
                            bool(m.reply_markup)]}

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

    OUT.write_text(json.dumps({"inline_message_id": INLINE_ID, "cases": out}, indent=1) + "\n")
    print(f"{len(out)} cases -> {OUT}")


if __name__ == "__main__":
    asyncio.run(main())
