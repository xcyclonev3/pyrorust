#!/usr/bin/env python3
"""Golden requests of pyrofork's get_chat_event_log: every request in order,
the answers given to them and the events pyrofork yields (every action of
ChatEvent._parse, ForumTopic._parse included).

pyrofork's Client runs offline as a user: -1001234567890 is the supergroup
inputPeerChannel(1234567890, 99), users are inputPeerUser(id, 7 * id).

    .venv/bin/python crates/pyrorust/tests/vectors/gen_chat_event_vectors.py
"""
import asyncio
import json
from io import BytesIO
from pathlib import Path

from pyrogram import Client, enums, raw, types
from pyrogram.raw.core import TLObject

OUT = Path(__file__).resolve().parent / "pyrofork_chat_event.json"
ME_ID = 5000000001
SUPERGROUP = -1001234567890
DATE = 1700000000
r = raw.types
CHANNEL = r.Channel(id=1234567890, access_hash=99, title="Group", photo=r.ChatPhotoEmpty(), date=0, megagroup=True)
NEWS = r.Channel(id=555, access_hash=5, title="News", photo=r.ChatPhotoEmpty(), date=0, broadcast=True)
BLOG = r.Channel(id=556, access_hash=6, title="Blog", photo=r.ChatPhotoEmpty(), date=0, broadcast=True)
ALICE = r.User(id=7, access_hash=49, first_name="Alice")
BOB = r.User(id=9, access_hash=63, first_name="Bob")
GONE = r.UserEmpty(id=13)
PHOTO = r.Photo(id=5, access_hash=6, file_reference=b"p", date=1, dc_id=2,
                sizes=[r.PhotoSize(type="a", w=160, h=160, size=10), r.PhotoSize(type="c", w=640, h=640, size=99)])


def message(msg_id, text, pinned=False, reply_to=None):
    return r.Message(id=msg_id, peer_id=r.PeerChannel(channel_id=1234567890), date=DATE, message=text,
                     from_id=r.PeerUser(user_id=7), pinned=pinned,
                     reply_to=r.MessageReplyHeader(reply_to_msg_id=reply_to) if reply_to else None)


def link(url, admin_id=7, **kw):
    return r.ChatInviteExported(link=url, admin_id=admin_id, date=DATE, **kw)


def topic(topic_id, title, from_id, **kw):
    return r.ForumTopic(id=topic_id, date=DATE, peer=r.PeerChannel(channel_id=1234567890), title=title,
                        icon_color=0x6FB9F0, top_message=3, read_inbox_max_id=4, read_outbox_max_id=5,
                        unread_count=6, unread_mentions_count=7, unread_reactions_count=8,
                        unread_poll_votes_count=9, from_id=from_id, notify_settings=r.PeerNotifySettings(), **kw)


def event(event_id, action, user_id=7):
    return r.ChannelAdminLogEvent(id=event_id, date=DATE + event_id, user_id=user_id, action=action)


def results(*events, users=(ALICE, BOB, GONE), chats=(CHANNEL, NEWS, BLOG)):
    return r.channels.AdminLogResults(events=list(events), chats=list(chats), users=list(users))


