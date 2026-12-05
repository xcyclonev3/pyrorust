#!/usr/bin/env python3
"""Golden requests of pyrofork's ephemeral messages: send_ephemeral_message,
edit_ephemeral_message, edit_ephemeral_message_caption,
delete_ephemeral_message, report_ephemeral_message,
request_ephemeral_callback_answer and the bound methods of EphemeralMessage
(reply, edit, delete) and of CallbackQuery (reply_with_ephemeral_message), with
the ephemeral messages parsed from the answers, and the ephemeral updates as
the dispatcher parses them (handler and parsed update).
Every request in order, uploads included, the answers given to them and what
pyrofork returns or raises.

pyrofork's Client runs offline as a bot: the chat is the supergroup
-1001234567890 (inputPeerChannel(1234567890, 99)), users are
inputPeerUser(id, 7 * id), save_file answers a fixed inputFile (id 2 for
thumbnails, else 1; name "f"), messages.uploadMedia answers photo / document
9000 + n, random ids are 0.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_ephemeral_vectors.py
"""
import asyncio
import json
import os
import tempfile
from io import BytesIO
from pathlib import Path

from pyrogram import Client, enums, raw, types
from pyrogram.file_id import FileId, FileType, ThumbnailSource
from pyrogram.raw.core import TLObject

OUT = Path(__file__).resolve().parent / "pyrofork_ephemeral.json"
ME_ID = 5000000001
CHAT = -1001234567890
CHANNEL_ID = 1234567890
PHOTO_FILE_ID = FileId(
    file_type=FileType.PHOTO, dc_id=2, file_reference=b"ref", media_id=111, access_hash=222,
    volume_id=0, thumbnail_source=ThumbnailSource.THUMBNAIL,
    thumbnail_file_type=FileType.PHOTO, thumbnail_size="y", local_id=0,
).encode()
r = raw.types

USERS = [
    r.User(id=7, access_hash=49, first_name="Receiver"),
    r.User(id=99, access_hash=693, first_name="Sender"),
]
CHATS = [r.Channel(id=CHANNEL_ID, access_hash=99, title="Group", photo=r.ChatPhotoEmpty(), date=0, megagroup=True)]


def ephemeral(**kwargs):
    fields = dict(id=5, from_id=r.PeerUser(user_id=99), peer_id=r.PeerChannel(channel_id=CHANNEL_ID), receiver_id=7,
                  date=1700000000, message="only for you")
    fields.update(kwargs)
    return r.EphemeralMessage(**fields)


def updates(*items, users=USERS, chats=CHATS):
    return r.Updates(updates=list(items), users=users, chats=chats, date=1, seq=0)


def new(**kwargs):
    return updates(r.UpdateNewEphemeralMessage(message=ephemeral(out=True, **kwargs)))


def edited(**kwargs):
    return updates(r.UpdateEditEphemeralMessage(message=ephemeral(out=True, **kwargs)))


KEYBOARD = r.ReplyInlineMarkup(rows=[r.KeyboardInlineButtonRow(buttons=[
    r.KeyboardInlineButton(text="ok", type=r.InlineButtonTypeCallback(data=b"ok"))])])
PHOTO = r.Photo(id=2001, access_hash=66, file_reference=b"p", date=1, dc_id=2,
                sizes=[r.PhotoSize(type="m", w=320, h=200, size=100)])

# Messages parsed for the bound methods: (name, answer whose first new ephemeral message is used)
PARSED = {
    "full": new(entities=[r.MessageEntityBold(offset=0, length=4)], top_msg_id=3, chat_instance=-77, noforwards=True,
                anchor_msg_id=40, reply_to=r.MessageReplyHeader(reply_to_msg_id=4, reply_to_ephemeral=True),
                reply_markup=KEYBOARD),
    "of a channel": new(from_id=r.PeerChannel(channel_id=CHANNEL_ID)),
}

