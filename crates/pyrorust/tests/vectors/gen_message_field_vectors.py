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
FORUM = r.Channel(id=402, access_hash=4, title="Forum", photo=r.ChatPhotoEmpty(), date=1, megagroup=True, forum=True)
COMMUNITY = r.Community(id=6, access_hash=6, title="Comm", photo=r.ChatPhotoEmpty(), date=1, creator=True)
PEER = r.PeerUser(user_id=7)

FIELDS = ("new_chat_members", "chat_join_type", "chat_joined_by_request", "left_chat_member", "new_chat_title",
          "delete_chat_photo", "migrate_to_chat_id", "migrate_from_chat_id", "group_chat_created",
          "channel_chat_created", "boosts_applied", "contact_registered", "screenshot_taken", "paid_messages_waived",
          "general_topic_hidden", "general_topic_unhidden", "forum_topic_closed", "forum_topic_reopened",
          "video_chat_started", "chat_removed_from_community", "sender_tag", "summary_language_code", "effect_id",
          "reply_to_story_id", "reply_to_story_user_id", "reply_to_story_chat_id", "reply_to_chat_id",
          "reply_to_poll_option_data", "guest_bot_caller", "reply_to_message_id",
          "forum_topic_created", "forum_topic_edited", "video_chat_scheduled", "video_chat_ended",
          "video_chat_members_invited", "web_app_data", "chat_theme_updated", "bot_allowed", "giveaway_launched",
          "poll_option_added", "poll_option_deleted", "chat_added_to_community", "chat_joined_from_community",
          "managed_bot_created", "chat_owner_left", "chat_owner_changed", "chat_has_protected_content_toggled",
          "chat_has_protected_content_disable_requested", "game_high_score", "quote", "chats_shared", "giveaway",
          "giveaway_result", "web_page_preview", "alternative_videos",
          "video", "external_reply", "chat_wallpaper_updated",
          "message_thread_id", "is_topic_message")
# The fields of the payload objects, in this order.
OBJECTS = {
    "ForumTopicCreated": ("id", "title", "icon_color", "custom_emoji_id"),
    "ForumTopicEdited": ("title", "icon_color", "custom_emoji_id", "is_closed", "is_hidden"),
    "VideoChatScheduled": ("start_date",),
    "VideoChatEnded": ("duration",),
    "VideoChatMembersInvited": ("users",),
    "WebAppData": ("data", "button_text"),
    "ChatTheme": ("emoticon",),
    "BotAllowed": ("attach_menu", "from_request", "domain", "app", "inviter"),
    "BotApp": ("id", "short_name", "title", "description", "photo", "document"),
    "GiveawayLaunched": ("stars",),
    "PollOption": ("text", "voter_count", "data"),
    "ManagedBotCreated": ("bot", "manager_bot"),
    "ChatOwnerLeft": ("new_owner",),
    "ChatOwnerChanged": ("new_owner",),
    "ChatHasProtectedContentToggled": ("request_message_id", "old_has_protected_content",
                                       "new_has_protected_content"),
    "ChatHasProtectedContentDisableRequested": ("is_expired",),
    "GameHighScore": ("user", "score", "position"),
    "Giveaway": ("chats", "quantity", "months", "stars", "expire_date", "new_subscribers", "additional_price",
                 "allowed_countries", "is_winners_hidden"),
    "GiveawayResult": ("chat", "giveaway_message", "quantity", "unclaimed_quantity", "winners", "months", "stars",
                       "expire_date", "new_subscribers", "is_refunded", "is_star_giveaway", "is_winners_hidden"),
    "WebPagePreview": ("webpage", "force_large_media", "force_small_media", "invert_media", "is_safe", "is_manual"),
    "WebPage": ("id", "url", "display_url", "type", "site_name", "title", "description", "audio", "document", "photo",
                "animation", "video", "embed_url", "embed_type", "embed_width", "embed_height", "duration", "author",
                "custom_emoji_id"),
    "WebPageEmpty": ("id", "url"),
    "AlternativeVideo": ("file_id", "file_unique_id", "width", "height", "codec", "duration", "file_name",
                         "mime_type", "file_size", "supports_streaming", "date", "thumbs"),
    "Thumbnail": ("file_unique_id", "width", "height"),
    "ExternalReplyInfo": ("origin", "chat", "message_id", "media", "animation", "audio", "document", "paid_media",
                          "photo", "sticker", "story", "video", "video_note", "voice", "has_media_spoiler", "contact",
                          "dice", "game", "giveaway", "giveaway_result", "invoice", "location", "poll", "venue"),
    "PaidMedia": ("stars_amount", "extended_media"),
    "Invoice": ("title", "currency", "total_amount"),
    "Game": ("id", "title"),
    "Poll": ("id", "question"),
    "Contact": ("phone_number", "first_name"),
    "Location": ("longitude", "latitude"),
    "Venue": ("title", "address"),
    "Dice": ("emoji", "value"),
    "ChatWallpaper": ("wallpaper", "is_same", "is_both"),
    "Wallpaper": ("id", "slug", "document", "is_creator", "is_default", "is_pattern", "is_dark", "settings"),
    "WallpaperSettings": ("is_blur", "is_motion", "background_color", "second_background_color",
                          "third_background_color", "fourth_background_color", "intensity", "rotation", "emoticon"),
    "TextQuote": ("text", "entities", "position", "is_manual"),
    "RequestedChats": ("button_id", "chats", "users"),
    "RequestedChat": ("chat_id", "chat_type", "name", "username", "photo"),
    "RequestedUser": ("user_id", "first_name", "last_name", "username", "photo"),
}


