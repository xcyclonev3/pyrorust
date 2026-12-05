#!/usr/bin/env python3
"""Golden requests of pyrofork's Message.copy and copy_message of rich
messages (types/rich_messages/rich_message_copy.py and Message._copy_rich_message):
every request in order (users.getUsers for the mentioned users the session
doesn't know, messages.getRichMessage, the send, the forward made instead),
the answers given to them and what pyrofork returns or raises.

pyrofork's Client runs offline, as a bot (id 5000000001) unless the case says
otherwise; its storage knows user 777 (the chat, access hash 5439) and user 8
(access hash 80). users.getUsers knows user 10 (access hash 100) and no one
else; random ids are 0. Each case first reads the message with get_messages
(not recorded), then copies it.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_rich_copy_vectors.py
"""
import asyncio
import json
import logging
from io import BytesIO
from pathlib import Path

from pyrogram import Client, raw, types
from pyrogram.errors import (FileReferenceExpired, MediaInvalid, MessageIdInvalid, ReplyMarkupInvalid,
                             UserIdInvalid, ChatWriteForbidden)
from pyrogram.raw.core import TLObject

logging.disable(logging.CRITICAL)

OUT = Path(__file__).resolve().parent / "pyrofork_rich_copy.json"
ME_ID = 5000000001
CHAT = 777
r = raw.types


def plain(text):
    return r.TextPlain(text=text)


def caption(text):
    return r.PageCaption(text=plain(text), credit=r.TextEmpty())


PHOTO = r.Photo(id=100, access_hash=101, file_reference=b"photo", date=1, dc_id=2,
                sizes=[r.PhotoSize(type="x", w=1, h=1, size=1)])
VIDEO = r.Document(id=200, access_hash=201, file_reference=b"video", date=1, mime_type="video/mp4", size=1, dc_id=2,
                   attributes=[])
AUDIO = r.Document(id=300, access_hash=301, file_reference=b"audio", date=1, mime_type="audio/mpeg", size=1, dc_id=2,
                   attributes=[r.DocumentAttributeAudio(duration=3)])
KEYBOARD = r.ReplyInlineMarkup(rows=[r.KeyboardInlineButtonRow(buttons=[
    r.KeyboardInlineButton(text="k", type=r.InlineButtonTypeCallback(data=b"k"))])])


def texts():
    """Every rich text: those Telegram finds by itself, formatting, links, mentions (known, unknown, found by
    users.getUsers), images, buttons, dates, anchors and the ones sent as they came."""
    return r.TextConcat(texts=[
        plain("a "),
        r.TextEmpty(),
        r.TextUrl(text=plain("link"), url="https://x.org", webpage_id=55),
        r.TextAutoUrl(text=plain("https://y.org")),
        r.TextAutoEmail(text=plain("a@b.c")),
        r.TextAutoPhone(text=plain("+1")),
        r.TextMention(text=plain("@durov")),
        r.TextHashtag(text=plain("#h")),
        r.TextCashtag(text=plain("$C")),
        r.TextBotCommand(text=plain("/start")),
        r.TextBankCard(text=plain("4242")),
        r.TextTonAddress(text=plain("EQ")),
        r.TextMentionName(text=plain("known"), user_id=8),
        r.TextMentionName(text=r.TextBold(text=plain("unknown")), user_id=9),
        r.TextMentionName(text=plain("found"), user_id=10),
        r.TextMentionName(text=plain("again"), user_id=8),
        r.TextBold(text=r.TextHashtag(text=plain("#tag"))),
        r.TextItalic(text=plain("i")), r.TextUnderline(text=plain("u")), r.TextStrike(text=plain("s")),
        r.TextFixed(text=plain("f")), r.TextSubscript(text=plain("2")), r.TextSuperscript(text=plain("3")),
        r.TextMarked(text=plain("m")), r.TextSpoiler(text=plain("sp")),
        r.TextImage(document_id=200, w=1, h=1),
        r.TextImage(document_id=404, w=1, h=1),
        r.TextButton(text=plain("cb"), type=r.InlineButtonTypeCallback(data=b"d"),
                     style=r.RichButtonStyle(bg_primary=True)),
        r.TextDiff(text=r.TextAutoUrl(text=plain("new")), old_text=plain("old")),
        r.TextDate(text=r.TextMention(text=plain("@when")), date=1_700_000_000, relative=True, day_of_week=True),
        r.TextAnchor(text=r.TextHashtag(text=plain("#a")), name="here"),
        r.TextEmail(text=r.TextCashtag(text=plain("$m")), email="e@x.org"),
        r.TextPhone(text=r.TextBotCommand(text=plain("/p")), phone="+2"),
        r.TextCustomEmoji(document_id=5, alt="*"),
        r.TextMath(source="x^2"),
    ])


