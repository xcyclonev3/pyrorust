#!/usr/bin/env python3
"""Golden Message fields of pyrofork's types.Message._parse beyond those of
gen_message_vectors.py: the simple service payloads (members, titles, chat
creations and migrations, markers) and the reply, sender tag, summary
language, effect and guest caller fields of messages. Every MessageAction
constructor of the golden TL vectors, then targeted cases; users by id (a
user without its data has only its id), the guest caller as ["user", id] or
["chat", id].

    .venv/bin/python crates/pyrorust/tests/vectors/gen_message_field_vectors.py
"""
import asyncio
import gzip
import json
import logging
import pathlib
from io import BytesIO

import pyrogram
from pyrogram import raw, types
from pyrogram.raw.core import TLObject

logging.disable(logging.CRITICAL)

HERE = pathlib.Path(__file__).resolve().parent
OUT = HERE / "pyrofork_message_fields.json"
GOLDEN = HERE.parents[2] / "pyrorust-tl/tests/vectors/pyrofork_combinators.txt.gz"
golden = {}
for line in gzip.open(GOLDEN, "rt"):
    name, mode, data = line.split()
    golden[(name, mode)] = bytes.fromhex(data)

r = raw.types
RAW_USER = r.User(id=7, access_hash=2, first_name="A", username="a7")
DELETED = r.UserEmpty(id=13)
CHANNEL = r.Channel(id=400, access_hash=4, title="Chan", photo=r.ChatPhotoEmpty(), date=1, broadcast=True)
PEER = r.PeerUser(user_id=7)

FIELDS = ("new_chat_members", "chat_join_type", "chat_joined_by_request", "left_chat_member", "new_chat_title",
          "delete_chat_photo", "migrate_to_chat_id", "migrate_from_chat_id", "group_chat_created",
          "channel_chat_created", "boosts_applied", "contact_registered", "screenshot_taken", "paid_messages_waived",
          "general_topic_hidden", "general_topic_unhidden", "forum_topic_closed", "forum_topic_reopened",
          "video_chat_started", "chat_removed_from_community", "sender_tag", "summary_language_code", "effect_id",
          "reply_to_story_id", "reply_to_story_user_id", "reply_to_story_chat_id", "reply_to_chat_id",
          "reply_to_poll_option_data", "guest_bot_caller", "reply_to_message_id")


def read(data):
    return TLObject.read(BytesIO(data))


def describe(value):
    if value is None:
        return None
    if isinstance(value, types.User):
        return value.id
    if isinstance(value, types.Chat):
        return ["chat", value.id]
    if isinstance(value, list):
        return [describe(v) for v in value]
    if isinstance(value, bytes):
        return value.hex()
    if hasattr(value, "name") and hasattr(value, "value"):
        return value.name
    if isinstance(value, (bool, int, str)):
        return value
    # The marker objects (ChatJoinedByRequest(), ScreenshotTaken(), ...)
    return True


def parse(message, chats=(CHANNEL,)):
    data = message.write()
    out = {"raw": data.hex()}
    client = pyrogram.Client("vectors", api_id=1, api_hash="x", in_memory=True)
    client.me = None
    users = {u.id: read(u.write()) for u in (RAW_USER, DELETED)}
    try:
        parsed = asyncio.run(types.Message._parse(
            client, read(data), users, {c.id: read(c.write()) for c in chats}, replies=0
        ))
    except Exception as e:  # pyrofork fails on this input
        out["error"] = type(e).__name__
        return out
    fields = {}
    for name in FIELDS:
        value = getattr(parsed, name, None)
        if name == "guest_bot_caller" and isinstance(value, types.User):
            value = ["user", value.id]
        else:
            value = describe(value)
        if value is not None and value is not False:
            fields[name] = value
    out["fields"] = fields
    return out


cases = []


def emit(case, message, **kw):
    row = {"case": case}
    row.update(parse(message, **kw))
    cases.append(row)


def service(action, **kw):
    return r.MessageService(id=1, peer_id=kw.pop("peer_id", PEER), from_id=kw.pop("from_id", PEER), date=1,
                            action=action, **kw)


def plain(**kw):
    return r.Message(id=1, peer_id=kw.pop("peer_id", PEER), from_id=PEER, date=1, message="body", **kw)


for (name, mode), data in sorted(golden.items()):
    if name.startswith("types.messageAction") and mode in ("set", "unset"):
        emit(f"{name} {mode}", service(read(data)))

emit("add users", service(r.MessageActionChatAddUser(users=[7, 13, 99])))
emit("joined by link", service(r.MessageActionChatJoinedByLink(inviter_id=1)))
emit("joined by link of an unknown user", service(r.MessageActionChatJoinedByLink(inviter_id=1),
                                                  from_id=r.PeerUser(user_id=99)))
