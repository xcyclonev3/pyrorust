#!/usr/bin/env python3
"""Golden parses of pyrofork's rich messages (RichMessage._parse, with its
blocks, texts and buttons; Message.rich_message and DraftMessage.rich_message):
each raw object and what pyrofork makes of it, as JSON. The first two cases
are the received messages of pyrofork's tests/test_feature_rich.py; the others
reach the corners of the parser (anchors, list labels, button types and
styles, missing media). The Rust test parses the same bytes.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_rich_vectors.py
"""
import enum
import json
from datetime import datetime
from io import BytesIO
from pathlib import Path

import pyrogram
from pyrogram import raw, types
from pyrogram.raw.core import TLObject

OUT = Path(__file__).resolve().parent / "pyrofork_rich.json"

PHOTO_ID, VIDEO_ID, ANIMATION_ID, AUDIO_ID, VOICE_ID, DOCUMENT_ID, ICON_ID = 101, 102, 103, 104, 105, 106, 107
ROUND_ID = 108


def plain(text):
    return raw.types.TextPlain(text=text)


def raw_photo(photo_id):
    return raw.types.Photo(
        id=photo_id, access_hash=1, file_reference=b"r", date=1, dc_id=2,
        sizes=[raw.types.PhotoSize(type="m", w=320, h=240, size=1000)]
    )


def raw_document(document_id, attributes, mime_type="application/octet-stream"):
    return raw.types.Document(
        id=document_id, access_hash=2, file_reference=b"r", date=1, mime_type=mime_type, size=10, dc_id=2,
        attributes=attributes
    )


RAW_DOCUMENTS = [
    raw_document(VIDEO_ID, [raw.types.DocumentAttributeVideo(duration=3, w=640, h=360)], "video/mp4"),
    raw_document(ANIMATION_ID, [raw.types.DocumentAttributeVideo(duration=1, w=320, h=180),
                                raw.types.DocumentAttributeAnimated()], "video/mp4"),
    raw_document(AUDIO_ID, [raw.types.DocumentAttributeAudio(duration=60, title="Song", performer="Band"),
                            raw.types.DocumentAttributeFilename(file_name="song.mp3")], "audio/mpeg"),
    raw_document(VOICE_ID, [raw.types.DocumentAttributeAudio(voice=True, duration=5)], "audio/ogg"),
    raw_document(DOCUMENT_ID, [raw.types.DocumentAttributeFilename(file_name="report.pdf")], "application/pdf"),
    raw_document(ICON_ID, [raw.types.DocumentAttributeFilename(file_name="icon.png")], "image/png"),
]


def empty_caption():
    return raw.types.PageCaption(text=raw.types.TextEmpty(), credit=raw.types.TextEmpty())


def caption(text, credit=None):
    return raw.types.PageCaption(text=plain(text), credit=plain(credit) if credit else raw.types.TextEmpty())