ALL = [
    event(101, r.ChannelAdminLogEventActionChangeAbout(prev_value="old", new_value="new")),
    event(102, r.ChannelAdminLogEventActionChangeHistoryTTL(prev_value=0, new_value=86400), user_id=8),
    event(103, r.ChannelAdminLogEventActionChangeLinkedChat(prev_value=555, new_value=556)),
    event(104, r.ChannelAdminLogEventActionChangePhoto(prev_photo=r.PhotoEmpty(id=1), new_photo=PHOTO)),
    event(105, r.ChannelAdminLogEventActionChangeTitle(prev_value="A", new_value="B")),
    event(106, r.ChannelAdminLogEventActionChangeUsername(prev_value="", new_value="grp")),
    event(107, r.ChannelAdminLogEventActionDefaultBannedRights(
        prev_banned_rights=r.ChatBannedRights(until_date=0, send_polls=True),
        new_banned_rights=r.ChatBannedRights(until_date=0, send_messages=True, send_plain=True))),
    event(108, r.ChannelAdminLogEventActionDeleteMessage(message=message(10, "gone"))),
    event(109, r.ChannelAdminLogEventActionEditMessage(prev_message=message(11, "before"),
                                                       new_message=message(11, "after"))),
    event(110, r.ChannelAdminLogEventActionParticipantInvite(
        participant=r.ChannelParticipant(user_id=9, date=DATE))),
    event(111, r.ChannelAdminLogEventActionParticipantToggleAdmin(
        prev_participant=r.ChannelParticipant(user_id=9, date=DATE),
        new_participant=r.ChannelParticipantAdmin(user_id=9, promoted_by=7, date=DATE, rank="mod",
                                                  admin_rights=r.ChatAdminRights(pin_messages=True)))),
    event(112, r.ChannelAdminLogEventActionParticipantToggleBan(
        prev_participant=r.ChannelParticipant(user_id=9, date=DATE),
        new_participant=r.ChannelParticipantBanned(peer=r.PeerUser(user_id=9), kicked_by=7, date=DATE,
                                                   banned_rights=r.ChatBannedRights(until_date=0,
                                                                                    view_messages=True)))),
    event(113, r.ChannelAdminLogEventActionStopPoll(message=message(12, "poll"))),
    event(114, r.ChannelAdminLogEventActionParticipantJoin(), user_id=9),
    event(115, r.ChannelAdminLogEventActionParticipantLeave(), user_id=13),
    event(116, r.ChannelAdminLogEventActionToggleInvites(new_value=True)),
    event(117, r.ChannelAdminLogEventActionTogglePreHistoryHidden(new_value=False)),
    event(118, r.ChannelAdminLogEventActionToggleSignatures(new_value=True)),
    event(119, r.ChannelAdminLogEventActionToggleSlowMode(prev_value=0, new_value=30)),
    event(120, r.ChannelAdminLogEventActionUpdatePinned(message=message(13, "pin", pinned=True))),
    event(121, r.ChannelAdminLogEventActionUpdatePinned(message=message(14, "unpin"))),
    event(122, r.ChannelAdminLogEventActionExportedInviteEdit(
        prev_invite=link("https://t.me/+a"), new_invite=link("https://t.me/+a", title="Ads", usage_limit=5))),
    event(123, r.ChannelAdminLogEventActionExportedInviteRevoke(invite=link("https://t.me/+b", revoked=True))),
    event(124, r.ChannelAdminLogEventActionExportedInviteDelete(invite=link("https://t.me/+c", admin_id=9))),
    event(125, r.ChannelAdminLogEventActionCreateTopic(topic=topic(
        2, "Talk", r.PeerUser(user_id=7), my=True, pinned=True, icon_emoji_id=77,
        draft=r.DraftMessage(message="draft", date=DATE)))),
    event(126, r.ChannelAdminLogEventActionEditTopic(
        prev_topic=topic(2, "Talk", r.PeerUser(user_id=7)),
        new_topic=topic(2, "Chat", r.PeerChannel(channel_id=555), closed=True, short=True))),
    event(127, r.ChannelAdminLogEventActionDeleteTopic(topic=r.ForumTopicDeleted(id=2))),
    event(128, r.ChannelAdminLogEventActionParticipantEditRank(user_id=9, prev_rank="", new_rank="boss")),
    event(129, r.ChannelAdminLogEventActionParticipantEditRank(user_id=99, prev_rank="x", new_rank="")),
    event(130, r.ChannelAdminLogEventActionChangeStickerSet(prev_stickerset=r.InputStickerSetEmpty(),
                                                            new_stickerset=r.InputStickerSetEmpty())),
]


def ts(dt):
    return None if dt is None else int(dt.timestamp())


def user(u):
    return None if u is None else [u.id, u.first_name]


def described_message(m):
    return [m.id, m.chat.id, m.text, m.from_user.id if m.from_user else None,
            m.reply_to_message.text if m.reply_to_message else None]


def described_member(m):
    return [m.status.name, m.user.id if m.user else None, m.custom_title,
            m.privileges.can_pin_messages if m.privileges else None,
            m.permissions.can_send_messages if m.permissions else None]


def described_link(i):
    return [i.invite_link, i.creator.id if i.creator else None, i.name, i.is_revoked, i.member_limit]


def described_topic(t):
    if isinstance(t, types.ForumTopicDeleted):
        return {"deleted": t.id}
    peer = t.from_id
    from_id = ["user", peer.user_id] if isinstance(peer, types.PeerUser) else ["channel", peer.channel_id]
    return {"id": t.id, "date": t.date, "title": t.title, "icon_color": t.icon_color,
            "top_message": t.top_message, "read_inbox_max_id": t.read_inbox_max_id,
            "read_outbox_max_id": t.read_outbox_max_id, "unread_count": t.unread_count,
            "unread_mentions_count": t.unread_mentions_count,
            "unread_reactions_count": t.unread_reactions_count, "from_id": from_id, "my": t.my,
            "closed": t.closed, "pinned": t.pinned, "short": t.short, "icon_emoji_id": t.icon_emoji_id,
            "unread_poll_votes_count": t.unread_poll_votes_count,
            "draft": t.draft.text if t.draft else None}


