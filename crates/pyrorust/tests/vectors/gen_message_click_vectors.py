#!/usr/bin/env python3
"""Golden behaviour of pyrofork's Message.click: the button each argument
finds, the request it makes (refused) or what it gives, and its
ValueErrors. The client's platform is ANDROID.

pyrofork's Client runs offline as a user: resolve_peer answers
inputPeerChannel(400, 4) for -1000000000400 and inputPeerUser(id, 7 * id) for
a user id. messages.requestWebView's bot is written as the inputUser the
schema wants (pyrofork puts resolve_peer's inputPeerUser there, D58).

    .venv/bin/python crates/pyrorust/tests/vectors/gen_message_click_vectors.py
"""
import asyncio
import json
from pathlib import Path

from pyrogram import Client, enums, raw, types

OUT = Path(__file__).resolve().parent / "pyrofork_message_click.json"
ME_ID = 5000000001
SUPERGROUP = -1000000000400
r = raw.types


class Refused(Exception):
    pass


async def main():
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True,
                    client_platform=enums.ClientPlatform.ANDROID)
    await client.storage.open()
    await client.storage.dc_id(2)
    await client.storage.user_id(ME_ID)
    await client.storage.is_bot(False)
    client.me = types.User(id=ME_ID, first_name="Me")
    captured = []

    async def resolve_peer(peer_id):
        if peer_id == SUPERGROUP:
            return r.InputPeerChannel(channel_id=400, access_hash=4)
        return r.InputPeerUser(user_id=peer_id, access_hash=7 * peer_id)

    async def invoke(query, *args, **kwargs):
        if isinstance(query, raw.functions.messages.RequestWebView):
            query.bot = r.InputUser(user_id=query.bot.user_id, access_hash=query.bot.access_hash)
        captured.append(query)
        raise Refused()

    client.resolve_peer = resolve_peer
    client.invoke = invoke

    B = types.InlineKeyboardButton
    inline = types.InlineKeyboardMarkup([
        [B("A", callback_data="a"), B("U", url="https://u.example")],
        [B("W", web_app=types.WebAppInfo(url="https://w.example")), B("S", switch_inline_query="q"),
         B("C", switch_inline_query_current_chat="cq")],
        [B("E", switch_inline_query=""), B("G", callback_game=types.CallbackGame()),
         B("P", callback_data="", requires_password=True), B("Q", callback_data="pq", requires_password=True)],
        [B("L", login_url=types.LoginUrl(url="https://l.example")), B("X", copy_text="cp"),
         B("N", callback_data="")],
        [B("D", url="https://d1.example"), B("D", url="https://d2.example"), B("V", url="")],
    ])
    reply = types.ReplyKeyboardMarkup([["one", "two"], ["three"]])

    def message(markup, via_bot=None, from_user=None):
        return types.Message(
            id=10, chat=types.Chat(id=SUPERGROUP, type=enums.ChatType.SUPERGROUP, client=client),
            reply_markup=markup, via_bot=via_bot, from_user=from_user, client=client,
        )

    plain = message(inline)
    via = message(inline, via_bot=types.User(id=77, is_bot=True))
    sent_by_bot = message(inline, from_user=types.User(id=78, is_bot=True))
    sent_by_user = message(inline, from_user=types.User(id=8, is_bot=False))
    keyboard = message(reply)

    # [name, message, x, y, password]
    cases = [
        ("no keyboard", message(None), 0, None, None),
        ("remove keyboard", message(types.ReplyKeyboardRemove()), 0, None, None),
        ("first", plain, 0, None, None),
        ("index", plain, 1, None, None),
        ("last", plain, -1, None, None),
        ("negative", plain, -12, None, None),
        ("too far", plain, 15, None, None),
        ("too negative", plain, -16, None, None),
        ("position", plain, 0, 1, None),
        ("position negative", plain, -1, -3, None),
        ("position out of row", plain, 2, 0, None),
        ("position out of rows", plain, 0, 5, None),
        ("label", plain, "S", None, None),
        ("label missing", plain, "Z", None, None),
        ("web app no bot", plain, "W", None, None),
        ("web app user", sent_by_user, "W", None, None),
        ("web app via bot", via, "W", None, None),
        ("web app bot sender", sent_by_bot, "W", None, None),
        ("current chat", plain, "C", None, None),
        ("empty query", plain, "E", None, None),
        ("game", plain, "G", None, None),
        ("password none", plain, "P", None, None),
        ("password", plain, "P", None, "secret"),
        ("password with data", plain, "Q", None, "secret"),
        ("login url", plain, "L", None, None),
        ("copy text", plain, "X", None, None),
        ("empty callback", plain, "N", None, None),
        ("same label", plain, "D", None, None),
        ("empty url", plain, "V", None, None),
        ("last row", plain, -1, -1, None),
        ("reply keyboard", keyboard, 1, None, None),
        ("reply keyboard position", keyboard, 0, 1, None),
        ("reply keyboard missing", keyboard, 3, None, None),
    ]

    out = []
    for name, m, x, y, password in cases:
        captured.clear()
        case = {"case": name}
        try:
            result = await m.click(x, y, password=password)
            case["result"] = result
        except Refused:
            pass
        except ValueError:
            case["error"] = "ValueError"
        case["requests"] = [q.write().hex() for q in captured]
        out.append(case)

    OUT.write_text(json.dumps({"cases": out}, indent=1) + "\n")
    print(f"{len(out)} cases -> {OUT}")


if __name__ == "__main__":
    asyncio.run(main())