emit("joined by link without sender", service(r.MessageActionChatJoinedByLink(inviter_id=1), from_id=None))
emit("joined by request", service(r.MessageActionChatJoinedByRequest()))
emit("joined via community", service(r.MessageActionChatJoinedViaCommunity(community_id=5)))
emit("joined via community without sender", service(r.MessageActionChatJoinedViaCommunity(community_id=5),
                                                     from_id=r.PeerChannel(channel_id=400),
                                                     peer_id=r.PeerChannel(channel_id=400)))
emit("left", service(r.MessageActionChatDeleteUser(user_id=99)))
emit("left deleted", service(r.MessageActionChatDeleteUser(user_id=13)))
emit("migrate to", service(r.MessageActionChatMigrateTo(channel_id=400)))
emit("migrate from", service(r.MessageActionChannelMigrateFrom(title="old", chat_id=12)))
emit("migrate to zero", service(r.MessageActionChatMigrateTo(channel_id=0)))
emit("migrate from zero", service(r.MessageActionChannelMigrateFrom(title="old", chat_id=0)))
emit("boost", service(r.MessageActionBoostApply(boosts=3)))
emit("topic hidden", service(r.MessageActionTopicEdit(hidden=True)))
emit("topic unhidden", service(r.MessageActionTopicEdit(hidden=False)))
emit("topic closed", service(r.MessageActionTopicEdit(closed=True)))
emit("topic reopened", service(r.MessageActionTopicEdit(closed=False)))
emit("topic edited", service(r.MessageActionTopicEdit(title="t", closed=True)))
emit("group call started", service(r.MessageActionGroupCall(call=r.InputGroupCall(id=1, access_hash=2))))
emit("group call ended", service(r.MessageActionGroupCall(call=r.InputGroupCall(id=1, access_hash=2), duration=5)))
emit("community added", service(r.MessageActionChangeCommunity(community_id=5)))
emit("community removed", service(r.MessageActionChangeCommunity()))
emit("service reply", service(r.MessageActionPinMessage(),
                              reply_to=r.MessageReplyHeader(reply_to_msg_id=4, poll_option=b"\x01",
                                                            reply_to_peer_id=r.PeerChannel(channel_id=400))))

emit("tag and summary", plain(from_rank="Designer", summary_from_language="en"))
emit("effect", plain(effect=5_000_000_000_123))
emit("story reply user", plain(reply_to=r.MessageReplyStoryHeader(peer=r.PeerUser(user_id=7), story_id=3)))
emit("story reply group", plain(reply_to=r.MessageReplyStoryHeader(peer=r.PeerChat(chat_id=12), story_id=4)))
emit("story reply channel", plain(reply_to=r.MessageReplyStoryHeader(peer=r.PeerChannel(channel_id=400),
                                                                     story_id=5)))
emit("reply in another chat", plain(reply_to=r.MessageReplyHeader(
    reply_to_msg_id=4, reply_to_peer_id=r.PeerChannel(channel_id=400))))
emit("reply in another user chat", plain(reply_to=r.MessageReplyHeader(
    reply_to_msg_id=4, reply_to_peer_id=r.PeerUser(user_id=8))))
emit("reply in the same chat", plain(reply_to=r.MessageReplyHeader(
    reply_to_msg_id=4, reply_to_peer_id=r.PeerUser(user_id=7))))
emit("channel reply in the same chat", plain(peer_id=r.PeerChannel(channel_id=400), reply_to=r.MessageReplyHeader(
    reply_to_msg_id=4, reply_to_peer_id=r.PeerChannel(channel_id=400))))
emit("reply to a poll option", plain(reply_to=r.MessageReplyHeader(reply_to_msg_id=4, poll_option=b"\x00\x02")))
emit("reply to a poll option in a topic", plain(reply_to=r.MessageReplyHeader(
    reply_to_msg_id=4, forum_topic=True, reply_to_top_id=2, poll_option=b"\x03")))
emit("guest caller user", plain(guestchat_via_from=r.PeerUser(user_id=7)))
emit("guest caller unknown user", plain(guestchat_via_from=r.PeerUser(user_id=99)))
emit("guest caller channel", plain(guestchat_via_from=r.PeerChannel(channel_id=400)))
emit("guest caller unknown channel", plain(guestchat_via_from=r.PeerChannel(channel_id=401)))

OUT.write_text(json.dumps({"users": [u.write().hex() for u in (RAW_USER, DELETED)], "chats": [CHANNEL.write().hex()],
                           "cases": cases}, indent=0, sort_keys=True) + "\n")
print(f"{len(cases)} cases -> {OUT}")