# tests/test_feature_rich.py: RICH_PARAGRAPH
RICH_PARAGRAPH = raw.types.TextConcat(texts=[
    plain("Hi "),
    raw.types.TextBold(text=raw.types.TextItalic(text=plain("you"))),
    raw.types.TextUnderline(text=plain("u")),
    raw.types.TextStrike(text=plain("s")),
    raw.types.TextFixed(text=plain("f")),
    raw.types.TextSubscript(text=plain("2")),
    raw.types.TextSuperscript(text=plain("3")),
    raw.types.TextMarked(text=plain("m")),
    raw.types.TextSpoiler(text=plain("hidden")),
    raw.types.TextMention(text=plain("@durov")),
    raw.types.TextHashtag(text=plain("#news")),
    raw.types.TextCashtag(text=plain("$USD")),
    raw.types.TextBotCommand(text=plain("/start")),
    raw.types.TextAutoUrl(text=plain("t.me/pyrogram")),
    raw.types.TextAutoEmail(text=plain("a@b.c")),
    raw.types.TextAutoPhone(text=plain("+123456")),
    raw.types.TextBankCard(text=plain("4242424242424242")),
    raw.types.TextTonAddress(text=plain("EQabc")),
    raw.types.TextMentionName(text=plain("Pavel"), user_id=7),
    raw.types.TextDate(text=plain("tomorrow"), date=1647531900, long_date=True, day_of_week=True),
    raw.types.TextDiff(text=plain("new"), old_text=plain("old")),
    raw.types.TextMath(source="x^2"),
    raw.types.TextCustomEmoji(document_id=5, alt="\U0001f600"),
    raw.types.TextUrl(text=plain("site"), url="https://telegram.org", webpage_id=9),
    raw.types.TextEmail(text=plain("mail"), email="me@example.org"),
    raw.types.TextPhone(text=plain("call"), phone="+100"),
    raw.types.TextUrl(text=plain("section"), url="#sec", webpage_id=0),
    raw.types.TextUrl(text=plain("see note"), url="#note", webpage_id=0),
    raw.types.TextUrl(text=plain("top"), url="#", webpage_id=0),
    raw.types.TextAnchor(text=plain("the note"), name="note"),
    raw.types.TextAnchor(text=raw.types.TextEmpty(), name="here"),
    raw.types.TextImage(document_id=ICON_ID, w=16, h=16),
    raw.types.TextButton(text=plain("Open"), type=raw.types.InlineButtonTypeUrl(url="https://example.org"),
                         style=raw.types.RichButtonStyle(link=True)),
])

# tests/test_feature_rich.py: test_received_rich_message_with_many_blocks_and_texts
MANY_BLOCKS = raw.types.RichMessage(
    rtl=True,
    part=True,
    blocks=[
        raw.types.PageBlockHeading1(text=plain("Title")),
        raw.types.PageBlockHeading6(text=raw.types.TextBold(text=plain("Small"))),
        raw.types.PageBlockParagraph(text=RICH_PARAGRAPH),
        raw.types.PageBlockAnchor(name="sec"),
        raw.types.PageBlockMath(source="e=mc^2"),
        raw.types.PageBlockThinking(text=plain("Thinking...")),
        raw.types.PageBlockPreformatted(text=plain("print(1)"), language="python"),
        raw.types.PageBlockFooter(text=plain("bye")),
        raw.types.PageBlockDivider(),
        raw.types.PageBlockList(items=[
            raw.types.PageListItemText(checkbox=True, checked=True, text=plain("done")),
            raw.types.PageListItemBlocks(checked=True, blocks=[]),
        ]),
        raw.types.PageBlockOrderedList(start=3, type="a", items=[
            raw.types.PageListOrderedItemText(text=plain("c")),
            raw.types.PageListOrderedItemBlocks(num="7", blocks=[raw.types.PageBlockParagraph(text=plain("x"))]),
            raw.types.PageListOrderedItemText(text=plain("roman"), value=14, type="I"),
            raw.types.PageListOrderedItemText(text=plain("next")),
        ]),
        raw.types.PageBlockOrderedList(reversed=True, items=[
            raw.types.PageListOrderedItemText(text=plain("one"), value=2),
            raw.types.PageListOrderedItemText(text=plain("zero")),
        ]),
        raw.types.PageBlockBlockquote(text=plain("quote"), caption=raw.types.TextEmpty()),
        raw.types.PageBlockBlockquote(collapsed=True, text=plain("long quote"), caption=plain("Author")),
        raw.types.PageBlockBlockquoteBlocks(blocks=[raw.types.PageBlockParagraph(text=plain("q"))],
                                            caption=plain("Credit")),
        raw.types.PageBlockPullquote(text=plain("pull"), caption=raw.types.TextEmpty()),
        raw.types.PageBlockPhoto(spoiler=True, photo_id=PHOTO_ID, caption=caption("A photo", "me")),
        raw.types.PageBlockVideo(autoplay=True, loop=True, video_id=VIDEO_ID, caption=empty_caption()),
        raw.types.PageBlockVideo(autoplay=True, loop=True, spoiler=True, video_id=ANIMATION_ID,
                                 caption=empty_caption()),
        raw.types.PageBlockAudio(audio_id=AUDIO_ID, caption=caption("A song")),
        raw.types.PageBlockAudio(audio_id=VOICE_ID, caption=empty_caption()),
        raw.types.PageBlockDocument(document_id=DOCUMENT_ID, caption=caption("A file")),
        raw.types.PageBlockDocument(document_id=999, caption=empty_caption()),
        raw.types.PageBlockCollage(items=[raw.types.PageBlockPhoto(photo_id=PHOTO_ID, caption=empty_caption())],
                                   caption=empty_caption()),
        raw.types.PageBlockTable(bordered=True, compact=True, title=plain("Table"), rows=[
            raw.types.PageTableRow(cells=[
                raw.types.PageTableCell(header=True, align_center=True, valign_bottom=True, text=plain("h"),
                                        colspan=2),
                raw.types.PageTableCell(),
            ]),
        ]),
        raw.types.PageBlockDetails(open=True, blocks=[raw.types.PageBlockParagraph(text=plain("in"))],
                                   title=plain("More")),
        raw.types.PageBlockMap(geo=raw.types.GeoPoint(long=1.5, lat=2.5, access_hash=0), zoom=10, w=300, h=200,
                               caption=empty_caption()),
        raw.types.PageBlockButtonRow(align_center=True, buttons=[
            raw.types.PageButton(text=plain("Data"), type=raw.types.InlineButtonTypeCallback(data=b"cb"),
                                 style=raw.types.RichButtonStyle(bg_primary=True)),
            raw.types.PageButton(text=raw.types.TextConcat(texts=[
                raw.types.TextCustomEmoji(document_id=8, alt="*"), plain("Copy")
            ]), type=raw.types.InlineButtonTypeCopy(copy_text="secret")),
            raw.types.PageButton(text=plain("Me"), type=raw.types.InlineButtonTypeUserProfile(user_id=7)),
        ]),
        raw.types.PageBlockUnsupported(),
        raw.types.InputPageBlockMap(geo=raw.types.InputGeoPoint(lat=1, long=2), zoom=1, w=1, h=1,
                                    caption=empty_caption()),
    ],
    photos=[raw_photo(PHOTO_ID)],
    documents=RAW_DOCUMENTS,
)

