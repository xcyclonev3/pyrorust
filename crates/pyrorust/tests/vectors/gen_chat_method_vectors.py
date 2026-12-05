#!/usr/bin/env python3
"""Golden requests of pyrofork's get_chat (users, groups, supergroups,
communities, invite links; the personal channel and pinned message it asks
for), restrict_chat_member and set_chat_permissions (which merge the chat's
current permissions read with get_chat): every request each call makes, in
order, the answers the Rust test's fake server replays, and what each call
returns.

pyrofork's Client runs offline: resolve_peer answers inputPeerChannel(id,
hash) for the channels below, inputPeerChat(300) for -300, inputPeerSelf for
"me" and inputPeerUser(id, 7 * id) for a user id; the account is the bot
5000000001.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_chat_method_vectors.py
"""
import asyncio
import json
import struct
from io import BytesIO
from pathlib import Path

from pyrogram import Client, raw, types
from pyrogram.errors import RPCError
from pyrogram.raw.core import TLObject

OUT = Path(__file__).resolve().parent / "pyrofork_chat_methods.json"

BOT_ID = 5000000001
DATE = 1_700_000_000
GROUP = -300
SUPERGROUP = -1000000000400
COMMUNITY = -1000000000500
CHANNELS = {SUPERGROUP: (400, 4), -1000000000401: (401, 5), -1000000000402: (402, 6),
            COMMUNITY: (500, 10), -1000000000410: (410, 11)}
LINK = "https://t.me/+AbCd_123"

ALICE = raw.types.User(id=7, access_hash=49, first_name="Alice", username="alice")
BOB = raw.types.User(id=8, access_hash=56, first_name="Bob", bot=True, bot_info_version=1)
ME = raw.types.User(id=BOT_ID, access_hash=1, first_name="Test bot", is_self=True, bot=True,
                    bot_info_version=1)
RIGHTS = raw.types.ChatBannedRights(until_date=0, send_messages=True, send_photos=True,
                                    pin_messages=True, manage_linked_peers=True, send_reactions=True,
                                    edit_rank=True)


def channel(id, hash, title, **kwargs):
    return raw.types.Channel(id=id, access_hash=hash, title=title, photo=raw.types.ChatPhotoEmpty(),
                             date=DATE, **kwargs)


SUPER = channel(400, 4, "Super", megagroup=True, default_banned_rights=RIGHTS, linked_monoforum_id=402)
SUPER_OPEN = channel(400, 4, "Super", megagroup=True)
LINKED = channel(401, 5, "News", broadcast=True)
MONOFORUM = channel(402, 6, "DMs", monoforum=True, broadcast=True)
PERSONAL = channel(410, 11, "Diary", broadcast=True)
COMMUNITY_RAW = raw.types.Community(id=500, access_hash=10, title="Club", photo=raw.types.ChatPhotoEmpty(),
                                    date=DATE)
GROUP_RAW = raw.types.Chat(id=300, title="Group", photo=raw.types.ChatPhotoEmpty(), participants_count=5,
                           date=DATE, version=1, default_banned_rights=RIGHTS)
WALLPAPER = raw.types.WallPaper(
    id=1, access_hash=2, slug="sl", document=raw.types.Document(
        id=600, access_hash=601, file_reference=b"w", date=DATE, mime_type="image/jpeg", size=77, dc_id=2,
        attributes=[raw.types.DocumentAttributeImageSize(w=10, h=20)]))
VERIFICATION = raw.types.BotVerification(bot_id=7, icon=99, description=raw.types.TextWithEntities(
    text="Verified ok", entities=[raw.types.MessageEntityBold(offset=0, length=8)]))
R = raw.types
BUSINESS = dict(
    business_work_hours=R.BusinessWorkHours(open_now=True, timezone_id="Asia/Jakarta", weekly_open=[
        R.BusinessWeeklyOpen(start_minute=480, end_minute=1020), R.BusinessWeeklyOpen(start_minute=1920,
                                                                                      end_minute=2460)]),
    business_location=R.BusinessLocation(address="Jl. 1", geo_point=R.GeoPoint(long=106.8, lat=-6.2,
                                                                                access_hash=3)),
    business_greeting_message=R.BusinessGreetingMessage(shortcut_id=4, no_activity_days=7, recipients=(
        R.BusinessRecipients(existing_chats=True, contacts=True, users=[7, 99]))),
    business_away_message=R.BusinessAwayMessage(shortcut_id=5, offline_only=True,
                                                schedule=R.BusinessAwayMessageScheduleOutsideWorkHours(),
                                                recipients=R.BusinessRecipients(new_chats=True, non_contacts=True,
                                                                                exclude_selected=True)))
