#!/usr/bin/env python3
"""Golden requests of pyrofork's create_group, create_channel,
create_supergroup, add_chat_members, get_send_as_chats, set_send_as_chat,
delete_user_history, get_chat_online_count, transfer_chat_ownership,
set_chat_member_tag and get_chat_owner_after_leaving: every request each call
makes, in order, the answers the Rust test's fake server replays, and what
each call returns (pyrofork's exception names for its errors).

pyrofork's Client runs offline: resolve_peer answers inputPeerChannel(400, 4)
for -1000000000400, inputPeerChat(300) for -300 and inputPeerUser(id, 7 * id)
for a user id; the account is the bot 5000000001. The password check's
random `a` makes its A and M1 differ on every run.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_chat_create_vectors.py
"""
import asyncio
import json
from io import BytesIO
from pathlib import Path

from pyrogram import Client, raw, types
from pyrogram.crypto.prime import CURRENT_DH_PRIME
from pyrogram.errors import RPCError
from pyrogram.raw.core import Bool, TLObject

OUT = Path(__file__).resolve().parent / "pyrofork_chat_create.json"

BOT_ID = 5000000001
DATE = 1_700_000_000
GROUP = -300
SUPERGROUP = -1000000000400

ME = raw.types.User(id=BOT_ID, access_hash=1, first_name="Test bot", is_self=True, bot=True,
                    bot_info_version=1)
BOB = raw.types.User(id=8, access_hash=56, first_name="Bob")
SUPER = raw.types.Channel(id=400, access_hash=4, title="Super", photo=raw.types.ChatPhotoEmpty(), date=DATE,
                          megagroup=True)
NEWS = raw.types.Channel(id=401, access_hash=5, title="News", photo=raw.types.ChatPhotoEmpty(), date=DATE,
                         broadcast=True)
GROUP_RAW = raw.types.Chat(id=300, title="Group", photo=raw.types.ChatPhotoEmpty(), participants_count=3,
                           date=DATE, version=1)
PASSWORD = raw.types.account.Password(
    has_password=True, current_algo=raw.types.PasswordKdfAlgoSHA256SHA256PBKDF2HMACSHA512iter100000SHA256ModPow(
        salt1=b"\x01" * 16, salt2=b"\x02" * 16, g=3, p=CURRENT_DH_PRIME.to_bytes(256, "big")),
    srp_B=(CURRENT_DH_PRIME // 3).to_bytes(256, "big"), srp_id=777,
    new_algo=raw.types.PasswordKdfAlgoUnknown(), new_secure_algo=raw.types.SecurePasswordKdfAlgoUnknown(),
    secure_random=b"\x00" * 8)


def updates(chats=()):
    return raw.types.Updates(updates=[], users=[], chats=list(chats), date=0, seq=0)


def affected(pts_count):
    return raw.types.messages.AffectedHistory(pts=1, pts_count=pts_count, offset=0)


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
        if isinstance(result, types.User):
            return {"user": [result.id, result.first_name]}
        if isinstance(result, list):
            return {"chats": [[c.id, c.type.name, c.title or c.first_name] for c in result]}
        return {"value": result}

    cases = [
        ("create group", lambda: client.create_group("Group", [7, 8]), [
            raw.types.messages.InvitedUsers(updates=updates([GROUP_RAW]), missing_invitees=[])]),
        ("create channel", lambda: client.create_channel("News", "About"), [updates([NEWS])]),
        ("create supergroup", lambda: client.create_supergroup("Super"), [updates([SUPER])]),
        ("add group", lambda: client.add_chat_members(GROUP, [7, 8]), [
            raw.types.messages.InvitedUsers(updates=updates(), missing_invitees=[])] * 2),
        ("add group limit", lambda: client.add_chat_members(GROUP, 7, forward_limit=5), [
            raw.types.messages.InvitedUsers(updates=updates(), missing_invitees=[])]),
        ("add supergroup", lambda: client.add_chat_members(SUPERGROUP, [7, 8]), [
            raw.types.messages.InvitedUsers(updates=updates(), missing_invitees=[])]),
        ("send as", lambda: client.get_send_as_chats(SUPERGROUP), [raw.types.channels.SendAsPeers(
            peers=[raw.types.SendAsPeer(peer=raw.types.PeerUser(user_id=8)),
                   raw.types.SendAsPeer(peer=raw.types.PeerChannel(channel_id=400), premium_required=True)],
            chats=[SUPER], users=[BOB])]),
        ("set send as", lambda: client.set_send_as_chat(SUPERGROUP, SUPERGROUP), [True]),
        ("delete history", lambda: client.delete_user_history(SUPERGROUP, 7), [affected(2)]),
        ("delete history none", lambda: client.delete_user_history(SUPERGROUP, 7), [affected(0)]),
        ("online", lambda: client.get_chat_online_count(SUPERGROUP), [raw.types.ChatOnlines(onlines=5)]),
        ("transfer", lambda: client.transfer_chat_ownership(SUPERGROUP, 8, "hunter2"), [PASSWORD, updates()]),
        ("transfer user chat", lambda: client.transfer_chat_ownership(7, 8, "hunter2"), []),
        ("transfer to channel", lambda: client.transfer_chat_ownership(GROUP, SUPERGROUP, "hunter2"), []),
        ("tag", lambda: client.set_chat_member_tag(SUPERGROUP, 7, "vip"), [updates()]),
        ("owner after leaving", lambda: client.get_chat_owner_after_leaving(SUPERGROUP), [BOB]),
        ("owner after leaving none", lambda: client.get_chat_owner_after_leaving(GROUP),
         [raw.types.UserEmpty(id=0)]),
        ("owner after leaving user", lambda: client.get_chat_owner_after_leaving(7), []),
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
        except (ValueError, AttributeError) as e:
            result = {"error": type(e).__name__}
        assert not queue, name
        data.append({"case": name, **result, "requests": [q.write().hex() for q in captured],
                     "answers": list(answers)})

    OUT.write_text(json.dumps(data, indent=1) + "\n")


asyncio.run(main())
