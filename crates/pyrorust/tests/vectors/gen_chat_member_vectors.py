#!/usr/bin/env python3
"""Golden parses of pyrofork's ChatMemberUpdated._parse (updateChatParticipant,
updateChannelParticipant, updateBotStopped) and ChatJoinRequest._parse
(updateBotChatInviteRequester): each raw update, its users and chats, and the
fields pyrofork gives (ChatMember, ChatPermissions, ChatPrivileges and
ChatInviteLink included). The Rust test parses the same bytes with
Update::parse.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_chat_member_vectors.py
"""
import json
from io import BytesIO
from pathlib import Path

import pyrogram
from pyrogram import raw, types
from pyrogram.raw.core import TLObject

OUT = Path(__file__).resolve().parent / "pyrofork_chat_members.json"

DATE = 1_700_000_000
ALICE = raw.types.User(id=7, access_hash=49, first_name="Alice", username="alice")
BOB = raw.types.User(id=8, access_hash=56, first_name="Bob")
ROBOT = raw.types.User(id=9, access_hash=63, first_name="Robot", username="robot_bot", bot=True,
                      bot_info_version=1)
GROUP = raw.types.Chat(id=300, title="Group", photo=raw.types.ChatPhotoEmpty(),
                       participants_count=3, date=DATE, version=1)
SUPERGROUP = raw.types.Channel(id=400, access_hash=4, title="Super", username="super",
                               photo=raw.types.ChatPhotoEmpty(), date=DATE, megagroup=True)
CHANNEL = raw.types.Channel(id=500, access_hash=5, title="News",
                            photo=raw.types.ChatPhotoEmpty(), date=DATE, broadcast=True)

PERMISSIONS = [
    "all_perms", "can_send_messages", "can_send_media_messages", "can_add_web_page_previews",
    "can_send_polls", "can_change_info", "can_invite_users", "can_pin_messages",
    "can_manage_topics", "can_send_audios", "can_send_docs", "can_send_games", "can_send_gifs",
    "can_send_inline", "can_send_photos", "can_send_plain", "can_send_roundvideos",
    "can_send_stickers", "can_send_videos", "can_send_voices", "can_react_to_messages",
    "can_edit_tag", "can_edit_chat_list",
]
PRIVILEGES = [
    "can_manage_chat", "can_delete_messages", "can_manage_video_chats", "can_restrict_members",
    "can_promote_members", "can_change_info", "can_post_messages", "can_edit_messages",
    "can_invite_users", "can_pin_messages", "can_manage_topics", "can_post_stories",
    "can_edit_stories", "can_delete_stories", "is_anonymous", "can_manage_direct_messages",
    "can_manage_tags", "can_send_welcome_messages", "can_edit_chat_list",
]
BANNED_FLAGS = [
    "view_messages", "send_messages", "send_media", "send_stickers", "send_gifs", "send_games",
    "send_inline", "embed_links", "send_polls", "change_info", "invite_users", "pin_messages",
    "manage_topics", "send_photos", "send_videos", "send_roundvideos", "send_audios",
    "send_voices", "send_docs", "send_plain", "edit_rank", "send_reactions", "manage_linked_peers",
]
ADMIN_FLAGS = [
    "change_info", "post_messages", "edit_messages", "delete_messages", "ban_users",
    "invite_users", "pin_messages", "add_admins", "anonymous", "manage_call", "other",
    "manage_topics", "post_stories", "edit_stories", "delete_stories", "manage_direct_messages",
    "manage_ranks", "manage_welcome_messages", "manage_linked_peers",
]


def wire(obj):
    return TLObject.read(BytesIO(obj.write()))


def ts(dt):
    return None if dt is None else int(dt.timestamp())


def user(u):
    return None if u is None else {"id": u.id, "first_name": u.first_name, "username": u.username}


def chat(c):
    return None if c is None else {"id": c.id, "type": c.type.name, "title": c.title,
                                   "username": c.username, "first_name": c.first_name}


def fields(obj, names):
    return None if obj is None else {n: getattr(obj, n) for n in names}


def member(m):
    if m is None:
        return None
    return {
        "status": m.status.name, "user": user(m.user), "chat": chat(m.chat),
        "custom_title": m.custom_title, "until_date": ts(m.until_date),
        "joined_date": ts(m.joined_date), "invited_by": user(m.invited_by),
        "promoted_by": user(m.promoted_by), "restricted_by": user(m.restricted_by),
        "is_member": m.is_member, "can_be_edited": m.can_be_edited,
        "permissions": fields(m.permissions, PERMISSIONS),
        "privileges": fields(m.privileges, PRIVILEGES),
        "subscription_until_date": ts(m.subscription_until_date),
    }


