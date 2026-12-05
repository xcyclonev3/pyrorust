#!/usr/bin/env python3
"""Golden requests of pyrofork's set_chat_draft_message and
send_text_message_draft: every request, the answers given to them and what
pyrofork returns or raises.

pyrofork's Client runs offline as a user: resolve_peer answers
inputPeerChannel(400, 4) for -1000000000400 and inputPeerUser(id, 7 * id) for
a user id.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_draft_vectors.py
"""
import asyncio
import json
from pathlib import Path

from pyrogram import Client, enums, raw, types

OUT = Path(__file__).resolve().parent / "pyrofork_drafts.json"
ME_ID = 5000000001
SUPERGROUP = -1000000000400
r = raw.types


async def main():
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    await client.storage.open()
    await client.storage.dc_id(2)
    await client.storage.user_id(ME_ID)
    await client.storage.is_bot(False)
    client.me = types.User(id=ME_ID, first_name="Me")
    captured, answers, queue = [], [], []

    async def resolve_peer(peer_id):
        if peer_id == SUPERGROUP:
            return r.InputPeerChannel(channel_id=400, access_hash=4)
        return r.InputPeerUser(user_id=peer_id, access_hash=7 * peer_id)

    async def invoke(query, *args, **kwargs):
        captured.append(query)
        answer = queue.pop(0)
        answers.append("b5757299" if answer else "379779bc")
        return answer

    client.resolve_peer = resolve_peer
    client.invoke = invoke
    bold = types.MessageEntity(type=enums.MessageEntityType.BOLD, offset=0, length=2)
    divider = types.InputRichMessage(types.RichMessageSourceBlocks([types.InputPageBlockDivider()]))

    cases = [
        ("draft", lambda: client.set_chat_draft_message(8, "**hi** there"), [True]),
        ("draft every option", lambda: client.set_chat_draft_message(
            SUPERGROUP, "<b>x</b> **y**", parse_mode=enums.ParseMode.HTML, message_thread_id=3,
            reply_to_message_id=4, disable_web_page_preview=True, invert_media=True, message_effect_id=77),
         [True]),
        ("draft entities", lambda: client.set_chat_draft_message(8, "**hi**", entities=[bold]), [False]),
        ("draft empty entities", lambda: client.set_chat_draft_message(8, "**hi**", entities=[]), [True]),
        ("draft thread", lambda: client.set_chat_draft_message(SUPERGROUP, "t", message_thread_id=3), [True]),
        ("clear draft", lambda: client.set_chat_draft_message(8), [True]),
        ("rich draft", lambda: client.set_chat_draft_message(8, rich_message=divider, reply_to_message_id=5),
         [True]),
        ("rich draft empty text", lambda: client.set_chat_draft_message(8, "", rich_message=divider), [True]),
        ("text and rich draft", lambda: client.set_chat_draft_message(8, "x", rich_message=divider), []),
        ("text draft", lambda: client.send_text_message_draft(8, 99, "**Thinking**..."), [True]),
        ("text draft every option", lambda: client.send_text_message_draft(
            SUPERGROUP, -5, "<i>a</i> **b**", parse_mode=enums.ParseMode.HTML, message_thread_id=3, can_stop=True,
            keep_on_stop=True), [True]),
        ("text draft entities", lambda: client.send_text_message_draft(8, 1, "ab", entities=[bold]), [True]),
        ("text draft empty", lambda: client.send_text_message_draft(8, 2), [True]),
    ]

    out = []
    for name, call, answer_queue in cases:
        captured.clear()
        answers.clear()
        queue[:] = answer_queue
        case = {"case": name}
        try:
            case["value"] = await call()
        except ValueError:
            case["error"] = "ValueError"
        assert not queue, name
        case["requests"] = [q.write().hex() for q in captured]
        case["answers"] = list(answers)
        out.append(case)

    OUT.write_text(json.dumps({"cases": out}, indent=1) + "\n")
    print(f"{len(out)} cases -> {OUT}")


if __name__ == "__main__":
    asyncio.run(main())
