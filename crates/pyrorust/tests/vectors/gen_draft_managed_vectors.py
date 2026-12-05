#!/usr/bin/env python3
"""Golden pending messages, stopped message drafts and managed bot updates
of pyrofork: updateUserTyping (its draft actions; the other actions have no
high-level update) and updateManagedBot as its dispatcher parses them (the
object and its handler, null for none), field by field
(gen_wallet_vectors.py's `describe`; entities by type, offset, length and
user id; chats by id, type and username; a rich message by its block count
and flags).

    .venv/bin/python crates/pyrorust/tests/vectors/gen_draft_managed_vectors.py
"""
import asyncio
import json
import sys
from pathlib import Path

from pyrogram import Client, raw, types

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gen_story_vectors as g  # noqa: E402
import gen_wallet_vectors as w  # noqa: E402
import gen_wallet_update_vectors as wu  # noqa: E402

OUT = Path(__file__).resolve().parent / "pyrofork_draft_managed_updates.json"
r = raw.types

BOT = r.User(id=21, access_hash=3, first_name="Managed", username="managed_bot", bot=True, bot_info_version=1)
USERS = [g.BOB, g.CID, r.UserEmpty(id=13), BOT]

TEXT = r.TextWithEntities(text="hi there you", entities=[
    r.MessageEntityBold(offset=0, length=2),
    r.MessageEntityMentionName(offset=3, length=5, user_id=9),
])
RICH = r.RichMessage(blocks=[r.PageBlockParagraph(text=r.TextPlain(text="a")),
                             r.PageBlockParagraph(text=r.TextPlain(text="b"))], photos=[], documents=[], rtl=True)


def typing(action, user_id=8, top_msg_id=None):
    return r.UpdateUserTyping(user_id=user_id, action=action, top_msg_id=top_msg_id)


def describe(o):
    if isinstance(o, types.MessageEntity):
        return [o.type.name, o.offset, o.length, o.user.id if o.user else None]
    if isinstance(o, types.Chat):
        return [o.id, o.type.name, o.username]
    if isinstance(o, types.RichMessage):
        return [len(o.blocks), o.is_rtl, o.is_full]
    if isinstance(o, list):
        return [describe(x) for x in o]
    if isinstance(o, (types.PendingMessage, types.MessageDraftStopped)):
        return {k: describe(v) for k, v in vars(o).items() if not k.startswith("_")}
    return w.describe(o)


async def main():
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    await client.storage.open()
    await client.storage.dc_id(2)
    await client.storage.user_id(g.BOT_ID)
    await client.storage.is_bot(True)
    client.me = types.User(id=g.BOT_ID, first_name="Test bot", is_bot=True)

    users = {u.id: wu.read(u) for u in USERS}
    updates = [
        ("text draft", typing(r.SendMessageTextDraftAction(random_id=77, text=TEXT, can_stop=True), top_msg_id=4)),
        ("empty text draft", typing(r.SendMessageTextDraftAction(random_id=-1, text=r.TextWithEntities(
            text="", entities=[]), keep_on_stop=True), user_id=99)),
        ("rich draft", typing(r.SendMessageRichMessageDraftAction(random_id=78, rich_message=RICH, can_stop=True),
         user_id=9)),
        ("draft of a deleted user", typing(r.SendMessageTextDraftAction(random_id=1, text=TEXT), user_id=13)),
        ("stopped", typing(r.SendMessageStopDraftAction(random_id=77), top_msg_id=6)),
        ("stopped of an unknown user", typing(r.SendMessageStopDraftAction(random_id=-3), user_id=99)),
        ("stopped without draft", typing(r.SendMessageStopDraftAction(random_id=0))),
        ("typing", typing(r.SendMessageTypingAction())),
        ("managed bot", r.UpdateManagedBot(user_id=8, bot_id=21, qts=1)),
        ("managed bot of unknown users", r.UpdateManagedBot(user_id=99, bot_id=13, qts=2)),
    ]
    out = {"users": [u.write().hex() for u in USERS], "updates": []}
    for name, update in updates:
        parser = client.dispatcher.update_parsers[type(update)]
        parsed, handler = await parser(wu.read(update), users, {})
        result = None if parsed is None else {"handler": handler.__name__, "result": describe(parsed)}
        out["updates"].append({"case": name, "update": update.write().hex(), "parsed": result})

    OUT.write_text(json.dumps(out, indent=1, ensure_ascii=False) + "\n")
    print(f"{len(out['updates'])} cases -> {OUT}")


if __name__ == "__main__":
    asyncio.run(main())
