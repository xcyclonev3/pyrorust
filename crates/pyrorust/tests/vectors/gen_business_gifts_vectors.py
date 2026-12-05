#!/usr/bin/env python3
"""Golden requests of pyrofork's get_business_account_gifts,
delete_business_account_gift, set_business_account_gift_settings and the
argument checks of set_business_account_profile_photo: every request, the
answers given to them and the gifts pyrofork reads, field by field.

pyrofork's Client runs offline as a bot: resolve_peer answers
inputPeerChannel(400, 4) for the channel -1000000000400 and
inputPeerUser(id, 7 * id) for a user id; the business connection "bc1" is
user 8's. A request through the connection is recorded as Client.invoke
sends it: wrapped in invokeWithBusinessConnection.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_business_gifts_vectors.py
"""
import asyncio
import json
import sys
from io import BytesIO
from pathlib import Path

from pyrogram import Client, raw, types
from pyrogram.raw.core import TLObject

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gen_gift_vectors as g  # noqa: E402

OUT = Path(__file__).resolve().parent / "pyrofork_business_gifts.json"
BOT_ID = g.BOT_ID
DATE = g.DATE
CHANNEL = g.CHANNEL
BC = "bc1"
r = raw.types

CONNECTION = r.Updates(updates=[r.UpdateBotBusinessConnect(connection=r.BotBusinessConnection(
    connection_id=BC, user_id=8, dc_id=2, date=DATE), qts=1)], users=[g.BOB], chats=[], date=DATE, seq=0)


async def main():
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    await client.storage.open()
    await client.storage.dc_id(2)
    await client.storage.user_id(BOT_ID)
    await client.storage.is_bot(True)
    client.me = types.User(id=BOT_ID, first_name="Bot", is_bot=True)
    captured, answers, queue = [], [], []

    async def resolve_peer(peer_id):
        if int(peer_id) == CHANNEL:
            return r.InputPeerChannel(channel_id=400, access_hash=4)
        return r.InputPeerUser(user_id=int(peer_id), access_hash=7 * int(peer_id))

    async def invoke(query, *args, business_connection_id=None, **kwargs):
        if business_connection_id is not None:
            query = raw.functions.InvokeWithBusinessConnection(connection_id=business_connection_id, query=query)
        captured.append(query)
        answer = queue.pop(0)
        if answer is True or answer is False:
            answers.append("b5757299" if answer else "379779bc")
            return answer
        answers.append(answer.write().hex())
        return TLObject.read(BytesIO(answer.write()))

    client.resolve_peer = resolve_peer
    client.invoke = invoke

    async def collect(gen):
        return [x async for x in gen]

    page = g.saved_gifts(g.saved(g.regular(3), msg_id=11, saved_id=5),
                         g.saved(g.unique(id=12), saved_id=6), next_offset="n1")
    last = g.saved_gifts(g.saved(g.regular(13), name_hidden=True, can_upgrade=True))
    empty = g.saved_gifts()
    accepted = types.AcceptedGiftTypes
    PRIVACY = r.GlobalPrivacySettings(display_gifts_button=True)
    cases = [
        ("gifts", lambda: collect(client.get_business_account_gifts(BC)), [CONNECTION, page, last]),
        ("gifts filters", lambda: collect(client.get_business_account_gifts(
            BC, exclude_unsaved=True, exclude_saved=True, exclude_unlimited=True, exclude_limited=True,
            exclude_upgraded=True, sort_by_price=True, limit=1, offset="o")), [CONNECTION, page]),
        ("gifts upgradable", lambda: collect(client.get_business_account_gifts(
            BC, exclude_upgradable=True, limit=-5)), [CONNECTION, page, last]),
        ("gifts unupgradable", lambda: collect(client.get_business_account_gifts(
            BC, exclude_unupgradable=True)), [CONNECTION, empty]),
        ("gifts empty page with offset", lambda: collect(client.get_business_account_gifts(BC)),
         [CONNECTION, g.saved_gifts(next_offset="n2")]),
        ("gifts empty offset", lambda: collect(client.get_business_account_gifts(BC)),
         [CONNECTION, g.saved_gifts(g.saved(g.regular(3)), next_offset="")]),
        ("delete message gift", lambda: client.delete_business_account_gift(BC, 31), [True]),
        ("delete chat gift", lambda: client.delete_business_account_gift(BC, "-1000000000400_7"), [True]),
        ("delete user gift", lambda: client.delete_business_account_gift(BC, "8_9"), [False]),
        ("delete link", lambda: client.delete_business_account_gift(BC, "https://t.me/nft/Cake-5"), [True]),
        ("delete string id", lambda: client.delete_business_account_gift(BC, "32"), [True]),
        ("delete not an int", lambda: client.delete_business_account_gift(BC, "Cake"), []),
        ("settings all", lambda: client.set_business_account_gift_settings(BC, True, accepted()), [PRIVACY]),
        ("settings none", lambda: client.set_business_account_gift_settings(BC, False, accepted(
            unlimited_gifts=False, limited_gifts=False, unique_gifts=False, premium_subscription=False,
            gifts_from_channels=False)), [PRIVACY]),
        ("settings some", lambda: client.set_business_account_gift_settings(BC, True, accepted(
            limited_gifts=False, gifts_from_channels=False)), [PRIVACY]),
        ("settings unique", lambda: client.set_business_account_gift_settings(BC, False, accepted(
            unique_gifts=False)), [PRIVACY]),
        ("settings premium", lambda: client.set_business_account_gift_settings(BC, True, accepted(
            unlimited_gifts=False, premium_subscription=False)), [PRIVACY]),
        ("photo none", lambda: client.set_business_account_profile_photo(BC), []),
        ("photo both", lambda: client.set_business_account_profile_photo(BC, photo="a.jpg", video="b.mp4"), []),
        ("photo start without video", lambda: client.set_business_account_profile_photo(
            BC, photo="a.jpg", video_start_ts=1.0), []),
        ("photo negative start", lambda: client.set_business_account_profile_photo(
            BC, video="b.mp4", video_start_ts=-1.0), []),
        ("photo not a file", lambda: client.set_business_account_profile_photo(BC, photo="/no/such/file.jpg"),
         []),
    ]

    def gift(x):
        return GIFT(x)

    out = []
    for name, call, answer_queue in cases:
        captured.clear()
        answers.clear()
        queue[:] = answer_queue
        case = {"case": name}
        try:
            result = await call()
            case["value"] = [gift(x) for x in result] if isinstance(result, list) else result
        except (ValueError, TypeError) as e:
            case["error"] = type(e).__name__
        assert not queue, name
        case["requests"] = [q.write().hex() for q in captured]
        case["answers"] = list(answers)
        out.append(case)

    OUT.write_text(json.dumps({"cases": out}, indent=1, ensure_ascii=False) + "\n")
    print(f"{len(out)} cases -> {OUT}")


GIFT = None

if __name__ == "__main__":
    # The gift description of gen_gift_vectors.py, field by field.
    import inspect
    source = inspect.getsource(g.main)
    start = source.index("    def ts(d):")
    end = source.index("    def described(result):")
    namespace = {}
    exec("\n".join(line[4:] for line in source[start:end].splitlines()), namespace)
    GIFT = namespace["gift"]
    asyncio.run(main())