THEME_GIFT = R.ShareThemeGift(stargift=R.StarGiftUnique(
    id=4, gift_id=5, title="G", slug="g-1", num=1, availability_issued=1, availability_total=2, attributes=[
        R.StarGiftAttributeModel(name="M", rarity=R.StarGiftAttributeRarity(permille=10), document=R.Document(
            id=610, access_hash=611, file_reference=b"m", date=DATE, mime_type="image/webp", size=5, dc_id=2,
            attributes=[R.DocumentAttributeSticker(alt="🎁", stickerset=R.InputStickerSetID(id=70, access_hash=71)),
                        R.DocumentAttributeImageSize(w=512, h=512)]))]))
THEME_SET = R.messages.StickerSet(set=R.StickerSet(id=70, access_hash=71, title="Gifts", short_name="gift_set",
                                                   count=1, hash=0), packs=[], keywords=[], documents=[])
INVITE = raw.types.ChatInviteExported(link="https://t.me/+primary", admin_id=7, date=DATE, permanent=True)


def channel_full(**kwargs):
    return raw.types.ChannelFull(
        id=400, about=kwargs.pop("about", ""), read_inbox_max_id=0, read_outbox_max_id=0, unread_count=0,
        chat_photo=raw.types.PhotoEmpty(id=0), notify_settings=raw.types.PeerNotifySettings(), bot_info=[],
        pts=1, **kwargs)


def chat_full(full, chats, users=()):
    return raw.types.messages.ChatFull(full_chat=full, chats=list(chats), users=list(users))


def user_full(chats=(), **kwargs):
    return raw.types.users.UserFull(full_user=raw.types.UserFull(
        id=kwargs.pop("id", 7), settings=raw.types.PeerSettings(), notify_settings=raw.types.PeerNotifySettings(),
        common_chats_count=0, **kwargs), chats=list(chats), users=[ALICE, BOB, ME])


def message(id, peer, text):
    return raw.types.Message(id=id, peer_id=peer, date=DATE, message=text)


SUPER_FULL = chat_full(channel_full(
    about="About", participants_count=42, admins_count=3, kicked_count=2, banned_count=1, requests_pending=4,
    slowmode_seconds=30, can_set_stickers=True, participants_hidden=True, antispam=True,
    paid_reactions_available=True, stargifts_available=True, stargifts_count=6, folder_id=1,
    has_welcome_messages=True, guard_bot_id=9, linked_chat_id=401, pinned_msg_id=5,
    default_send_as=raw.types.PeerChannel(channel_id=400), exported_invite=INVITE, reactions_limit=3,
    available_reactions=raw.types.ChatReactionsSome(reactions=[
        raw.types.ReactionEmoji(emoticon="👍"), raw.types.ReactionCustomEmoji(document_id=5),
        raw.types.ReactionPaid()]),
    wallpaper=WALLPAPER, bot_verification=VERIFICATION,
    stories=R.PeerStories(peer=R.PeerChannel(channel_id=400), stories=[R.StoryItem(
        id=21, date=DATE, expire_date=DATE + 86400, media=R.MessageMediaEmpty(), caption="s")]),
    share_theme=R.ShareThemeEmojiBackdrop(backdrop_id=3, emojis=[R.ReactionEmoji(emoticon="🔥"),
                                                                 R.ReactionCustomEmoji(document_id=6)]),
    stickerset=raw.types.StickerSet(id=1, access_hash=2, title="Set", short_name="set_name", count=0,
                                    hash=0)),
    [SUPER, LINKED, MONOFORUM], [ALICE])
SUPER_STORY_CHAT = raw.types.messages.Chats(chats=[SUPER])
SUPER_PINNED = raw.types.messages.ChannelMessages(
    pts=1, count=1, messages=[message(5, raw.types.PeerChannel(channel_id=400), "pinned")], topics=[],
    chats=[SUPER], users=[])
GROUP_FULL = chat_full(raw.types.ChatFull(
    id=300, about="", notify_settings=raw.types.PeerNotifySettings(), exported_invite=INVITE,
    pinned_msg_id=9, requests_pending=1, has_welcome_messages=True,
    available_reactions=raw.types.ChatReactionsAll(allow_custom=True),
    participants=raw.types.ChatParticipants(chat_id=300, version=1, participants=[
        raw.types.ChatParticipant(user_id=7, inviter_id=8, date=DATE),
        raw.types.ChatParticipant(user_id=8, inviter_id=7, date=DATE)])),
    [GROUP_RAW], [ALICE, BOB])
