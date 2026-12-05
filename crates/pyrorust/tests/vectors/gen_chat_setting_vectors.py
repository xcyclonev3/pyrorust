#!/usr/bin/env python3
"""Golden requests of pyrofork's chat settings methods (set_chat_title,
set_chat_description, delete_chat_photo, leave_chat, join_chat,
pin_chat_message, unpin_chat_message, unpin_all_chat_messages, set_slow_mode,
set_chat_protected_content, mark_chat_unread, set_chat_username,
archive_chats, unarchive_chats, delete_channel, delete_supergroup,
set_chat_join_by_request): every request each call makes, in order, the
answers the Rust test's fake server replays, and what each call returns.

pyrofork's Client runs offline: resolve_peer answers inputPeerChannel(400, 4)
for -1000000000400, inputPeerChat(300) for -300 and inputPeerUser(id, 7 * id)
for a user id; the account is the bot 5000000001.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_chat_setting_vectors.py
"""
import asyncio
import json
from io import BytesIO
from pathlib import Path

from pyrogram import Client, errors, raw, types
from pyrogram.errors import RPCError
from pyrogram.raw.core import Bool, TLObject

OUT = Path(__file__).resolve().parent / "pyrofork_chat_settings.json"

BOT_ID = 5000000001
DATE = 1_700_000_000
GROUP = -300
SUPERGROUP = -1000000000400
LINK = "https://t.me/joinchat/XyZ-9"

GUARD = raw.types.User(id=8, access_hash=56, first_name="Guard", bot=True, bot_info_version=1)
SUPER = raw.types.Channel(id=400, access_hash=4, title="Super", photo=raw.types.ChatPhotoEmpty(), date=DATE,
                          megagroup=True)
GROUP_RAW = raw.types.Chat(id=300, title="Group", photo=raw.types.ChatPhotoEmpty(), participants_count=5,
                           date=DATE, version=1)


def updates(*list, chats=()):
    return raw.types.Updates(updates=list, users=[], chats=list_of(chats), date=0, seq=0)


def list_of(x):
    return list(x)


def pin_service(id, reply):
    return raw.types.MessageService(
        id=id, peer_id=raw.types.PeerChannel(channel_id=400), date=DATE, action=raw.types.MessageActionPinMessage(),
        reply_to=raw.types.MessageReplyHeader(reply_to_msg_id=reply))


PINNED = raw.types.messages.ChannelMessages(
    pts=1, count=1, topics=[], chats=[SUPER], users=[],
    messages=[raw.types.Message(id=5, peer_id=raw.types.PeerChannel(channel_id=400), date=DATE, message="pinned")])