def buttons():
    return r.PageBlockButtonRow(align_center=True, buttons=[
        r.PageButton(text=plain("callback"), type=r.InlineButtonTypeCallback(data=b"d")),
        r.PageButton(text=plain("login"), type=r.InlineButtonTypeUrlAuth(url="https://auth.org", button_id=3,
                                                                          fwd_text="f")),
        r.PageButton(text=plain("login plain"), type=r.InlineButtonTypeUrlAuth(url="https://a2.org", button_id=4)),
        r.PageButton(text=plain("profile"), type=r.InlineButtonTypeUserProfile(user_id=8)),
        r.PageButton(text=plain("stranger"), type=r.InlineButtonTypeUserProfile(user_id=9)),
        r.PageButton(text=r.TextAutoUrl(text=plain("url")), type=r.InlineButtonTypeUrl(url="https://u.org"),
                     style=r.RichButtonStyle(link=True)),
        r.PageButton(text=plain("game"), type=r.InlineButtonTypeGame()),
        r.PageButton(text=plain("buy"), type=r.InlineButtonTypeBuy()),
        r.PageButton(text=plain("inline"), type=r.InlineButtonTypeSwitchInline(query="q", same_peer=True)),
        r.PageButton(text=plain("web"), type=r.InlineButtonTypeWebView(url="https://w.org")),
        r.PageButton(text=plain("copy"), type=r.InlineButtonTypeCopy(copy_text="c")),
        r.PageButton(text=plain("off"), type=r.InlineButtonTypeDisabled()),
    ])