DESCRIBE = {
    "user": user, "member_tag_user": user,
    "old_linked_chat": lambda c: [c.id, c.title], "new_linked_chat": lambda c: [c.id, c.title],
    "old_photo": lambda p: [p.file_id, p.width], "new_photo": lambda p: [p.file_id, p.width],
    "old_chat_permissions": lambda p: [p.can_send_messages, p.can_send_polls],
    "new_chat_permissions": lambda p: [p.can_send_messages, p.can_send_polls],
    **{k: described_message for k in ("deleted_message", "old_message", "new_message", "stopped_poll",
                                       "pinned_message", "unpinned_message")},
    **{k: described_member for k in ("invited_member", "old_administrator_privileges",
                                      "new_administrator_privileges", "old_member_permissions",
                                      "new_member_permissions")},
    **{k: described_link for k in ("old_invite_link", "new_invite_link", "revoked_invite_link",
                                    "deleted_invite_link")},
    **{k: described_topic for k in ("created_forum_topic", "old_forum_topic", "new_forum_topic",
                                     "deleted_forum_topic")},
}
PLAIN = ["old_description", "new_description", "old_history_ttl", "new_history_ttl", "old_title", "new_title",
         "old_username", "new_username", "invites_enabled", "history_hidden", "signatures_enabled",
         "old_slow_mode", "new_slow_mode", "old_member_tag", "new_member_tag"]


def described(e):
    out = {"id": e.id, "date": ts(e.date),
           "action": e.action.name if isinstance(e.action, enums.ChatEventAction) else e.action}
    for name, describe in DESCRIBE.items():
        value = getattr(e, name)
        if value is not None:
            out[name] = describe(value)
    for name in PLAIN:
        value = getattr(e, name)
        if value is not None:
            out[name] = value
    if e.user is None:
        out["user"] = None
    return out


async def main():
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    await client.storage.open()
    await client.storage.dc_id(2)
    await client.storage.user_id(ME_ID)
    await client.storage.is_bot(False)
    client.me = types.User(id=ME_ID, first_name="Me")
    captured, answers, queue = [], [], []

    async def resolve_peer(peer_id):
        if peer_id == SUPERGROUP:
            return r.InputPeerChannel(channel_id=1234567890, access_hash=99)
        return r.InputPeerUser(user_id=peer_id, access_hash=7 * peer_id)

    async def invoke(query, *args, **kwargs):
        captured.append(query)
        assert queue, query
        answer = queue.pop(0)
        answers.append(answer.write().hex())
        return TLObject.read(BytesIO(answer.write()))

    client.resolve_peer = resolve_peer
    client.invoke = invoke
    log = client.get_chat_event_log
    page = [event(50, r.ChannelAdminLogEventActionParticipantJoin()),
            event(40, r.ChannelAdminLogEventActionParticipantLeave(), user_id=9)]
    every = types.ChatEventFilter(
        new_restrictions=True, new_privileges=True, new_members=True, chat_info=True, chat_settings=True,
        invite_links=True, deleted_messages=True, edited_messages=True, pinned_messages=True,
        leaving_members=True, video_chats=True, member_tags=True)

    cases = [
        ("every action", lambda: log(SUPERGROUP), [results(*ALL), results()]),
        ("pages", lambda: log(SUPERGROUP, query="q", offset_id=77, limit=150,
                              filters=types.ChatEventFilter(new_members=True, member_tags=True), user_ids=[7, 9]),
         [results(*page), results(event(30, r.ChannelAdminLogEventActionParticipantJoin())), results()]),
        ("limit", lambda: log(SUPERGROUP, limit=2),
         [results(*page, event(30, r.ChannelAdminLogEventActionParticipantJoin()))]),
        ("negative limit", lambda: log(SUPERGROUP, limit=-1), [results(*page)]),
        ("every filter", lambda: log(SUPERGROUP, filters=every, user_ids=[]), [results()]),
        ("no filter", lambda: log(SUPERGROUP, filters=types.ChatEventFilter()), [results()]),
        ("over a hundred", lambda: log(SUPERGROUP),
         [results(*[event(1000 - i, r.ChannelAdminLogEventActionParticipantJoin()) for i in range(100)]),
          results(event(5, r.ChannelAdminLogEventActionParticipantLeave())), results()]),
        ("some filters", lambda: log(SUPERGROUP, filters=types.ChatEventFilter(
            chat_info=True, new_restrictions=True, pinned_messages=True, leaving_members=True,
            invite_links=True)), [results()]),
        ("replied message", lambda: log(SUPERGROUP, limit=1),
         [results(event(60, r.ChannelAdminLogEventActionDeleteMessage(message=message(20, "answer", reply_to=19)))),
          r.messages.ChannelMessages(pts=1, count=1, messages=[message(19, "question")], topics=[], chats=[CHANNEL],
                                     users=[ALICE])]),
        ("missing users", lambda: log(SUPERGROUP, limit=2), [results(*page, users=())]),
    ]

    out = []
    for name, call, answer_queue in cases:
        captured.clear()
        answers.clear()
        queue[:] = answer_queue
        events = [described(e) async for e in call()]
        assert not queue, name
        out.append({"case": name, "events": events, "requests": [q.write().hex() for q in captured],
                    "answers": list(answers)})

    OUT.write_text(json.dumps({"cases": out}, indent=1, ensure_ascii=False) + "\n")
    print(f"{len(out)} cases -> {OUT}")


if __name__ == "__main__":
    asyncio.run(main())
