#!/usr/bin/env python3
"""Golden users: pyrofork's User._parse on raw users and bots, with every
field it sets (pyrofork tests/test_feature_fields.py's bot and username
flags among them). pyrofork's `None` for no usernames or restrictions is
written as an empty list.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_user_field_vectors.py
"""
import json
from io import BytesIO
from pathlib import Path

from pyrogram import raw
from pyrogram.raw.core import TLObject
from pyrogram.types import User

OUT = Path(__file__).resolve().parent / "pyrofork_user_fields.json"

REASONS = [raw.types.RestrictionReason(platform="ios", reason="porn", text="No.")]


def name(n, editable=False, active=True):
    return raw.types.Username(username=n, editable=editable, active=active)


def bot(**kw):
    return raw.types.User(id=99, access_hash=3, first_name="Bot", bot=True, bot_info_version=1, **kw)


USERS = [
    ("user", raw.types.User(
        id=7, access_hash=49, first_name="Alice", last_name="A", username="alice", is_self=True,
        contact=True, mutual_contact=True, verified=True, restricted=True, scam=True, fake=True,
        support=True, premium=True, contact_require_premium=True, lang_code="id", phone="628",
        restriction_reason=REASONS,
        status=raw.types.UserStatusOnline(expires=1_700_000_100),
        photo=raw.types.UserProfilePhoto(photo_id=4444, dc_id=4, has_video=True, personal=True,
                                         stripped_thumb=b"\x01\x02"),
        emoji_status=raw.types.EmojiStatus(document_id=5, until=9),
        color=raw.types.PeerColor(color=3, background_emoji_id=55),
        profile_color=raw.types.PeerColor(color=2, background_emoji_id=66),
        linked_community_id=77, bot_forum_view=True, bot_guard=True)),
    ("deleted", raw.types.User(id=8, deleted=True, status=raw.types.UserStatusOffline(was_online=5))),
    ("frozen", raw.types.User(id=9, first_name="F", bot_verification_icon=123,
                              emoji_status=raw.types.EmojiStatusCollectible(
                                  collectible_id=1, document_id=2, title="T", slug="s",
                                  pattern_document_id=3, center_color=4, edge_color=5, pattern_color=6,
                                  text_color=7))),
    ("zero icon", raw.types.User(id=10, bot_verification_icon=0)),
    # pyrofork test_feature_fields test_bot_flags
    ("bot everything", bot(bot_forum_view=True, bot_forum_can_manage_topics=True, bot_can_manage_bots=True,
                           bot_guestchat=True, bot_guard=True, bot_business=True, bot_active_users=12,
                           bot_nochats=True, bot_chat_history=True, bot_inline_placeholder="Search",
                           bot_inline_geo=True, bot_has_main_app=True, bot_forum_sidebar=True)),
    ("bot forum view", bot(bot_forum_view=True)),
    ("bot manages topics only", bot(bot_forum_can_manage_topics=True)),
    ("bot empty placeholder", bot(bot_inline_placeholder="")),
    # pyrofork test_feature_fields test_username_flags
    ("usernames", bot(usernames=[
        name("main_bot", editable=True), raw.types.Username(username="second_bot", active=True, deletable=True),
        raw.types.Username(username="old_bot", expired=True)])),
    ("usernames none editable", raw.types.User(id=11, usernames=[name("first"), name("second", active=False)])),
    ("username and usernames", raw.types.User(id=12, username="plain", usernames=[name("other")])),
    ("editable second", raw.types.User(id=14, usernames=[name("other"), name("mine", editable=True)])),
    ("empty", raw.types.UserEmpty(id=13)),
]


def color(c):
    if c is None:
        return None
    return [c.color.value if c.color is not None else None, c.background_emoji_id]


def described(user):
    if user is None:
        return None
    photo, status, emoji = user.photo, user.emoji_status, user.emoji_status
    return {
        "id": user.id,
        "flags": [bool(getattr(user, f)) for f in (
            "is_self", "is_contact", "is_mutual_contact", "is_deleted", "is_bot", "is_verified",
            "is_restricted", "is_scam", "is_fake", "is_support", "is_premium", "is_frozen",
            "is_contacts_only", "is_bot_business")],
        "names": [user.first_name, user.last_name, user.username, user.language_code, user.phone_number],
        "usernames": [[u.username, u.editable, u.active, u.deletable, u.expired] for u in user.usernames or []],
        "status": [user.status.name if user.status else None,
                   int(user.last_online_date.timestamp()) if user.last_online_date else None,
                   int(user.next_offline_date.timestamp()) if user.next_offline_date else None],
        "dc_id": user.dc_id,
        "photo": photo and [photo.small_file_id, photo.small_photo_unique_id, photo.big_file_id,
                            photo.big_photo_unique_id, photo.has_animation, photo.is_personal],
        "emoji_status": emoji and [emoji.custom_emoji_id, emoji.gift_id,
                                   int(emoji.until_date.timestamp()) if emoji.until_date else None,
                                   emoji.title, emoji.name, emoji.pattern_custom_emoji_id, emoji.center_color,
                                   emoji.edge_color, emoji.pattern_color, emoji.text_color],
        "restrictions": [[r.platform, r.reason, r.text] for r in user.restrictions or []],
        "reply_color": color(user.reply_color), "profile_color": color(user.profile_color),
        "active_users": user.active_users, "frozen_icon": user.frozen_icon, "community_id": user.community_id,
        "bot": [getattr(user, f) for f in (
            "has_topics", "allows_users_to_create_topics", "can_manage_bots", "supports_guest_queries",
            "is_guard_bot", "can_join_groups", "can_read_all_group_messages", "supports_inline_queries",
            "inline_query_placeholder", "needs_inline_query_location", "has_main_web_app",
            "has_topic_sidebar")],
    }


def read(obj):
    """The object as pyrofork reads it (absent vectors become empty lists)."""
    return TLObject.read(BytesIO(obj.write()))


def main():
    data = [{"case": n, "raw": u.write().hex(), "user": described(User._parse(None, read(u)))}
            for n, u in USERS]
    OUT.write_text(json.dumps(data, indent=1) + "\n")
    print(f"{len(data)} users -> {OUT}")


if __name__ == "__main__":
    main()