def read(data):
    return TLObject.read(BytesIO(data))


def describe(value):
    if value is None:
        return None
    if isinstance(value, types.User):
        return value.id
    if isinstance(value, types.Chat):
        return ["chat", value.id, value.type.name, value.title]
    if isinstance(value, types.MessageEntity):
        return [value.type.name, value.offset, value.length]
    if isinstance(value, types.MessageOrigin):
        return [type(value).__name__] + [describe(v) for k, v in vars(value).items()
                                         if not k.startswith("_") and k != "type"]
    if isinstance(value, types.Video):
        return ["Video", value.file_unique_id, value.file_name, describe(value.cover), value.start_timestamp]
    if isinstance(value, (types.Sticker, types.VideoNote, types.Voice)):
        return [type(value).__name__, value.file_unique_id]
    if isinstance(value, (types.Audio, types.Animation)):
        return [type(value).__name__, value.file_unique_id, value.file_name]
    if isinstance(value, types.Photo):
        return value.file_unique_id
    if isinstance(value, types.Document):
        return [value.file_unique_id, value.file_name]
    if hasattr(value, "timestamp"):
        return int(value.timestamp())
    if type(value).__name__ in OBJECTS:
        return [describe(getattr(value, k, None)) for k in OBJECTS[type(value).__name__]]
    if isinstance(value, list):
        return [describe(v) for v in value]
    if isinstance(value, bytes):
        return value.hex()
    if hasattr(value, "name") and hasattr(value, "value"):
        return value.name
    if isinstance(value, (bool, int, float, str)):
        return value
    # The marker objects (ChatJoinedByRequest(), ScreenshotTaken(), ...)
    return True


def parse(message, chats=(CHANNEL, COMMUNITY, FORUM)):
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
        elif name == "guest_bot_caller" and isinstance(value, types.Chat):
            value = ["chat", value.id]
        else:
            value = describe(value)
        if value is not None and value is not False:
            fields[name] = value
    out["fields"] = fields
    # pyrofork reads no emoji from the current chatTheme (D156): what pyrorust reads.
    theme = getattr(getattr(message, "action", None), "theme", None)
    if theme is not None:
        out["theme_emoticon"] = getattr(theme, "emoticon", None)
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

def answer(text, option):
    return r.PollAnswer(text=r.TextWithEntities(text=text, entities=[]), option=option)


PHOTO = r.Photo(id=1, access_hash=2, file_reference=b"r", date=1, sizes=[r.PhotoSize(type="x", w=2, h=3, size=4)],
                dc_id=2)
