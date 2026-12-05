#!/usr/bin/env python3
"""Golden requests of pyrofork's set_bot_commands, get_bot_commands and
delete_bot_commands with every BotCommandScope: every request, the answers
given to them and what pyrofork returns.

pyrofork's Client runs offline as a bot: -1001234567890 is the supergroup
inputPeerChannel(1234567890, 99), -45 the basic group inputPeerChat(45),
users are inputPeerUser(id, 7 * id).

    .venv/bin/python crates/pyrorust/tests/vectors/gen_bot_command_vectors.py
"""
import asyncio
import json
from io import BytesIO
from pathlib import Path

from pyrogram import Client, raw, types
from pyrogram.raw.core import TLObject, Vector

OUT = Path(__file__).resolve().parent / "pyrofork_bot_commands.json"
ME_ID = 5000000001
SUPERGROUP = -1001234567890
GROUP = -45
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
        if peer_id == SUPERGROUP:
            return r.InputPeerChannel(channel_id=1234567890, access_hash=99)
        if peer_id == GROUP:
            return r.InputPeerChat(chat_id=45)
        return r.InputPeerUser(user_id=peer_id, access_hash=7 * peer_id)

    async def invoke(query, *args, **kwargs):
        captured.append(query)
        answer = queue.pop(0)
        if isinstance(answer, bool):
            answers.append("b5757299" if answer else "379779bc")
            return answer
        answers.append(Vector(answer).hex())
        return [TLObject.read(BytesIO(c.write())) for c in answer]

    client.resolve_peer = resolve_peer
    client.invoke = invoke
    commands = [types.BotCommand("start", "Start the bot"), types.BotCommand("help", "Help", is_ephemeral=True)]
    scopes = {
        "default": types.BotCommandScopeDefault(),
        "private chats": types.BotCommandScopeAllPrivateChats(),
        "group chats": types.BotCommandScopeAllGroupChats(),
        "chat administrators": types.BotCommandScopeAllChatAdministrators(),
        "chat": types.BotCommandScopeChat(SUPERGROUP),
        "group administrators": types.BotCommandScopeChatAdministrators(GROUP),
        "member": types.BotCommandScopeChatMember(SUPERGROUP, 7),
        "group member": types.BotCommandScopeChatMember(GROUP, 9),
        "user": types.BotCommandScopeChat(7),
    }
    listed = [r.BotCommand(command="start", description="Start"),
              r.BotCommand(command="secret", description="Shh", ephemeral=True)]

    cases = [("set", "default", "", lambda s, l: client.set_bot_commands(commands), [True]),
             ("set", "default", "es", lambda s, l: client.set_bot_commands([], scope=s, language_code=l), [False]),
             ("get", "default", "", lambda s, l: client.get_bot_commands(), [listed]),
             ("get", "default", "it", lambda s, l: client.get_bot_commands(scope=s, language_code=l), [[]]),
             ("delete", "default", "", lambda s, l: client.delete_bot_commands(), [True])]
    for name in scopes:
        cases += [
            ("set", name, "en", lambda s, l: client.set_bot_commands(commands, scope=s, language_code=l), [True]),
            ("get", name, "", lambda s, l: client.get_bot_commands(scope=s, language_code=l), [listed]),
            ("delete", name, "ru", lambda s, l: client.delete_bot_commands(scope=s, language_code=l), [True]),
        ]

    out = []
    for method, scope, lang, call, answer_queue in cases:
        captured.clear()
        answers.clear()
        queue[:] = answer_queue
        result = await call(scopes[scope], lang)
        assert not queue
        case = {"method": method, "scope": scope, "language_code": lang}
        if isinstance(result, bool):
            case["value"] = result
        else:
            case["commands"] = [[c.command, c.description, c.is_ephemeral] for c in result]
        case["requests"] = [q.write().hex() for q in captured]
        case["answers"] = list(answers)
        out.append(case)

    OUT.write_text(json.dumps({"cases": out}, indent=1) + "\n")
    print(f"{len(out)} cases -> {OUT}")


if __name__ == "__main__":
    asyncio.run(main())
