#!/usr/bin/env python3
"""Golden requests of pyrofork's answer_web_app_query, answer_guest_query,
answer_chat_join_request_query and request_callback_answer (without a
password: its SRP proof is random): every request, the answers given to them
and what pyrofork returns or raises.

pyrofork's Client runs offline as a bot: -1001234567890 is the supergroup
inputPeerChannel(1234567890, 99).

    .venv/bin/python crates/pyrorust/tests/vectors/gen_bot_query_vectors.py
"""
import asyncio
import json
from io import BytesIO
from pathlib import Path

from pyrogram import Client, enums, raw, types
from pyrogram.raw.core import TLObject

OUT = Path(__file__).resolve().parent / "pyrofork_bot_queries.json"
ME_ID = 5000000001
SUPERGROUP = -1001234567890
r = raw.types


async def main():
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    await client.storage.open()
    await client.storage.dc_id(2)
    await client.storage.user_id(ME_ID)
    await client.storage.is_bot(True)
    client.me = types.User(id=ME_ID, is_bot=True, first_name="Test bot")
    captured, answers, queue = [], [], []

    async def resolve_peer(peer_id):
        return r.InputPeerChannel(channel_id=1234567890, access_hash=99)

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
    article = types.InlineQueryResultArticle(
        "Title", types.InputTextMessageContent("**hi**"), id="7", description="d")
    J = enums.ChatJoinResultType

    cases = [
        ("web app", lambda: client.answer_web_app_query("q-1", article), [r.WebViewMessageSent(
            msg_id=r.InputBotInlineMessageID(dc_id=2, id=1234, access_hash=5678))]),
        ("web app 64", lambda: client.answer_web_app_query("q-2", article), [r.WebViewMessageSent(
            msg_id=r.InputBotInlineMessageID64(dc_id=4, owner_id=77, id=12, access_hash=-9))]),
        ("guest", lambda: client.answer_guest_query(123456789, article),
         [r.InputBotInlineMessageID64(dc_id=1, owner_id=5, id=6, access_hash=7)]),
        ("guest string id", lambda: client.answer_guest_query("-42", article),
         [r.InputBotInlineMessageID(dc_id=3, id=8, access_hash=9)]),
        ("approve", lambda: client.answer_chat_join_request_query(5, J.APPROVED), [True]),
        ("decline", lambda: client.answer_chat_join_request_query("6", J.DECLINED), [True]),
        ("queue", lambda: client.answer_chat_join_request_query(7, J.QUEUED), [False]),
        ("web app join", lambda: client.answer_chat_join_request_query(8, J.WEB_APP, "https://w.org"), [True]),
        ("web app without url", lambda: client.answer_chat_join_request_query(8, J.WEB_APP), []),
        ("web app empty url", lambda: client.answer_chat_join_request_query(8, J.WEB_APP, ""), []),
        ("approve with url", lambda: client.answer_chat_join_request_query(8, J.APPROVED, "https://w.org"), []),
        ("decline with empty url", lambda: client.answer_chat_join_request_query(8, J.DECLINED, ""), []),
        ("callback", lambda: client.request_callback_answer(SUPERGROUP, 15, "data"),
         [r.messages.BotCallbackAnswer(cache_time=3, message="hi", alert=True)]),
        ("callback bytes", lambda: client.request_callback_answer(SUPERGROUP, 16, b"\x00\xff"),
         [r.messages.BotCallbackAnswer(cache_time=0, url="https://t.me/g", has_url=True)]),
    ]

    def described(result):
        if isinstance(result, bool):
            return {"value": result}
        if isinstance(result, str):
            return {"inline_message_id": result}
        if isinstance(result, types.SentWebAppMessage):
            return {"inline_message_id": result.inline_message_id}
        return {"answer": result.write().hex()}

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