DOC = r.Document(id=5, access_hash=6, file_reference=b"f", date=1, mime_type="video/mp4", size=10, dc_id=2,
                 attributes=[r.DocumentAttributeFilename(file_name="a.mp4"), r.DocumentAttributeFilename(file_name="b.mp4")])
emit("topic created", service(r.MessageActionTopicCreate(title="T", icon_color=0xFF0000, icon_emoji_id=9)))
emit("topic edited fully", service(r.MessageActionTopicEdit(title="New", icon_emoji_id=3, closed=False, hidden=True)))
emit("topic edited empty title", service(r.MessageActionTopicEdit(title="", closed=True)))
emit("call scheduled", service(r.MessageActionGroupCallScheduled(call=r.InputGroupCall(id=1, access_hash=2),
                                                                  schedule_date=1_700_000_000)))
emit("call invite", service(r.MessageActionInviteToGroupCall(call=r.InputGroupCall(id=1, access_hash=2),
                                                              users=[7, 13, 99])))
emit("web app data", service(r.MessageActionWebViewDataSentMe(text="Open", data="{\"a\":1}")))
emit("chat theme", service(r.MessageActionSetChatTheme(theme=r.ChatTheme(emoticon="🎄"))))
emit("bot allowed by domain", service(r.MessageActionBotAllowed(domain="example.org", from_request=True)))
emit("bot allowed by app", service(r.MessageActionBotAllowed(attach_menu=True, app=r.BotApp(
    id=11, access_hash=12, short_name="game", title="Game", description="d", photo=PHOTO, document=DOC, hash=1))))
emit("bot allowed by app without media", service(r.MessageActionBotAllowed(app=r.BotApp(
    id=11, access_hash=12, short_name="game", title="Game", description="d", photo=r.PhotoEmpty(id=1), hash=1))))
emit("bot invited", service(r.MessageActionBotInvite(inviter_id=7)))
emit("bot invited by an unknown user", service(r.MessageActionBotInvite(inviter_id=99)))
emit("giveaway stars", service(r.MessageActionGiveawayLaunch(stars=500)))
emit("giveaway", service(r.MessageActionGiveawayLaunch()))
emit("poll option added", service(r.MessageActionPollAppendAnswer(answer=answer("yes", b"\x01")),
                                  reply_to=r.MessageReplyHeader(reply_to_msg_id=8)))
emit("poll option deleted", service(r.MessageActionPollDeleteAnswer(answer=answer("no", b"\x02"))))
emit("community added known", service(r.MessageActionChangeCommunity(community_id=6)))
emit("community added unknown", service(r.MessageActionChangeCommunity(community_id=5)))
emit("community added zero", service(r.MessageActionChangeCommunity(community_id=0)))
emit("joined via known community", service(r.MessageActionChatJoinedViaCommunity(community_id=6)))
emit("joined via community zero", service(r.MessageActionChatJoinedViaCommunity(community_id=0)))
emit("managed bot sent", service(r.MessageActionManagedBotCreated(bot_id=7), out=True))
emit("managed bot sent unknown", service(r.MessageActionManagedBotCreated(bot_id=99), out=True,
                                         peer_id=r.PeerUser(user_id=98)))
emit("managed bot received", service(r.MessageActionManagedBotCreated(bot_id=7)))
emit("owner pending", service(r.MessageActionNewCreatorPending(new_creator_id=7)))
emit("owner pending none", service(r.MessageActionNewCreatorPending(new_creator_id=0)))
emit("owner pending unknown", service(r.MessageActionNewCreatorPending(new_creator_id=99)))
emit("owner changed", service(r.MessageActionChangeCreator(new_creator_id=7)))
emit("owner changed unknown", service(r.MessageActionChangeCreator(new_creator_id=99)))
emit("protection toggled", service(r.MessageActionNoForwardsToggle(prev_value=True, new_value=False),
                                   reply_to=r.MessageReplyHeader(reply_to_msg_id=3)))
