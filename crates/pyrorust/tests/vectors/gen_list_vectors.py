#!/usr/bin/env python3
"""Golden lists read page by page, the scenarios of pyrofork
tests/test_lists.py: dialogs, folders, global searches and forum topics with
pyrofork's real Client.invoke, resolve_peer and storage, and only
Session.send answering, as Telegram would. Every request pyrofork sends, the
answers it gets (an error as [code, id]) and what it gives. Then the parsing
of users Telegram doesn't send along.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_list_vectors.py
"""
import asyncio
import json
from io import BytesIO
from pathlib import Path

import pyrogram
from pyrogram import errors, raw, types, utils
from pyrogram.raw.core import TLObject
from pyrogram.session import Session

OUT = Path(__file__).resolve().parent / "pyrofork_lists.json"
AUTH_KEY = bytes(range(256))
SELF = 5_000_000_001  # pyrorust tests/common BOT_ID


def wire(obj):
    return TLObject.read(BytesIO(obj.write()))


def user(user_id, **kwargs):
    return raw.types.User(id=user_id, access_hash=user_id * 10, first_name=f"u{user_id}", **kwargs)


def group(chat_id):
    return raw.types.Chat(id=chat_id, title=f"g{chat_id}", photo=raw.types.ChatPhotoEmpty(), participants_count=1,
                          date=0, version=1)


def channel(channel_id, **kwargs):
    return raw.types.Channel(id=channel_id, access_hash=channel_id * 10, title=f"c{channel_id}",
                             photo=raw.types.ChatPhotoEmpty(), date=0, megagroup=True, **kwargs)


def message(peer, message_id, date):
    return raw.types.Message(id=message_id, peer_id=peer, date=date, message=f"m{message_id}")


def dialog(peer, top_message, pinned=None):
    return raw.types.Dialog(peer=peer, top_message=top_message, read_inbox_max_id=0, read_outbox_max_id=0,
                            unread_count=0, unread_mentions_count=0, unread_reactions_count=0,
                            unread_poll_votes_count=0, notify_settings=raw.types.PeerNotifySettings(), pinned=pinned)


def users_page(user_ids, count=500, top=lambda i: i):
    return raw.types.messages.DialogsSlice(
        count=count,
        dialogs=[dialog(raw.types.PeerUser(user_id=i), top(i)) for i in user_ids],
        messages=[message(raw.types.PeerUser(user_id=i), top(i), 2000 - i) for i in user_ids if top(i)],
        chats=[], users=[user(i) for i in user_ids])


class Telegram:
    """Answers each request with the next page (or raises it), and keeps the requests and answers."""

    def __init__(self, *pages):
        self.pages = list(pages)
        self.requests = []
        self.answers = []

    def answer(self, query):
        page = self.pages.pop(0)
        if isinstance(page, Exception):
            raise page
        return page

    async def send(self, query, *args, **kwargs):
        self.requests.append(query.write().hex())
        try:
            page = self.answer(query)
        except errors.RPCError as e:
            self.answers.append([e.CODE, e.ID])
            raise
        self.answers.append(page.write().hex())
        return wire(page)


class FolderTelegram(Telegram):
    """messages.getDialogFilters gives the folders, messages.getPeerDialogs all the peers asked for, or
    CHANNEL_PRIVATE if one of them is a channel that can't be opened (pyrofork's test)."""

    def __init__(self, folders, users=(), chats=(), private=()):
        super().__init__()
        self.folders = folders
        self.users = {u.id: u for u in users}
        self.chats = {c.id: c for c in chats}
        self.private = set(private)

    def answer(self, query):
        if isinstance(query, raw.functions.messages.GetDialogFilters):
            return raw.types.messages.DialogFilters(filters=self.folders)
        assert isinstance(query, raw.functions.messages.GetPeerDialogs), query
        peers = [p.peer for p in query.peers]
        if any(isinstance(p, raw.types.InputPeerChannel) and p.channel_id in self.private for p in peers):
            raise errors.ChannelPrivate()
        users, chats = [], []
        for p in peers:
            if isinstance(p, raw.types.InputPeerSelf):
                users.append(user(SELF, is_self=True))
            elif isinstance(p, raw.types.InputPeerUser) and p.user_id in self.users:
                users.append(self.users[p.user_id])
            elif isinstance(p, raw.types.InputPeerChat) and p.chat_id in self.chats:
                chats.append(self.chats[p.chat_id])
            elif isinstance(p, raw.types.InputPeerChannel) and p.channel_id in self.chats:
                chats.append(self.chats[p.channel_id])
        return raw.types.messages.PeerDialogs(dialogs=[], messages=[], chats=chats, users=users,
                                              state=raw.types.updates.State(pts=1, qts=1, date=1, seq=1,
                                                                            unread_count=0))