GROUP_PINNED = raw.types.messages.Messages(
    messages=[message(9, raw.types.PeerChat(chat_id=300), "group pin")], topics=[], chats=[GROUP_RAW],
    users=[])


async def main():
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    await client.storage.open()
    await client.storage.user_id(BOT_ID)
    await client.storage.is_bot(True)
    client.me = types.User(id=BOT_ID, is_bot=True, first_name="Test bot")
    captured = []
    answers = []
    queue = []

    async def resolve_peer(peer_id):
        if peer_id in ("me", "self"):
            return raw.types.InputPeerSelf()
        if peer_id in CHANNELS:
            id, hash = CHANNELS[peer_id]
            return raw.types.InputPeerChannel(channel_id=id, access_hash=hash)
        if peer_id == GROUP:
            return raw.types.InputPeerChat(chat_id=300)
        return raw.types.InputPeerUser(user_id=peer_id, access_hash=7 * peer_id)

    async def invoke(query, *args, **kwargs):
        captured.append(query)
        answer = queue.pop(0)
        if isinstance(answer, list):
            # A Vector<...> answer (users.getUsers).
            data = struct.pack("<Ii", 0x1cb5c415, len(answer)) + b"".join(a.write() for a in answer)
            answers.append(data.hex())
            return [TLObject.read(BytesIO(a.write())) for a in answer]
        answers.append(answer.write().hex())
        return TLObject.read(BytesIO(answer.write()))

    client.resolve_peer = resolve_peer
    client.invoke = invoke

    def ids(chat):
        return chat.id if chat else None

    def ts(d):
        return int(d.timestamp()) if d else None

    def business_message(m):
        if m is None:
            return None
        r = m.recipients
        return [m.shortcut_id, bool(m.is_greeting), bool(m.is_away), m.no_activity_days, bool(m.offline_only),
                [bool(r.existing_chats), bool(r.new_chats), bool(r.contacts), bool(r.non_contacts),
                 bool(r.exclude_selected), [u.id for u in r.users] if r.users else None],
                m.schedule.name if m.schedule else None, ts(m.start_date), ts(m.end_date)]

    def business(b):
        if b is None:
            return None
        h = b.working_hours
        return [b.address, [b.location.latitude, b.location.longitude] if b.location else None,
                business_message(b.greeting_message), business_message(b.away_message),
                [h.timezone, [[o.start_minute, o.end_minute] for o in h.working_hours], bool(h.is_open_now)]
                if h else None]

    def share_theme(t):
        if isinstance(t, types.ChatShareThemeEmoji):
            return ["emoji", [[x.type.name, x.emoji, x.custom_emoji_id] for x in t.emojis],
                    t.background_backdrop_id]
        if isinstance(t, types.ChatShareThemeUniqueGift):
            return ["gift", t.gift.id, [a.sticker.set_name for a in t.gift.attributes if a.sticker]]
        assert t is None
        return None

    def described(chat):
        if isinstance(chat, types.ChatPreview):
            return {"preview": [chat.title, chat.type, chat.members_count, chat.photo is not None,
                                [u.id for u in chat.members or []]]}
        p = chat.permissions
        b = chat.birthday
        r = chat.available_reactions
        v = chat.bot_verification
        w = chat.wallpaper
        return {"chat": {
            "id": chat.id, "type": chat.type.name, "title": chat.title, "username": chat.username,
            "first_name": chat.first_name,
            "flags": [bool(getattr(chat, f)) for f in (
                "has_protected_content", "is_participants_hidden", "is_antispam",
                "is_paid_reactions_available", "is_gifts_available", "is_auto_translation_enabled",
                "can_set_sticker_set", "has_welcome_messages", "uses_unofficial_app")],
            "bio": chat.bio, "description": chat.description, "folder_id": chat.folder_id,
            "invite_link": chat.invite_link,
            "pinned_message": [chat.pinned_message.id, chat.pinned_message.text]
            if chat.pinned_message else None,
            "sticker_set_name": chat.sticker_set_name, "slow_mode_delay": chat.slow_mode_delay,
            "linked_chat": ids(chat.linked_chat), "linked_forum": ids(chat.linked_forum),
            "send_as_chat": ids(chat.send_as_chat), "personal_chat": ids(chat.personal_chat),
            "birthday": [b.day, b.month, b.year] if b else None,
            "max_reaction_count": chat.max_reaction_count, "gifts_count": chat.gifts_count,
            "members_count": chat.members_count, "join_requests_count": chat.join_requests_count,
            "administrators_count": chat.administrators_count,
            "banned_members_count": chat.banned_members_count,
            "chat_requests_count": chat.chat_requests_count,
            "guard_bot": ids(chat.guard_bot), "manager_bot": ids(chat.manager_bot),
            "permissions": [p.can_send_messages, p.can_send_photos, p.can_pin_messages,
                            p.can_change_info] if p else None,
            "available_reactions": [bool(r.all_are_enabled), bool(r.allow_custom_emoji), [
                [x.type.name, x.emoji, x.custom_emoji_id] for x in r.reactions or []]] if r else None,
            "bot_verification": [ids(v.bot), v.custom_emoji_id, v.description, [
                [e.type.name, e.offset, e.length] for e in v.description_entities or []]] if v else None,
            "wallpaper": [w.file_name, w.file_unique_id, w.file_size, w.mime_type] if w else None,
            "business_info": business(chat.business_info),
            "share_theme": share_theme(chat.share_theme),
            "stories": [[type(x).__name__, x.id, ids(x.from_user), ids(x.sender_chat)] for x in chat.stories]
            if chat.stories else None,
            "community_chats": [[c.chat.id, bool(c.can_view_history), bool(c.is_hidden)]
                                for c in chat.community_chats] if chat.community_chats is not None else None,
        }}

    def updates(chat):
        return raw.types.Updates(updates=[], users=[], chats=[chat], date=0, seq=0)

    cases = [
        ("supergroup", lambda: client.get_chat(SUPERGROUP), [SUPER_FULL, SUPER_STORY_CHAT, SUPER_PINNED]),
        ("supergroup bare", lambda: client.get_chat(SUPERGROUP),
         [chat_full(channel_full(), [SUPER_OPEN])]),
        ("group", lambda: client.get_chat(GROUP), [GROUP_FULL, GROUP_PINNED]),
        ("user", lambda: client.get_chat(7), [
            user_full(about="Hi", birthday=raw.types.Birthday(day=2, month=3, year=1990),
                      personal_channel_id=410, personal_channel_message=1, pinned_msg_id=11, folder_id=2,
                      stargifts_count=4, noforwards_peer_enabled=True, unofficial_security_risk=True,
                      bot_manager_id=8, wallpaper=WALLPAPER, chats=[PERSONAL], share_theme=THEME_GIFT,
                      stories=R.PeerStories(peer=R.PeerUser(user_id=7), stories=[R.StoryItemDeleted(id=22)]),
                      **BUSINESS),
            THEME_SET,
            raw.types.messages.Chats(chats=[PERSONAL]),
            raw.types.messages.Messages(messages=[message(11, raw.types.PeerUser(user_id=7), "dm pin")],
                                        topics=[], chats=[], users=[ALICE]),
            [ALICE]]),
        ("me", lambda: client.get_chat("me"), [user_full(id=BOT_ID, birthday=raw.types.Birthday(day=1, month=1))]),
        ("user pinned zero", lambda: client.get_chat(8), [user_full(id=8, pinned_msg_id=0)]),
        ("business away", lambda: client.get_chat(8), [user_full(
            id=8, business_location=R.BusinessLocation(address=""),
            business_away_message=R.BusinessAwayMessage(
                shortcut_id=6, schedule=R.BusinessAwayMessageScheduleCustom(start_date=DATE, end_date=DATE + 60),
                recipients=R.BusinessRecipients(users=[])))]),
        ("share theme default", lambda: client.get_chat(8), [user_full(id=8, share_theme=R.ShareThemeDefault())]),
        ("share theme without emoji", lambda: client.get_chat(SUPERGROUP), [chat_full(channel_full(
            share_theme=R.ShareThemeEmojiBackdrop()), [SUPER_OPEN])]),
        ("business always", lambda: client.get_chat(8), [user_full(
            id=8, business_away_message=R.BusinessAwayMessage(
                shortcut_id=7, schedule=R.BusinessAwayMessageScheduleAlways(),
                recipients=R.BusinessRecipients()))]),
        ("community", lambda: client.get_chat(COMMUNITY), [chat_full(raw.types.CommunityFull(
            id=500, about="Club about", chat_photo=raw.types.PhotoEmpty(id=0), linked_peers=[
                raw.types.CommunityPeer(peer=raw.types.PeerChannel(channel_id=401), can_view_history=True),
                raw.types.CommunityPeer(peer=raw.types.PeerChannel(channel_id=402), visible=False),
                raw.types.CommunityPeer(peer=raw.types.PeerChannel(channel_id=403), visible=True)],
            admins_count=2, kicked_count=1, peer_link_requests_pending=3), [COMMUNITY_RAW, LINKED, MONOFORUM])]),
        ("community without chats", lambda: client.get_chat(COMMUNITY), [chat_full(raw.types.CommunityFull(
            id=500, about="", chat_photo=raw.types.PhotoEmpty(id=0), linked_peers=[]), [COMMUNITY_RAW])]),
        ("group no reactions", lambda: client.get_chat(GROUP), [chat_full(raw.types.ChatFull(
            id=300, about="", notify_settings=raw.types.PeerNotifySettings(),
            participants=raw.types.ChatParticipantsForbidden(chat_id=300),
            available_reactions=raw.types.ChatReactionsNone()), [GROUP_RAW])]),
        ("wallpaper without file", lambda: client.get_chat(SUPERGROUP), [chat_full(channel_full(
            wallpaper=raw.types.WallPaperNoFile(id=3)), [SUPER_OPEN])]),
        ("link member", lambda: client.get_chat(LINK), [
            raw.types.ChatInviteAlready(chat=SUPER_OPEN), chat_full(channel_full(), [SUPER_OPEN])]),
        ("link preview", lambda: client.get_chat(LINK), [raw.types.ChatInvite(
            title="Secret", photo=raw.types.PhotoEmpty(id=0), participants_count=12, color=1, channel=True,
            participants=[ALICE, BOB])]),
        ("restrict all", lambda: client.restrict_chat_member(SUPERGROUP, 7, types.ChatPermissions(all_perms=True)),
         [updates(SUPER)]),
        ("restrict none", lambda: client.restrict_chat_member(SUPERGROUP, 7, types.ChatPermissions(all_perms=False)),
         [updates(SUPER)]),
        ("restrict messages", lambda: client.restrict_chat_member(
            SUPERGROUP, 7, types.ChatPermissions(can_send_messages=True)),
         [chat_full(channel_full(), [SUPER]), updates(SUPER)]),
        ("restrict media", lambda: client.restrict_chat_member(
            SUPERGROUP, 7, types.ChatPermissions(can_send_media_messages=False, can_pin_messages=True,
                                                 can_edit_tag=False),
            until_date=__import__("datetime").datetime.fromtimestamp(DATE + 3600)),
         [chat_full(channel_full(), [SUPER]), updates(SUPER)]),
        ("restrict open chat", lambda: client.restrict_chat_member(
            SUPERGROUP, 7, types.ChatPermissions(can_invite_users=False)),
         [chat_full(channel_full(), [SUPER_OPEN]), updates(SUPER)]),
        ("permissions all", lambda: client.set_chat_permissions(
            SUPERGROUP, types.ChatPermissions(all_perms=False, can_edit_chat_list=False)), [updates(SUPER)]),
        ("permissions all chat list", lambda: client.set_chat_permissions(
            SUPERGROUP, types.ChatPermissions(all_perms=True)), [updates(SUPER)]),
        ("permissions keep", lambda: client.set_chat_permissions(
            SUPERGROUP, types.ChatPermissions(can_change_info=False)),
         [chat_full(channel_full(), [SUPER]), updates(SUPER)]),
        ("permissions group", lambda: client.set_chat_permissions(
            GROUP, types.ChatPermissions(can_send_messages=False, can_send_media_messages=True,
                                         can_edit_chat_list=True)),
         [GROUP_FULL, GROUP_PINNED, updates(GROUP_RAW)]),
        # A community without default rights: nothing banned yet.
        ("permissions community", lambda: client.set_chat_permissions(
            COMMUNITY, types.ChatPermissions(can_edit_chat_list=False)),
         [chat_full(raw.types.CommunityFull(id=500, about="", chat_photo=raw.types.PhotoEmpty(id=0),
                                            linked_peers=[]), [COMMUNITY_RAW]), updates(COMMUNITY_RAW)]),
    ]

    data = []
    for name, call, replies in cases:
        captured.clear()
        answers.clear()
        queue[:] = replies
        try:
            result = described(await call())
        except RPCError as e:
            result = {"error": e.ID}
        assert not queue, name
        data.append({"case": name, **result, "requests": [q.write().hex() for q in captured],
                     "answers": list(answers)})

    OUT.write_text(json.dumps(data, indent=1) + "\n")


asyncio.run(main())