emit("protection toggled elsewhere", service(r.MessageActionNoForwardsToggle(prev_value=False, new_value=True),
                                             reply_to=r.MessageReplyHeader(
                                                 reply_to_msg_id=3, reply_to_peer_id=r.PeerUser(user_id=7))))
emit("protection toggled alone", service(r.MessageActionNoForwardsToggle(prev_value=False, new_value=True)))
emit("protection disable request", service(r.MessageActionNoForwardsRequest(prev_value=True, new_value=False,
                                                                             expired=True)))
emit("protection disable request live", service(r.MessageActionNoForwardsRequest(prev_value=True, new_value=False)))
emit("protection enable request", service(r.MessageActionNoForwardsRequest(prev_value=False, new_value=True)))
emit("protection same request", service(r.MessageActionNoForwardsRequest(prev_value=True, new_value=True)))
emit("game score", service(r.MessageActionGameScore(game_id=1, score=42)))
emit("game score in a channel", service(r.MessageActionGameScore(game_id=1, score=45),
                                        peer_id=r.PeerChannel(channel_id=400)))
emit("call ended without duration", service(r.MessageActionGroupCall(call=r.InputGroupCall(id=1, access_hash=2),
                                                                      duration=0)))
emit("game score of the chat", service(r.MessageActionGameScore(game_id=1, score=43), from_id=None))
emit("game score of an unknown user", service(r.MessageActionGameScore(game_id=1, score=44),
                                              from_id=r.PeerUser(user_id=99)))

emit("quote", plain(reply_to=r.MessageReplyHeader(
    reply_to_msg_id=4, quote=True, quote_text="quoted text", quote_offset=5,
    quote_entities=[r.MessageEntityBold(offset=0, length=6)])))
emit("quote without offset and text", plain(reply_to=r.MessageReplyHeader(reply_to_msg_id=4, quote=True)))
emit("quote not manual", plain(reply_to=r.MessageReplyHeader(reply_to_msg_id=4, quote_text="t", quote_offset=1)))
emit("shared peers", service(r.MessageActionRequestedPeer(button_id=3, peers=[
    r.PeerUser(user_id=7), r.PeerChat(chat_id=12), r.PeerChannel(channel_id=400)])))
emit("shared users", service(r.MessageActionRequestedPeer(button_id=4, peers=[r.PeerUser(user_id=7)])))
emit("shared nothing", service(r.MessageActionRequestedPeer(button_id=5, peers=[])))
emit("shared with the bot", service(r.MessageActionRequestedPeerSentMe(button_id=6, peers=[
    r.RequestedPeerUser(user_id=7, first_name="A", last_name="B", username="ab", photo=PHOTO),
    r.RequestedPeerChat(chat_id=12, title="Group", photo=r.PhotoEmpty(id=1)),
    r.RequestedPeerChannel(channel_id=400, title="Chan", username="chan"),
    r.RequestedPeerUser(user_id=8)])))
emit("chats shared with the bot", service(r.MessageActionRequestedPeerSentMe(button_id=7, peers=[
    r.RequestedPeerChannel(channel_id=401)])))

emit("giveaway media", plain(media=r.MessageMediaGiveaway(
    channels=[400], quantity=3, until_date=1_700_000_000, months=6, countries_iso2=["ID", "US"],
    prize_description="extra", only_new_subscribers=True, winners_are_visible=True)))
emit("stars giveaway", plain(media=r.MessageMediaGiveaway(channels=[400], quantity=1, until_date=5, stars=1000)))
emit("giveaway of an unknown channel", plain(media=r.MessageMediaGiveaway(channels=[401], quantity=1, until_date=5)))
emit("giveaway results", plain(media=r.MessageMediaGiveawayResults(
    channel_id=400, launch_msg_id=9, winners_count=2, unclaimed_count=1, winners=[7, 99], months=3,
    until_date=1_700_000_100, only_new_subscribers=True, refunded=True, prize_description="p")))
emit("stars giveaway results", plain(media=r.MessageMediaGiveawayResults(
    channel_id=400, launch_msg_id=9, winners_count=1, unclaimed_count=0, winners=[7], stars=500, until_date=6)))
