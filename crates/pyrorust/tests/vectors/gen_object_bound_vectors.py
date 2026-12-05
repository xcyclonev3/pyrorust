#!/usr/bin/env python3
"""Golden requests of pyrofork's bound methods of chats, users, gifts and
queries (Chat.archive ... unpin_all_messages, User.archive / unarchive /
block / unblock / get_common_chats, Gift.show / hide / convert / upgrade /
transfer / wear, InlineQuery.answer, CallbackQuery.answer and its
edit_message_*): the first request each makes, refused. And pyrofork's
`Chat.full_name` and `User.mention`.

pyrofork's Client runs offline as a bot: resolve_peer answers
inputPeerChannel(400, 4) for -1000000000400 and "grp", (401, 5) for "grp2",
and inputPeerUser(id, 7 * id) for a user id.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_object_bound_vectors.py
"""
import asyncio
import json
import logging
from datetime import datetime
from pathlib import Path

from pyrogram import Client, enums, raw, types, utils
from pyrogram.file_id import FileId, FileType, ThumbnailSource

OUT = Path(__file__).resolve().parent / "pyrofork_object_bound.json"
ME_ID = 5000000001
SUPERGROUP = -1000000000400
r = raw.types

PHOTO_ID = FileId(
    file_type=FileType.PHOTO, dc_id=2, file_reference=b"ref", media_id=111, access_hash=222,
    volume_id=0, thumbnail_source=ThumbnailSource.THUMBNAIL,
    thumbnail_file_type=FileType.PHOTO, thumbnail_size="y", local_id=0,
).encode()
INLINE_ID = utils.pack_inline_message_id(r.InputBotInlineMessageID(dc_id=2, id=77, access_hash=88))


class Refused(Exception):
    pass


