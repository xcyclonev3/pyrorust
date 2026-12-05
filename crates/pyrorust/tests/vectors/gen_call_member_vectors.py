#!/usr/bin/env python3
"""Golden requests of pyrofork's get_call_members: every request, the
answers given to them and what pyrofork returns or raises.

pyrofork's Client runs offline as a user: resolve_peer answers
inputPeerChannel(400, 4) for -1000000000400, inputPeerChat(50) for -50 and
inputPeerUser(id, 7 * id) for a user id.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_call_member_vectors.py
"""
import asyncio
import json
from io import BytesIO
from pathlib import Path

from pyrogram import Client, raw, types
from pyrogram.raw.core import TLObject

OUT = Path(__file__).resolve().parent / "pyrofork_call_members.json"
ME_ID = 5000000001
DATE = 1_700_000_000
CHANNEL = -1000000000400
GROUP = -50
r = raw.types

BOB = r.User(id=8, access_hash=56, first_name="Bob")
CID = r.User(id=9, access_hash=63, first_name="Cid")
SUPER = r.Channel(id=400, access_hash=4, title="Super", photo=r.ChatPhotoEmpty(), date=DATE, megagroup=True)
CALL = r.InputGroupCall(id=1, access_hash=2)


def channel_full(call=CALL):
    return r.messages.ChatFull(full_chat=r.ChannelFull(
        id=400, about="", read_inbox_max_id=0, read_outbox_max_id=0, unread_count=0, chat_photo=r.PhotoEmpty(id=0),
        notify_settings=r.PeerNotifySettings(), bot_info=[], pts=1, call=call), chats=[SUPER], users=[])


def participants(*members, offset=""):
    return r.phone.GroupParticipants(count=len(members), participants=list(members), next_offset=offset,
                                     chats=[SUPER], users=[BOB, CID], version=1)


VIDEO = r.GroupCallParticipantVideo(endpoint="e", source_groups=[])
LOUD = r.GroupCallParticipant(peer=r.PeerUser(user_id=8), date=DATE, source=1, muted=True, can_self_unmute=True,
                              active_date=DATE + 5, volume=5000, about="hi", raise_hand_rating=3, video=VIDEO,
                              volume_by_admin=True, video_joined=True)
QUIET = r.GroupCallParticipant(peer=r.PeerUser(user_id=9), date=DATE + 1, source=2, left=True, just_joined=True,
                               muted_by_you=True, is_self=True, raise_hand_rating=0)
SHARING = r.GroupCallParticipant(peer=r.PeerChannel(channel_id=400), date=DATE + 2, source=3, presentation=VIDEO)


async def main():
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    await client.storage.open()
    await client.storage.dc_id(2)
    await client.storage.user_id(ME_ID)
    await client.storage.is_bot(False)
    client.me = types.User(id=ME_ID, first_name="Me")
    captured, answers, queue = [], [], []

    async def resolve_peer(peer_id):
        if peer_id == CHANNEL:
            return r.InputPeerChannel(channel_id=400, access_hash=4)
        if peer_id == GROUP:
            return r.InputPeerChat(chat_id=50)
        return r.InputPeerUser(user_id=peer_id, access_hash=7 * peer_id)

    async def invoke(query, *args, **kwargs):
        captured.append(query)
        answer = queue.pop(0)
        answers.append(answer.write().hex())
        return TLObject.read(BytesIO(answer.write()))

    client.resolve_peer = resolve_peer
    client.invoke = invoke

    async def listed(chat_id, limit=0):
        return [m async for m in client.get_call_members(chat_id, limit)]

    group_full = r.messages.ChatFull(full_chat=r.ChatFull(
        id=50, about="", participants=r.ChatParticipants(chat_id=50, participants=[], version=1),
        notify_settings=r.PeerNotifySettings(), call=CALL), chats=[], users=[])
    cases = [
        ("channel", lambda: listed(CHANNEL), [channel_full(), participants(LOUD, QUIET, offset="n1"),
                                              participants(SHARING, offset="n2"), participants()]),
        ("limit", lambda: listed(CHANNEL, 1), [channel_full(), participants(LOUD, QUIET)]),
        ("group", lambda: listed(GROUP, 25), [group_full, participants(SHARING), participants()]),
        ("no call", lambda: listed(CHANNEL), [channel_full(None)]),
        ("user", lambda: listed(8), []),
    ]

    def member(m):
        return [m.chat.id, m.chat.type.name, m.chat.bio, int(m.date.timestamp()),
                m.active_date and int(m.active_date.timestamp()), m.volume, bool(m.can_self_unmute),
                bool(m.is_muted), bool(m.is_left), bool(m.is_just_joined), bool(m.is_muted_by_you),
                bool(m.is_volume_by_admin), bool(m.is_self), bool(m.is_video_joined), m.is_hand_raised,
                m.is_video_enabled, m.is_screen_sharing_enabled]

    out = []
    for name, call, answer_queue in cases:
        captured.clear()
        answers.clear()
        queue[:] = answer_queue
        case = {"case": name}
        try:
            case["members"] = [member(m) for m in await call()]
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
