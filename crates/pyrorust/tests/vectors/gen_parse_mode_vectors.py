#!/usr/bin/env python3
"""Golden texts of pyrofork's `set_parse_mode`: the example of its docstring
(a text sent after each `set_parse_mode`, then with a parse mode given to
the method) as pyrofork's parser makes it (the message and its raw
entities, hex).

    .venv/bin/python crates/pyrorust/tests/vectors/gen_parse_mode_vectors.py
"""
import asyncio
import json
from pathlib import Path

from pyrogram import Client, enums

OUT = Path(__file__).resolve().parent / "pyrofork_parse_mode.json"
TEXT = "{}. **markdown** and <i>html</i>"


async def main():
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    cases = []

    async def case(n, given=None):
        parsed = await client.parser.parse(TEXT.format(n), given)
        cases.append({
            "global": client.parse_mode.name,
            "given": given.name if given else None,
            "text": TEXT.format(n),
            "message": parsed["message"],
            "entities": [e.write().hex() for e in parsed["entities"] or []],
            "no_entities": parsed["entities"] is None,
        })

    await case(1)
    for n, mode in enumerate([enums.ParseMode.MARKDOWN, enums.ParseMode.HTML, enums.ParseMode.DISABLED,
                              enums.ParseMode.DEFAULT], start=2):
        client.set_parse_mode(mode)
        await case(n)
    client.set_parse_mode(enums.ParseMode.DISABLED)
    await case(6, enums.ParseMode.HTML)
    await case(7, enums.ParseMode.DEFAULT)

    OUT.write_text(json.dumps({"cases": cases}, indent=1, ensure_ascii=False) + "\n")
    print(f"{len(cases)} cases -> {OUT}")


if __name__ == "__main__":
    asyncio.run(main())
