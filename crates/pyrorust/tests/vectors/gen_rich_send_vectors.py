#!/usr/bin/env python3
"""Golden requests of pyrofork's send_rich_message, edit_message_rich_message,
edit_inline_rich_message and get_full_rich_message: every request in order
(uploads included), the answers given to them, and what pyrofork returns or
raises. The rich messages use every input block, text and button.

pyrofork's Client runs offline: resolve_peer answers users with access hash
7 * id (the bot "mybot" is user 20) and "me" / "self" with inputPeerSelf,
save_file answers a fixed inputFile (id 2 for thumbnails, else 1; name "f")
and random ids are 0. The Rust test normalises its requests the same way.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_rich_send_vectors.py
"""
import asyncio
import json
import os
import tempfile
from datetime import datetime, timezone
from io import BytesIO
from pathlib import Path

from pyrogram import Client, enums, raw, types, utils
from pyrogram.errors import InputTextEmpty, MessageIdInvalid, ToLangInvalid
from pyrogram.file_id import FileId, FileType, ThumbnailSource
from pyrogram.raw.core import TLObject

OUT = Path(__file__).resolve().parent / "pyrofork_rich_send.json"

ME_ID = 5000000001
PHOTO_FILE_ID = FileId(
    file_type=FileType.PHOTO, dc_id=2, file_reference=b"ref", media_id=111, access_hash=222,
    volume_id=0, thumbnail_source=ThumbnailSource.THUMBNAIL,
    thumbnail_file_type=FileType.PHOTO, thumbnail_size="y", local_id=0,
).encode()
DOCUMENT_FILE_ID = FileId(
    file_type=FileType.DOCUMENT, dc_id=1, file_reference=b"d", media_id=555, access_hash=666,
).encode()

A, B, HA = types.InlineButton, types.RichTextBold, enums.PageBlockHorizontalAlignment


def rich_message(blocks=None, photos=(), documents=()):
    return raw.types.RichMessage(
        blocks=blocks or [raw.types.PageBlockParagraph(text=raw.types.TextPlain(text="hi"))],
        photos=list(photos), documents=list(documents))


def sent(message_id=10, update=raw.types.UpdateNewMessage, peer=7, rich=True):
    message = raw.types.Message(id=message_id, out=True, peer_id=raw.types.PeerUser(user_id=peer), date=1,
                                message="", rich_message=rich_message() if rich else None)
    return raw.types.Updates(updates=[update(message=message, pts=1, pts_count=1)],
                             users=[raw.types.User(id=7, access_hash=49, first_name="A")], chats=[], date=1, seq=0)


