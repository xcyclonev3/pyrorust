#!/usr/bin/env python3
"""Golden chats: pyrofork's Chat._parse_user_chat / _parse_chat (its
_parse_chat_chat, _parse_channel_chat and _parse_community_chat) on raw users,
groups, channels and communities, with every field they set. pyrofork's
`None` for a flag it didn't find is written as false, and its `None` for no
usernames or restrictions as an empty list.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_chat_vectors.py
"""
import json
from io import BytesIO
from pathlib import Path

from pyrogram import raw
from pyrogram.raw.core import TLObject
from pyrogram.types import Chat

OUT = Path(__file__).resolve().parent / "pyrofork_chats.json"
DATE = 1_700_000_000

RIGHTS = raw.types.ChatBannedRights(until_date=0, send_messages=True, pin_messages=True)
REASONS = [raw.types.RestrictionReason(platform="ios", reason="porn", text="No."),
           raw.types.RestrictionReason(platform="all", reason="spam", text="Spam.")]


def chat_photo(**kwargs):
    return raw.types.ChatPhoto(photo_id=5555, dc_id=2, **kwargs)


USERS = [
    ("user", raw.types.User(
        id=7, access_hash=49, first_name="Alice", last_name="A", username="alice", verified=True,
        restricted=True, scam=True, fake=True, support=True, restriction_reason=REASONS,
        photo=raw.types.UserProfilePhoto(photo_id=4444, dc_id=4, has_video=True, personal=True,
                                         stripped_thumb=b"\x01\x02\x03"),
        color=raw.types.PeerColor(color=3, background_emoji_id=55),
        profile_color=raw.types.PeerColor(color=0, background_emoji_id=66),
        linked_community_id=77)),
    ("bot", raw.types.User(
        id=8, access_hash=56, first_name="Bot", bot=True, bot_info_version=1,
        photo=raw.types.UserProfilePhotoEmpty(),
        color=raw.types.PeerColorCollectible(collectible_id=1, gift_emoji_id=2, background_emoji_id=3,
                                             accent_color=4, colors=[5]),
        profile_color=raw.types.PeerColor(color=12))),
    ("user bare", raw.types.User(id=9)),
    ("user unknown color", raw.types.User(id=10, access_hash=70, color=raw.types.PeerColor(color=40))),
    ("user empty", raw.types.UserEmpty(id=11)),
]

CHATS = [
    ("group", raw.types.Chat(
        id=300, title="Group", photo=chat_photo(stripped_thumb=b"\x09"), participants_count=3, date=DATE,
        version=1, creator=True, noforwards=True, default_banned_rights=RIGHTS)),
    ("group bare", raw.types.Chat(
        id=301, title="Bare", photo=raw.types.ChatPhotoEmpty(), participants_count=0, date=DATE, version=1)),
    ("group forbidden", raw.types.ChatForbidden(id=302, title="Gone")),
    ("group empty", raw.types.ChatEmpty(id=303)),
    ("supergroup", raw.types.Channel(
        id=400, access_hash=4, title="Super", photo=chat_photo(has_video=True), date=DATE, megagroup=True,
        verified=True, restricted=True, creator=True, scam=True, fake=True, join_request=True,
        join_to_send=True, slowmode_enabled=True, noforwards=True, username="old",
        usernames=[raw.types.Username(username="extra", active=True, deletable=True),
                   raw.types.Username(username="main", editable=True, active=True),
                   raw.types.Username(username="gone", expired=True)],
        restriction_reason=REASONS, default_banned_rights=RIGHTS, participants_count=42,
        color=raw.types.PeerColor(color=21), subscription_until_date=DATE + 9,
        linked_community_id=78)),
    ("channel usernames", raw.types.Channel(
        id=401, access_hash=5, title="News", photo=raw.types.ChatPhotoEmpty(), date=DATE, broadcast=True,
        usernames=[raw.types.Username(username="first", active=True),
                   raw.types.Username(username="second")])),
    ("forum", raw.types.Channel(
        id=402, access_hash=6, title="Forum", photo=raw.types.ChatPhotoEmpty(), date=DATE, megagroup=True,
        forum=True)),
    ("monoforum", raw.types.Channel(
        id=403, access_hash=7, title="DMs", photo=raw.types.ChatPhotoEmpty(), date=DATE, monoforum=True,
        broadcast=True)),
    ("channel min", raw.types.Channel(
        id=404, title="Min", photo=raw.types.ChatPhotoEmpty(), date=DATE, min=True, megagroup=True)),
    ("channel group", raw.types.Channel(
        id=405, access_hash=8, title="Neither", photo=raw.types.ChatPhotoEmpty(), date=DATE)),
    ("channel forbidden", raw.types.ChannelForbidden(id=406, access_hash=9, title="Banned", broadcast=True)),
    ("channel forbidden monoforum", raw.types.ChannelForbidden(
        id=407, access_hash=9, title="Banned DMs", monoforum=True, megagroup=True)),
    ("community", raw.types.Community(
        id=500, access_hash=10, title="Club", photo=chat_photo(), date=DATE, creator=True,
        collapsed_in_dialogs=True, default_banned_rights=RIGHTS)),
    ("community forbidden", raw.types.CommunityForbidden(id=501, title="Closed")),
]


def color(c):
    if c is None:
        return None
    return [c.color.value if c.color is not None else None, c.background_emoji_id]


def described(chat):
    if chat is None:
        return None
    photo = chat.photo
    return {
        "id": chat.id, "type": chat.type.name,
        "flags": [bool(getattr(chat, f)) for f in (
            "is_verified", "is_restricted", "is_creator", "is_scam", "is_fake", "is_support",
            "is_join_request", "is_join_to_send", "is_slowmode_enabled", "is_collapsed",
            "has_protected_content")],
        "title": chat.title, "username": chat.username,
        "usernames": [[u.username, u.editable, u.active, u.deletable, u.expired]
                      for u in chat.usernames or []],
        "first_name": chat.first_name, "last_name": chat.last_name,
        "photo": photo and [photo.small_file_id, photo.small_photo_unique_id, photo.big_file_id,
                            photo.big_photo_unique_id, photo.has_animation, photo.is_personal,
                            photo.minithumbnail.data.hex() if photo.minithumbnail else None],
        "dc_id": chat.dc_id, "members_count": chat.members_count,
        "join_requests_count": chat.join_requests_count,
        "restrictions": [[r.platform, r.reason, r.text] for r in chat.restrictions or []],
        "permissions": chat.permissions and [chat.permissions.can_send_messages,
                                             chat.permissions.can_pin_messages,
                                             chat.permissions.can_change_info],
        "reply_color": color(chat.reply_color), "profile_color": color(chat.profile_color),
        "subscription_until_date": int(chat.subscription_until_date.timestamp())
        if chat.subscription_until_date else None,
        "community_id": chat.community_id,
    }


def read(obj):
    """The object as pyrofork reads it (absent vectors become empty lists)."""
    return TLObject.read(BytesIO(obj.write()))


def main():
    data = []
    for name, user in USERS:
        try:
            parsed = described(Chat._parse_user_chat(None, read(user)))
        except ValueError:
            parsed = "ValueError"
        data.append({"case": name, "user": user.write().hex(), "chat": parsed})
    for name, chat in CHATS:
        parsed = None if isinstance(chat, raw.types.ChatEmpty) else described(Chat._parse_chat(None, read(chat)))
        data.append({"case": name, "raw": chat.write().hex(), "chat": parsed})
    OUT.write_text(json.dumps(data, indent=1) + "\n")


main()
