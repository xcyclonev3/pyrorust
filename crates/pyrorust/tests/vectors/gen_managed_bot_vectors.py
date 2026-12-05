#!/usr/bin/env python3
"""Golden requests of pyrofork's get_owned_bots, get_similar_bots,
get_managed_bot_token, get_managed_bot_access_settings,
set_managed_bot_access_settings, create_bot and invite_users_to_bot: every
request, the answers given to them and what pyrofork returns.

pyrofork's Client runs offline as a user: users are inputPeerUser(id, 7 * id).

    .venv/bin/python crates/pyrorust/tests/vectors/gen_managed_bot_vectors.py
"""
import asyncio
import json
from io import BytesIO
from pathlib import Path

from pyrogram import Client, raw, types
from pyrogram.raw.core import TLObject, Vector

OUT = Path(__file__).resolve().parent / "pyrofork_managed_bots.json"
ME_ID = 5000000001
r = raw.types


def bot(user_id, name, username):
    return r.User(id=user_id, access_hash=7 * user_id, first_name=name, username=username, bot=True,
                  bot_info_version=1)


def user(user_id, name):
    return r.User(id=user_id, access_hash=7 * user_id, first_name=name)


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
    news, shop = bot(7, "News", "news_bot"), bot(8, "Shop", "shop_bot")

    cases = [
        ("owned bots", lambda: client.get_owned_bots(), [[news, shop]]),
        ("no owned bots", lambda: client.get_owned_bots(), [[]]),
        ("similar bots", lambda: client.get_similar_bots(7), [r.users.Users(users=[shop])]),
        ("similar bots slice", lambda: client.get_similar_bots(8),
         [r.users.UsersSlice(count=10, users=[news, shop])]),
        ("token", lambda: client.get_managed_bot_token(7), [r.bots.ExportedBotToken(token="7:AAA")]),
        ("new token", lambda: client.get_managed_bot_token(7, revoke=True),
         [r.bots.ExportedBotToken(token="7:BBB")]),
        ("restricted access", lambda: client.get_managed_bot_access_settings(7),
         [r.bots.AccessSettings(restricted=True, add_users=[user(9, "Ann"), user(10, "Ben")])]),
        ("open access", lambda: client.get_managed_bot_access_settings(8), [r.bots.AccessSettings()]),
        ("open access no users", lambda: client.get_managed_bot_access_settings(8),
         [r.bots.AccessSettings(add_users=[])]),
        ("restrict", lambda: client.set_managed_bot_access_settings(7, True, [9, 10]), [True]),
        ("open", lambda: client.set_managed_bot_access_settings(7, False), [True]),
        ("open no users", lambda: client.set_managed_bot_access_settings(8, False, []), [False]),
        ("create bot", lambda: client.create_bot(7, "Helper", "helper_bot"), [bot(11, "Helper", "helper_bot")]),
        ("create bot via link", lambda: client.create_bot(8, "Linked", "linked_bot", via_link=True),
         [bot(12, "Linked", "linked_bot")]),
        ("invite a user", lambda: client.invite_users_to_bot(11, 9), [True]),
        ("invite users", lambda: client.invite_users_to_bot(7, [9, 10]), [False]),
    ]

    def described(result):
        if isinstance(result, bool):
            return {"value": result}
        if isinstance(result, str):
            return {"token": result}
        if isinstance(result, types.User):
            return {"user": [result.id, result.first_name, result.username, result.is_bot]}
        if isinstance(result, types.BotAccessSettings):
            return {"restricted": result.is_restricted,
                    "added_users": None if result.added_users is None else [u.id for u in result.added_users]}
        return {"users": [[u.id, u.first_name, u.username, u.is_bot] for u in result]}

    out = []
    for name, call, answer_queue in cases:
        captured.clear()
        answers.clear()
        queue[:] = answer_queue
        case = {"case": name}
        case.update(described(await call()))
        assert not queue, name
        case["requests"] = [q.write().hex() for q in captured]
        case["answers"] = list(answers)
        out.append(case)

    OUT.write_text(json.dumps({"cases": out}, indent=1) + "\n")
    print(f"{len(out)} cases -> {OUT}")


if __name__ == "__main__":
    asyncio.run(main())
