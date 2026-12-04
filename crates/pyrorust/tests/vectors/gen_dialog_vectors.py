#!/usr/bin/env python3
"""Golden requests of pyrofork's get_dialogs and get_dialogs_count: every
request each call makes, in order, the answers the Rust test's fake server
replays, and the dialogs each call gives.

pyrofork's Client runs offline: resolve_peer answers inputPeerChannel(400, 4)
for -1000000000400 and inputPeerUser(id, 7 * id) for a user id.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_dialog_vectors.py
"""
import asyncio
import json
from io import BytesIO
from pathlib import Path

from pyrogram import Client, raw, types
from pyrogram.raw.core import TLObject

OUT = Path(__file__).resolve().parent / "pyrofork_dialogs.json"

DATE = 1_700_000_000
SUPERGROUP = -1000000000400

ALICE = raw.types.User(id=7, access_hash=70, first_name="Alice")
ALICE_MIN = raw.types.User(id=7, access_hash=123, first_name="Alice", min=True)
BOB = raw.types.User(id=8, access_hash=56, first_name="Bob")
CAROL = raw.types.User(id=9, access_hash=63, first_name="Carol")
SUPER = raw.types.Channel(id=400, access_hash=4, title="Super", photo=raw.types.ChatPhotoEmpty(), date=DATE,
                          megagroup=True)
NEWS = raw.types.Channel(id=401, access_hash=5, title="News", photo=raw.types.ChatPhotoEmpty(), date=DATE,
                         broadcast=True)
GROUP = raw.types.Chat(id=300, title="Group", photo=raw.types.ChatPhotoEmpty(), participants_count=3, date=DATE,
                       version=1)


def peer(chat_id):
    if chat_id > 0:
        return raw.types.PeerUser(user_id=chat_id)
    if chat_id > -1000000000000:
        return raw.types.PeerChat(chat_id=-chat_id)
    return raw.types.PeerChannel(channel_id=-1000000000000 - chat_id)


def dialog(chat_id, top, unread=0, mentions=0, mark=False, pinned=False, polls=0, draft=None):
    return raw.types.Dialog(peer=peer(chat_id), top_message=top, read_inbox_max_id=0, read_outbox_max_id=0,
                            unread_count=unread, unread_mentions_count=mentions, unread_reactions_count=0,
                            unread_poll_votes_count=polls, notify_settings=raw.types.PeerNotifySettings(),
                            unread_mark=mark, pinned=pinned, draft=draft)


def message(chat_id, msg_id, text, date=DATE, reply_to=None):
    return raw.types.Message(id=msg_id, peer_id=peer(chat_id), date=date, message=text,
                             from_id=raw.types.PeerUser(user_id=8) if chat_id < 0 else None,
                             reply_to=raw.types.MessageReplyHeader(reply_to_msg_id=reply_to) if reply_to else None)


DRAFT = raw.types.DraftMessage(message="hi there", date=DATE + 5,
                               entities=[raw.types.MessageEntityBold(offset=0, length=2)],
                               reply_to=raw.types.InputReplyToMessage(reply_to_msg_id=4, top_msg_id=2),
                               no_webpage=True, invert_media=True, effect=99)
FOLDER = raw.types.DialogFolder(folder=raw.types.Folder(id=1, title="Archive"), peer=peer(-300), top_message=1,
                                unread_muted_peers_count=0, unread_unmuted_peers_count=0,
                                unread_muted_messages_count=0, unread_unmuted_messages_count=0)


def dialogs(items, messages, chats=(), users=(), count=None):
    if count is None:
        return raw.types.messages.Dialogs(dialogs=items, messages=messages, chats=list(chats), users=list(users))
    return raw.types.messages.DialogsSlice(count=count, dialogs=items, messages=messages, chats=list(chats),
                                           users=list(users))