emit("giveaway results of an unknown channel", plain(media=r.MessageMediaGiveawayResults(
    channel_id=401, launch_msg_id=9, winners_count=1, unclaimed_count=0, winners=[], until_date=6)))
emit("giveaway results service", service(r.MessageActionGiveawayResults(winners_count=4, unclaimed_count=2)))
emit("stars giveaway results service", service(r.MessageActionGiveawayResults(winners_count=4, unclaimed_count=0,
                                                                              stars=True)))

def document(id, *attributes, mime="application/octet-stream"):
    return r.Document(id=id, access_hash=6, file_reference=b"f", date=1, mime_type=mime, size=10, dc_id=2,
                      attributes=list(attributes),
                      thumbs=[r.PhotoSize(type="m", w=90, h=60, size=100)])


VIDEO_ATTR = r.DocumentAttributeVideo(duration=2.5, w=640, h=360, supports_streaming=True, video_codec="h265")


def page(**kw):
    base = dict(id=77, url="https://example.org/a", display_url="example.org/a", hash=1)
    base.update(kw)
    return r.WebPage(**base)


emit("web page full", plain(media=r.MessageMediaWebPage(
    webpage=page(type="video", site_name="Ex", title="T", description="D", photo=PHOTO, embed_url="https://e/p",
                 embed_type="text/html", embed_width=640, embed_height=360, duration=30, author="Au",
                 document=document(21, VIDEO_ATTR, r.DocumentAttributeFilename(file_name="v.mp4"), mime="video/mp4"),
                 attributes=[r.WebPageAttributeAiComposeTone(emoji_id=5), r.WebPageAttributeAiComposeTone(emoji_id=6)]),
    force_large_media=True, manual=True, safe=True), invert_media=True))
emit("web page voice", plain(media=r.MessageMediaWebPage(webpage=page(document=document(
    22, r.DocumentAttributeAudio(duration=3, voice=True), mime="audio/ogg")), force_small_media=True)))
emit("web page animation", plain(media=r.MessageMediaWebPage(webpage=page(document=document(
    23, r.DocumentAttributeAnimated(), VIDEO_ATTR, mime="video/mp4")))))
emit("web page file", plain(media=r.MessageMediaWebPage(webpage=page(document=document(
    24, r.DocumentAttributeFilename(file_name="a.pdf"))))))
emit("web page bare", plain(media=r.MessageMediaWebPage(webpage=page())))
emit("web page empty", plain(media=r.MessageMediaWebPage(webpage=r.WebPageEmpty(id=78, url="https://x"))))
emit("web page empty without url", plain(media=r.MessageMediaWebPage(webpage=r.WebPageEmpty(id=79))))
emit("web page pending", plain(media=r.MessageMediaWebPage(webpage=r.WebPagePending(id=80, date=1))))
emit("video with alternatives", plain(media=r.MessageMediaDocument(
    document=document(30, VIDEO_ATTR, mime="video/mp4"),
    alt_documents=[document(31, r.DocumentAttributeVideo(duration=2.5, w=320, h=180), mime="video/mp4"),
                   document(32, r.DocumentAttributeFilename(file_name="x.bin")),
                   r.DocumentEmpty(id=33),
                   document(34, r.DocumentAttributeFilename(file_name="hd.mp4"), VIDEO_ATTR, mime="video/mp4")])))
emit("video with unusable alternatives", plain(media=r.MessageMediaDocument(
    document=document(35, VIDEO_ATTR, mime="video/mp4"), alt_documents=[r.DocumentEmpty(id=36)])))
emit("round video with alternatives", plain(media=r.MessageMediaDocument(
    document=document(37, r.DocumentAttributeVideo(duration=2.5, w=240, h=240, round_message=True)),
    alt_documents=[document(38, VIDEO_ATTR, mime="video/mp4")])))

def external(media=None, peer=r.PeerChannel(channel_id=400), origin=None, msg_id=5):
    return plain(reply_to=r.MessageReplyHeader(
        reply_from=origin or r.MessageFwdHeader(date=3, from_id=r.PeerUser(user_id=7)),
        reply_to_peer_id=peer, reply_to_msg_id=msg_id, reply_media=media))


