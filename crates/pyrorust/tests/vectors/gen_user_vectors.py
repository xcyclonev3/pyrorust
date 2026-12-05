#!/usr/bin/env python3
"""Golden requests of pyrofork's user methods (block_user, unblock_user,
set_username, update_birthday, update_personal_chat, update_profile,
set_emoji_status, get_default_emoji_statuses, get_common_chats,
delete_profile_photos and the web browser settings methods): every
request, the answers given to them and what pyrofork returns or raises.

pyrofork's Client runs offline as a user: resolve_peer answers
inputPeerChannel(400, 4) for -1000000000400 and inputPeerUser(id, 7 * id) for
a user id. The photo file ids are pyrofork's, in the JSON's `photo_ids`.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_user_vectors.py
"""
import asyncio
import json
from datetime import datetime
from io import BytesIO
from pathlib import Path

from pyrogram import Client, raw, types
from pyrogram.raw.core import Long, TLObject, Vector

OUT = Path(__file__).resolve().parent / "pyrofork_users.json"
ME_ID = 5000000001
DATE = 1_700_000_000
CHANNEL = -1000000000400
r = raw.types

BOB = r.User(id=8, access_hash=56, first_name="Bob")
SUPER = r.Channel(id=400, access_hash=4, title="Super", photo=r.ChatPhotoEmpty(), date=DATE, megagroup=True)
GROUP = r.Chat(id=50, title="Group", photo=r.ChatPhotoEmpty(), participants_count=3, date=DATE, version=1)


def photo(photo_id):
    return r.Photo(id=photo_id, access_hash=photo_id * 3, file_reference=b"fr", date=DATE, dc_id=2,
                   sizes=[r.PhotoSize(type="x", w=800, h=600, size=1000)])


def exception(domain, favicon=None):
    return r.WebDomainException(domain=domain, url=f"https://{domain}/p", title=domain.upper(), favicon=favicon)


