#!/usr/bin/env python3
"""Golden messages.setInlineBotResults requests of pyrofork's
answer_inline_query, with every InlineQueryResult* and InputMessageContent
type. pyrofork's Client runs offline: invoke records the request. Results
are given ids (a result without one gets a random UUID, which the Rust test
checks apart).

    .venv/bin/python crates/pyrorust/tests/vectors/gen_inline_result_vectors.py
"""
import asyncio
import json
from pathlib import Path

from pyrogram import Client, enums, raw, types, utils
from pyrogram.types.input_message_content import input_location_message_content
from pyrogram.file_id import FileId, FileType, ThumbnailSource

# pyrofork's InputLocationMessageContent uses utils without importing it (it fails on every write):
# the request it means is recorded (D66).
input_location_message_content.utils = utils

OUT = Path(__file__).resolve().parent / "pyrofork_inline_results.json"

PHOTO_ID = FileId(
    file_type=FileType.PHOTO, dc_id=2, file_reference=b"ref", media_id=111, access_hash=222,
    volume_id=0, thumbnail_source=ThumbnailSource.THUMBNAIL,
    thumbnail_file_type=FileType.PHOTO, thumbnail_size="y", local_id=0,
).encode()
DOCUMENT_ID = FileId(
    file_type=FileType.DOCUMENT, dc_id=1, file_reference=b"d", media_id=555, access_hash=666,
).encode()


