#!/usr/bin/env python3
"""Golden requests of pyrofork's chat member methods (ban_chat_member,
unban_chat_member, promote_chat_member, set_administrator_title,
get_chat_member, get_chat_members, get_chat_members_count): every request each
call makes, in order, the answers the Rust test's fake server replays, and
what each call returns.

pyrofork's Client runs offline: resolve_peer answers inputPeerChannel(400, 4)
for the supergroup -1000000000400, inputPeerChat(300) for the group -300,
inputPeerSelf for "me" and inputPeerUser(id, 7 * id) for a user id; the
account is the bot 5000000001.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_chat_member_method_vectors.py
"""
import asyncio
import json
from datetime import datetime
from io import BytesIO
from pathlib import Path

from pyrogram import Client, enums, raw, types
from pyrogram.errors import RPCError
from pyrogram.raw.core import TLObject

OUT = Path(__file__).resolve().parent / "pyrofork_chat_member_methods.json"

BOT_ID = 5000000001
SUPERGROUP = -1000000000400
GROUP = -300
DATE = 1_700_000_000
ALICE = raw.types.User(id=7, access_hash=49, first_name="Alice")
BOB = raw.types.User(id=8, access_hash=56, first_name="Bob")
ME = raw.types.User(id=BOT_ID, access_hash=1, first_name="Test bot", is_self=True, bot=True,
                    bot_info_version=1)
CHANNEL = raw.types.Channel(id=400, access_hash=4, title="Super", photo=raw.types.ChatPhotoEmpty(),
                            date=DATE, megagroup=True)
RIGHTS = raw.types.ChatAdminRights(change_info=True, delete_messages=True, other=True)


def updates(*list, chats=()):
    return raw.types.Updates(updates=list, users=[ALICE], chats=chats, date=0, seq=0)


def channel_participant(participant):
    return raw.types.channels.ChannelParticipant(participant=participant, chats=[], users=[ALICE, BOB])


def participants(*list):
    return raw.types.channels.ChannelParticipants(count=len(list), participants=list, chats=[],
                                                  users=[ALICE, BOB])


GROUP_FULL = raw.types.messages.ChatFull(
    full_chat=raw.types.ChatFull(
        id=300, about="", notify_settings=raw.types.PeerNotifySettings(),
        participants=raw.types.ChatParticipants(chat_id=300, version=1, participants=[
            raw.types.ChatParticipant(user_id=7, inviter_id=8, date=DATE),
            raw.types.ChatParticipantAdmin(user_id=8, inviter_id=7, date=DATE + 1),
            raw.types.ChatParticipantCreator(user_id=BOT_ID, rank="boss"),
        ])),
    chats=[], users=[ALICE, BOB, ME])
CHANNEL_FULL = raw.types.messages.ChatFull(
    full_chat=raw.types.ChannelFull(
        id=400, about="", read_inbox_max_id=0, read_outbox_max_id=0, unread_count=0,
        chat_photo=raw.types.PhotoEmpty(id=0), notify_settings=raw.types.PeerNotifySettings(),
        bot_info=[], pts=1, participants_count=10, requests_pending=2),
    chats=[CHANNEL], users=[])