# tests/test_feature_rich.py: test_received_instant_view_blocks
INSTANT_VIEW = raw.types.RichMessage(
    blocks=[
        raw.types.PageBlockTitle(text=plain("T")),
        raw.types.PageBlockSubtitle(text=plain("S")),
        raw.types.PageBlockAuthorDate(author=plain("A"), published_date=1700000000),
        raw.types.PageBlockHeader(text=plain("H")),
        raw.types.PageBlockSubheader(text=plain("SH")),
        raw.types.PageBlockKicker(text=plain("K")),
        raw.types.PageBlockCover(cover=raw.types.PageBlockPhoto(photo_id=PHOTO_ID, caption=empty_caption(),
                                                                url="https://t.me/x", webpage_id=1)),
        raw.types.PageBlockEmbed(full_width=True, url="https://e.org", poster_photo_id=PHOTO_ID, w=10, h=20,
                                 caption=caption("embed")),
        raw.types.PageBlockEmbedPost(url="https://p.org", webpage_id=0, author_photo_id=0, author="Bob", date=0,
                                     blocks=[raw.types.PageBlockParagraph(text=plain("post"))],
                                     caption=empty_caption()),
        raw.types.PageBlockSlideshow(items=[], caption=empty_caption()),
        raw.types.PageBlockChannel(channel=raw.types.Channel(
            id=123, access_hash=1, title="News", username="news", photo=raw.types.ChatPhotoEmpty(), date=0,
            broadcast=True)),
        raw.types.PageBlockRelatedArticles(title=plain("Related"), articles=[
            raw.types.PageRelatedArticle(url="https://r.org", webpage_id=0, title="R", photo_id=PHOTO_ID,
                                         published_date=1700000000),
        ]),
    ],
    photos=[raw_photo(PHOTO_ID)],
    documents=[],
)


