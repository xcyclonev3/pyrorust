#!/usr/bin/env python3
"""Golden requests of pyrofork's widget methods (every request, the answers
given to them and what pyrofork returns or raises), and what pyrofork's
decompress_widget_html reads from compressed payloads.

pyrofork's Client runs offline as a bot on data center 2: resolve_peer
answers inputPeerUser(id, 7 * id).

    .venv/bin/python crates/pyrorust/tests/vectors/gen_widget_vectors.py
"""
import asyncio
import gzip
import json
import zlib
from io import BytesIO
from pathlib import Path

from pyrogram import Client, enums, raw, types, utils
from pyrogram.raw.core import TLObject
from pyrogram.types.messages_and_media.widget import MAX_WIDGET_HTML_SIZE, decompress_widget_html

OUT = Path(__file__).resolve().parent / "pyrofork_widgets.json"
BOT_ID = 6000000001
DATE = 1_700_000_000
r = raw.types

HTML = "<b>Widget</b> ünïcode"


def raw_deflate(data):
    c = zlib.compressobj(wbits=-15)
    return c.compress(data) + c.flush()


def payloads():
    html = HTML.encode()
    z = zlib.compress(html)
    g = gzip.compress(html, mtime=0)
    bad_adler = z[:-1] + bytes([z[-1] ^ 1])
    bad_crc = bytearray(g)
    bad_crc[-5] ^= 1
    named = bytearray(g)
    named[3] |= 8  # FNAME
    named = bytes(named[:10]) + b"w.html\0" + bytes(named[10:])
    return [
        ("zlib", z),
        ("gzip", g),
        ("gzip named", named),
        ("empty html", zlib.compress(b"")),
        ("raw deflate", raw_deflate(html)),
        ("nothing", b""),
        ("not compressed", html),
        ("zlib cut", z[:-3]),
        ("zlib cut checksum", z[:-1]),
        ("gzip cut", g[:-3]),
        ("gzip cut body", g[:12]),
        ("zlib bad checksum", bad_adler),
        ("gzip bad crc", bytes(bad_crc)),
        ("zlib then bytes", z + b"tail"),
        ("gzip then bytes", g + b"tail"),
        ("two gzip members", g + gzip.compress(b"second", mtime=0)),
        ("biggest", zlib.compress(b"a" * MAX_WIDGET_HTML_SIZE, 9)),
        ("too big", zlib.compress(b"a" * (MAX_WIDGET_HTML_SIZE + 1), 9)),
        ("gzip biggest", gzip.compress(b"b" * MAX_WIDGET_HTML_SIZE, 9, mtime=0)),
        ("gzip too big", gzip.compress(b"b" * (MAX_WIDGET_HTML_SIZE + 1), 9, mtime=0)),
        ("invalid utf-8", zlib.compress(b"\xff\xfe<b>")),
        ("utf-8 cut", zlib.compress(html[:-1])),
        ("utf-8 cut char", zlib.compress("ü".encode()[:1])),
        ("gzip magic only", b"\x1f\x8b"),
    ]


def widget_media(payload, **kwargs):
    return r.MessageMediaWidget(width=kwargs.pop("width", 300), height=kwargs.pop("height", 200), payload=payload,
                                **kwargs)


def sent(media, message_id=40, caption=""):
    return r.Updates(updates=[
        r.UpdateMessageID(id=message_id, random_id=1),
        r.UpdateNewMessage(message=r.Message(
            id=message_id, peer_id=r.PeerUser(user_id=8), from_id=r.PeerUser(user_id=BOT_ID), out=True, date=DATE,
            message=caption, media=media), pts=1, pts_count=1)],
        users=[r.User(id=8, access_hash=56, first_name="Bob"),
               r.User(id=BOT_ID, access_hash=1, first_name="Bot", bot=True, bot_info_version=1, is_self=True)], chats=[], date=DATE, seq=0)