def everything():
    """A rich message with every block."""
    cell = r.PageTableCell(header=True, align_center=True, valign_bottom=True, text=r.TextAutoUrl(text=plain("c")),
                           colspan=2, rowspan=3)
    blank = r.PageTableCell(align_right=True, valign_middle=True)
    return r.RichMessage(
        rtl=True,
        blocks=[
            r.PageBlockParagraph(text=texts()),
            r.PageBlockUnsupported(),
            r.PageBlockEmbed(caption=caption("e"), url="https://embed.org"),
            r.PageBlockEmbedPost(url="https://p.org", webpage_id=1, author_photo_id=0, author="a", date=1,
                                 blocks=[], caption=caption("ep")),
            r.PageBlockChannel(channel=r.ChannelForbidden(id=5, access_hash=6, title="c")),
            r.PageBlockRelatedArticles(title=plain("rel"), articles=[]),
            r.PageBlockTitle(text=r.TextAutoUrl(text=plain("title"))),
            r.PageBlockSubtitle(text=plain("subtitle")),
            r.PageBlockHeader(text=plain("header")),
            r.PageBlockSubheader(text=plain("subheader")),
            r.PageBlockFooter(text=plain("footer")),
            r.PageBlockKicker(text=plain("kicker")),
            r.PageBlockThinking(text=plain("thinking")),
            r.PageBlockHeading1(text=plain("h1")), r.PageBlockHeading2(text=plain("h2")),
            r.PageBlockHeading3(text=plain("h3")), r.PageBlockHeading4(text=plain("h4")),
            r.PageBlockHeading5(text=plain("h5")), r.PageBlockHeading6(text=plain("h6")),
            r.PageBlockAuthorDate(author=r.TextMention(text=plain("@me")), published_date=7),
            r.PageBlockPreformatted(text=r.TextHashtag(text=plain("#code")), language="py"),
            r.PageBlockBlockquote(collapsed=True, text=plain("q"), caption=r.TextHashtag(text=plain("#c"))),
            r.PageBlockPullquote(text=plain("pull"), caption=plain("pc")),
            r.PageBlockBlockquoteBlocks(collapsed=True, blocks=[r.PageBlockDivider()], caption=plain("bc")),
            r.PageBlockList(items=[
                r.PageListItemText(checkbox=True, checked=True, text=r.TextAutoEmail(text=plain("x@y.z"))),
                r.PageListItemBlocks(blocks=[r.PageBlockUnsupported()]),
            ]),
            r.PageBlockOrderedList(reversed=True, start=3, type="a", items=[
                r.PageListOrderedItemText(checkbox=True, num="c.", text=r.TextHashtag(text=plain("#o")), value=3,
                                          type="a"),
                r.PageListOrderedItemBlocks(checked=True, num="b", blocks=[r.PageBlockUnsupported()], value=2),
            ]),
            r.PageBlockPhoto(photo_id=100, caption=caption("p"), url="https://z.org", webpage_id=66, spoiler=True),
            r.PageBlockPhoto(photo_id=100, caption=caption("p again")),
            r.PageBlockPhoto(photo_id=404, caption=caption("missing")),
            r.PageBlockVideo(video_id=200, caption=caption("v"), loop=True, autoplay=True, spoiler=True),
            r.PageBlockVideo(video_id=404, caption=caption("missing")),
            r.PageBlockAudio(audio_id=300, caption=caption("a")),
            r.PageBlockAudio(audio_id=404, caption=caption("missing")),
            r.PageBlockDocument(document_id=300, caption=caption("d")),
            r.PageBlockDocument(document_id=404, caption=caption("missing")),
            r.PageBlockCover(cover=r.PageBlockPhoto(photo_id=100, caption=caption("cover"))),
            r.PageBlockCollage(items=[r.PageBlockEmbed(caption=caption("x"))], caption=caption("col")),
            r.PageBlockSlideshow(items=[r.PageBlockPhoto(photo_id=404, caption=caption("x"))],
                                 caption=caption("show")),
            r.PageBlockTable(bordered=True, striped=True, compact=True, title=r.TextHashtag(text=plain("#t")),
                             rows=[r.PageTableRow(cells=[cell, blank])]),
            r.PageBlockDetails(open=True, title=r.TextAutoUrl(text=plain("t")), blocks=[r.PageBlockUnsupported()]),
            r.PageBlockMap(geo=r.GeoPoint(long=1.5, lat=2.5, access_hash=7, accuracy_radius=9), zoom=3, w=4, h=5,
                           caption=caption("m")),
            r.PageBlockMap(geo=r.GeoPointEmpty(), zoom=1, w=2, h=3, caption=caption("nowhere")),
            buttons(),
            r.PageBlockDivider(),
            r.PageBlockAnchor(name="here"),
            r.PageBlockMath(source="e=mc^2"),
        ],
        photos=[PHOTO, r.PhotoEmpty(id=500)],
        documents=[VIDEO, AUDIO, r.DocumentEmpty(id=600)],
    )


def simple(text="hi", part=False):
    return r.RichMessage(blocks=[r.PageBlockParagraph(text=plain(text))], photos=[], documents=[], part=part)


def with_photo(reference=b"photo"):
    photo = r.Photo(id=100, access_hash=101, file_reference=reference, date=1, dc_id=2,
                    sizes=[r.PhotoSize(type="x", w=1, h=1, size=1)])
    return r.RichMessage(blocks=[r.PageBlockPhoto(photo_id=100, caption=caption("p"))], photos=[photo], documents=[])


def mentions(*user_ids):
    return r.RichMessage(blocks=[r.PageBlockParagraph(text=r.TextConcat(texts=[
        r.TextMentionName(text=plain(f"u{i}"), user_id=i) for i in user_ids]))], photos=[], documents=[])