# Updates parsed by the dispatcher: (name, updates whose first update is parsed with their users and chats)
DISPATCHED = {
    "new": updates(r.UpdateNewEphemeralMessage(message=ephemeral(top_msg_id=3))),
    "edited": updates(r.UpdateEditEphemeralMessage(message=ephemeral(message="changed"))),
    "new template": updates(r.UpdateNewEphemeralMessage(message=ephemeral(welcome_template=True))),
    "edited without chat": updates(r.UpdateEditEphemeralMessage(message=ephemeral(peer_id=None))),
    "deleted": updates(r.UpdateDeleteEphemeralMessages(peer=r.PeerChannel(channel_id=CHANNEL_ID), ids=[5, 6])),
    "deleted unknown group": updates(r.UpdateDeleteEphemeralMessages(peer=r.PeerChat(chat_id=45), ids=[1])),
    "deleted private": updates(r.UpdateDeleteEphemeralMessages(peer=r.PeerUser(user_id=7), ids=[2])),
    "query": updates(r.UpdateEphemeralBotCallbackQuery(
        query_id=77, user_id=7, msg_id=5, data=b"ok", chat_instance=3, message=ephemeral(top_msg_id=4))),
    "query without chat instance": updates(r.UpdateEphemeralBotCallbackQuery(
        query_id=78, user_id=99, msg_id=5, data=b"\xff", message=ephemeral())),
    "query without chat": updates(r.UpdateEphemeralBotCallbackQuery(
        query_id=79, user_id=7, msg_id=5, data=b"ok", message=ephemeral(peer_id=None))),
}