async def main():
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    await client.storage.open()
    await client.storage.dc_id(2)
    await client.storage.user_id(BOT_ID)
    await client.storage.is_bot(True)
    client.me = types.User(id=BOT_ID, first_name="Bot", is_bot=True)
    captured, answers, queue = [], [], []

    async def resolve_peer(peer_id):
        return r.InputPeerUser(user_id=peer_id, access_hash=7 * peer_id)

    async def invoke(query, *args, **kwargs):
        captured.append(query)
        answer = queue.pop(0)
        if isinstance(answer, bool):
            answers.append("b5757299" if answer else "379779bc")
            return answer
        answers.append(answer.write().hex())
        return TLObject.read(BytesIO(answer.write()))

    client.resolve_peer = resolve_peer
    client.invoke = invoke
    gz = gzip.compress(HTML.encode(), mtime=0)
    inline_id = utils.pack_inline_message_id(r.InputBotInlineMessageID(dc_id=2, id=12, access_hash=34))
    no_updates = r.Updates(updates=[], users=[], chats=[], date=DATE, seq=0)

    cases = [
        ("send widget", lambda: client.send_widget(
            8, HTML, width=300, height=200, public_data="pub", chat_data="chat", allow_queries=True, is_shared=True,
            caption="**hi**", parse_mode=enums.ParseMode.MARKDOWN, disable_notification=True,
            reply_to_message_id=5, protect_content=True, message_effect_id=9),
         [sent(widget_media(gz, public_data="pub", chat_data="chat", can_query=True, widget_id=77,
                            public_data_hash=1), caption="hi")]),
        ("send widget defaults", lambda: client.send_widget(8, "<i>x</i>"),
         [sent(widget_media(zlib.compress(b"<i>x</i>"), width=0, height=0, is_copy=True))]),
        ("send widget empty", lambda: client.send_widget(8, ""), []),
        ("send widget unreadable", lambda: client.send_widget(8, "<i>x</i>", width=10),
         [sent(widget_media(b"not compressed"))]),
        ("send shared", lambda: client.send_shared_widget(8, 77, chat_data="chat", caption="cap"),
         [sent(widget_media(gz, widget_id=77, chat_data="chat"), caption="cap")]),
        ("send shared plain", lambda: client.send_shared_widget(8, 78),
         [sent(widget_media(gz, widget_id=78))]),
        ("edit data", lambda: client.edit_message_widget_data(chat_id=8, message_id=5, public_data="pub"),
         [no_updates]),
        ("edit data both", lambda: client.edit_message_widget_data(8, 5, public_data="pub", chat_data="chat"),
         [no_updates]),
        ("edit data nothing", lambda: client.edit_message_widget_data(8, 5), [no_updates]),
        ("edit inline", lambda: client.edit_message_widget_data(inline_message_id=inline_id, chat_data="chat"),
         [True]),
        ("edit shared", lambda: client.edit_shared_widget_data(77, "pub", cache_time=60), [True]),
        ("edit shared no cache", lambda: client.edit_shared_widget_data(77, ""), [False]),
        ("answer", lambda: client.answer_widget_query("123", "data"), [True]),
        ("answer nothing", lambda: client.answer_widget_query(124), [True]),
    ]

    def described(result):
        if isinstance(result, bool):
            return {"value": result}
        w = result.widget
        return {"message": [result.id, result.chat.id, result.caption, result.media.name, w and [
            w.html, w.id, w.width, w.height, w.public_data, w.chat_data, w.can_send_queries, w.is_copy]]}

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

    def read(payload):
        # The biggest HTML as its letter and length
        html = decompress_widget_html(payload)
        return html if html is None or len(html) < 1000 else {"repeat": html[0], "len": len(html)}

    html = [[name, payload.hex(), read(payload)] for name, payload in payloads()]
    OUT.write_text(json.dumps({"cases": out, "inline_message_id": inline_id, "html": html}, indent=1,
                              ensure_ascii=False) + "\n")
    print(f"{len(out)} cases, {len(html)} payloads -> {OUT}")


if __name__ == "__main__":
    asyncio.run(main())
