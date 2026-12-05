#!/usr/bin/env python3
"""Golden requests of pyrofork's get_folders, update_folder, delete_folder,
export_folder_link and the Folder methods: every request each call makes, in
order, the answers (or errors) the Rust test's fake server replays, and what
each call gives.

pyrofork's Client runs offline: resolve_peer answers inputPeerChannel(400, 4)
and (401, 5) for the two channels, inputPeerChat(300) for -300 and
inputPeerUser(id, 7 * id) for a user id; the account is 5000000001.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_folder_vectors.py
"""
import asyncio
import json
from io import BytesIO
from pathlib import Path

from pyrogram import Client, enums, raw, types
from pyrogram.errors import ChannelPrivate, RPCError
from pyrogram.raw.core import Bool, TLObject

OUT = Path(__file__).resolve().parent / "pyrofork_folders.json"

ME_ID = 5000000001
DATE = 1_700_000_000
SUPERGROUP = -1000000000400
NEWS_ID = -1000000000401

ME = raw.types.User(id=ME_ID, access_hash=1, first_name="Test bot", is_self=True, bot=True, bot_info_version=1)
BOB = raw.types.User(id=8, access_hash=56, first_name="Bob")
CAROL = raw.types.User(id=9, access_hash=63, first_name="Carol")
SUPER = raw.types.Channel(id=400, access_hash=4, title="Super", photo=raw.types.ChatPhotoEmpty(), date=DATE,
                          megagroup=True)
NEWS = raw.types.Channel(id=401, access_hash=5, title="News", photo=raw.types.ChatPhotoEmpty(), date=DATE,
                         broadcast=True)

P_BOB = raw.types.InputPeerUser(user_id=8, access_hash=56)
P_CAROL = raw.types.InputPeerUser(user_id=9, access_hash=63)
P_SUPER = raw.types.InputPeerChannel(channel_id=400, access_hash=4)
P_NEWS = raw.types.InputPeerChannel(channel_id=401, access_hash=5)
P_GROUP = raw.types.InputPeerChat(chat_id=300)

WORK = raw.types.DialogFilter(
    id=2, title=raw.types.TextWithEntities(text="Work", entities=[raw.types.MessageEntityBold(offset=0, length=4)]),
    pinned_peers=[P_SUPER], include_peers=[P_BOB, P_SUPER, P_GROUP], exclude_peers=[P_CAROL],
    contacts=True, groups=True, exclude_read=True, emoticon="💼", color=3)
SHARED = raw.types.DialogFilterChatlist(
    id=3, title=raw.types.TextWithEntities(text="", entities=[]), pinned_peers=[raw.types.InputPeerSelf()],
    include_peers=[P_SUPER, P_NEWS], has_my_invites=True, color=99)
FILTERS = raw.types.messages.DialogFilters(filters=[raw.types.DialogFilterDefault(), WORK, SHARED])
STATE = raw.types.updates.State(pts=1, qts=0, date=DATE, seq=0, unread_count=0)


def peer_dialogs(chats=(), users=()):
    return raw.types.messages.PeerDialogs(dialogs=[], messages=[], chats=list(chats), users=list(users), state=STATE)


# Group 300 doesn't come along: it is left out of the folder.
ALL_PEERS = peer_dialogs([SUPER, NEWS], [BOB, CAROL, ME])
WORK_PEERS = peer_dialogs([SUPER], [BOB, CAROL])
INVITE = raw.types.chatlists.ExportedChatlistInvite(
    filter=WORK, invite=raw.types.ExportedChatlistInvite(title="Work", url="https://t.me/addlist/abc",
                                                         peers=[raw.types.PeerChannel(channel_id=400)]))