def message(rich, msg_id=1, out=None, reply_markup=None, from_id=CHAT, via_bot_id=None):
    return r.Message(id=msg_id, peer_id=r.PeerUser(user_id=CHAT), from_id=r.PeerUser(user_id=from_id), date=1,
                     message="", rich_message=rich, reply_markup=reply_markup, out=out, via_bot_id=via_bot_id)


def sent(msg_id=20):
    return r.Updates(updates=[r.UpdateNewMessage(message=r.Message(
        id=msg_id, out=True, peer_id=r.PeerUser(user_id=CHAT), date=1, message="", rich_message=simple("copied")),
        pts=1, pts_count=1)], users=[r.User(id=CHAT, access_hash=5439, first_name="A")], chats=[], date=1, seq=0)


def full(rich, msg_id=1):
    return r.messages.Messages(messages=[r.MessageEmpty(id=2), message(rich, msg_id=msg_id)], chats=[], users=[],
                               topics=[])


FOUND = [r.User(id=10, access_hash=100, first_name="F")]
NOBODY = []
OTHER = types.InlineKeyboardMarkup([[types.InlineKeyboardButton("other", url="https://o.org")]])

# (name, raw message, method ("copy" or "copy_message"), keyword arguments, answers in order, account is a bot)
CASES = [
    ("own", message(everything(), out=True, reply_markup=KEYBOARD), "copy",
     dict(disable_notification=True, reply_to_message_id=3), [FOUND, sent()], True),
    ("others", message(everything(), reply_markup=KEYBOARD), "copy", {}, [FOUND, sent()], True),
    ("via this bot", message(everything(), via_bot_id=ME_ID, from_id=CHAT), "copy", {}, [FOUND, sent()], True),
    ("user account", message(everything(), out=True), "copy", {}, [FOUND, sent()], False),
    ("from me", message(simple(), from_id=ME_ID, reply_markup=KEYBOARD), "copy", {}, [sent()], True),
    ("markup replaced", message(simple(), out=True, reply_markup=KEYBOARD), "copy", dict(reply_markup=OTHER),
     [sent()], True),
    ("markup removed", message(simple(), out=True, reply_markup=KEYBOARD), "copy", dict(reply_markup=None),
     [sent()], True),
    ("options", message(simple()), "copy",
     dict(message_thread_id=5, protect_content=True, allow_paid_broadcast=True, schedule_date=None,
          reply_to_message_id=4, reply_to_chat_id=CHAT, quote_text="<b>q</b>"), [sent()], True),
    ("thread", message(simple()), "copy", dict(message_thread_id=5), [sent()], True),
    ("partial", message(simple("part", part=True)), "copy", {}, [full(simple("full")), sent()], True),
    ("partial other id", message(simple("part", part=True)), "copy", {},
     [full(simple("full"), msg_id=3), sent(21)], True),
    ("partial unreadable", message(simple("part", part=True)), "copy", dict(disable_notification=True),
     [MessageIdInvalid(), sent(21)], True),
    ("reference expired", message(with_photo()), "copy", {},
     [FileReferenceExpired(), full(with_photo(b"new")), sent()], True),
    ("reference expired twice", message(with_photo()), "copy", dict(message_thread_id=5),
     [FileReferenceExpired(), full(with_photo(b"new")), FileReferenceExpired(), sent(22)], True),
    ("refused", message(simple()), "copy", dict(disable_notification=True, reply_to_message_id=3),
     [MediaInvalid(), sent(23)], True),
    ("refused with markup", message(simple(), out=True), "copy", dict(reply_markup=OTHER),
     [ReplyMarkupInvalid()], True),
    ("refused markup removed", message(simple(), out=True), "copy", dict(reply_markup=None),
     [ReplyMarkupInvalid()], True),
    ("forbidden", message(simple()), "copy", {}, [ChatWriteForbidden()], True),
    ("users refused", message(mentions(9, 10, 11)), "copy", {},
     [UserIdInvalid(), UserIdInvalid(), FOUND, NOBODY, sent()], True),
    ("users refused many", message(mentions(9, 10, 11, 12, 13, 14)), "copy", {}, [UserIdInvalid(), sent()], True),
    ("one user refused", message(mentions(9)), "copy", {}, [UserIdInvalid(), sent()], True),
    ("users known", message(mentions(8, 0, -5, 2 ** 63 - 1)), "copy", {}, [NOBODY, sent()], True),
    ("profile only", message(r.RichMessage(blocks=[r.PageBlockButtonRow(buttons=[r.PageButton(
        text=plain("p"), type=r.InlineButtonTypeUserProfile(user_id=10))])], photos=[], documents=[])), "copy", {},
     [FOUND, sent()], True),
    ("refused in topic", message(simple()), "copy", dict(reply_to_message_id=3, message_thread_id=5),
     [MediaInvalid(), sent(23)], True),
    ("copy_message", message(simple(), out=True, reply_markup=KEYBOARD), "copy_message", {}, [sent()], True),
]