def link(i):
    if i is None:
        return None
    return {
        "invite_link": i.invite_link, "date": ts(i.date), "is_primary": i.is_primary,
        "is_revoked": i.is_revoked, "creator": user(i.creator), "name": i.name,
        "creates_join_request": i.creates_join_request, "start_date": ts(i.start_date),
        "expire_date": ts(i.expire_date), "member_limit": i.member_limit,
        "member_count": i.member_count, "pending_join_request_count": i.pending_join_request_count,
        "subscription_expired": i.subscription_expired,
        "subscription_period": i.subscription_period, "subscription_price": i.subscription_price,
    }


def banned(*denied, until_date=0):
    return raw.types.ChatBannedRights(until_date=until_date, **{f: True for f in denied})


def admin(*granted):
    return raw.types.ChatAdminRights(**{f: True for f in granted})


client = pyrogram.Client("vectors", api_id=1, api_hash="x", in_memory=True)
cases = []


def add(name, update, users=(ALICE, BOB), chats=()):
    u = {x.id: wire(x) for x in users}
    c = {x.id: wire(x) for x in chats}
    entry = {"case": name, "update": update.write().hex(),
             "users": [x.write().hex() for x in users], "chats": [x.write().hex() for x in chats]}
    if isinstance(update, raw.types.UpdateBotChatInviteRequester):
        p = types.ChatJoinRequest._parse(client, wire(update), u, c)
        entry.update(kind="join_request", chat=chat(p.chat), from_user=user(p.from_user),
                     date=ts(p.date), bio=p.bio, invite_link=link(p.invite_link),
                     query_id=p.query_id)
    else:
        p = types.ChatMemberUpdated._parse(client, wire(update), u, c)
        entry.update(kind="member_updated", chat=chat(p.chat), from_user=user(p.from_user),
                     date=ts(p.date), old_chat_member=member(p.old_chat_member),
                     new_chat_member=member(p.new_chat_member), invite_link=link(p.invite_link),
                     via_join_request=p.via_join_request,
                     via_chat_folder_invite_link=p.via_chat_folder_invite_link)
    cases.append(entry)


def in_group(new=None, prev=None, invite=None, actor=8, **kw):
    return raw.types.UpdateChatParticipant(chat_id=300, date=DATE, actor_id=actor, user_id=7,
                                           qts=1, prev_participant=prev, new_participant=new,
                                           invite=invite, **kw)


def in_channel(new=None, prev=None, invite=None, channel=400, actor=8, **kw):
    return raw.types.UpdateChannelParticipant(channel_id=channel, date=DATE, actor_id=actor,
                                              user_id=7, qts=1, prev_participant=prev,
                                              new_participant=new, invite=invite, **kw)


FULL_LINK = raw.types.ChatInviteExported(
    link="https://t.me/+full", admin_id=8, date=DATE, revoked=True, permanent=True,
    request_needed=True, start_date=DATE + 1, expire_date=DATE + 2, usage_limit=10, usage=4,
    requested=2, subscription_expired=1, title="Friends",
    subscription_pricing=raw.types.StarsSubscriptionPricing(period=2592000, amount=25))
PLAIN_LINK = raw.types.ChatInviteExported(link="https://t.me/+plain", admin_id=7, date=DATE,
                                          start_date=0)

GROUP_CHATS = (GROUP,)
SUPER_CHATS = (SUPERGROUP,)

add("group joined by link", in_group(
    new=raw.types.ChatParticipant(user_id=7, inviter_id=8, date=DATE + 5), invite=FULL_LINK),
    chats=GROUP_CHATS)
add("group promoted", in_group(
    prev=raw.types.ChatParticipant(user_id=7, inviter_id=8, date=DATE + 5),
    new=raw.types.ChatParticipantAdmin(user_id=7, inviter_id=8, date=DATE + 6, rank="mod")),
    chats=GROUP_CHATS)
add("group creator by join request", in_group(
    new=raw.types.ChatParticipantCreator(user_id=7, rank="boss"),
    invite=raw.types.ChatInvitePublicJoinRequests()), chats=GROUP_CHATS)
add("group left", in_group(
    prev=raw.types.ChatParticipant(user_id=7, inviter_id=99, date=DATE)), chats=GROUP_CHATS)
add("unknown actor", in_group(
    new=raw.types.ChatParticipant(user_id=7, inviter_id=8, date=DATE), actor=1234),
    chats=GROUP_CHATS)
add("channel member by chatlist", in_channel(
    new=raw.types.ChannelParticipant(user_id=7, date=DATE + 3, subscription_until_date=DATE + 9,
                                     rank="fan"),
    invite=PLAIN_LINK, via_chatlist=True), chats=SUPER_CHATS)