def folder(folder_id, include_peers, color=None):
    return raw.types.DialogFilter(
        id=folder_id, title=raw.types.TextWithEntities(text=f"f{folder_id}", entities=[]),
        pinned_peers=[], include_peers=list(include_peers), exclude_peers=[], color=color)


def search_page(messages, next_rate=None, slice_=True, chats=()):
    if slice_:
        return raw.types.messages.MessagesSlice(count=1000, messages=messages, chats=list(chats), users=[],
                                                topics=[], next_rate=next_rate)
    return raw.types.messages.Messages(messages=messages, chats=list(chats), users=[], topics=[])


def full_page(start, empty_last=False, next_rate=None):
    messages = [message(raw.types.PeerChannel(channel_id=5), i, 5000 - i) for i in range(start, start + 100)]
    if empty_last:
        messages[-1] = raw.types.MessageEmpty(id=start + 99)
    return search_page(messages, next_rate=next_rate, chats=[channel(5)])


def topic(topic_id, top_message, date=1):
    return raw.types.ForumTopic(
        id=topic_id, date=date, peer=raw.types.PeerChannel(channel_id=5), title=f"t{topic_id}", icon_color=1,
        top_message=top_message, read_inbox_max_id=0, read_outbox_max_id=0, unread_count=0, unread_mentions_count=0,
        unread_reactions_count=0, unread_poll_votes_count=0, from_id=raw.types.PeerUser(user_id=1),
        notify_settings=raw.types.PeerNotifySettings())


def topics_page(topics, messages=(), by_creation=None):
    return raw.types.messages.ForumTopics(count=500, topics=topics, messages=list(messages), chats=[channel(5)],
                                          users=[], pts=1, order_by_create_date=by_creation)


def run(telegram, scenario, peers=()):
    async def main():
        client = pyrogram.Client("lists", api_id=1, api_hash="x", in_memory=True)
        await client.storage.open()
        client.is_connected = True
        client.me = types.User(id=SELF, is_self=True)
        session = Session(client, 2, AUTH_KEY, False)
        session.is_started.set()
        session.send = telegram.send
        client.session = session
        if peers:
            await client.fetch_peers(list(peers))
        try:
            return await scenario(client)
        finally:
            await client.storage.close()

    return asyncio.run(main())


async def collect(gen):
    return [x async for x in gen]


def dialogs(result):
    return [[d.chat.id, d.top_message.id if d.top_message else None] for d in result]


def found(result):
    return [[m.id, bool(m.empty), m.chat.id if m.chat else None] for m in result]


def topics(result):
    return [t.id for t in result]


def folders(result):
    return [[f.id, [c.id for c in f.included_chats or []], f.color.name if f.color else None] for f in result]


def first_page_without_last_top():
    first = raw.types.messages.DialogsSlice(
        count=101,
        dialogs=[dialog(raw.types.PeerUser(user_id=i), i) for i in range(1, 101)],
        messages=[message(raw.types.PeerUser(user_id=i), i, 2000 - i) for i in range(1, 100)],
        chats=[], users=[user(i) for i in range(1, 101)])
    second = raw.types.messages.DialogsSlice(
        count=101, dialogs=[dialog(raw.types.PeerChat(chat_id=300), 30)],
        messages=[message(raw.types.PeerChat(chat_id=300), 30, 900)], chats=[group(300)], users=[])
    empty = raw.types.messages.DialogsSlice(count=101, dialogs=[], messages=[], chats=[], users=[])
    return Telegram(first, second, empty)