async def main():
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    await client.storage.open()
    await client.storage.user_id(ME_ID)
    await client.storage.is_bot(True)
    client.me = types.User(id=ME_ID, is_bot=True, first_name="Test bot")
    captured = []
    answers = []
    queue = []

    async def resolve_peer(peer_id):
        if peer_id == SUPERGROUP:
            return P_SUPER
        if peer_id == NEWS_ID:
            return P_NEWS
        if peer_id < 0:
            return raw.types.InputPeerChat(chat_id=-peer_id)
        return raw.types.InputPeerUser(user_id=peer_id, access_hash=7 * peer_id)

    async def invoke(query, *args, **kwargs):
        captured.append(query)
        answer = queue.pop(0)
        if isinstance(answer, RPCError):
            answers.append(f"error:{answer.CODE}:{answer.ID}")
            raise answer
        if isinstance(answer, bool):
            answers.append(Bool(answer).hex())
            return answer
        answers.append(answer.write().hex())
        return TLObject.read(BytesIO(answer.write()))

    client.resolve_peer = resolve_peer
    client.invoke = invoke

    def folder(f):
        return [f.id, f.title, [[e.type.name, e.offset, e.length] for e in f.title_entities or []],
                [c.id for c in f.included_chats or []], [c.id for c in f.excluded_chats or []],
                [c.id for c in f.pinned_chats or []],
                [bool(f.contacts), bool(f.non_contacts), bool(f.groups), bool(f.channels), bool(f.bots),
                 bool(f.exclude_muted), bool(f.exclude_read), bool(f.exclude_archived)],
                f.emoji, f.color.name, bool(f.has_my_invites)]

    def described(result):
        if result is None:
            return {"value": None}
        if isinstance(result, bool):
            return {"value": result}
        if isinstance(result, types.Folder):
            return {"folder": folder(result)}
        if isinstance(result, types.ExportedFolderLink):
            return {"link": [result.link, result.title]}
        return {"folders": [folder(f) for f in result]}

    async def bound(call):
        work = await client.get_folders(2)
        return await call(work)

    cases = [
        ("all", lambda: client.get_folders(), [FILTERS, ALL_PEERS]),
        ("ids", lambda: client.get_folders([3]), [FILTERS, peer_dialogs([SUPER, NEWS], [ME])]),
        ("one", lambda: client.get_folders(2), [FILTERS, ALL_PEERS]),
        ("one missing", lambda: client.get_folders(7), [FILTERS, ALL_PEERS]),
        ("none", lambda: client.get_folders(), [raw.types.messages.DialogFilters(
            filters=[raw.types.DialogFilterDefault()])]),
        ("halves", lambda: client.get_folders([2]), [
            FILTERS, ChannelPrivate(), peer_dialogs([], [BOB]), ChannelPrivate(),
            peer_dialogs([SUPER], []), ChannelPrivate()]),
        ("update", lambda: client.update_folder(
            5, "**Work** now", included_chats=[8, SUPERGROUP], excluded_chats=9, pinned_chats=[8], contacts=True,
            bots=True, exclude_read=True, color=enums.FolderColor.GREEN, emoji="💼"), [True]),
        ("update entities", lambda: client.update_folder(
            5, "Plain", title_entities=[types.MessageEntity(type=enums.MessageEntityType.ITALIC, offset=0,
                                                            length=5)],
            channels=True, non_contacts=True, groups=True, exclude_muted=True, exclude_archived=True), [True]),
        ("update no color", lambda: client.update_folder(6, "Bare", color=enums.FolderColor.NO_COLOR), [True]),
        ("delete", lambda: client.delete_folder(5), [True]),
        ("export", lambda: client.export_folder_link(2), [FILTERS, ALL_PEERS, INVITE]),
        ("export missing", lambda: client.export_folder_link(7), [FILTERS, ALL_PEERS]),
        ("bound include", lambda: bound(lambda f: f.include_chat(NEWS_ID)), [FILTERS, WORK_PEERS, True]),
        ("bound exclude", lambda: bound(lambda f: f.exclude_chat(7)), [FILTERS, WORK_PEERS, True]),
        ("bound pin", lambda: bound(lambda f: f.pin_chat(9)), [FILTERS, WORK_PEERS, True]),
        ("bound remove", lambda: bound(lambda f: f.remove_chat(8)), [FILTERS, WORK_PEERS, True]),
        ("bound color", lambda: bound(lambda f: f.update_color(enums.FolderColor.PINK)), [FILTERS, WORK_PEERS, True]),
        ("bound title", lambda: bound(lambda f: f.update(title="Job", bots=True)), [FILTERS, WORK_PEERS, True]),
        ("bound included only", lambda: bound(lambda f: f.update(included_chats=[7])), [FILTERS, WORK_PEERS, True]),
        ("bound delete", lambda: bound(lambda f: f.delete()), [FILTERS, WORK_PEERS, True]),
        ("bound export", lambda: bound(lambda f: f.export_link()), [FILTERS, WORK_PEERS, FILTERS, ALL_PEERS, INVITE]),
    ]

    data = []
    for name, call, replies in cases:
        captured.clear()
        answers.clear()
        queue[:] = replies
        try:
            result = described(await call())
        except NameError as e:  # export_folder_link doesn't import `types`
            result = {"error": type(e).__name__}
        assert not queue, name
        data.append({"case": name, **result, "requests": [q.write().hex() for q in captured],
                     "answers": list(answers)})

    OUT.write_text(json.dumps(data, indent=1, ensure_ascii=False) + "\n")


asyncio.run(main())
