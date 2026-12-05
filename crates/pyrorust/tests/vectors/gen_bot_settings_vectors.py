#!/usr/bin/env python3
"""Golden requests of pyrofork's get_bot_info, set_bot_info,
get_bot_default_privileges, set_bot_default_privileges, get_chat_menu_button
and set_chat_menu_button: every request, the answers given to them and what
pyrofork returns.

pyrofork's Client runs offline as a bot: users are inputPeerUser(id, 7 * id),
"me" is inputPeerSelf.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_bot_settings_vectors.py
"""
import asyncio
import json
from io import BytesIO
from pathlib import Path

from pyrogram import Client, raw, types
from pyrogram.raw.core import TLObject

OUT = Path(__file__).resolve().parent / "pyrofork_bot_settings.json"
ME_ID = 5000000001
r = raw.types
PRIVILEGES = [
    "can_manage_chat", "can_delete_messages", "can_manage_video_chats", "can_restrict_members",
    "can_promote_members", "can_change_info", "can_post_messages", "can_edit_messages",
    "can_invite_users", "can_pin_messages", "can_manage_topics", "can_post_stories",
    "can_edit_stories", "can_delete_stories", "is_anonymous", "can_manage_direct_messages",
    "can_manage_tags", "can_send_welcome_messages", "can_edit_chat_list",
]


def full_user(**kw):
    return r.users.UserFull(
        full_user=r.UserFull(id=ME_ID, settings=r.PeerSettings(), notify_settings=r.PeerNotifySettings(),
                             common_chats_count=0, **kw),
        chats=[], users=[])


async def main():
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    await client.storage.open()
    await client.storage.dc_id(2)
    await client.storage.user_id(ME_ID)
    await client.storage.is_bot(True)
    client.me = types.User(id=ME_ID, is_bot=True, first_name="Test bot")
    captured, answers, queue = [], [], []

    async def resolve_peer(peer_id):
        if peer_id == "me":
            return r.InputPeerSelf()
        return r.InputPeerUser(user_id=peer_id, access_hash=7 * peer_id)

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
    info = r.bots.BotInfo(name="Bot", about="About", description="Does things")
    group_rights = r.ChatAdminRights(delete_messages=True, ban_users=True, pin_messages=True, other=True)
    channel_rights = r.ChatAdminRights(post_messages=True, edit_messages=True, manage_topics=True)
    every = types.ChatPrivileges(**{p: True for p in PRIVILEGES})
    some = types.ChatPrivileges(can_manage_chat=False, can_delete_messages=True, can_invite_users=True,
                                can_manage_tags=True, can_edit_chat_list=True)
    web_app = types.MenuButtonWebApp(text="Open", web_app=types.WebAppInfo(url="https://app.org/x"))

    cases = [
        ("info", lambda: client.get_bot_info("en"), [info]),
        ("info of a bot", lambda: client.get_bot_info("", bot=7), [info]),
        ("set name", lambda: client.set_bot_info("en", name="Bot"), [True]),
        ("set every field", lambda: client.set_bot_info("", bot=7, name="N", about="A", description="D"), [True]),
        ("set empty about", lambda: client.set_bot_info("de", about=""), [False]),
        ("group privileges", lambda: client.get_bot_default_privileges(), [full_user(
            bot_group_admin_rights=group_rights, bot_broadcast_admin_rights=channel_rights)]),
        ("channel privileges", lambda: client.get_bot_default_privileges(for_channels=True), [full_user(
            bot_group_admin_rights=group_rights, bot_broadcast_admin_rights=channel_rights)]),
        ("no channel privileges", lambda: client.get_bot_default_privileges(for_channels=True), [full_user(
            bot_group_admin_rights=group_rights)]),
        ("no group privileges", lambda: client.get_bot_default_privileges(), [full_user()]),
        ("set every privilege", lambda: client.set_bot_default_privileges(every), [True]),
        ("set some channel privileges", lambda: client.set_bot_default_privileges(some, for_channels=True),
         [True]),
        ("set no privileges", lambda: client.set_bot_default_privileges(), [False]),
        ("set no channel privileges", lambda: client.set_bot_default_privileges(for_channels=True), [True]),
        ("menu button web app", lambda: client.get_chat_menu_button(7),
         [r.BotMenuButton(text="Open", url="https://app.org/x")]),
        ("menu button commands", lambda: client.get_chat_menu_button(9), [r.BotMenuButtonCommands()]),
        ("default menu button", lambda: client.get_chat_menu_button(), [full_user(
            bot_info=r.BotInfo(menu_button=r.BotMenuButtonDefault()))]),
        ("default menu button web app", lambda: client.get_chat_menu_button(), [full_user(
            bot_info=r.BotInfo(user_id=ME_ID, menu_button=r.BotMenuButton(text="Go", url="https://g.org")))]),
        ("no default menu button", lambda: client.get_chat_menu_button(), [full_user(bot_info=r.BotInfo())]),
        ("set default menu button", lambda: client.set_chat_menu_button(), [True]),
        ("set web app", lambda: client.set_chat_menu_button(7, web_app), [True]),
        ("set commands", lambda: client.set_chat_menu_button(9, types.MenuButtonCommands()), [False]),
        ("set default web app", lambda: client.set_chat_menu_button(menu_button=web_app), [True]),
        ("set default", lambda: client.set_chat_menu_button(7, types.MenuButtonDefault()), [True]),
    ]

    def described(result):
        if isinstance(result, bool):
            return {"value": result}
        if result is None:
            return {"none": True}
        if isinstance(result, types.BotInfo):
            return {"info": [result.name, result.about, result.description, result.privacy_policy_url]}
        if isinstance(result, types.ChatPrivileges):
            return {"privileges": {p: getattr(result, p) for p in PRIVILEGES}}
        if isinstance(result, types.MenuButtonWebApp):
            return {"menu_button": [result.type, result.text, result.web_app.url]}
        return {"menu_button": [result.type]}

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