async def main():
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    await client.storage.open()
    await client.storage.user_id(5000000001)
    await client.storage.is_bot(False)
    client.me = types.User(id=5000000001, is_bot=False, first_name="Me")
    captured = []
    answers = []
    queue = []

    async def resolve_peer(peer_id):
        if peer_id == SUPERGROUP:
            return raw.types.InputPeerChannel(channel_id=400, access_hash=4)
        if peer_id < 0:
            return raw.types.InputPeerChat(chat_id=-peer_id)
        return raw.types.InputPeerUser(user_id=peer_id, access_hash=7 * peer_id)

    async def invoke(query, *args, **kwargs):
        captured.append(query)
        answer = queue.pop(0)
        answers.append(answer.write().hex())
        return TLObject.read(BytesIO(answer.write()))

    client.resolve_peer = resolve_peer
    client.invoke = invoke

    def draft(d):
        if d is None:
            return None
        return [d.date and int(d.date.timestamp()), d.text, [[e.type.name, e.offset, e.length] for e in d.entities or []],
                d.reply_to_message_id, d.message_thread_id, d.disable_web_page_preview, d.invert_media, d.effect_id]

    def described(result):
        if isinstance(result, int):
            return {"value": result}
        out = []
        for d in result:
            m = d.top_message
            out.append([d.chat.id, d.chat.type.name, d.chat.title or d.chat.first_name,
                        m and [m.id, m.text, m.reply_to_message.id if m.reply_to_message else None],
                        d.unread_messages_count, d.unread_mentions_count, bool(d.unread_mark), bool(d.is_pinned),
                        d.unread_poll_votes_count, draft(d.draft)])
        return {"dialogs": out}

    async def collect(limit=0):
        return [d async for d in client.get_dialogs(limit)]

    replied = raw.types.messages.Messages(messages=[message(8, 3, "earlier")], topics=[], chats=[], users=[BOB])
    one_page = dialogs(
        [dialog(8, 10, unread=2, mark=True, pinned=True, draft=DRAFT),
         FOLDER,
         dialog(SUPERGROUP, 20, unread=5, mentions=1, polls=3, draft=raw.types.DraftMessageEmpty()),
         dialog(-301, 30),
         dialog(-300, 31),
         dialog(9, 40)],
        [message(8, 10, "hello", reply_to=3), message(SUPERGROUP, 20, "super"), message(-301, 30, "lost"),
         raw.types.MessageService(id=31, peer_id=peer(-300), date=DATE, from_id=raw.types.PeerUser(user_id=8),
                                  action=raw.types.MessageActionChatCreate(title="Group", users=[8])),
         raw.types.MessageEmpty(id=40)],
        chats=[SUPER, GROUP], users=[BOB, CAROL])

    page1 = dialogs([dialog(8, 12, pinned=True), dialog(SUPERGROUP, 22)],
                    [message(8, 12, "b", date=DATE + 10), message(SUPERGROUP, 22, "s", date=DATE + 9)],
                    chats=[SUPER], users=[BOB], count=6)
    page2 = dialogs([dialog(SUPERGROUP, 22), dialog(-1000000000401, 50), dialog(7, 60), dialog(-300, 70)],
                    [message(SUPERGROUP, 22, "s", date=DATE + 9), message(-1000000000401, 50, "n", date=DATE + 8),
                     message(7, 60, "a", date=DATE + 7), message(-300, 70, "g", date=DATE + 6)],
                    chats=[SUPER, NEWS, GROUP], users=[ALICE_MIN], count=6)
    page3 = dialogs([dialog(9, 80)], [], users=[CAROL], count=6)
    min_last = dialogs([dialog(SUPERGROUP, 22), dialog(7, 60)],
                       [message(SUPERGROUP, 22, "s", date=DATE + 9), message(7, 60, "a", date=DATE + 7)],
                       chats=[SUPER], users=[ALICE_MIN], count=9)
    channel_last = dialogs([dialog(7, 60), dialog(-1000000000401, 50)],
                           [message(7, 60, "a", date=DATE + 7), message(-1000000000401, 50, "n", date=DATE + 8)],
                           chats=[NEWS], users=[ALICE], count=9)
    user_last = dialogs([dialog(-1000000000401, 50), dialog(7, 60)],
                        [message(-1000000000401, 50, "n", date=DATE + 8), message(7, 60, "a", date=DATE + 7)],
                        chats=[NEWS], users=[ALICE], count=9)
    end = dialogs([], [], count=9)

    cases = [
        ("one page", lambda: collect(), [one_page, replied]),
        ("pages", lambda: collect(), [page1, page2, page3]),
        ("limit", lambda: collect(1), [page1]),
        ("limit across pages", lambda: collect(3), [page1, page2]),
        ("same page", lambda: collect(), [page1, page1]),
        ("min user offset", lambda: collect(), [min_last, end]),
        ("channel offset", lambda: collect(), [channel_last, end]),
        ("user offset", lambda: collect(), [user_last, end]),
        ("not modified", lambda: collect(), [raw.types.messages.DialogsNotModified(count=4)]),
        ("count", lambda: client.get_dialogs_count(), [page1]),
        ("count all", lambda: client.get_dialogs_count(), [one_page]),
        ("count pinned", lambda: client.get_dialogs_count(pinned_only=True), [raw.types.messages.PeerDialogs(
            dialogs=[dialog(8, 10), dialog(7, 60)], messages=[], chats=[], users=[],
            state=raw.types.updates.State(pts=1, qts=0, date=DATE, seq=0, unread_count=0))]),
    ]

    data = []
    for name, call, replies in cases:
        captured.clear()
        answers.clear()
        queue[:] = replies
        result = described(await call())
        assert not queue, name
        data.append({"case": name, **result, "requests": [q.write().hex() for q in captured],
                     "answers": list(answers)})

    OUT.write_text(json.dumps(data, indent=1) + "\n")


asyncio.run(main())