async def main():
    workdir = Path(tempfile.mkdtemp())
    for name in ("photo.jpg", "clip.mp4", "anim.gif", "song.mp3", "voice.ogg", "report.pdf", "thumb.jpg",
                 "noext"):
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
        if peer_id in ("me", "self"):
            return raw.types.InputPeerSelf()
        if peer_id == "mybot":
            return raw.types.InputPeerUser(user_id=20, access_hash=140)
        return raw.types.InputPeerUser(user_id=peer_id, access_hash=7 * peer_id)

    async def save_file(path, file_id=None, file_part=0, progress=None, progress_args=()):
        if path is None:
            return None
        name = os.path.basename(getattr(path, "name", None) or str(path))
        return raw.types.InputFile(id=2 if name == "thumb.jpg" else 1, parts=1, name="f", md5_checksum="")

    async def invoke(query, *args, **kwargs):
        captured.append(query)
        if isinstance(query, raw.functions.messages.UploadMedia):
            n = sum(isinstance(q, raw.functions.messages.UploadMedia) for q in captured)
            if isinstance(query.media, (raw.types.InputMediaUploadedPhoto, raw.types.InputMediaPhotoExternal)):
                answer = raw.types.MessageMediaPhoto(photo=raw.types.Photo(
                    id=9000 + n, access_hash=10 * n, file_reference=f"ref{n}".encode(), date=0, sizes=[], dc_id=2))
            else:
                answer = raw.types.MessageMediaDocument(document=raw.types.Document(
                    id=9000 + n, access_hash=10 * n, file_reference=f"ref{n}".encode(), date=0,
                    mime_type="video/mp4", size=1, dc_id=2, attributes=[]))
        else:
            answer = queue.pop(0)
        if isinstance(answer, Exception):
            answers.append(f"error:{answer.CODE}:{answer.ID}")
            raise answer
        if isinstance(answer, bool):
            answers.append(raw.core.Bool(answer).hex() if hasattr(raw.core, "Bool") else ("b5757299" if answer else "379779bc"))
            return answer
        answers.append(answer.write().hex())
        return TLObject.read(BytesIO(answer.write()))

    client.resolve_peer = resolve_peer
    client.save_file = save_file
    client.invoke = invoke

    when = datetime.fromtimestamp(1_700_000_000, timezone.utc)
    keyboard = types.InlineKeyboardMarkup([[types.InlineKeyboardButton("k", callback_data="kd")]])
    inline_id = utils.pack_inline_message_id(raw.types.InputBotInlineMessageID64(
        dc_id=2, owner_id=ME_ID, id=77, access_hash=-5))

    heading = types.RichTexts([
        "Hi ", B(types.RichTextItalic("you")), types.RichTextUnderline("u"), types.RichTextStrikethrough("s"),
        types.RichTextSpoiler("sp"), types.RichTextSubscript("2"), types.RichTextSuperscript("3"),
        types.RichTextMarked("m"), types.RichTextFixed("f"), types.RichTextPlain(""),
        types.RichTextDateTime("when", date=when, relative=True, day_of_week=True),
        types.RichTextMention("@durov", username="durov"), types.RichTextHashtag("#h"),
        types.RichTextCashtag("$C"), types.RichTextBankCardNumber("4242"), types.RichTextTonAddress("EQ"),
        types.RichTextBotCommand("/start"), types.RichTextMentionName("Bob", user_id=8),
        types.RichTextMentionName(B("Bob again"), user_id=8),
        types.RichTextUrl("site", url="https://telegram.org", is_cached=True),
        types.RichTextEmailAddress("mail", email_address="a@b.c"),
        types.RichTextPhoneNumber("call", phone_number="+1"),
        types.RichTextCustomEmoji(custom_emoji_id=5, alternative_text="*"),
        types.RichTextMathematicalExpression("x^2"),
        types.RichTextButton(A("Profile", user_id=9, style=enums.ButtonStyle.SUCCESS)),
        types.RichTextReference("note", "the note"), types.RichTextReferenceLink("see", reference_name="a b/é"),
        types.RichTextAnchor("here"), types.RichTextAnchorLink("go", anchor_name="here"),
        types.RichTexts([]),
    ])
    buttons = [
        A("cb", callback_data="data", requires_password=True, style=enums.ButtonStyle.PRIMARY),
        A(types.RichTexts([types.RichTextCustomEmoji(custom_emoji_id=6, alternative_text="!"), "url"]),
          url="https://u.org", style=enums.ButtonStyle.LINK),
        A("app", web_app=types.WebAppInfo(url="https://app.org"), style=enums.ButtonStyle.DEFAULT),
        A("login", login_url=types.LoginUrl(url="https://l.org", forward_text="fw", bot_username="mybot",
                                            request_write_access=True), style=enums.ButtonStyle.DANGER),
        A("login self", login_url=types.LoginUrl(url="https://l2.org")),
        A("inline", switch_inline_query="q"), A("here", switch_inline_query_current_chat="q2"),
        A("copy", copy_text="c"), A("off", is_disabled=True), A("bytes", callback_data=b"\xff"),
        A("user", user_id=7),
    ]
    all_blocks = [
        types.InputPageBlockSectionHeading(heading, size=2),
        types.InputPageBlockParagraph("para"),
        types.InputPageBlockPreformatted("code", language="py"), types.InputPageBlockPreformatted("plain"),
        types.InputPageBlockFooter("foot"), types.InputPageBlockThinking("think"),
        types.InputPageBlockDivider(), types.InputPageBlockMathematicalExpression("e=mc^2"),
        types.InputPageBlockAnchor("sec"),
        types.InputPageBlockList([
            types.InputPageBlockListItem([types.InputPageBlockParagraph("a")], has_checkbox=True, is_checked=True),
            types.InputPageBlockListItem([], is_checked=True),
        ]),
        types.InputPageBlockList([
            types.InputPageBlockListItem([types.InputPageBlockParagraph("i")], value=4, type="i"),
            types.InputPageBlockListItem([types.InputPageBlockParagraph("A")], value=28, type="A", has_checkbox=True),
            types.InputPageBlockListItem([types.InputPageBlockParagraph("1")], type="1"),
        ]),
        types.InputPageBlockBlockQuote([types.InputPageBlockParagraph("q")], credit="me"),
        types.InputPageBlockBlockQuote([types.InputPageBlockParagraph("q2")]),
        types.InputPageBlockExpandableBlockQuote(text="long", credit=B("c")),
        types.InputPageBlockExpandableBlockQuote(blocks=[types.InputPageBlockDivider()]),
        types.InputPageBlockPullQuote("pull"),
        types.InputPageBlockPhoto(p("photo.jpg"), caption="A photo", has_spoiler=True),
        types.InputPageBlockPhoto("https://example.org/x.jpg",
                                  caption=types.PageBlockCaption("cap", credit="credit")),
        types.InputPageBlockPhoto(PHOTO_FILE_ID, caption=B("bold caption")),
        types.InputPageBlockVideo(types.InputMediaVideo(p("clip.mp4"), thumb=p("thumb.jpg"), width=640, height=360,
                                                        duration=12, file_name="renamed.mkv")),
        types.InputPageBlockVideo(p("clip.mp4"), has_spoiler=True),
        types.InputPageBlockVideo("https://example.org/v.mp4"),
        types.InputPageBlockAnimation(p("anim.gif"), has_spoiler=True),
        types.InputPageBlockAnimation(types.InputMediaAnimation(p("anim.gif"), width=10, height=20, duration=3)),
        types.InputPageBlockAudio(types.InputMediaAudio(p("song.mp3"), duration=60, performer="Band", title="Song")),
        types.InputPageBlockAudio(p("song.mp3"), caption="song"),
        types.InputPageBlockDocument(types.InputMediaDocument(p("report.pdf"), file_name="dir/renamed.txt")),
        types.InputPageBlockDocument(p("noext")),
        types.InputPageBlockDocument(DOCUMENT_FILE_ID),
        types.InputPageBlockVoiceNote(p("voice.ogg"), duration=7),
        types.InputPageBlockVoiceNote(p("voice.ogg")),
        types.InputPageBlockCollage([types.InputPageBlockPhoto(PHOTO_FILE_ID)], caption="collage"),
        types.InputPageBlockSlideshow([types.InputPageBlockDivider()]),
        types.InputPageBlockTable([
            [types.PageBlockTableCell("h", is_header=True, colspan=2, align=HA.CENTER,
                                      valign=enums.PageBlockVerticalAlignment.BOTTOM),
             types.PageBlockTableCell(""), types.PageBlockTableCell()],
            [types.PageBlockTableCell("r", rowspan=3, align=HA.RIGHT,
                                      valign=enums.PageBlockVerticalAlignment.TOP),
             types.PageBlockTableCell("z", colspan=0)],
        ], caption="Table", is_bordered=True, is_striped=True, is_compact=True),
        types.InputPageBlockTable([[types.PageBlockTableCell("x")]]),
        types.InputPageBlockDetails("More", [types.InputPageBlockParagraph("in")], is_open=True),
        types.InputPageBlockDetails("Less", []),
        types.InputPageBlockMap(types.Location(longitude=1.5, latitude=2.5), zoom=10, width=300, height=200,
                                caption="map"),
        types.InputPageBlockButtonRow(buttons, align=HA.RIGHT),
        types.InputPageBlockButtonRow([A("one", url="https://one.org")]),
    ]

    def ask(rich, **kwargs):
        return lambda: client.send_rich_message(7, rich, **kwargs)

    def invalid(*blocks):
        return ask(types.InputRichMessage(types.RichMessageSourceBlocks(list(blocks))))

    short = raw.types.UpdateShortSentMessage(id=33, date=5, out=True, pts=1, pts_count=1)
    got_back = raw.types.messages.Messages(messages=[raw.types.Message(
        id=33, out=True, peer_id=raw.types.PeerUser(user_id=7), date=5, message="",
        rich_message=rich_message())], chats=[], users=[raw.types.User(id=7, access_hash=49, first_name="A")],
        topics=[])
    cases = [
        ("blocks", ask(types.InputRichMessage(types.RichMessageSourceBlocks(all_blocks)),
                       disable_notification=True, reply_to_message_id=5, schedule_date=when, protect_content=True,
                       allow_paid_broadcast=True, message_effect_id=99, clear_draft=True, reply_markup=keyboard),
         [sent()]),
        ("rtl autolink", ask(types.InputRichMessage(types.RichMessageSourceBlocks([types.InputPageBlockDivider()]),
                                                    is_rtl=True, detect_automatic_blocks=True)), [sent()]),
        ("markdown", ask(types.InputRichMessage(types.RichMessageSourceMarkdown("**md** ![](p1)", media=[
            types.InputRichMessageMedia("p1", types.InputMediaPhoto(p("photo.jpg"))),
            types.InputRichMessageMedia("d_2-x", types.InputMediaDocument(DOCUMENT_FILE_ID)),
            types.InputRichMessageMedia("v", types.InputMediaVideo(p("clip.mp4"))),
        ]), is_rtl=True)), [sent()]),
        ("html", ask(types.InputRichMessage(types.RichMessageSourceHtml("<b>html</b>"),
                                            detect_automatic_blocks=True)), [sent()]),
        ("business", ask(types.InputRichMessage(types.RichMessageSourceBlocks([
            types.InputPageBlockPhoto(p("photo.jpg"))])), business_connection_id="biz"), [sent()]),
        ("thread", ask(types.InputRichMessage(types.RichMessageSourceBlocks([types.InputPageBlockDivider()])),
                       message_thread_id=3), [sent()]),
        ("short", ask(types.InputRichMessage(types.RichMessageSourceBlocks([types.InputPageBlockDivider()]))),
         [short, got_back]),
        ("short unreadable", ask(types.InputRichMessage(types.RichMessageSourceBlocks([
            types.InputPageBlockDivider()]))), [short, MessageIdInvalid()]),
        ("short business", ask(types.InputRichMessage(types.RichMessageSourceBlocks([
            types.InputPageBlockDivider()])), business_connection_id="biz"), [short]),
        ("short empty", ask(types.InputRichMessage(types.RichMessageSourceBlocks([types.InputPageBlockDivider()]))),
         [short, raw.types.messages.Messages(messages=[raw.types.MessageEmpty(id=33)], chats=[], users=[],
                                             topics=[])]),
        ("short scheduled", ask(types.InputRichMessage(types.RichMessageSourceBlocks([
            types.InputPageBlockDivider()])), schedule_date=when, reply_markup=keyboard), [short]),
        ("short self", lambda: client.send_rich_message("me", types.InputRichMessage(
            types.RichMessageSourceBlocks([types.InputPageBlockDivider()])), schedule_date=when), [short]),
        ("edit", lambda: client.edit_message_rich_message(7, 12, types.InputRichMessage(
            types.RichMessageSourceBlocks([types.InputPageBlockParagraph(types.RichTextMentionName("x", user_id=8)),
                                           types.InputPageBlockPhoto(p("photo.jpg"))])),
            reply_markup=keyboard), [sent(12, raw.types.UpdateEditMessage)]),
        ("edit business", lambda: client.edit_message_rich_message(7, 12, types.InputRichMessage(
            types.RichMessageSourceBlocks([types.InputPageBlockDivider()])), business_connection_id="biz"),
         [sent(12, raw.types.UpdateEditMessage)]),
        ("edit inline", lambda: client.edit_inline_rich_message(inline_id, types.InputRichMessage(
            types.RichMessageSourceBlocks([types.InputPageBlockPhoto(p("photo.jpg"))])), reply_markup=keyboard),
         [True]),
        ("full", lambda: client.get_full_rich_message(7, 12), [raw.types.messages.Messages(
            messages=[raw.types.MessageEmpty(id=1), raw.types.Message(
                id=12, peer_id=raw.types.PeerUser(user_id=7), date=1, message="", rich_message=rich_message([
                    raw.types.PageBlockParagraph(text=raw.types.TextPlain(text="all")),
                    raw.types.PageBlockDivider()]))],
            chats=[], users=[], topics=[])]),
        ("full none", lambda: client.get_full_rich_message(7, 12), [raw.types.messages.Messages(
            messages=[raw.types.Message(id=12, peer_id=raw.types.PeerUser(user_id=7), date=1, message="x")],
            chats=[], users=[], topics=[])]),
        ("draft", lambda: client.send_rich_message_draft(7, 99, types.InputRichMessage(types.RichMessageSourceBlocks([
            types.InputPageBlockThinking("Thinking..."), types.InputPageBlockPhoto(p("photo.jpg"))])),
            message_thread_id=3, can_stop=True, keep_on_stop=True), [True]),
        ("draft plain", lambda: client.send_rich_message_draft(7, 1, types.InputRichMessage(
            types.RichMessageSourceBlocks([types.InputPageBlockDivider()]))), [False]),
        ("translate", lambda: client.translate_rich_message(types.InputRichMessage(types.RichMessageSourceBlocks([
            types.InputPageBlockParagraph("Ciao"), types.InputPageBlockPhoto(p("photo.jpg"))])), "en", tone="formal"),
         [raw.types.messages.TranslatedRichMessage(result=[rich_message([
             raw.types.PageBlockParagraph(text=raw.types.TextPlain(text="Hello"))]),
             rich_message([raw.types.PageBlockDivider()])])]),
        ("translate neutral", lambda: client.translate_rich_message(types.InputRichMessage(
            types.RichMessageSourceBlocks([types.InputPageBlockDivider()]), is_rtl=True), "en", tone="neutral"),
         [raw.types.messages.TranslatedRichMessage(result=[])]),
        ("translate empty", lambda: client.translate_rich_message(types.InputRichMessage(
            types.RichMessageSourceBlocks([types.InputPageBlockDivider()])), "en", tone=""), [InputTextEmpty()]),
        ("translate refused", lambda: client.translate_rich_message(types.InputRichMessage(
            types.RichMessageSourceBlocks([types.InputPageBlockDivider()])), "en"), [ToLangInvalid()]),
        ("translate bad tone", lambda: client.translate_rich_message(types.InputRichMessage(
            types.RichMessageSourceBlocks([types.InputPageBlockDivider()])), "en", tone="angry"), []),
        ("translate message", lambda: client.translate_message_rich_message(7, 12, "de", tone="casual"),
         [raw.types.messages.TranslatedRichMessage(result=[rich_message([raw.types.PageBlockDivider()])])]),
        ("create ai", lambda: client.create_rich_message_with_ai("write", language_code="en", add_emojis=True),
         [raw.types.messages.ComposedRichMessageWithAI(result=rich_message())]),
        ("create ai plain", lambda: client.create_rich_message_with_ai("p", language_code=""),
         [raw.types.messages.ComposedRichMessageWithAI(result=rich_message([raw.types.PageBlockDivider()]))]),
        ("fix ai", lambda: client.fix_rich_message_with_ai(types.InputRichMessage(types.RichMessageSourceBlocks([
            types.InputPageBlockParagraph("teh"), types.InputPageBlockPhoto(p("photo.jpg"))]))),
         [raw.types.messages.ComposedRichMessageWithAI(result=rich_message())]),
        ("heading size", invalid(types.InputPageBlockPhoto(p("photo.jpg")),
                                 types.InputPageBlockSectionHeading("h", size=7)), []),
        ("icon", invalid(types.InputPageBlockParagraph(types.RichTextIcon(document=None, width=1, height=1))), []),
        ("diff", invalid(types.InputPageBlockParagraph(types.RichTextDiff("a", old_text="b"))), []),
        ("empty list", invalid(types.InputPageBlockList([])), []),
        ("mixed list", invalid(types.InputPageBlockList([
            types.InputPageBlockListItem([], type="1"), types.InputPageBlockListItem([])])), []),
        ("bad list type", invalid(types.InputPageBlockList([types.InputPageBlockListItem([], type="ii")])), []),
        ("empty row", invalid(types.InputPageBlockButtonRow([])), []),
        ("no action", invalid(types.InputPageBlockButtonRow([A("x")])), []),
        ("bad map", invalid(types.InputPageBlockMap(types.Location(longitude=0, latitude=0), zoom=1, width=100,
                                                    height=1)), []),
        ("negative colspan", invalid(types.InputPageBlockTable([[types.PageBlockTableCell("x", colspan=-1)]])), []),
        ("bad media id", ask(types.InputRichMessage(types.RichMessageSourceMarkdown("x", media=[
            types.InputRichMessageMedia("bad id", types.InputMediaPhoto(p("photo.jpg")))]))), []),
        ("photo id as video", invalid(types.InputPageBlockVideo(PHOTO_FILE_ID)), []),
        ("document id as photo", invalid(types.InputPageBlockPhoto(DOCUMENT_FILE_ID)), []),
        ("empty given name", invalid(types.InputPageBlockDocument(
            types.InputMediaDocument(p("report.pdf"), file_name=""))), [sent()]),
        ("default names", invalid(
            types.InputPageBlockDocument(BytesIO(b"x")), types.InputPageBlockAudio(BytesIO(b"x")),
            types.InputPageBlockVideo(BytesIO(b"x")), types.InputPageBlockAnimation(BytesIO(b"x")),
            types.InputPageBlockVoiceNote(BytesIO(b"x"))), [sent()]),
        ("list type pair", invalid(types.InputPageBlockList([types.InputPageBlockListItem([], type="aA")])), []),
        ("map zoom", invalid(types.InputPageBlockMap(types.Location(longitude=0, latitude=0), zoom=25, width=100,
                                                     height=100)), []),
        ("media id char", ask(types.InputRichMessage(types.RichMessageSourceMarkdown("x", media=[
            types.InputRichMessageMedia("a.b", types.InputMediaPhoto(p("photo.jpg")))]))), []),
        ("empty media id", ask(types.InputRichMessage(types.RichMessageSourceMarkdown("x", media=[
            types.InputRichMessageMedia("", types.InputMediaPhoto(p("photo.jpg")))]))), []),
        ("long media id", ask(types.InputRichMessage(types.RichMessageSourceMarkdown("x", media=[
            types.InputRichMessageMedia("a" * 65, types.InputMediaPhoto(p("photo.jpg")))]))), []),
        ("expandable both", lambda: client.send_rich_message(7, types.InputRichMessage(
            types.RichMessageSourceBlocks([types.InputPageBlockExpandableBlockQuote(
                text="t", blocks=[])]))), []),
    ]

    def described(result):
        if result is None or isinstance(result, bool):
            return {"value": result}
        if isinstance(result, types.RichMessage):
            return {"rich": [type(b).__name__ for b in result.blocks], "is_full": result.is_full}
        return {"message": [result.id, result.chat.id if result.chat else None,
                            result.chat.type.name if result.chat else None, result.date and int(result.date.timestamp()),
                            bool(result.outgoing), result.rich_message is not None,
                            result.reply_markup is not None]}

    out = []
    for name, call, answer_queue in cases:
        captured.clear()
        answers.clear()
        queue[:] = answer_queue
        case = {"case": name}
        try:
            case.update(described(await call()))
        except Exception as e:  # what pyrofork raises
            case["error"] = type(e).__name__
        case["requests"] = [q.write().hex() for q in captured]
        case["answers"] = list(answers)
        out.append(case)

    OUT.write_text(json.dumps({"files": {"photo": PHOTO_FILE_ID, "document": DOCUMENT_FILE_ID},
                               "cases": out}, indent=1, ensure_ascii=False) + "\n")
    print(f"{len(out)} cases -> {OUT}")


if __name__ == "__main__":
    asyncio.run(main())