async def main():
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    await client.storage.open()
    await client.storage.user_id(BOT_ID)
    client.me = types.User(id=BOT_ID, is_bot=True, first_name="Test bot")
    captured = []
    answers = []
    queue = []

    async def resolve_peer(peer_id):
        if peer_id in ("me", "self"):
            return raw.types.InputPeerSelf()
        if peer_id == SUPERGROUP:
            return raw.types.InputPeerChannel(channel_id=400, access_hash=4)
        if peer_id == GROUP:
            return raw.types.InputPeerChat(chat_id=300)
        return raw.types.InputPeerUser(user_id=peer_id, access_hash=7 * peer_id)

    async def invoke(query, *args, **kwargs):
        captured.append(query)
        answer = queue.pop(0)
        answers.append(answer.write().hex())
        return TLObject.read(BytesIO(answer.write()))

    client.resolve_peer = resolve_peer
    client.invoke = invoke

    def member(m):
        return [m.status.name, m.user.id if m.user else None, m.custom_title, m.can_be_edited,
                int(m.joined_date.timestamp()) if m.joined_date else None]

    def described(result):
        if isinstance(result, types.ChatMember):
            return {"member": member(result)}
        if isinstance(result, types.Message):
            return {"message": result.id}
        if isinstance(result, list):
            return {"members": [member(m) for m in result]}
        return {"value": result}

    async def collect(gen):
        return [m async for m in gen]

    service = raw.types.Message(id=10, peer_id=raw.types.PeerChannel(channel_id=400), date=DATE,
                                message="")
    admin = raw.types.ChannelParticipantAdmin(user_id=8, promoted_by=7, date=DATE, admin_rights=RIGHTS,
                                              can_edit=True, rank="mod", inviter_id=7)
    cases = [
        ("ban supergroup", client.ban_chat_member(SUPERGROUP, 7), [updates()]),
        ("ban supergroup until", client.ban_chat_member(
            SUPERGROUP, 7, until_date=datetime.fromtimestamp(DATE + 60)),
         [updates(raw.types.UpdateNewChannelMessage(message=service, pts=1, pts_count=1),
                  chats=[CHANNEL])]),
        ("ban group", client.ban_chat_member(GROUP, 7, revoke_messages=True), [updates()]),
        ("unban", client.unban_chat_member(SUPERGROUP, 7), [updates()]),
        ("promote default", client.promote_chat_member(SUPERGROUP, 8), [updates()]),
        ("promote", client.promote_chat_member(SUPERGROUP, 8, types.ChatPrivileges(
            can_manage_chat=False, can_delete_messages=True, can_restrict_members=True,
            can_promote_members=True, is_anonymous=True, can_manage_tags=True,
            can_send_welcome_messages=True, can_edit_chat_list=True), title="boss"), [updates()]),
        ("promote empty title", client.promote_chat_member(SUPERGROUP, 8, title=""), [updates()]),
        ("title owner", client.set_administrator_title(SUPERGROUP, 8, "chief"), [
            channel_participant(raw.types.ChannelParticipantCreator(user_id=8, admin_rights=RIGHTS)),
            updates()]),
        ("title admin", client.set_administrator_title(SUPERGROUP, 8, "mod"), [
            channel_participant(admin), updates()]),
        ("title member", client.set_administrator_title(SUPERGROUP, 7, "x"), [
            channel_participant(raw.types.ChannelParticipant(user_id=7, date=DATE))]),
        ("member supergroup", client.get_chat_member(SUPERGROUP, 8), [channel_participant(admin)]),
        ("member group", client.get_chat_member(GROUP, 8), [GROUP_FULL]),
        ("member group self", client.get_chat_member(GROUP, "me"), [GROUP_FULL]),
        ("member group missing", client.get_chat_member(GROUP, 99), [GROUP_FULL]),
        ("members group", collect(client.get_chat_members(GROUP)), [GROUP_FULL]),
        ("members supergroup", collect(client.get_chat_members(SUPERGROUP)), [
            participants(raw.types.ChannelParticipant(user_id=7, date=DATE), admin),
            participants()]),
        ("members admins limit", collect(client.get_chat_members(
            SUPERGROUP, limit=1, filter=enums.ChatMembersFilter.ADMINISTRATORS)),
         [participants(admin, raw.types.ChannelParticipant(user_id=7, date=DATE))]),
        ("members banned query", collect(client.get_chat_members(
            SUPERGROUP, query="al", filter=enums.ChatMembersFilter.BANNED)),
         [participants()]),
        ("members restricted", collect(client.get_chat_members(
            SUPERGROUP, filter=enums.ChatMembersFilter.RESTRICTED)),
         [participants()]),
        ("members bots", collect(client.get_chat_members(
            SUPERGROUP, filter=enums.ChatMembersFilter.BOTS)),
         [participants()]),
        ("members recent", collect(client.get_chat_members(
            SUPERGROUP, filter=enums.ChatMembersFilter.RECENT)),
         [participants()]),
        ("count group", client.get_chat_members_count(GROUP), [raw.types.messages.Chats(chats=[
            raw.types.Chat(id=300, title="G", photo=raw.types.ChatPhotoEmpty(), participants_count=3,
                           date=DATE, version=1)])]),
        ("count supergroup", client.get_chat_members_count(SUPERGROUP), [CHANNEL_FULL]),
        ("count requests", client.get_chat_members_count(SUPERGROUP, join_request=True),
         [CHANNEL_FULL]),
    ]

    data = []
    for name, call, replies in cases:
        captured.clear()
        answers.clear()
        queue[:] = replies
        try:
            result = described(await call)
        except RPCError as e:
            result = {"error": e.ID}
        except ValueError:
            result = {"error": "ValueError"}
        assert not queue, name
        data.append({"case": name, **result, "requests": [q.write().hex() for q in captured],
                     "answers": list(answers)})

    OUT.write_text(json.dumps(data, indent=1) + "\n")


asyncio.run(main())
