#!/usr/bin/env python3
"""Golden requests of pyrofork's get_login_url_info, get_login_url,
get_external_link_info and get_external_link: every request, the answers
given to them (an RPC error as "error:<code>:<id>") and what pyrofork returns
or raises.

pyrofork's Client runs offline as a user: users are inputPeerUser(id, 7 * id);
message 20 of the chat with the bot 7 has a login button (button_id 5).

    .venv/bin/python crates/pyrorust/tests/vectors/gen_login_url_vectors.py
"""
import asyncio
import json
from io import BytesIO
from pathlib import Path

from pyrogram import Client, errors, raw, types
from pyrogram.raw.core import TLObject

OUT = Path(__file__).resolve().parent / "pyrofork_login_url.json"
ME_ID = 5000000001
BOT = 7
LOGIN = "https://example.com/login"
LINK = "https://example.org/start"
r = raw.types


def bot_user():
    return r.User(id=BOT, access_hash=49, first_name="Bot", username="a_bot", bot=True, bot_info_version=1)


def button(t):
    return r.KeyboardInlineButton(text="B", type=t)


def message(markup, reply_to=None):
    return r.messages.Messages(messages=[r.Message(
        id=20, peer_id=r.PeerUser(user_id=BOT), from_id=r.PeerUser(user_id=BOT), date=1700000000, message="hi",
        reply_markup=markup, reply_to=reply_to)], chats=[], users=[bot_user()], topics=[])


KEYBOARD = r.ReplyInlineMarkup(rows=[
    r.KeyboardInlineButtonRow(buttons=[button(r.InlineButtonTypeUrl(url="https://example.com/other"))]),
    r.KeyboardInlineButtonRow(buttons=[
        button(r.InlineButtonTypeCallback(data=b"x")),
        button(r.InlineButtonTypeUrlAuth(url="https://example.com/six", button_id=6)),
        button(r.InlineButtonTypeUrlAuth(url=LOGIN, button_id=5, fwd_text="F")),
    ]),
])
WITH_BUTTON = message(KEYBOARD)


async def main():
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    await client.storage.open()
    await client.storage.dc_id(2)
    await client.storage.user_id(ME_ID)
    await client.storage.is_bot(False)
    client.me = types.User(id=ME_ID, first_name="Me")
    captured, answers, queue = [], [], []

    async def resolve_peer(peer_id):
        return r.InputPeerUser(user_id=peer_id, access_hash=7 * peer_id)

    async def invoke(query, *args, **kwargs):
        captured.append(query)
        answer = queue.pop(0)
        if isinstance(answer, errors.RPCError):
            answers.append(f"error:{answer.CODE}:{answer.ID}")
            raise answer
        answers.append(answer.write().hex())
        return TLObject.read(BytesIO(answer.write()))

    client.resolve_peer = resolve_peer
    client.invoke = invoke
    confirm = r.UrlAuthResultRequest(bot=bot_user(), domain="example.com", request_write_access=True)
    confirm_phone = r.UrlAuthResultRequest(bot=r.UserEmpty(id=8), domain="example.org", request_phone_number=True)
    accepted = r.UrlAuthResultAccepted(url="https://example.com/ok")
    logged_in = r.UrlAuthResultAccepted()
    default = r.UrlAuthResultDefault()

    def info(button_id=5):
        return lambda: client.get_login_url_info(BOT, 20, button_id)

    cases = [
        ("info confirm", info(), [WITH_BUTTON, confirm]),
        ("info confirm empty bot", info(), [WITH_BUTTON, confirm_phone]),
        ("info accepted", info(), [WITH_BUTTON, accepted]),
        ("info logged in", info(), [WITH_BUTTON, logged_in]),
        ("info default", info(), [WITH_BUTTON, default]),
        ("info bad request", info(), [WITH_BUTTON, errors.BotInvalid()]),
        ("info forbidden", info(), [WITH_BUTTON, errors.ChatWriteForbidden()]),
        ("info not acceptable", info(), [WITH_BUTTON, errors.FreshChangePhoneForbidden()]),
        ("info expired", info(), [WITH_BUTTON, errors.UrlExpired()]),
        ("info invalid", info(), [WITH_BUTTON, errors.UrlInvalid()]),
        ("info other button", info(6), [WITH_BUTTON, default]),
        ("info reply", info(), [message(KEYBOARD, r.MessageReplyHeader(reply_to_msg_id=19)), default]),
        ("info no button", info(9), [WITH_BUTTON]),
        ("info no keyboard", info(), [message(None)]),
        ("info reply keyboard", info(), [message(r.ReplyKeyboardMarkup(rows=[]))]),
        ("info no message", info(), [r.messages.Messages(messages=[r.MessageEmpty(id=20)], chats=[], users=[],
                                                         topics=[])]),
        ("url accepted", lambda: client.get_login_url(BOT, 20, 5, allow_write_access=True), [WITH_BUTTON, accepted]),
        ("url logged in", lambda: client.get_login_url(BOT, 20, 5, True, True), [WITH_BUTTON, logged_in]),
        ("url default", lambda: client.get_login_url(BOT, 20, 5, allow_phone_number_access=True),
         [WITH_BUTTON, default]),
        ("url request", lambda: client.get_login_url(BOT, 20, 5), [WITH_BUTTON, confirm]),
        ("url no button", lambda: client.get_login_url(BOT, 20, 9), [WITH_BUTTON]),
        ("external info confirm", lambda: client.get_external_link_info(LINK), [confirm]),
        ("external info accepted", lambda: client.get_external_link_info(LINK), [accepted]),
        ("external info default", lambda: client.get_external_link_info(LINK), [default]),
        ("external info bad request", lambda: client.get_external_link_info(LINK), [errors.BotInvalid()]),
        ("external info invalid", lambda: client.get_external_link_info(LINK), [errors.UrlInvalid()]),
        ("external url default", lambda: client.get_external_link(LINK), [default]),
        ("external url accepted", lambda: client.get_external_link(LINK, allow_write_access=True), [accepted]),
        ("external url request", lambda: client.get_external_link(LINK, True, True), [confirm]),
    ]

    def described(result):
        if result is None or isinstance(result, str):
            return {"url": result}
        if isinstance(result, types.LoginUrlInfoOpen):
            return {"open": [result.url, result.skip_confirmation]}
        bot = result.bot
        return {"confirm": [result.url, result.domain, [bot.id, bot.username] if bot else None,
                            result.request_write_access, result.request_phone_number_access]}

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
        except errors.RPCError as e:
            case["error"] = e.ID
        assert not queue, name
        case["requests"] = [q.write().hex() for q in captured]
        case["answers"] = list(answers)
        out.append(case)

    OUT.write_text(json.dumps({"cases": out}, indent=1) + "\n")
    print(f"{len(out)} cases -> {OUT}")


if __name__ == "__main__":
    asyncio.run(main())