async def main():
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    await client.storage.open()
    await client.storage.user_id(BOT_ID)
    await client.storage.is_bot(True)
    client.me = types.User(id=BOT_ID, is_bot=True, first_name="Test bot")
    captured = []
    answers = []
    queue = []

    async def resolve_peer(peer_id):
        if peer_id == SUPERGROUP:
            return raw.types.InputPeerChannel(channel_id=400, access_hash=4)
        if peer_id == GROUP:
            return raw.types.InputPeerChat(chat_id=300)
        return raw.types.InputPeerUser(user_id=peer_id, access_hash=7 * peer_id)

    async def invoke(query, *args, **kwargs):
        captured.append(query)
        answer = queue.pop(0)
        if isinstance(answer, bool):
            answers.append(Bool(answer).hex())
            return answer
        answers.append(answer.write().hex())
        return TLObject.read(BytesIO(answer.write()))

    client.resolve_peer = resolve_peer
    client.invoke = invoke

    def described(result):
        if isinstance(result, types.Chat):
            return {"chat": [result.id, result.type.name, result.title]}
        if isinstance(result, types.Message):
            return {"message": [result.id, result.business_connection_id,
                                result.pinned_message.id if result.pinned_message else None]}
        if isinstance(result, raw.core.TLObject):
            return {"value": None}
        return {"value": result}

    channel_message = lambda m: raw.types.UpdateNewChannelMessage(message=m, pts=1, pts_count=1)
    cases = [
        ("title group", lambda: client.set_chat_title(GROUP, "New"), [updates()]),
        ("title supergroup", lambda: client.set_chat_title(SUPERGROUP, "New"), [updates()]),
        ("title user", lambda: client.set_chat_title(7, "New"), []),
        ("description", lambda: client.set_chat_description(SUPERGROUP, "About"), [True]),
        ("description group", lambda: client.set_chat_description(GROUP, ""), [True]),
        ("description user", lambda: client.set_chat_description(7, "About"), []),
        ("delete photo group", lambda: client.delete_chat_photo(GROUP), [updates()]),
        ("delete photo supergroup", lambda: client.delete_chat_photo(SUPERGROUP), [updates()]),
        ("delete photo user", lambda: client.delete_chat_photo(7), []),
        ("leave supergroup", lambda: client.leave_chat(SUPERGROUP), [updates()]),
        ("leave group", lambda: client.leave_chat(GROUP), [updates()]),
        ("leave group delete", lambda: client.leave_chat(GROUP, delete=True), [
            updates(), raw.types.messages.AffectedHistory(pts=1, pts_count=1, offset=0)]),
        ("leave user", lambda: client.leave_chat(7), []),
        ("join link", lambda: client.join_chat(LINK), [
            raw.types.messages.ChatInviteJoinResultOk(updates=updates(chats=[SUPER]))]),
        ("join link group", lambda: client.join_chat(LINK), [
            raw.types.messages.ChatInviteJoinResultOk(updates=updates(chats=[GROUP_RAW]))]),
        ("join channel", lambda: client.join_chat(SUPERGROUP), [
            raw.types.messages.ChatInviteJoinResultOk(updates=updates(chats=[SUPER]))]),
        ("join guard bot", lambda: client.join_chat(SUPERGROUP), [
            raw.types.messages.ChatInviteJoinResultWebView(bot_id=8, query_id=99, users=[GUARD])]),
        ("pin", lambda: client.pin_chat_message(SUPERGROUP, 5), [
            updates(channel_message(pin_service(20, 5)), chats=[SUPER]), PINNED]),
        ("pin silent both sides", lambda: client.pin_chat_message(
            SUPERGROUP, 5, disable_notification=True, both_sides=True), [updates()]),
        ("pin business", lambda: client.pin_chat_message(SUPERGROUP, 5, business_connection_id="conn"), [
            updates(channel_message(pin_service(21, 5)), chats=[SUPER]), PINNED]),
        ("unpin", lambda: client.unpin_chat_message(SUPERGROUP, 5), [updates()]),
        ("unpin last business", lambda: client.unpin_chat_message(SUPERGROUP, business_connection_id="conn"),
         [updates()]),
        ("unpin all", lambda: client.unpin_all_chat_messages(SUPERGROUP), [
            raw.types.messages.AffectedHistory(pts=9, pts_count=3, offset=0)]),
        ("unpin all thread", lambda: client.unpin_all_chat_messages(SUPERGROUP, message_thread_id=4), [
            raw.types.messages.AffectedHistory(pts=9, pts_count=0, offset=0)]),
        ("slow mode", lambda: client.set_slow_mode(SUPERGROUP, 30), [updates()]),
        ("slow mode off", lambda: client.set_slow_mode(SUPERGROUP, None), [updates()]),
        ("protected", lambda: client.set_chat_protected_content(SUPERGROUP, True), [updates()]),
        ("unprotected", lambda: client.set_chat_protected_content(GROUP, False), [updates()]),
        ("mark unread", lambda: client.mark_chat_unread(SUPERGROUP), [True]),
        ("username", lambda: client.set_chat_username(SUPERGROUP, "super"), [True]),
        ("username none", lambda: client.set_chat_username(SUPERGROUP, None), [False]),
        ("username group", lambda: client.set_chat_username(GROUP, "x"), []),
        ("archive", lambda: client.archive_chats([SUPERGROUP, 7]), [updates()]),
        ("unarchive", lambda: client.unarchive_chats(GROUP), [updates()]),
        ("delete channel", lambda: client.delete_channel(SUPERGROUP), [updates()]),
        ("delete supergroup", lambda: client.delete_supergroup(SUPERGROUP), [updates()]),
        ("join requests on", lambda: client.set_chat_join_by_request(
            SUPERGROUP, True, guard_bot_id=8, apply_to_invite_links=True), [updates()]),
        ("join requests off", lambda: client.set_chat_join_by_request(SUPERGROUP, False, guard_bot_id=8),
         [updates()]),
        ("join requests no guard", lambda: client.set_chat_join_by_request(SUPERGROUP, True), [updates()]),
    ]

    data = []
    for name, call, replies in cases:
        captured.clear()
        answers.clear()
        queue[:] = replies
        try:
            result = described(await call())
        except RPCError as e:
            result = {"error": e.ID}
        except ValueError:
            result = {"error": "ValueError"}
        except errors.GuardBotApprovalRequired as e:
            result = {"error": "GuardBotApprovalRequired", "guard": [e.bot_id, e.query_id, e.bot.id]}
        assert not queue, name
        data.append({"case": name, **result, "requests": [q.write().hex() for q in captured],
                     "answers": list(answers)})

    OUT.write_text(json.dumps(data, indent=1) + "\n")


asyncio.run(main())