def url(text, target):
    return raw.types.TextUrl(text=plain(text), url=target, webpage_id=0)


ANCHORS = raw.types.RichMessage(
    blocks=[
        raw.types.PageBlockParagraph(text=raw.types.TextConcat(texts=[
            url("quoted", "#a%20b"),
            url("unicode", "#%C3%A9t%C3%A9"),
            url("bad escape", "#x%ZZ"),
            url("unknown", "#nowhere"),
            url("first wins", "#dup"),
            url("in table", "#cell"),
            url("in details", "#det"),
            url("in caption", "#cap"),
            url("in button", "#btn"),
            url("raw percent", "#100%"),
            url("not a link", "https://example.org/#a%20b"),
            url("plus escape", "#a%+Fb"),
        ])),
        raw.types.PageBlockAnchor(name="a\x0fb"),
        raw.types.PageBlockAnchor(name="a b"),
        raw.types.PageBlockAnchor(name="été"),
        raw.types.PageBlockAnchor(name="dup"),
        raw.types.PageBlockParagraph(text=raw.types.TextAnchor(text=plain("later"), name="dup")),
        raw.types.PageBlockParagraph(text=raw.types.TextAnchor(text=plain("pct"), name="100%")),
        raw.types.PageBlockTable(title=raw.types.TextEmpty(), striped=True, rows=[
            raw.types.PageTableRow(cells=[raw.types.PageTableCell(
                text=raw.types.TextAnchor(text=plain("cell ref"), name="cell"))]),
        ]),
        raw.types.PageBlockDetails(blocks=[raw.types.PageBlockAnchor(name="det")],
                                   title=raw.types.TextAnchor(text=plain("det ref"), name="det")),
        raw.types.PageBlockPhoto(photo_id=0, caption=raw.types.PageCaption(
            text=raw.types.TextEmpty(), credit=raw.types.TextAnchor(text=raw.types.TextEmpty(), name="cap"))),
        raw.types.PageBlockButtonRow(buttons=[raw.types.PageButton(
            text=raw.types.TextBold(text=raw.types.TextAnchor(text=plain("b"), name="btn")),
            type=raw.types.InlineButtonTypeUrl(url="https://b.org"))]),
    ],
    photos=[],
    documents=[],
)

LISTS = raw.types.RichMessage(
    blocks=[
        raw.types.PageBlockOrderedList(start=0, type="A", items=[
            raw.types.PageListOrderedItemText(text=plain("zero")),
            raw.types.PageListOrderedItemText(text=plain("aa"), value=27),
            raw.types.PageListOrderedItemText(text=plain("big"), value=702),
            raw.types.PageListOrderedItemText(text=plain("lower"), value=28, type="a"),
            raw.types.PageListOrderedItemText(text=plain("dotted"), num="5."),
            raw.types.PageListOrderedItemText(text=plain("empty type"), type=""),
            raw.types.PageListOrderedItemText(text=plain("bad type"), type="ii"),
            raw.types.PageListOrderedItemText(text=plain("roman big"), value=4000, type="i"),
            raw.types.PageListOrderedItemText(text=plain("roman"), value=3999, type="i"),
            raw.types.PageListOrderedItemText(text=plain("checked no box"), checked=True),
            raw.types.PageListOrderedItemBlocks(checkbox=True, blocks=[]),
        ]),
        raw.types.PageBlockOrderedList(reversed=True, start=1, type="I", items=[
            raw.types.PageListOrderedItemText(text=plain("one")),
            raw.types.PageListOrderedItemText(text=plain("zero")),
            raw.types.PageListOrderedItemText(text=plain("minus")),
            raw.types.PageListOrderedItemText(text=plain("empty num"), num=""),
        ]),
        raw.types.PageBlockOrderedList(type="x", items=[raw.types.PageListOrderedItemText(text=plain("one"))]),
        raw.types.PageBlockOrderedList(type="aA", items=[raw.types.PageListOrderedItemText(text=plain("one"))]),
        raw.types.PageBlockOrderedList(type="", items=[raw.types.PageListOrderedItemText(text=plain("one"))]),
        raw.types.PageBlockList(items=[
            raw.types.PageListItemBlocks(checkbox=True, checked=True, blocks=[
                raw.types.PageBlockParagraph(text=plain("a")), raw.types.PageBlockDivider()]),
        ]),
    ],
    photos=[],
    documents=[],
)