GEO = r.GeoPoint(long=1.5, lat=2.5, access_hash=1)
emit("video with cover", plain(media=r.MessageMediaDocument(
    document=document(40, VIDEO_ATTR, mime="video/mp4"), video_cover=PHOTO, video_timestamp=12)))
emit("external reply without media", external())
emit("external reply of a hidden user", external(origin=r.MessageFwdHeader(date=3, from_name="Hidden"), peer=None,
                                                 msg_id=None))
emit("external reply of a channel post", external(origin=r.MessageFwdHeader(
    date=3, from_id=r.PeerChannel(channel_id=400), channel_post=9, post_author="Au")))
emit("external reply of an unknown chat", external(peer=r.PeerChannel(channel_id=401)))
emit("external reply of a user chat", external(peer=r.PeerUser(user_id=7)))
emit("external reply without origin", plain(reply_to=r.MessageReplyHeader(reply_to_msg_id=5,
                                                                           reply_to_peer_id=r.PeerChannel(channel_id=400))))
emit("external reply photo", external(r.MessageMediaPhoto(photo=PHOTO, spoiler=True, ttl_seconds=4)))
emit("external reply empty photo", external(r.MessageMediaPhoto()))
emit("external reply geo", external(r.MessageMediaGeo(geo=GEO)))
emit("external reply live geo", external(r.MessageMediaGeoLive(geo=GEO, period=60)))
emit("external reply contact", external(r.MessageMediaContact(phone_number="1", first_name="F", last_name="L",
                                                              vcard="", user_id=7)))
emit("external reply venue", external(r.MessageMediaVenue(geo=GEO, title="V", address="Ad", provider="p",
                                                          venue_id="i", venue_type="t")))
emit("external reply game", external(r.MessageMediaGame(game=r.Game(id=8, access_hash=1, short_name="g",
                                                                    title="G", description="d", photo=PHOTO))))
emit("external reply giveaway", external(r.MessageMediaGiveaway(channels=[400], quantity=2, until_date=9)))
emit("external reply invoice", external(r.MessageMediaInvoice(title="I", description="d", currency="USD",
                                                              total_amount=5, start_param="s")))
emit("external reply poll", external(r.MessageMediaPoll(
    poll=r.Poll(id=9, question=r.TextWithEntities(text="Q?", entities=[]), hash=0,
                answers=[r.PollAnswer(text=r.TextWithEntities(text="a", entities=[]), option=b"0")]),
    results=r.PollResults())))
emit("external reply dice", external(r.MessageMediaDice(value=3, emoticon="🎲")))
emit("external reply paid media", external(r.MessageMediaPaidMedia(stars_amount=5, extended_media=[])))
emit("external reply animation", external(r.MessageMediaDocument(
    document=document(41, r.DocumentAttributeAnimated(), VIDEO_ATTR, mime="video/mp4"), spoiler=True)))
emit("external reply sticker", external(r.MessageMediaDocument(document=document(
    42, r.DocumentAttributeSticker(alt="x", stickerset=r.InputStickerSetEmpty()),
    r.DocumentAttributeImageSize(w=5, h=5), mime="image/webp"), spoiler=True)))
emit("external reply video", external(r.MessageMediaDocument(
    document=document(43, VIDEO_ATTR, r.DocumentAttributeFilename(file_name="e.mp4"), mime="video/mp4"),
    spoiler=True, ttl_seconds=3, video_cover=PHOTO, video_timestamp=4)))
emit("external reply video note", external(r.MessageMediaDocument(document=document(
    44, r.DocumentAttributeVideo(duration=1, w=1, h=1, round_message=True)), spoiler=True)))
emit("external reply voice", external(r.MessageMediaDocument(document=document(
    45, r.DocumentAttributeAudio(duration=1, voice=True)))))
emit("external reply audio", external(r.MessageMediaDocument(document=document(
    46, r.DocumentAttributeAudio(duration=1), r.DocumentAttributeFilename(file_name="s.mp3")))))
