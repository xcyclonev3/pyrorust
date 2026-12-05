#!/usr/bin/env python3
"""Golden requests of pyrofork's community methods: every request, the
answers given to them and what pyrofork returns.

pyrofork's Client runs offline as a user: resolve_peer answers
inputPeerChannel(500, 5) for the community -1000000000500,
inputPeerChannel(400, 4) for the supergroup -1000000000400 and
inputPeerUser(id, 7 * id) for a user id.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_community_vectors.py
"""
import asyncio
import json
from io import BytesIO
from pathlib import Path

from pyrogram import Client, raw, types
from pyrogram.raw.core import TLObject

OUT = Path(__file__).resolve().parent / "pyrofork_communities.json"
ME_ID = 5000000001
DATE = 1_700_000_000
COMMUNITY = -1000000000500
CHANNEL = -1000000000400
r = raw.types

COMM = r.Community(id=500, access_hash=5, title="Comm", photo=r.ChatPhotoEmpty(), date=DATE, creator=True,
                   collapsed_in_dialogs=True)
OTHER_COMM = r.Community(id=501, access_hash=6, title="Other", photo=r.ChatPhotoEmpty(), date=DATE)
SUPER = r.Channel(id=400, access_hash=4, title="Super", photo=r.ChatPhotoEmpty(), date=DATE, megagroup=True)
GROUP = r.Chat(id=45, title="Group", photo=r.ChatPhotoEmpty(), participants_count=3, date=DATE, version=1)
BOB = r.User(id=8, access_hash=56, first_name="Bob")
CID = r.User(id=9, access_hash=63, first_name="Cid", bot=True, bot_info_version=1)


def requests(*items, next_offset=None, chats=(SUPER, GROUP), users=(BOB, CID)):
    return r.communities.PeerLinkRequests(total_count=len(items), requests=list(items), next_offset=next_offset,
                                          chats=list(chats), users=list(users))


def request(peer, by=8, visible=True, date=DATE):
    return r.CommunityPeerRequest(peer=peer, requested_by=by, date=date, visible=visible)


async def main():
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    await client.storage.open()
    await client.storage.dc_id(2)
    await client.storage.user_id(ME_ID)
    await client.storage.is_bot(False)
    client.me = types.User(id=ME_ID, first_name="Me")
    captured, answers, queue = [], [], []

    async def resolve_peer(peer_id):
        if peer_id == COMMUNITY:
            return r.InputPeerChannel(channel_id=500, access_hash=5)
        if peer_id == CHANNEL:
            return r.InputPeerChannel(channel_id=400, access_hash=4)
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
    updates = r.Updates(updates=[], users=[], chats=[SUPER, COMM], date=DATE, seq=0)
    no_community = r.Updates(updates=[], users=[], chats=[SUPER], date=DATE, seq=0)
    short = r.UpdatesTooLong()

    async def listed(limit=0):
        return [x async for x in client.get_community_chat_requests(COMMUNITY, limit)]

    cases = [
        ("create", lambda: client.create_community("Comm", CHANNEL, description="About", is_chat_hidden=True),
         [updates]),
        ("create plain", lambda: client.create_community("Comm", CHANNEL), [updates]),
        ("create no community", lambda: client.create_community("Comm", CHANNEL), [no_community]),
        ("create short", lambda: client.create_community("Comm", CHANNEL), [short]),
        ("create combined", lambda: client.create_community("Comm", CHANNEL), [r.UpdatesCombined(
            updates=[], users=[], chats=[COMM], date=DATE, seq_start=0, seq=0)]),
        ("add", lambda: client.add_chat_to_community(COMMUNITY, CHANNEL), [True]),
        ("add hidden", lambda: client.add_chat_to_community(COMMUNITY, CHANNEL, is_hidden=True), [True]),
        ("add shown", lambda: client.add_chat_to_community(COMMUNITY, CHANNEL, is_hidden=False), [False]),
        ("remove", lambda: client.remove_chat_from_community(COMMUNITY, CHANNEL), [True]),
        ("joined", lambda: client.get_joined_communities(),
         [r.messages.Chats(chats=[COMM, SUPER, OTHER_COMM])]),
        ("joined slice", lambda: client.get_joined_communities(),
         [r.messages.ChatsSlice(count=9, chats=[OTHER_COMM])]),
        ("collapse", lambda: client.set_community_collapsed(COMMUNITY), [updates]),
        ("expand", lambda: client.set_community_collapsed(COMMUNITY, False), [updates]),
        ("requests", lambda: listed(), [
            requests(request(r.PeerChannel(channel_id=400)), request(r.PeerChat(chat_id=45), by=9, visible=False),
                     next_offset="n1"),
            requests(request(r.PeerChannel(channel_id=999)), request(r.PeerUser(user_id=8), by=77)),
        ]),
        ("requests limit", lambda: listed(2), [
            requests(request(r.PeerChannel(channel_id=400)), request(r.PeerChat(chat_id=45)),
                     request(r.PeerUser(user_id=9)), next_offset="n1"),
        ]),
        ("requests pages", lambda: listed(150), [
            requests(request(r.PeerChannel(channel_id=400)), next_offset="n1"),
            requests(request(r.PeerChat(chat_id=45)), next_offset=""),
        ]),
        ("requests empty", lambda: listed(), [requests(next_offset="n1")]),
        ("requests then empty", lambda: listed(), [requests(request(r.PeerChannel(channel_id=400)), next_offset="n1"),
                                                  requests(next_offset="n2")]),
        ("approve", lambda: client.approve_community_chat_request(COMMUNITY, CHANNEL), [True]),
        ("decline", lambda: client.decline_community_chat_request(COMMUNITY, CHANNEL), [True]),
        ("approve all", lambda: client.approve_all_community_chat_requests(COMMUNITY), [True]),
        ("decline all", lambda: client.decline_all_community_chat_requests(COMMUNITY), [False]),
        ("ban", lambda: client.ban_community_member(COMMUNITY, 8), [True]),
        ("unban", lambda: client.unban_community_member(COMMUNITY, 8), [True]),
        ("member chats", lambda: client.get_community_member_chats(COMMUNITY, 8), [
            r.communities.ParticipantJoinedChats(creator_chat_ids=[400, 777], joined_chat_ids=[45, 400],
                                                 chats=[GROUP, SUPER], users=[BOB])]),
    ]

    def chat(c):
        # pyrorust keeps None as False (D72)
        return [c.id, c.type.name, c.title, bool(c.is_creator), bool(getattr(c, "is_collapsed", None))]

    def described(result):
        if isinstance(result, bool):
            return {"value": result}
        if result is None or isinstance(result, types.Chat):
            return {"chat": result and chat(result)}
        if isinstance(result, types.CommunityMemberChats):
            return {"owned": [chat(c) for c in result.owned_chats], "joined": [chat(c) for c in result.joined_chats]}
        if result and isinstance(result[0], types.CommunityChatRequest):
            return {"chat_requests": [[chat(x.chat), x.requested_by and x.requested_by.id, int(x.date.timestamp()),
                                  x.is_hidden] for x in result]}
        return {"chats": [chat(c) for c in result]}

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
