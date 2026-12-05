#!/usr/bin/env python3
"""Golden outputs of pyrofork's keyboard helpers (pyrogram.helpers: ikb,
bki, ntb, kb, force_reply, array_chunk) and of pyrogram.nav.Pagination.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_helper_vectors.py
"""
import json
from pathlib import Path

from pyrogram import types
from pyrogram.helpers import array_chunk, bki, force_reply, ikb, kb
from pyrogram.nav import Pagination

OUT = Path(__file__).resolve().parent / "pyrofork_helpers.json"
B = types.InlineKeyboardButton


def described(button):
    for kind in ["callback_data", "url", "switch_inline_query", "switch_inline_query_current_chat",
                 "callback_game", "user_id", "web_app", "login_url", "copy_text"]:
        value = getattr(button, kind)
        if value is not None:
            if kind == "web_app":
                value = value.url
            elif kind == "login_url":
                value = value.url
            elif kind == "callback_game":
                value = None
            elif isinstance(value, bytes):
                value = value.decode()
            return [button.text, kind, value if value is None else str(value)]
    return [button.text, None, None]


def main():
    out = {}
    out["ikb"] = [[described(b) for b in row] for row in ikb([
        ["a", ("b", "bd"), ("u", "https://u.example", "url")],
        [("s", "q", "switch_inline_query"), ("c", "cq", "switch_inline_query_current_chat")],
        [("w", types.WebAppInfo(url="https://w.example"), "web_app"), ("p", 8, "user_id"),
         ("x", "cp", "copy_text"), ("g", types.CallbackGame(), "callback_game")],
        [],
    ]).inline_keyboard]
    keyboard = types.InlineKeyboardMarkup([
        [B("a", callback_data="ad"), B("b", callback_data=b"bytes"), B("u", url="https://u.example")],
        [B("s", switch_inline_query="q"), B("c", switch_inline_query_current_chat="cq"),
         B("g", callback_game=types.CallbackGame())],
        [B("w", web_app=types.WebAppInfo(url="https://w.example")), B("e", url=""), B("n", callback_data="")],
    ])
    def value(v):
        if isinstance(v, types.CallbackGame):
            return None
        return v.decode() if isinstance(v, bytes) else v

    out["bki"] = [[[b[0], value(b[1]), b[2] if len(b) > 2 else "callback_data"] for b in row]
                  for row in bki(keyboard)]
    reply = kb([["a", "b"], ["c"]], resize_keyboard=True)
    out["kb"] = {"keyboard": reply.keyboard, "resize_keyboard": reply.resize_keyboard}
    out["force_reply"] = [force_reply().selective, force_reply(False).selective]
    out["array_chunk"] = [[n, size, array_chunk(list(range(n)), size)] for n in [0, 1, 6, 7] for size in [1, 2, 3, 10]]

    pages = []
    for n in [0, 1, 3, 4, 5, 6, 10, 16, 25, 30, 61]:
        for custom in [False, True]:
            if custom:
                p = Pagination(list(range(1, n + 1)), page_data=lambda x: f"p{x}",
                               item_data=lambda i, pg: f"i{i}", item_title=lambda i, pg: f"{i}@{pg}")
            else:
                p = Pagination(list(range(1, n + 1)))
            for page in [-1, 0, 1, 2, 3, 4, 5, 6, 8, 10, 13, 30]:
                for lines, columns in [(5, 1), (2, 2), (1, 1), (3, 2)]:
                    rows = [[[str(text), data] for text, data in row] for row in p.create(page, lines, columns)]
                    pages.append([n, custom, page, lines, columns, rows])
    out["pages"] = pages

    OUT.write_text(json.dumps(out, ensure_ascii=False) + "\n")
    print(f"{len(pages)} pages -> {OUT}")


if __name__ == "__main__":
    main()