def chats_left_out(users):
    return Telegram(raw.types.messages.Dialogs(
        dialogs=[dialog(raw.types.PeerUser(user_id=1), 10), dialog(raw.types.PeerUser(user_id=2), 20),
                 dialog(raw.types.PeerChannel(channel_id=4), 40)],
        messages=[message(raw.types.PeerUser(user_id=1), 10, 1000), message(raw.types.PeerUser(user_id=2), 20, 990),
                  message(raw.types.PeerChannel(channel_id=4), 40, 980)],
        chats=[], users=[user(1), *users]))


def min_last_unknown():
    """The last dialog's user is min and not in the storage: its offset peer is asked for, and Telegram doesn't
    know it either."""
    page = raw.types.messages.DialogsSlice(
        count=500, dialogs=[dialog(raw.types.PeerUser(user_id=1), 1), dialog(raw.types.PeerUser(user_id=8), 8)],
        messages=[message(raw.types.PeerUser(user_id=1), 1, 1999), message(raw.types.PeerUser(user_id=8), 8, 1992)],
        chats=[], users=[user(1), raw.types.User(id=8, min=True, first_name="m8")])
    return Telegram(page, errors.PeerIdInvalid(), users_page([]))


def min_last_stored():
    """The last dialog's channel is min, and the storage has its access hash."""
    page = raw.types.messages.DialogsSlice(
        count=500, dialogs=[dialog(raw.types.PeerChannel(channel_id=5), 7)],
        messages=[message(raw.types.PeerChannel(channel_id=5), 7, 1500)],
        chats=[channel(5, min=True)], users=[])
    return Telegram(page, users_page([]))


def new_color_folder():
    raw_folder = folder(2, [raw.types.InputPeerUser(user_id=1, access_hash=10),
                            raw.types.InputPeerUser(user_id=2, access_hash=20)], color=99)
    return FolderTelegram([raw_folder, raw.types.DialogFilterDefault()], users=[user(1), raw.types.UserEmpty(id=2)])


CASES = [
    ("dialogs last without top", "dialogs", first_page_without_last_top, ()),
    ("dialogs chat missing", "dialogs", lambda: chats_left_out([]), ()),
    ("dialogs chat empty", "dialogs", lambda: chats_left_out([raw.types.UserEmpty(id=2)]), ()),
    ("dialogs short pages", "dialogs", lambda: Telegram(users_page([1]), users_page([2]), users_page([])), ()),
    ("dialogs same page", "dialogs",
     lambda: Telegram(users_page(range(1, 101)), users_page(range(1, 101))), ()),
    ("dialogs no top messages", "dialogs", lambda: Telegram(users_page(range(1, 101), top=lambda i: 0)), ()),
    ("dialogs limit", "dialogs limit", lambda: Telegram(users_page(range(1, 4))), ()),
    ("dialogs min unknown", "dialogs", min_last_unknown, ()),
    ("dialogs min stored", "dialogs", min_last_stored, (channel(5),)),
    ("folder saved messages", "folders", lambda: FolderTelegram(
        [folder(2, [raw.types.InputPeerSelf(), raw.types.InputPeerUser(user_id=1, access_hash=10)])],
        users=[user(1)]), ()),
    ("folder private channel", "folders", lambda: FolderTelegram(
        [folder(2, [raw.types.InputPeerChannel(channel_id=i, access_hash=i * 10) for i in range(1, 9)])],
        chats=[channel(i) for i in range(1, 9)], private=[5]), ()),
    ("folder missing chat new color", "folders", new_color_folder, ()),
    ("search empty last", "search",
     lambda: Telegram(full_page(1, empty_last=True, next_rate=777), search_page([], slice_=False)), ()),
    ("search all at once", "search", lambda: Telegram(search_page(
        [message(raw.types.PeerChannel(channel_id=5), 1, 1)], slice_=False, chats=[channel(5)])), ()),
    ("search same page", "search",
     lambda: Telegram(full_page(1, next_rate=9), full_page(1, next_rate=9)), ()),
    ("hashtag pages", "hashtag", lambda: Telegram(full_page(1), full_page(101), search_page([])), ()),
    ("topics deleted last", "topics", lambda: Telegram(topics_page(
        [topic(i, i * 10) for i in range(2, 101)] + [raw.types.ForumTopicDeleted(id=101)],
        messages=[message(raw.types.PeerChannel(channel_id=5), 1000, 4321)]), topics_page([])), (channel(5),)),
    ("topics by creation", "topics", lambda: Telegram(topics_page(
        [topic(i, i * 10, date=i) for i in range(2, 102)],
        messages=[message(raw.types.PeerChannel(channel_id=5), 1010, 4321)], by_creation=True), topics_page([])),
     (channel(5),)),
]