def wire(obj):
    return TLObject.read(BytesIO(obj.write()))


async def main():
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    await client.storage.open()
    await client.storage.dc_id(2)
    await client.storage.user_id(ME_ID)
    client.is_connected = True
    client.me = types.User(id=ME_ID, is_bot=True, is_self=True, first_name="Test bot")
    client.rnd_id = lambda: 0
    captured, answers, queue, current = [], [], [], {}

    async def invoke(query, *args, **kwargs):
        if isinstance(query, raw.functions.messages.GetMessages) and "reading" in current:
            return wire(current["reading"])
        captured.append(query)
        answer = queue.pop(0)
        if isinstance(answer, Exception):
            answers.append(f"error:{answer.CODE}:{answer.ID}")
            raise answer
        if isinstance(answer, list):
            vector = b"\x15\xc4\xb5\x1c" + len(answer).to_bytes(4, "little") + b"".join(u.write() for u in answer)
            answers.append(vector.hex())
            return [wire(u) for u in answer]
        answers.append(answer.write().hex())
        return wire(answer)

    client.invoke = invoke

    out = []
    for name, msg, method, kwargs, answer_queue, is_bot in CASES:
        # A fresh session for each case: the users found by users.getUsers aren't known before it
        client.storage.conn.execute("DELETE FROM peers")
        await client.storage.update_peers([(CHAT, 5439, "user", None, None), (8, 80, "user", None, None),
                                         (ME_ID, 1, "bot", None, None)])
        await client.storage.is_bot(is_bot)
        reading = r.messages.Messages(messages=[msg], chats=[], users=[
            r.User(id=CHAT, access_hash=5439, first_name="A"), r.User(id=8, access_hash=80, first_name="K"),
            r.User(id=ME_ID, access_hash=1, first_name="Test bot", bot=True, bot_info_version=1, is_self=True)],
            topics=[])
        current["reading"] = reading
        parsed = await client.get_messages(CHAT, msg.id, replies=0)
        del current["reading"]
        captured.clear()
        answers.clear()
        queue[:] = answer_queue
        case = {"case": name, "message": reading.write().hex(), "bot": is_bot}
        try:
            if method == "copy":
                result = await asyncio.wait_for(parsed.copy(CHAT, **kwargs), 10)
            else:
                current["reading"] = reading
                result = await asyncio.wait_for(client.copy_message(CHAT, CHAT, msg.id, **kwargs), 10)
                current.pop("reading", None)
            case["result"] = None if result is None else [result.id, result.rich_message is not None]
        except Exception as e:  # what pyrofork raises
            case["error"] = getattr(e, "ID", None) or type(e).__name__
        assert not queue, (name, queue)
        case["requests"] = [q.write().hex() for q in captured]
        case["answers"] = list(answers)
        out.append(case)

    OUT.write_text(json.dumps({"cases": out}, indent=1) + "\n")
    print(f"{len(out)} cases -> {OUT}")


if __name__ == "__main__":
    asyncio.run(main())