emit("external reply file", external(r.MessageMediaDocument(document=document(
    47, r.DocumentAttributeFilename(file_name="f.txt")))))
emit("external reply empty document", external(r.MessageMediaDocument()))
emit("external reply web page", external(r.MessageMediaWebPage(webpage=page())))
emit("external reply story", external(r.MessageMediaStory(peer=r.PeerUser(user_id=7), id=3)))
emit("external reply story with item", external(r.MessageMediaStory(peer=r.PeerUser(user_id=7), id=3, story=r.StoryItem(
    id=3, date=1, expire_date=2, caption="c", media=r.MessageMediaPhoto(photo=PHOTO)))))
emit("external reply giveaway results", external(r.MessageMediaGiveawayResults(
    channel_id=400, launch_msg_id=9, winners_count=1, unclaimed_count=0, winners=[7], until_date=9)))
emit("external reply unsupported", external(r.MessageMediaUnsupported()))

SETTINGS = r.WallPaperSettings(blur=True, motion=True, background_color=1, second_background_color=2,
                               third_background_color=3, fourth_background_color=4, intensity=50, rotation=90,
                               emoticon="🌲")
emit("wallpaper", service(r.MessageActionSetChatWallPaper(same=True, for_both=True, wallpaper=r.WallPaper(
    id=5, creator=True, default=True, pattern=True, dark=True, access_hash=1, slug="sl",
    document=document(50, r.DocumentAttributeFilename(file_name="w.jpg")), settings=SETTINGS))))
emit("wallpaper without settings", service(r.MessageActionSetChatWallPaper(for_both=True, wallpaper=r.WallPaper(
    id=6, access_hash=1, slug="s2", document=document(51)))))
emit("wallpaper with empty settings", service(r.MessageActionSetChatWallPaper(same=True, wallpaper=r.WallPaper(
    id=9, access_hash=1, slug="s4", document=document(52), settings=r.WallPaperSettings()))))
emit("wallpaper without document", service(r.MessageActionSetChatWallPaper(wallpaper=r.WallPaper(
    id=7, access_hash=1, slug="s3", document=r.DocumentEmpty(id=1)))))
emit("wallpaper without file", service(r.MessageActionSetChatWallPaper(wallpaper=r.WallPaperNoFile(
    id=8, default=True, dark=True, settings=SETTINGS))))

IN_FORUM = r.PeerChannel(channel_id=402)
emit("service in a topic", service(r.MessageActionTopicEdit(title="New"), peer_id=IN_FORUM,
                                   reply_to=r.MessageReplyHeader(forum_topic=True, reply_to_msg_id=10)))
emit("service in a topic thread", service(r.MessageActionPinMessage(), peer_id=IN_FORUM,
                                          reply_to=r.MessageReplyHeader(forum_topic=True, reply_to_msg_id=11,
                                                                        reply_to_top_id=10)))
emit("service in the general topic", service(r.MessageActionChatEditTitle(title="F"), peer_id=IN_FORUM))
emit("service replying in a forum", service(r.MessageActionPinMessage(), peer_id=IN_FORUM,
                                            reply_to=r.MessageReplyHeader(reply_to_msg_id=11)))
emit("service in a topic of a channel", service(r.MessageActionPinMessage(),
                                                reply_to=r.MessageReplyHeader(forum_topic=True, reply_to_msg_id=12)))
emit("message in a topic", plain(peer_id=IN_FORUM, reply_to=r.MessageReplyHeader(forum_topic=True,
                                                                                 reply_to_msg_id=10)))
emit("message in the general topic", plain(peer_id=IN_FORUM))
emit("message replying in a forum", plain(peer_id=IN_FORUM, reply_to=r.MessageReplyHeader(reply_to_msg_id=11)))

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

OUT.write_text(json.dumps({"users": [u.write().hex() for u in (RAW_USER, DELETED)], "chats": [c.write().hex() for c in (CHANNEL, COMMUNITY, FORUM)],
                           "cases": cases}, indent=0, sort_keys=True) + "\n")
print(f"{len(cases)} cases -> {OUT}")