add("channel member zero dates", in_channel(
    new=raw.types.ChannelParticipant(user_id=7, date=0)), chats=SUPER_CHATS)
add("channel self", in_channel(
    new=raw.types.ChannelParticipantSelf(user_id=7, inviter_id=8, date=DATE + 3,
                                         via_request=True)), chats=SUPER_CHATS)
add("channel admin invited", in_channel(
    new=raw.types.ChannelParticipantAdmin(
        user_id=7, promoted_by=8, date=DATE + 4, inviter_id=8, can_edit=True, rank="editor",
        admin_rights=admin("change_info", "delete_messages", "other", "manage_ranks",
                           "manage_welcome_messages", "manage_linked_peers", "manage_call")),
    channel=500), chats=(CHANNEL,))
add("channel admin not invited", in_channel(
    new=raw.types.ChannelParticipantAdmin(
        user_id=7, promoted_by=8, date=DATE + 4, admin_rights=admin(
            "post_messages", "edit_messages", "ban_users", "invite_users", "pin_messages",
            "add_admins", "anonymous", "manage_topics", "post_stories", "edit_stories",
            "delete_stories", "manage_direct_messages"))), chats=SUPER_CHATS)
add("channel creator", in_channel(
    new=raw.types.ChannelParticipantCreator(user_id=7, admin_rights=admin(*ADMIN_FLAGS),
                                            rank="owner")), chats=SUPER_CHATS)
add("banned everything", in_channel(
    new=raw.types.ChannelParticipantBanned(
        peer=raw.types.PeerUser(user_id=7), kicked_by=8, date=DATE + 7, left=True,
        banned_rights=banned(*BANNED_FLAGS, until_date=DATE + 100), rank="gone")),
    chats=SUPER_CHATS)
add("restricted some", in_channel(
    prev=raw.types.ChannelParticipant(user_id=7, date=DATE),
    new=raw.types.ChannelParticipantBanned(
        peer=raw.types.PeerUser(user_id=7), kicked_by=8, date=DATE + 7,
        banned_rights=banned("send_media", "send_polls", "manage_topics", "edit_rank"))),
    chats=SUPER_CHATS)
add("restricted nothing", in_channel(
    new=raw.types.ChannelParticipantBanned(
        peer=raw.types.PeerUser(user_id=7), kicked_by=8, date=DATE + 7,
        banned_rights=banned("manage_topics", "manage_linked_peers"))), chats=SUPER_CHATS)
add("restricted counted", in_channel(
    new=raw.types.ChannelParticipantBanned(
        peer=raw.types.PeerUser(user_id=7), kicked_by=8, date=DATE + 7,
        banned_rights=banned(*[f for f in BANNED_FLAGS if f not in
                               ("view_messages", "manage_topics", "manage_linked_peers")]))),
    chats=SUPER_CHATS)
add("banned channel", in_channel(
    new=raw.types.ChannelParticipantBanned(
        peer=raw.types.PeerChannel(channel_id=500), kicked_by=8, date=DATE + 7,
        banned_rights=banned("view_messages"))), chats=(SUPERGROUP, CHANNEL))
add("left user", in_channel(
    prev=raw.types.ChannelParticipant(user_id=7, date=DATE),
    new=raw.types.ChannelParticipantLeft(peer=raw.types.PeerUser(user_id=7))), chats=SUPER_CHATS)
add("left group", in_channel(
    new=raw.types.ChannelParticipantLeft(peer=raw.types.PeerChat(chat_id=300))),
    chats=(SUPERGROUP, GROUP))
add("bot stopped", raw.types.UpdateBotStopped(user_id=7, date=DATE, stopped=True, qts=1))
add("bot restarted", raw.types.UpdateBotStopped(user_id=7, date=DATE, stopped=False, qts=1))
add("bot stopped by bot", raw.types.UpdateBotStopped(user_id=9, date=DATE, stopped=True, qts=1),
    users=(ROBOT,))
add("join request", raw.types.UpdateBotChatInviteRequester(
    peer=raw.types.PeerChannel(channel_id=400), date=DATE, user_id=7, about="hi there",
    invite=FULL_LINK, qts=1, query_id=-77), chats=SUPER_CHATS)
add("join request to group", raw.types.UpdateBotChatInviteRequester(
    peer=raw.types.PeerChat(chat_id=300), date=DATE, user_id=1234, about="",
    invite=raw.types.ChatInvitePublicJoinRequests(), qts=1), chats=GROUP_CHATS)

OUT.write_text(json.dumps(cases, indent=1) + "\n")
