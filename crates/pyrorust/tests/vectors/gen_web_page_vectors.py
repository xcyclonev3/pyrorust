#!/usr/bin/env python3
"""Golden requests of pyrofork's send_web_page: every request, the answers
given to them and what pyrofork returns or raises.

pyrofork's Client runs offline as a user: resolve_peer answers
inputPeerChannel(400, 4) for -1000000000400 and inputPeerUser(id, 7 * id) for
a user id.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_web_page_vectors.py
"""
import asyncio
import json
from datetime import datetime
from io import BytesIO
from pathlib import Path

from pyrogram import Client, enums, raw, types
from pyrogram.raw.core import TLObject

OUT = Path(__file__).resolve().parent / "pyrofork_web_page.json"
ME_ID = 5000000001
DATE = 1_700_000_000
SUPERGROUP = -1000000000400
r = raw.types

BOB = r.User(id=8, access_hash=56, first_name="Bob")
SUPER = r.Channel(id=400, access_hash=4, title="Super", photo=r.ChatPhotoEmpty(), date=DATE, megagroup=True)


async def main():
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    await client.storage.open()
    await client.storage.dc_id(2)
    await client.storage.user_id(ME_ID)
    await client.storage.is_bot(False)
    client.me = types.User(id=ME_ID, first_name="Me")
    captured, answers, queue = [], [], []

    async def resolve_peer(peer_id):
        if peer_id == SUPERGROUP:
            return r.InputPeerChannel(channel_id=400, access_hash=4)
        return r.InputPeerUser(user_id=peer_id, access_hash=7 * peer_id)

    async def invoke(query, *args, **kwargs):
        captured.append(query)
        answer = queue.pop(0)
        answers.append(answer.write().hex())
        return TLObject.read(BytesIO(answer.write()))

    client.resolve_peer = resolve_peer
    client.invoke = invoke

    def sent(chat_id, text, update=r.UpdateNewMessage, **kwargs):
        peer = r.PeerUser(user_id=chat_id) if chat_id > 0 else r.PeerChannel(channel_id=400)
        message = r.Message(id=60, peer_id=peer, date=DATE, message=text, out=True,
                            media=r.MessageMediaWebPage(webpage=r.WebPageEmpty(id=1)))
        if update is r.UpdateBotNewBusinessMessage:
            u = update(connection_id="bc1", message=message, qts=1)
        elif update is r.UpdateNewScheduledMessage:
            u = update(message=message)
        else:
            u = update(message=message, pts=1, pts_count=1)
        return r.Updates(updates=[u], users=[BOB], chats=[SUPER], date=DATE, seq=0)

    keyboard = types.InlineKeyboardMarkup([[types.InlineKeyboardButton("Go", callback_data="go")]])
    link = types.MessageEntity(type=enums.MessageEntityType.TEXT_LINK, offset=0, length=5, url="https://ent.example")

    cases = [
        ("url", lambda: client.send_web_page(8, "https://example.com/a"), [sent(8, "")]),
        ("first url", lambda: client.send_web_page(8, text="see https://example.org/x?y=1. and http://b.co"),
         [sent(8, "see https://example.org/x?y=1. and http://b.co")]),
        ("first url http", lambda: client.send_web_page(8, text="at http://plain.example/p"),
         [sent(8, "at http://plain.example/p")]),
        ("first url bare domain", lambda: client.send_web_page(8, text="go to https://example.com"),
         [sent(8, "go to https://example.com")]),
        ("text link", lambda: client.send_web_page(8, text="[here](https://link.example/p) https://later.example/q"),
         [sent(8, "here https://later.example/q")]),
        ("url and text", lambda: client.send_web_page(8, "https://given.example", "**bold** https://other.example/z"),
         [sent(8, "bold https://other.example/z")]),
        ("entities", lambda: client.send_web_page(8, text="click https://no.example", entities=[link]),
         [sent(8, "click https://no.example")]),
        ("no url", lambda: client.send_web_page(8, text="nothing here"), []),
        ("nothing", lambda: client.send_web_page(8), []),
        ("large", lambda: client.send_web_page(8, "https://l.example", large_media=True), [sent(8, "")]),
        ("small", lambda: client.send_web_page(8, "https://s.example", "x", large_media=False), [sent(8, "x")]),
        ("every option", lambda: client.send_web_page(
            SUPERGROUP, text="<b>x</b> **y** https://e.example/1", parse_mode=enums.ParseMode.HTML, invert_media=True,
            disable_notification=True, message_thread_id=3, reply_to_message_id=4, quote_text="**q**",
            quote_parse_mode=enums.ParseMode.MARKDOWN, schedule_date=datetime.fromtimestamp(1_800_000_000),
            protect_content=True, allow_paid_broadcast=True, message_effect_id=77, reply_markup=keyboard),
         [sent(SUPERGROUP, "x **y** https://e.example/1", r.UpdateNewScheduledMessage)]),
        ("story reply", lambda: client.send_web_page(8, "https://st.example", reply_to_story_id=5), [sent(8, "")]),
        ("short sent", lambda: client.send_web_page(8, text="**hi** https://s.example/a", reply_markup=keyboard),
         [r.UpdateShortSentMessage(out=True, id=70, pts=1, pts_count=1, date=DATE)]),
        ("business", lambda: client.send_web_page(8, "https://b.example", business_connection_id="bc1"),
         [sent(8, "", r.UpdateBotNewBusinessMessage)]),
        ("business plain update", lambda: client.send_web_page(8, "https://b.example", business_connection_id="bc1"),
         [sent(8, "")]),
        ("no message", lambda: client.send_web_page(8, "https://n.example"),
         [r.Updates(updates=[], users=[], chats=[], date=DATE, seq=0)]),
    ]

    def entities(es):
        return es and [[e.type.name, e.offset, e.length, e.url] for e in es]

    def described(m):
        return {"message": m and [m.id, m.chat.id, m.text or None, entities(m.entities), bool(m.outgoing),
                                  bool(m.scheduled), m.business_connection_id, bool(m.reply_markup)]}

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

    OUT.write_text(json.dumps({"cases": out}, indent=1) + "\n")
    print(f"{len(out)} cases -> {OUT}")


if __name__ == "__main__":
    asyncio.run(main())