async def main():
    workdir = Path(tempfile.mkdtemp())
    for name in ("photo.jpg",):
        (workdir / name).write_bytes(b"x")

    def p(name):
        return str(workdir / name)

    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    await client.storage.open()
    await client.storage.dc_id(2)
    await client.storage.user_id(ME_ID)
    await client.storage.is_bot(True)
    client.me = types.User(id=ME_ID, is_bot=True, first_name="Test bot")
    client.rnd_id = lambda: 0
    captured, answers, queue = [], [], []

    async def resolve_peer(peer_id):
        if peer_id in (CHAT, "group"):
            return r.InputPeerChannel(channel_id=CHANNEL_ID, access_hash=99)
        if peer_id in ("me", "self", ME_ID):
            return r.InputPeerSelf()
        return r.InputPeerUser(user_id=peer_id, access_hash=7 * peer_id)

    async def save_file(path, file_id=None, file_part=0, progress=None, progress_args=()):
        if path is None:
            return None
        name = os.path.basename(getattr(path, "name", None) or str(path))
        return r.InputFile(id=2 if name == "thumb.jpg" else 1, parts=1, name="f", md5_checksum="")

    async def invoke(query, *args, **kwargs):
        captured.append(query)
        if isinstance(query, raw.functions.messages.UploadMedia):
            n = sum(isinstance(q, raw.functions.messages.UploadMedia) for q in captured)
            answer = r.MessageMediaPhoto(photo=r.Photo(
                id=9000 + n, access_hash=10 * n, file_reference=f"ref{n}".encode(), date=0, sizes=[], dc_id=2))
        else:
            answer = queue.pop(0)
        if isinstance(answer, bool):
            answers.append("b5757299" if answer else "379779bc")
            return answer
        answers.append(answer.write().hex())
        return TLObject.read(BytesIO(answer.write()))

    client.resolve_peer = resolve_peer
    client.save_file = save_file
    client.invoke = invoke
    send, edit = client.send_ephemeral_message, client.edit_ephemeral_message
    keyboard = types.InlineKeyboardMarkup([[types.InlineKeyboardButton("ok", callback_data="ok")]])

    async def parsed(name):
        update = PARSED[name]
        message = TLObject.read(BytesIO(update.write()))
        users = {u.id: u for u in message.users}
        chats = {c.id: c for c in message.chats}
        return await types.EphemeralMessage._parse(client, message.updates[0].message, users, chats)

    async def dispatched(name):
        update = TLObject.read(BytesIO(DISPATCHED[name].write()))
        users = {u.id: u for u in update.users}
        chats = {c.id: c for c in update.chats}
        update = update.updates[0]
        return await client.dispatcher.update_parsers[type(update)](update, users, chats)

    async def dispatch(name):
        parsed, handler = await dispatched(name)
        return {"handler": handler.__name__, "parsed": parsed_update(parsed)}

    async def query_reply(name, **kwargs):
        query, _ = await dispatched(name)
        return await query.reply_with_ephemeral_message(**kwargs)

    async def bound(name, method, **kwargs):
        message = await parsed(name)
        return await getattr(message, method)(**kwargs)

    cases = [
        ("text", lambda: send(CHAT, 7, "<b>hi</b>", parse_mode=enums.ParseMode.HTML, reply_to_ephemeral_message_id=4,
                              callback_query_id="123", replace_callback_query_message=True, protect_content=True,
                              reply_markup=keyboard), [new()]),
        ("reply in topic", lambda: send(CHAT, 7, "hi", reply_to_message_id=10, message_thread_id=3), [new()]),
        ("reply to ephemeral 0", lambda: send(CHAT, 7, "hi", reply_to_ephemeral_message_id=0, reply_to_message_id=10),
         [new()]),
        ("thread only", lambda: send(CHAT, 7, "hi", message_thread_id=3), [new()]),
        ("photo id", lambda: send(CHAT, 7, media=types.InputMediaPhoto(PHOTO_FILE_ID, caption="pic", has_spoiler=True),
                                  invert_media=True), [new(media=r.MessageMediaPhoto(photo=PHOTO, spoiler=True),
                                                           message="pic")]),
        ("photo upload", lambda: send(CHAT, 7, media=types.InputMediaPhoto(p("photo.jpg"))), [new()]),
        ("rich", lambda: send(CHAT, 7, rich_message=types.InputRichMessage(types.RichMessageSourceHtml("<p>rich</p>"))),
         [new()]),
        ("force reply", lambda: send(CHAT, 7, "x", reply_markup=types.ForceReply(selective=True)), [new()]),
        ("self", lambda: send(CHAT, "me", "x"), [new()]),
        ("channel receiver", lambda: send(CHAT, "group", "x"), []),
        ("nothing", lambda: send(CHAT, 7), []),
        ("text and media", lambda: send(CHAT, 7, "a", media=types.InputMediaPhoto(PHOTO_FILE_ID)), []),
        ("no update", lambda: send(CHAT, 7, "x"), [updates()]),
        ("edit answered", lambda: send(CHAT, 7, "x"), [edited()]),
        ("update short", lambda: send(CHAT, 7, "x"), [r.UpdateShort(
            update=r.UpdateNewEphemeralMessage(message=ephemeral()), date=1)]),
        ("welcome template", lambda: send(CHAT, 7, "x"), [new(welcome_template=True)]),
        ("no chat", lambda: send(CHAT, 7, "x"), [new(peer_id=None)]),
        ("full", lambda: send(CHAT, 7, "x"), [PARSED["full"]]),
        ("media", lambda: send(CHAT, 7, "x"), [new(media=r.MessageMediaPhoto(photo=PHOTO, spoiler=True), message="look",
                                                  reply_to=r.MessageReplyHeader(reply_to_msg_id=9))]),
        ("web page", lambda: send(CHAT, 7, "x"), [new(media=r.MessageMediaWebPage(
            webpage=r.WebPageEmpty(id=1, url="https://x.org")), message="see https://x.org")]),
        ("unknown chat and receiver", lambda: send(CHAT, 7, "x"), [updates(
            r.UpdateNewEphemeralMessage(message=ephemeral(receiver_id=555)), users=USERS[1:], chats=[])]),
        ("of a channel", lambda: send(CHAT, 7, "x"), [PARSED["of a channel"]]),
        ("second update", lambda: send(CHAT, 7, "x"), [updates(
            r.UpdateEditEphemeralMessage(message=ephemeral(id=1)), r.UpdateNewEphemeralMessage(message=ephemeral(id=2)),
            r.UpdateNewEphemeralMessage(message=ephemeral(id=3)))]),
        ("combined", lambda: send(CHAT, 7, "x"), [r.UpdatesCombined(
            updates=[r.UpdateNewEphemeralMessage(message=ephemeral(id=8))], users=USERS, chats=CHATS, date=1,
            seq_start=0, seq=0)]),
        ("edit text", lambda: edit(CHAT, 7, 5, "new **text**"), [edited()]),
        ("edit markup", lambda: edit(CHAT, 7, 5, reply_markup=keyboard), [edited()]),
        ("edit media", lambda: edit(CHAT, 7, 5, media=types.InputMediaPhoto(p("photo.jpg"), caption="c"),
                                    invert_media=True), [edited()]),
        ("edit rich", lambda: edit(CHAT, 7, 5, rich_message=types.InputRichMessage(
            types.RichMessageSourceMarkdown("*r*"))), [edited()]),
        ("edit text and rich", lambda: edit(CHAT, 7, 5, "a", rich_message=types.InputRichMessage(
            types.RichMessageSourceMarkdown("r"))), []),
        ("edit answered new", lambda: edit(CHAT, 7, 5, "x"), [new()]),
        ("edit caption", lambda: client.edit_ephemeral_message_caption(
            CHAT, 7, 5, "<i>cap</i>", invert_media=True, reply_markup=keyboard), [edited()]),
        ("edit caption entities", lambda: client.edit_ephemeral_message_caption(
            CHAT, 7, 5, "cap", caption_entities=[types.MessageEntity(type=enums.MessageEntityType.BOLD, offset=0,
                                                                     length=3)]), [edited()]),
        ("delete", lambda: client.delete_ephemeral_message(CHAT, 7, 5), [True]),
        ("delete refused", lambda: client.delete_ephemeral_message(CHAT, "me", 6), [False]),
        ("report options", lambda: client.report_ephemeral_message(CHAT, 5), [r.ReportResultChooseOption(
            title="Why?", options=[r.MessageReportOption(text="Spam", option=b"1"),
                                   r.MessageReportOption(text="Other", option=b"2")])]),
        ("report comment", lambda: client.report_ephemeral_message(CHAT, 5, b"1"), [r.ReportResultAddComment(
            option=b"1", optional=True)]),
        ("reported", lambda: client.report_ephemeral_message(CHAT, 5, b"2", "details"), [r.ReportResultReported()]),
        ("callback answer", lambda: client.request_ephemeral_callback_answer(CHAT, 5, "ok"), [
            r.messages.BotCallbackAnswer(cache_time=0, message="pressed", alert=True)]),
        ("callback answer bytes", lambda: client.request_ephemeral_callback_answer(CHAT, 6, b"\x00\xff"), [
            r.messages.BotCallbackAnswer(cache_time=5, url="https://t.me/x")]),
        ("bound reply", lambda: bound("full", "reply", text="thanks", protect_content=True), [new()]),
        ("bound reply of a channel", lambda: bound("of a channel", "reply", text="x"), []),
        ("bound edit", lambda: bound("full", "edit", text="changed", reply_markup=keyboard), [edited()]),
        ("bound delete", lambda: bound("full", "delete"), [True]),
        ("query reply", lambda: query_reply("query", text="details", replace_message=True), [new()]),
        ("query reply plain", lambda: query_reply("query without chat instance", text="x", protect_content=True),
         [new()]),
    ] + [
        (f"dispatch {name}", lambda name=name: dispatch(name), []) for name in DISPATCHED
    ]

    def user_id(u):
        return u.id if u else None

    def message_described(m):
        markup = m.reply_markup
        return [
            m.id, m.chat.id, m.chat.type.name, m.chat.title, user_id(m.receiver),
            int(m.date.timestamp()) if m.date else None,
            user_id(m.from_user), m.sender_chat.id if m.sender_chat else None, m.message_thread_id,
            m.reply_to_message_id, m.reply_to_ephemeral_message_id, m.anchor_message_id, m.chat_instance,
            bool(m.outgoing), bool(m.has_protected_content), m.text,
            [[e.type.name, e.offset, e.length] for e in (m.entities or m.caption_entities or [])], m.caption,
            m.media.name if m.media else None, bool(m.has_media_spoiler), bool(m.invert_media),
            m.photo.file_id if m.photo else None,
            [[b.text, b.callback_data] for row in markup.inline_keyboard for b in row] if markup else None,
            m.web_page_preview.webpage.url if m.web_page_preview else None,
        ]

    def parsed_update(parsed):
        if parsed is None:
            return None
        if isinstance(parsed, types.CallbackQuery):
            data = parsed.data
            return {"query": [parsed.id, user_id(parsed.from_user), data.hex() if isinstance(data, bytes) else
                              data.encode().hex(), parsed.chat_instance, parsed.message is None,
                              message_described(parsed.ephemeral_message)]}
        if isinstance(parsed, list):
            return {"deleted": [message_described(m) for m in parsed]}
        return {"ephemeral": message_described(parsed)}

    def described(result):
        if isinstance(result, dict):
            return result
        if isinstance(result, bool):
            return {"value": result}
        if result is None:
            return {"value": None}
        if isinstance(result, types.ReportResult):
            return {"report": [result.type.name, result.title, [[o.id.hex(), o.text] for o in result.options or []],
                               result.option_id.hex() if result.option_id is not None else None,
                               bool(result.is_text_optional)]}
        if isinstance(result, raw.types.messages.BotCallbackAnswer):
            return {"answer": result.write().hex()}
        return {"ephemeral": message_described(result)}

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

    OUT.write_text(json.dumps({
        "files": {"photo": PHOTO_FILE_ID},
        "parsed": {name: update.write().hex() for name, update in PARSED.items()},
        "dispatched": {name: update.write().hex() for name, update in DISPATCHED.items()},
        "cases": out,
    }, indent=1, ensure_ascii=False) + "\n")
    print(f"{len(out)} cases -> {OUT}")


if __name__ == "__main__":
    asyncio.run(main())