def button(type_, style=None, text="B"):
    return raw.types.PageButton(text=plain(text), type=type_, style=style)


BUTTONS = raw.types.RichMessage(
    blocks=[
        raw.types.PageBlockButtonRow(align_left=True, buttons=[
            button(raw.types.InlineButtonTypeCallback(data=b"\xff\x00", requires_password=True),
                   raw.types.RichButtonStyle(bg_danger=True)),
            button(raw.types.InlineButtonTypeUrlAuth(url="https://login.org", fwd_text="Go", button_id=3),
                   raw.types.RichButtonStyle(bg_success=True)),
            button(raw.types.InlineButtonTypeSwitchInline(query="q", same_peer=True), raw.types.RichButtonStyle()),
            button(raw.types.InlineButtonTypeSwitchInline(query="q2")),
            button(raw.types.InlineButtonTypeWebView(url="https://app.org")),
        ]),
        raw.types.PageBlockButtonRow(align_right=True, buttons=[
            button(raw.types.InlineButtonTypeGame()),
            button(raw.types.InlineButtonTypeDisabled()),
            button(raw.types.InputInlineButtonTypeUserProfile(user_id=raw.types.InputUser(user_id=9, access_hash=1))),
            button(raw.types.InlineButtonTypeCallback(data=b"")),
        ]),
        raw.types.PageBlockButtonRow(buttons=[]),
    ],
    photos=[],
    documents=[],
)

MEDIA = raw.types.RichMessage(
    blocks=[
        raw.types.PageBlockVideo(video_id=AUDIO_ID, caption=caption("", "only credit")),
        raw.types.PageBlockVideo(video_id=777, caption=empty_caption()),
        raw.types.PageBlockVideo(video_id=ROUND_ID, caption=empty_caption()),
        raw.types.PageBlockAudio(audio_id=VIDEO_ID, caption=empty_caption()),
        raw.types.PageBlockDocument(document_id=VIDEO_ID, caption=empty_caption()),
        raw.types.PageBlockPhoto(photo_id=PHOTO_ID + 1, caption=empty_caption()),
        raw.types.PageBlockPhoto(photo_id=PHOTO_ID, caption=empty_caption(), url="https://x.org", webpage_id=4),
        raw.types.PageBlockEmbed(html="<b>x</b>", allow_scrolling=True, caption=empty_caption()),
        raw.types.PageBlockEmbedPost(url="https://p.org", webpage_id=0, author_photo_id=PHOTO_ID, author="Ann",
                                     date=1700000001, blocks=[], caption=caption("post")),
        raw.types.PageBlockRelatedArticles(title=raw.types.TextEmpty(), articles=[
            raw.types.PageRelatedArticle(url="https://r1.org", webpage_id=0, description="D", author="Au",
                                         photo_id=0),
            raw.types.PageRelatedArticle(url="https://r2.org", webpage_id=0, photo_id=PHOTO_ID + 5,
                                         published_date=0),
        ]),
        raw.types.PageBlockMap(geo=raw.types.GeoPointEmpty(), zoom=1, w=2, h=3, caption=caption("map")),
        raw.types.PageBlockChannel(channel=raw.types.ChannelForbidden(id=55, access_hash=5, title="Gone")),
        raw.types.PageBlockChannel(channel=raw.types.Chat(
            id=300, title="Group", photo=raw.types.ChatPhotoEmpty(), participants_count=3, date=1, version=1)),
        raw.types.PageBlockTable(title=plain("T"), rows=[raw.types.PageTableRow(cells=[
            raw.types.PageTableCell(align_right=True, valign_middle=True, text=raw.types.TextEmpty(), colspan=0,
                                    rowspan=-3),
            raw.types.PageTableCell(rowspan=4, text=plain("r")),
        ])]),
        raw.types.PageBlockCover(cover=raw.types.PageBlockCover(cover=raw.types.PageBlockDivider())),
        raw.types.PageBlockPhoto(photo_id=0, caption=raw.types.PageCaption(text=plain(""), credit=plain(""))),
        raw.types.PageBlockTable(title=plain(""), rows=[raw.types.PageTableRow(cells=[
            raw.types.PageTableCell(text=plain(""))])]),
        raw.types.PageBlockParagraph(text=raw.types.TextAnchor(text=plain(""), name="empty plain")),
        raw.types.PageBlockParagraph(text=raw.types.TextConcat(texts=[
            raw.types.TextImage(document_id=999, w=1, h=2),
            raw.types.TextImage(document_id=VIDEO_ID, w=3, h=4),
            raw.types.TextEmpty(),
            plain(""),
            raw.types.TextConcat(texts=[]),
        ])),
    ],
    photos=[raw.types.PhotoEmpty(id=PHOTO_ID + 1), raw_photo(PHOTO_ID), raw_photo(0)],
    documents=RAW_DOCUMENTS + [
        raw.types.DocumentEmpty(id=777),
        raw_document(ROUND_ID, [raw.types.DocumentAttributeVideo(round_message=True, duration=2, w=240, h=240),
                                raw.types.DocumentAttributeFilename(file_name="round.mp4")], "video/mp4"),
    ],
)