CALLS = {
    "dialogs": (lambda c: collect(c.get_dialogs()), dialogs),
    "dialogs limit": (lambda c: collect(c.get_dialogs(limit=2)), dialogs),
    "folders": (lambda c: c.get_folders(), folders),
    "search": (lambda c: collect(c.search_global("x")), found),
    "hashtag": (lambda c: collect(c.search_global_hashtag_messages("#x")), found),
    "topics": (lambda c: collect(c.get_forum_topics(utils.get_channel_id(5))), topics),
}


def parsed_without_users():
    """pyrofork's parsing of what Telegram sends without its users."""
    client = pyrogram.Client("lists", api_id=1, api_hash="x", in_memory=True)
    out = []

    member = raw.types.UpdateChannelParticipant(
        channel_id=5, date=1, actor_id=8, user_id=9, qts=1,
        new_participant=raw.types.ChannelParticipant(user_id=9, date=1))
    chats = [channel(5)]
    parsed, _ = asyncio.run(client.dispatcher.update_parsers[raw.types.UpdateChannelParticipant](
        wire(member), {}, {c.id: wire(c) for c in chats}))
    out.append({"case": "member update", "raw": member.write().hex(), "users": [], "chats": [c.write().hex() for c in chats],
                "got": [parsed.chat.id, parsed.from_user.id, parsed.new_chat_member.user.id]})

    def parse(name, raw_message, users, chats, describe):
        m = asyncio.run(types.Message._parse(client, wire(raw_message), {u.id: wire(u) for u in users},
                                             {c.id: wire(c) for c in chats}, replies=0))
        out.append({"case": name, "raw": raw_message.write().hex(), "users": [u.write().hex() for u in users],
                    "chats": [c.write().hex() for c in chats], "got": describe(m)})

    parse("new members", raw.types.MessageService(
        id=1, peer_id=raw.types.PeerChat(chat_id=3), from_id=raw.types.PeerUser(user_id=1), date=1,
        action=raw.types.MessageActionChatAddUser(users=[1, 2])), [user(1)], [group(3)],
        lambda m: [[u.id, u.first_name] for u in m.new_chat_members])
    parse("sender not along", raw.types.MessageService(
        id=1, peer_id=raw.types.PeerChannel(channel_id=5), from_id=raw.types.PeerUser(user_id=99), date=1,
        action=raw.types.MessageActionChatJoinedByLink(inviter_id=1)), [], [],
        lambda m: [m.from_user.id, m.sender_chat and m.sender_chat.id, m.chat.id])
    post = message(raw.types.PeerChannel(channel_id=5), 1, 1)
    post.from_id = raw.types.PeerChannel(channel_id=5)
    parse("channel post", post, [], [channel(5)],
          lambda m: [m.from_user and m.from_user.id, m.sender_chat.id, m.chat.id])
    return out


def main():
    cases = []
    for name, call, make, peers in CASES:
        telegram = make()
        invoke, describe = CALLS[call]
        result = run(telegram, invoke, peers)
        assert not telegram.pages, name
        cases.append({"case": name, "call": call, "peers": [p.write().hex() for p in peers],
                      "got": describe(result), "requests": telegram.requests, "answers": telegram.answers})
    OUT.write_text(json.dumps({"cases": cases, "parsed": parsed_without_users()}, indent=1) + "\n")
    print(f"{len(cases)} lists -> {OUT}")


if __name__ == "__main__":
    main()