async def main():
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    await client.storage.open()
    await client.storage.dc_id(2)
    await client.storage.user_id(ME_ID)
    await client.storage.is_bot(False)
    client.me = types.User(id=ME_ID, first_name="Me")
    captured, answers, queue = [], [], []

    async def resolve_peer(peer_id):
        if peer_id == CHANNEL:
            return r.InputPeerChannel(channel_id=400, access_hash=4)
        return r.InputPeerUser(user_id=peer_id, access_hash=7 * peer_id)

    async def invoke(query, *args, **kwargs):
        captured.append(query)
        answer = queue.pop(0)
        if isinstance(answer, bool):
            answers.append("b5757299" if answer else "379779bc")
            return answer
        if isinstance(answer, list):
            answers.append(Vector(answer, Long).hex())
            return answer
        answers.append(answer.write().hex())
        return TLObject.read(BytesIO(answer.write()))

    client.resolve_peer = resolve_peer
    client.invoke = invoke
    empty = r.Updates(updates=[], users=[], chats=[], date=DATE, seq=0)
    photo_ids = [types.Photo._parse(client, photo(i)).file_id for i in (70, 71)]
    document_id = types.Document._parse(client, r.Document(
        id=90, access_hash=1, file_reference=b"fr", date=DATE, mime_type="text/plain", size=1, dc_id=2,
        attributes=[], thumbs=[]), "a.txt").file_id
    settings = r.account.WebBrowserSettings(
        open_external_browser=True, external_exceptions=[exception("ext.example", 77)],
        inapp_exceptions=[exception("in.example"), exception("app.example")], hash=5)
    collectible = r.EmojiStatusCollectible(
        collectible_id=9, document_id=10, title="Cap", slug="cap-9", pattern_document_id=11, center_color=1,
        edge_color=2, pattern_color=3, text_color=4, until=DATE)

    cases = [
        ("block", lambda: client.block_user(8), [True]),
        ("unblock", lambda: client.unblock_user(8), [False]),
        ("username", lambda: client.set_username("new_name"), [BOB]),
        ("username none", lambda: client.set_username(None), [BOB]),
        ("birthday", lambda: client.update_birthday(5, 6), [True]),
        ("birthday year", lambda: client.update_birthday(5, 6, 1990), [False]),
        ("personal chat", lambda: client.update_personal_chat(CHANNEL), [True]),
        ("profile", lambda: client.update_profile(first_name="A", last_name="", bio="Hi"), [BOB]),
        ("profile nothing", lambda: client.update_profile(), [BOB]),
        ("emoji status", lambda: client.set_emoji_status(types.EmojiStatus(
            custom_emoji_id=5, until_date=datetime.fromtimestamp(1_800_000_000))), [True]),
        ("emoji status forever", lambda: client.set_emoji_status(types.EmojiStatus(custom_emoji_id=6)), [True]),
        ("emoji status gift", lambda: client.set_emoji_status(types.EmojiStatus(
            gift_id=9, custom_emoji_id=5, until_date=datetime.fromtimestamp(1_800_000_001))),
         [True]),
        ("emoji status none", lambda: client.set_emoji_status(), [False]),
        ("default emoji statuses", lambda: client.get_default_emoji_statuses(), [r.account.EmojiStatuses(
            hash=1, statuses=[r.EmojiStatus(document_id=1, until=DATE + 1), collectible])]),
        ("common chats", lambda: client.get_common_chats(8), [r.messages.Chats(chats=[SUPER, GROUP])]),
        ("common chats slice", lambda: client.get_common_chats(9), [r.messages.ChatsSlice(count=9, chats=[GROUP])]),
        ("common chats not a user", lambda: client.get_common_chats(CHANNEL), []),
        ("delete photos", lambda: client.delete_profile_photos(photo_ids), [[70, 71]]),
        ("delete photo", lambda: client.delete_profile_photos(photo_ids[1]), [[]]),
        ("delete not a photo", lambda: client.delete_profile_photos([photo_ids[0], document_id]), []),
        ("browser", lambda: client.get_web_browser_settings(), [settings]),
        ("browser not modified", lambda: client.get_web_browser_settings(),
         [r.account.WebBrowserSettingsNotModified()]),
        ("browser change", lambda: client.change_web_browser_settings(False, True), [settings]),
        ("browser exception", lambda: client.add_web_browser_settings_exception("https://x.example", False),
         [empty]),
        ("browser exception external", lambda: client.add_web_browser_settings_exception("https://y.example", True),
         [empty]),
        ("browser remove exception", lambda: client.remove_web_browser_settings_exception("https://x.example"),
         [empty]),
        ("browser remove all", lambda: client.remove_all_web_browser_settings_exceptions(), [settings]),
    ]

    def status(s):
        return [s.custom_emoji_id, s.gift_id, s.until_date and int(s.until_date.timestamp()), s.title, s.name,
                s.pattern_custom_emoji_id, s.center_color, s.edge_color, s.pattern_color, s.text_color]

    def described(result):
        if isinstance(result, bool):
            return {"value": result}
        if result is None or isinstance(result, types.WebBrowserSettings):
            return {"settings": result and [
                result.open_external_browser, result.display_close_button,
                [[e.url, e.domain, e.title, e.favicon_custom_emoji_id]
                 for e in result.external_exceptions + result.in_app_exceptions],
                len(result.external_exceptions)]}
        if result and isinstance(result[0], types.EmojiStatus):
            return {"statuses": [status(s) for s in result]}
        return {"chats": [[c.id, c.type.name, c.title] for c in result]}

    out = []
    for name, call, answer_queue in cases:
        captured.clear()
        answers.clear()
        queue[:] = answer_queue
        case = {"case": name}
        try:
            case.update(described(await call()))
        except ValueError:
            case["error"] = "ValueError"
        assert not queue, name
        case["requests"] = [q.write().hex() for q in captured]
        case["answers"] = list(answers)
        out.append(case)

    OUT.write_text(json.dumps({"photo_ids": photo_ids, "document_id": document_id, "cases": out}, indent=1) + "\n")
    print(f"{len(out)} cases -> {OUT}")


if __name__ == "__main__":
    asyncio.run(main())
