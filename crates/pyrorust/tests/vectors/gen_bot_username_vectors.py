#!/usr/bin/env python3
"""Golden requests of pyrofork's bot username methods
(add_bot_secondary_username, delete_bot_secondary_username,
toggle_bot_username_is_active, check_bot_username), verifications
(verify_chat, verify_user, remove_chat_verification,
remove_user_verification) and set_user_emoji_status: every request, the
answers given to them (an RPC error as "error:<code>:<id>") and what pyrofork
returns or raises.

pyrofork's Client runs offline as a bot: -1001234567890 is the supergroup
inputPeerChannel(1234567890, 99), users are inputPeerUser(id, 7 * id).

    .venv/bin/python crates/pyrorust/tests/vectors/gen_bot_username_vectors.py
"""
import asyncio
import json
from datetime import datetime
from io import BytesIO
from pathlib import Path

from pyrogram import Client, enums, errors, raw, types
from pyrogram.raw.core import TLObject, Vector

OUT = Path(__file__).resolve().parent / "pyrofork_bot_usernames.json"
ME_ID = 5000000001
SUPERGROUP = -1001234567890
r = raw.types


def bot(*usernames):
    return r.User(id=7, access_hash=49, first_name="Bot", bot=True, bot_info_version=1, usernames=list(usernames))


async def main():
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    await client.storage.open()
    await client.storage.dc_id(2)
    await client.storage.user_id(ME_ID)
    await client.storage.is_bot(True)
    client.me = types.User(id=ME_ID, is_bot=True, first_name="Test bot")
    captured, answers, queue = [], [], []

    async def resolve_peer(peer_id):
        if peer_id == SUPERGROUP:
            return r.InputPeerChannel(channel_id=1234567890, access_hash=99)
        return r.InputPeerUser(user_id=peer_id, access_hash=7 * peer_id)

    async def invoke(query, *args, **kwargs):
        captured.append(query)
        answer = queue.pop(0)
        if isinstance(answer, errors.RPCError):
            answers.append(f"error:{answer.CODE}:{answer.ID}")
            raise answer
        if isinstance(answer, bool):
            answers.append("b5757299" if answer else "379779bc")
            return answer
        if isinstance(answer, list):
            answers.append(Vector(answer).hex())
            return [TLObject.read(BytesIO(u.write())) for u in answer]
        answers.append(answer.write().hex())
        return TLObject.read(BytesIO(answer.write()))

    client.resolve_peer = resolve_peer
    client.invoke = invoke
    link = types.MessageEntity(type=enums.MessageEntityType.TEXT_LINK, offset=0, length=4, url="https://a.org")
    bold = types.MessageEntity(type=enums.MessageEntityType.BOLD, offset=5, length=4)
    html = enums.ParseMode.HTML
    until = datetime.fromtimestamp(1700000000)

    cases = [
        ("add username", lambda: client.add_bot_secondary_username(7, "second_bot"), [True]),
        ("delete username", lambda: client.delete_bot_secondary_username(7), [[bot(
            r.Username(username="first_bot", editable=True, active=True),
            r.Username(username="old_bot", active=True),
            r.Username(username="second_bot", deletable=True),
            r.Username(username="third_bot", deletable=True))], True]),
        ("delete no deletable username", lambda: client.delete_bot_secondary_username(7),
         [[bot(r.Username(username="first_bot", editable=True))]]),
        ("delete no usernames", lambda: client.delete_bot_secondary_username(7), [[bot()]]),
        ("delete no user", lambda: client.delete_bot_secondary_username(7), [[]]),
        ("delete refused", lambda: client.delete_bot_secondary_username(7), [[bot(
            r.Username(username="second_bot", deletable=True))], False]),
        ("hide username", lambda: client.toggle_bot_username_is_active(7, "second_bot", False), [True]),
        ("show username", lambda: client.toggle_bot_username_is_active(7, "second_bot", True), [True]),
        ("free username", lambda: client.check_bot_username("free_bot"), [True]),
        ("free secondary username", lambda: client.check_bot_username("free_bot", is_secondary=True), [False]),
        ("occupied username", lambda: client.check_bot_username("taken_bot"), [errors.UsernameOccupied()]),
        ("username for sale", lambda: client.check_bot_username("sale_bot", True),
         [errors.UsernamePurchaseAvailable()]),
        ("invalid username", lambda: client.check_bot_username("x"), [errors.UsernameInvalid()]),
        ("verify chat", lambda: client.verify_chat(SUPERGROUP), [True]),
        ("verify user html", lambda: client.verify_user(
            7, 'Look <a href="https://a.org">here</a> <b>now</b>', parse_mode=html), [True]),
        ("verify user entities", lambda: client.verify_user(
            7, "Look here", custom_description_entities=[link, bold]), [True]),
        ("verify user plain", lambda: client.verify_user(7, "<b>Trusted</b>", parse_mode=enums.ParseMode.DISABLED),
         [False]),
        ("verify empty description", lambda: client.verify_user(7, ""), [True]),
        ("verify empty text", lambda: client.verify_chat(SUPERGROUP, "<b></b>", parse_mode=html), [True]),
        ("remove chat verification", lambda: client.remove_chat_verification(SUPERGROUP), [True]),
        ("remove user verification", lambda: client.remove_user_verification(7), [True]),
        ("emoji status", lambda: client.set_user_emoji_status(7, 5368324170671202286), [True]),
        ("emoji status until", lambda: client.set_user_emoji_status(7, 12, until), [True]),
        ("no emoji status", lambda: client.set_user_emoji_status(9), [True]),
        ("zero emoji status", lambda: client.set_user_emoji_status(9, 0), [False]),
        ("expiration alone", lambda: client.set_user_emoji_status(9, None, until), []),
    ]

    out = []
    for name, call, answer_queue in cases:
        captured.clear()
        answers.clear()
        queue[:] = answer_queue
        case = {"case": name}
        try:
            case["value"] = await call()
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