TEXTS = raw.types.RichMessage(
    blocks=[
        raw.types.PageBlockParagraph(text=raw.types.TextConcat(texts=[
            raw.types.TextMention(text=raw.types.TextConcat(texts=[plain("@"), raw.types.TextBold(text=plain("x"))])),
            raw.types.TextMention(text=plain("nobody")),
            raw.types.TextHashtag(text=raw.types.TextDiff(text=plain("#a"), old_text=plain("b"))),
            raw.types.TextCashtag(text=raw.types.TextCustomEmoji(document_id=1, alt="$E")),
            raw.types.TextBotCommand(text=raw.types.TextMath(source="/cmd")),
            raw.types.TextAutoUrl(text=raw.types.TextImage(document_id=1, w=1, h=1)),
            raw.types.TextAutoEmail(text=raw.types.TextEmpty()),
            raw.types.TextBankCard(text=raw.types.TextUrl(text=plain("4000"), url="u", webpage_id=0)),
            raw.types.TextTonAddress(text=raw.types.TextAnchor(text=plain("T"), name="ton")),
            raw.types.TextAutoPhone(text=raw.types.TextButton(
                text=plain("+1"), type=raw.types.InlineButtonTypeUrl(url="https://x.org"))),
            raw.types.TextDate(text=plain("d"), date=5, relative=True, short_time=True, long_time=True,
                               short_date=True),
            raw.types.TextUrl(text=raw.types.TextEmpty(), url="https://empty.org", webpage_id=1),
        ])),
        raw.types.PageBlockParagraph(text=raw.types.TextEmpty()),
        raw.types.PageBlockPullquote(text=plain("p"), caption=plain("c")),
        raw.types.PageBlockBlockquoteBlocks(collapsed=True, blocks=[], caption=raw.types.TextEmpty()),
        raw.types.PageBlockAuthorDate(author=raw.types.TextEmpty(), published_date=0),
        raw.types.PageBlockHeading2(text=plain("2")),
        raw.types.PageBlockHeading3(text=plain("3")),
        raw.types.PageBlockHeading4(text=plain("4")),
        raw.types.PageBlockHeading5(text=plain("5")),
    ],
    photos=[],
    documents=[],
)


def roundtrip(obj):
    return TLObject.read(BytesIO(obj.write()))