async def main():
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    captured = []

    async def invoke(query, *args, **kwargs):
        captured.append(query)
        return True

    client.invoke = invoke
    kb = types.InlineKeyboardMarkup([[types.InlineKeyboardButton("b", callback_data="d")]])
    text = types.InputTextMessageContent("**hi** <i>x</i>", disable_web_page_preview=True)
    T = types
    cases = [
        ("article", [T.InlineQueryResultArticle("A", text, id="1", url="https://e.com", description="d",
                                                reply_markup=kb, thumb_url="https://e.com/t.jpg",
                                                thumb_width=10, thumb_height=20)], {}),
        ("article_plain", [T.InlineQueryResultArticle(
            "A", T.InputTextMessageContent("*x*", parse_mode=enums.ParseMode.DISABLED), id="2")], {}),
        ("contents", [
            T.InlineQueryResultArticle("L", T.InputLocationMessageContent(1.5, 2.5, horizontal_accuracy=10.2,
                                                                         live_period=60, heading=90,
                                                                         proximity_alert_radius=5), id="3"),
            T.InlineQueryResultArticle("V", T.InputVenueMessageContent(1.5, 2.5, "T", "Addr", foursquare_id="f",
                                                                      foursquare_type="ft"), id="4"),
            T.InlineQueryResultArticle("C", T.InputContactMessageContent("+1", "A", last_name="B", vcard="v"),
                                       id="5", reply_markup=kb),
        ], {}),
        ("photo", [T.InlineQueryResultPhoto("https://e.com/p.jpg", id="6", photo_width=1, photo_height=2,
                                            title="t", description="d", caption="**c**", reply_markup=kb),
                   T.InlineQueryResultPhoto("https://e.com/p.jpg", thumb_url="https://e.com/t.jpg", id="7",
                                            input_message_content=text)], {}),
        ("animation", [T.InlineQueryResultAnimation("https://e.com/a.gif", 3, 4, 5, id="8", title="t",
                                                    description="d", caption="c"),
                       T.InlineQueryResultAnimation("https://e.com/a.mp4", thumb_url="https://e.com/t.png",
                                                    thumb_mime_type="image/png", id="9")], {}),
        ("audio", [T.InlineQueryResultAudio("https://e.com/a.mp3", "T", id="10", performer="P",
                                            audio_duration=7, caption="c", description="d",
                                            thumb_url="https://e.com/t.jpg")], {}),
        ("document", [T.InlineQueryResultDocument("https://e.com/a.pdf", "T", mime_type="application/pdf",
                                                  id="11", caption="c", description="d",
                                                  thumb_url="https://e.com/t.jpg", thumb_width=3,
                                                  thumb_height=4),
                      T.InlineQueryResultDocument("https://e.com/a.zip", "Z", id="12")], {}),
        ("video", [T.InlineQueryResultVideo("https://e.com/v.mp4", "https://e.com/t.jpg", "T", id="13",
                                            video_width=1, video_height=2, video_duration=3, description="d",
                                            caption="__c__")], {}),
        ("voice", [T.InlineQueryResultVoice("https://e.com/v.ogg", "T", id="14", voice_duration=4,
                                            caption="c", reply_markup=kb)], {}),
        ("contact", [T.InlineQueryResultContact("+1", "A", last_name="B", vcard="v", id="15",
                                                thumb_url="https://e.com/t.jpg", thumb_width=1,
                                                thumb_height=2),
                     T.InlineQueryResultContact("+2", "C", id="16", input_message_content=text)], {}),
        ("location", [T.InlineQueryResultLocation("T", 1.5, 2.5, horizontal_accuracy=1600, live_period=60,
                                                  heading=90, proximity_alert_radius=5, id="17",
                                                  reply_markup=kb)], {}),
        ("venue", [T.InlineQueryResultVenue("T", "A", 1.5, 2.5, id="18", foursquare_id="f",
                                            foursquare_type="ft"),
                   T.InlineQueryResultVenue("T", "A", 1.5, 2.5, id="19", google_place_id="g",
                                            google_place_type="gt"),
                   T.InlineQueryResultVenue("T", "A", 1.5, 2.5, id="20")], {}),
        ("cached", [
            T.InlineQueryResultCachedPhoto(PHOTO_ID, id="21", title="t", description="d", caption="c"),
            T.InlineQueryResultCachedAnimation(DOCUMENT_ID, id="22", title="t", caption="c"),
            T.InlineQueryResultCachedAudio(DOCUMENT_ID, id="23", caption="c", reply_markup=kb),
            T.InlineQueryResultCachedDocument(DOCUMENT_ID, "T", id="24", description="d", caption="c"),
            T.InlineQueryResultCachedSticker(DOCUMENT_ID, id="25", reply_markup=kb),
            T.InlineQueryResultCachedVideo(DOCUMENT_ID, "T", id="26", description="d", caption="c"),
            T.InlineQueryResultCachedVoice(DOCUMENT_ID, id="27", title="t", caption="c"),
            T.InlineQueryResultCachedSticker(DOCUMENT_ID, id="28", input_message_content=text),
        ], {}),
        ("options", [T.InlineQueryResultArticle("A", text, id="29")],
         dict(cache_time=10, is_gallery=True, is_personal=True, next_offset="20", switch_pm_text="Go",
              switch_pm_parameter="start")),
        ("rich", [T.InlineQueryResultArticle("R", T.InputRichMessageContent(T.InputRichMessage(
            T.RichMessageSourceBlocks([T.InputPageBlockPhoto(PHOTO_ID, caption="chart"),
                                       T.InputPageBlockParagraph("p")]), is_rtl=True)), id="30", reply_markup=kb),
                  T.InlineQueryResultPhoto("https://e.com/p.jpg", id="31", input_message_content=T.InputRichMessageContent(
                      T.InputRichMessage(T.RichMessageSourceHtml("<b>h</b>"))))], {}),
        # pyrofork writes neither max_tip_amount nor suggested_tip_amounts, and needs a provider token (D166).
        ("invoice", [
            T.InlineQueryResultArticle("I", T.InputInvoiceMessageContent(
                "T", "D", b"\x00p", "USD", [T.LabeledPrice("a", 100), T.LabeledPrice("b", 5)],
                provider_token="tok", max_tip_amount=50, suggested_tip_amounts=[10, 20],
                provider_data='{"k":1}', photo_url="https://e.com/i.jpg", photo_size=9, photo_width=3,
                photo_height=4, need_name=True, need_phone_number=True, need_email=True,
                need_shipping_address=True, send_phone_number_to_provider=True, send_email_to_provider=True,
                is_flexible=True), id="32", reply_markup=kb),
            T.InlineQueryResultArticle("S", T.InputInvoiceMessageContent(
                "Stars", "D", "payload", "XTR", [T.LabeledPrice("s", 1)], provider_token=""), id="33"),
        ], {}),
        ("defaults", [], {}),
    ]

    data = []
    for name, results, options in cases:
        captured.clear()
        await client.answer_inline_query("123", results, **options)
        data.append({"case": name, "request": captured[0].write().hex()})
    OUT.write_text(json.dumps({"file_ids": {"photo": PHOTO_ID, "document": DOCUMENT_ID}, "cases": data},
                              indent=1) + "\n")


asyncio.run(main())