async def main():
    logging.disable(logging.WARNING)
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    await client.storage.open()
    await client.storage.dc_id(2)
    await client.storage.user_id(ME_ID)
    await client.storage.is_bot(True)
    client.me = types.User(id=ME_ID, first_name="Me", is_bot=True)
    captured = []

    async def resolve_peer(peer_id):
        if peer_id in (SUPERGROUP, "grp"):
            return r.InputPeerChannel(channel_id=400, access_hash=4)
        if peer_id == "grp2":
            return r.InputPeerChannel(channel_id=401, access_hash=5)
        if peer_id in ("me", "self"):
            return r.InputPeerSelf()
        return r.InputPeerUser(user_id=peer_id, access_hash=7 * peer_id)

    async def invoke(query, *args, **kwargs):
        captured.append(query)
        raise Refused()

    client.resolve_peer = resolve_peer
    client.invoke = invoke

    group = types.Chat(id=SUPERGROUP, type=enums.ChatType.SUPERGROUP, username="grp", client=client)
    plain_group = types.Chat(id=SUPERGROUP, type=enums.ChatType.SUPERGROUP, client=client)
    private = types.Chat(id=8, type=enums.ChatType.PRIVATE, client=client)
    user = types.User(id=8, first_name="Bob", client=client)
    gift = types.Gift(id=77, message_id=5, client=client)
    keyboard = types.InlineKeyboardMarkup([[types.InlineKeyboardButton("Go", callback_data="go")]])

    def message(chat_id, chat_type, business=None):
        return types.Message(id=10, chat=types.Chat(id=chat_id, type=chat_type, client=client),
                             business_connection_id=business, client=client)

    def query(message=None, inline=None):
        return types.CallbackQuery(client=client, id="123", from_user=user, chat_instance="1", message=message,
                                   inline_message_id=inline, data=b"go")

    in_group = query(message(SUPERGROUP, enums.ChatType.SUPERGROUP))
    in_business = query(message(8, enums.ChatType.PRIVATE, "bc1"))
    inline = query(inline=INLINE_ID)
    # An ephemeral message is edited before the message under it.
    in_ephemeral = query(message(SUPERGROUP, enums.ChatType.SUPERGROUP))
    in_ephemeral.ephemeral_message = types.EphemeralMessage(
        client=client, id=3, chat=types.Chat(id=SUPERGROUP, type=enums.ChatType.SUPERGROUP, client=client),
        receiver=user)
    inline_query = types.InlineQuery(client=client, id="456", from_user=user, query="q", offset="",
                                     chat_type=enums.ChatType.PRIVATE)
    photo = types.InputMediaPhoto(PHOTO_ID, caption="p")

    cases = [
        ("chat archive", lambda: group.archive()),
        ("chat unarchive", lambda: private.unarchive()),
        ("chat set title", lambda: group.set_title("T")),
        ("chat set description", lambda: group.set_description("D")),
        ("chat ban member", lambda: group.ban_member(8)),
        ("chat ban member until", lambda: group.ban_member(
            8, until_date=datetime.fromtimestamp(1_800_000_000), revoke_messages=True)),
        ("chat unban member", lambda: group.unban_member(8)),
        ("chat restrict member", lambda: group.restrict_member(8, types.ChatPermissions(can_send_messages=True))),
        ("chat restrict member until", lambda: group.restrict_member(
            8, types.ChatPermissions(), until_date=datetime.fromtimestamp(1_800_000_000))),
        ("chat promote member", lambda: group.promote_member(8)),
        ("chat promote member title", lambda: group.promote_member(
            8, types.ChatPrivileges(can_pin_messages=True), title="Boss")),
        ("chat join", lambda: group.join()),
        ("chat join by id", lambda: plain_group.join()),
        ("chat join other username", lambda: types.Chat(
            id=SUPERGROUP, type=enums.ChatType.SUPERGROUP, username="grp2", client=client).join()),
        ("chat leave", lambda: group.leave()),
        ("chat export invite link", lambda: group.export_invite_link()),
        ("chat get member", lambda: group.get_member(8)),
        ("chat get members", lambda: collect(group.get_members())),
        ("chat get members query", lambda: collect(group.get_members("bo", limit=5))),
        ("chat add members", lambda: group.add_members([8, 9])),
        ("chat mark unread", lambda: group.mark_unread()),
        ("chat set protected content", lambda: group.set_protected_content(True)),
        ("chat unpin all messages", lambda: group.unpin_all_messages()),
        ("user archive", lambda: user.archive()),
        ("user unarchive", lambda: user.unarchive()),
        ("user block", lambda: user.block()),
        ("user unblock", lambda: user.unblock()),
        ("user common chats", lambda: user.get_common_chats()),
        ("gift show", lambda: gift.show()),
        ("gift hide", lambda: gift.hide()),
        ("gift convert", lambda: gift.convert()),
        ("gift upgrade", lambda: gift.upgrade()),
        ("gift transfer", lambda: gift.transfer(9)),
        # pyrofork's wear gives the coroutine of set_emoji_status without awaiting it (D182).
        ("gift wear", lambda: twice(gift.wear())),
        ("inline answer", lambda: inline_query.answer([], cache_time=10, is_personal=True, next_offset="n")),
        ("callback answer", lambda: in_group.answer()),
        ("callback answer options", lambda: in_group.answer("hi", show_alert=True, url="https://u.example",
                                                            cache_time=5)),
        ("callback edit text", lambda: in_group.edit_message_text(
            "**t**", disable_web_page_preview=True, reply_markup=keyboard)),
        ("callback edit text business", lambda: in_business.edit_message_text("t")),
        ("callback edit text inline", lambda: inline.edit_message_text("t", reply_markup=keyboard)),
        ("callback edit caption", lambda: in_group.edit_message_caption("c")),
        ("callback edit caption business given", lambda: in_business.edit_message_caption(
            "c", business_connection_id="bc2")),
        ("callback edit media", lambda: in_group.edit_message_media(photo, reply_markup=keyboard)),
        ("callback edit media business given", lambda: in_business.edit_message_media(
            photo, business_connection_id="bc2")),
        ("callback edit media inline", lambda: inline.edit_message_media(photo)),
        ("callback edit reply markup", lambda: in_group.edit_message_reply_markup(keyboard)),
        ("callback edit reply markup business", lambda: in_business.edit_message_reply_markup(keyboard)),
        ("callback edit reply markup business given", lambda: in_business.edit_message_reply_markup(
            None, business_connection_id="bc2")),
        ("callback edit reply markup inline", lambda: inline.edit_message_reply_markup(keyboard)),
        ("callback edit text ephemeral", lambda: in_ephemeral.edit_message_text("**t**", reply_markup=keyboard)),
        ("callback edit caption ephemeral", lambda: in_ephemeral.edit_message_caption("c")),
        ("callback edit media ephemeral", lambda: in_ephemeral.edit_message_media(photo)),
        ("callback edit reply markup ephemeral", lambda: in_ephemeral.edit_message_reply_markup(keyboard)),
    ]

    async def twice(coroutine):
        return await (await coroutine)

    async def collect(gen):
        return [x async for x in gen]

    out = []
    for name, call in cases:
        captured.clear()
        try:
            await call()
        except Refused:
            pass
        else:
            raise AssertionError(f"{name}: not refused")
        assert len(captured) == 1, name
        out.append({"case": name, "requests": [q.write().hex() for q in captured]})

    names = []
    for first, last, title in [("Ann", "Lee", None), ("Ann", None, "T"), (None, "Lee", None), ("", "", "T"),
                               (None, None, "T"), (None, None, None), ("", None, "")]:
        names.append([first, last, title, types.Chat(id=1, type=enums.ChatType.PRIVATE, first_name=first,
                                                     last_name=last, title=title).full_name])
    mentions = []
    for first in ["Bob", "<b>&'\"", "", None]:
        u = types.User(id=8, first_name=first, client=client)
        for style in [enums.ParseMode.DEFAULT, enums.ParseMode.HTML, enums.ParseMode.MARKDOWN,
                      enums.ParseMode.DISABLED]:
            client.parse_mode = style
            mentions.append([first, style.name, str(u.mention), u.mention("x <y>")])

    OUT.write_text(json.dumps({"photo_id": PHOTO_ID, "inline_message_id": INLINE_ID, "cases": out,
                               "full_names": names, "mentions": mentions}, indent=1, ensure_ascii=False) + "\n")
    print(f"{len(out)} cases -> {OUT}")


if __name__ == "__main__":
    asyncio.run(main())
