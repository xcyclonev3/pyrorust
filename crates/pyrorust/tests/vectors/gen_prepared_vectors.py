#!/usr/bin/env python3
"""Golden requests of pyrofork's save_prepared_inline_message,
save_prepared_keyboard_button and get_prepared_keyboard_button: every
request, the answers given to them and what pyrofork returns or raises.

pyrofork's Client runs offline as a bot: users are inputPeerUser(id, 7 * id).

    .venv/bin/python crates/pyrorust/tests/vectors/gen_prepared_vectors.py
"""
import asyncio
import json
from io import BytesIO
from pathlib import Path

from pyrogram import Client, raw, types
from pyrogram.raw.core import TLObject

OUT = Path(__file__).resolve().parent / "pyrofork_prepared.json"
ME_ID = 5000000001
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
        return r.InputPeerUser(user_id=peer_id, access_hash=7 * peer_id)

    async def invoke(query, *args, **kwargs):
        captured.append(query)
        answer = queue.pop(0)
        answers.append(answer.write().hex())
        return TLObject.read(BytesIO(answer.write()))

    client.resolve_peer = resolve_peer
    client.invoke = invoke
    article = types.InlineQueryResultArticle(
        "Title", types.InputTextMessageContent("**hi**"), id="7", description="d")
    prepared = r.messages.BotPreparedInlineMessage(id="abc", expire_date=1700003600)

    def save(*allowed):
        return lambda: client.save_prepared_inline_message(9, article, *allowed)

    def requested(req_id):
        return r.bots.RequestedButton(webapp_req_id=req_id)

    def button(t, text="Hi"):
        return r.KeyboardButton(text=text, type=t)

    cases = [
        ("inline every chat", save(True, True, True, True), [prepared]),
        ("inline users", save(True), [prepared]),
        ("inline bots", save(False, True), [prepared]),
        ("inline groups", save(None, None, True), [prepared]),
        ("inline channels", save(None, None, None, True), [prepared]),
        ("inline all but channels", save(True, True, True, False), [prepared]),
        ("inline no chat", save(False, False, False, False), []),
        ("save text button", lambda: client.save_prepared_keyboard_button(9, types.KeyboardButton("Hi")),
         [requested("r1")]),
        ("save contact button", lambda: client.save_prepared_keyboard_button(
            9, types.KeyboardButton("Phone", request_contact=True)), [requested("r2")]),
        ("save web app button", lambda: client.save_prepared_keyboard_button(
            10, types.KeyboardButton("App", web_app=types.WebAppInfo(url="https://example.com/app"))),
         [requested("r3")]),
        ("get text button", lambda: client.get_prepared_keyboard_button(7, "r1"), [button(r.ButtonTypeDefault())]),
        ("get location button", lambda: client.get_prepared_keyboard_button(7, "r2"),
         [button(r.ButtonTypeRequestGeoLocation(), "Where")]),
        ("get web app button", lambda: client.get_prepared_keyboard_button(7, "r3"),
         [button(r.ButtonTypeSimpleWebView(url="https://example.com/app"), "App")]),
    ]

    def described(result):
        if isinstance(result, str):
            return {"id": result}
        if isinstance(result, types.PreparedInlineMessage):
            return {"prepared": [result.id, int(result.expiration_date.timestamp())]}
        return {"button": [result.text, bool(result.request_contact), bool(result.request_location),
                           result.web_app.url if result.web_app else None]}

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