def dump(obj):
    if obj is None or isinstance(obj, (bool, int, float, str)):
        return obj
    if isinstance(obj, bytes):
        return {"bytes": obj.hex()}
    if isinstance(obj, datetime):
        return int(obj.timestamp())
    if isinstance(obj, enum.Enum):
        return obj.name
    if isinstance(obj, list):
        return [dump(o) for o in obj]
    name = type(obj).__name__
    if isinstance(obj, types.Photo):
        return {"_": name, "file_id": obj.file_id, "file_unique_id": obj.file_unique_id,
                "width": obj.width, "height": obj.height}
    if isinstance(obj, (types.Video, types.Animation)):
        return {"_": name, "file_id": obj.file_id, "file_unique_id": obj.file_unique_id, "width": obj.width,
                "height": obj.height, "duration": obj.duration, "file_name": obj.file_name}
    if isinstance(obj, types.Audio):
        return {"_": name, "file_id": obj.file_id, "file_unique_id": obj.file_unique_id, "duration": obj.duration,
                "title": obj.title, "performer": obj.performer, "file_name": obj.file_name}
    if isinstance(obj, types.Voice):
        return {"_": name, "file_id": obj.file_id, "file_unique_id": obj.file_unique_id, "duration": obj.duration}
    if isinstance(obj, types.Document):
        return {"_": name, "file_id": obj.file_id, "file_unique_id": obj.file_unique_id,
                "file_name": obj.file_name}
    if isinstance(obj, types.Chat):
        return {"_": name, "id": obj.id, "title": obj.title, "type": obj.type.name}
    if isinstance(obj, types.Location):
        return {"_": name, "latitude": obj.latitude, "longitude": obj.longitude}
    if isinstance(obj, types.WebAppInfo):
        return {"_": name, "url": obj.url}
    if isinstance(obj, types.LoginUrl):
        return {"_": name, "url": obj.url, "forward_text": obj.forward_text, "button_id": obj.button_id}
    return {"_": name, **{k: dump(v) for k, v in vars(obj).items() if not k.startswith("_")}}


def client():
    c = pyrogram.Client("rich", api_id=1, api_hash="x", in_memory=True)
    c.me = None
    return c


def main():
    cases = []
    for name, rich in [("many blocks", MANY_BLOCKS), ("instant view", INSTANT_VIEW), ("anchors", ANCHORS),
                       ("lists", LISTS), ("buttons", BUTTONS), ("media", MEDIA), ("texts", TEXTS)]:
        parsed = types.RichMessage._parse(client(), roundtrip(rich))
        cases.append({"name": name, "kind": "rich", "raw": rich.write().hex(), "want": dump(parsed)})

    small = raw.types.RichMessage(blocks=[raw.types.PageBlockParagraph(text=plain("hi"))], photos=[], documents=[])
    message = raw.types.Message(id=1, peer_id=raw.types.PeerUser(user_id=7), date=1, message="", rich_message=small)
    parsed = types.RichMessage._parse(client(), roundtrip(message).rich_message)
    cases.append({"name": "message", "kind": "message", "raw": message.write().hex(), "want": dump(parsed)})
    plain_message = raw.types.Message(id=2, peer_id=raw.types.PeerUser(user_id=7), date=1, message="x")
    cases.append({"name": "message without", "kind": "message", "raw": plain_message.write().hex(),
                  "want": dump(types.RichMessage._parse(client(), roundtrip(plain_message).rich_message))})

    draft = raw.types.DraftMessage(message="", date=3, rich_message=small)
    parsed = types.DraftMessage._parse(client(), roundtrip(draft), {})
    cases.append({"name": "draft", "kind": "draft", "raw": draft.write().hex(),
                  "want": dump(parsed.rich_message), "text": parsed.text})

    OUT.write_text(json.dumps(cases, indent=1, ensure_ascii=False) + "\n")
    print(f"{len(cases)} cases -> {OUT}")


if __name__ == "__main__":
    main()
