#!/usr/bin/env python3
"""Differential vectors for the HTML/Markdown parsers, from pyrofork's pyrogram/parser (client None).

Usage (venv with pyrofork installed): python gen_pyrofork_parser_vectors.py | gzip -9n > pyrofork_parser.jsonl.gz

One JSON object per line:
  {"op": "html"|"markdown"|"markdown_strict", "input": str, "message": str, "entities": [...]}  or  {..., "error": str}
  {"op": "unparse_html"|"unparse_markdown", "text": str, "entities": [...], "output": str}
Entities are dicts of the raw entity class name ("type") and its fields. Inputs are a hand-written corpus (including
the cases of tests/parser) and random strings of markup tokens (fixed seed).
"""

import asyncio
import json
import random

import pyrogram
from pyrogram import enums, raw
from pyrogram.parser.html import HTML
from pyrogram.parser.markdown import Markdown

CORPUS = [
    "", "plain", "  padded  ", "<b>bold</b>", "<strong>s</strong>", "<i>i</i><em>e</em>", "<u>u</u>", "<s>s</s><del>d</del><strike>k</strike>",
    "<spoiler>x</spoiler>", "<code>c</code>", '<pre language="python">x = 1</pre>', "<pre>p</pre>", "<blockquote>q</blockquote>",
    "<blockquote expandable>q</blockquote>", '<a href="https://pyrogram.org/">URL</a>', '<a href="tg://user?id=123456789">m</a>',
    '<a href="">no url</a>', '<emoji id="5368324170671202286">👍</emoji>', '<emoji id="abc">x</emoji>', '<tg-time unix="1647531900" format="wDT">t</tg-time>',
    '<tg-time unix="0">t</tg-time>', '<tg-time unix="1647531900" format="r">t</tg-time>', "a &amp; b &lt; c &gt; d &quot; &#39; &#x1F600; &nbsp; &copy &notit; &unknown;",
    "<b>unclosed", "unopened</b>", "<b><i>nested</i></b>", "<b>a<i>b</b>c</i>", "<B>upper</B>", "<b >sp</b >", "<b/>", "<br/>x",
    "<!-- c --><b>x</b>", "<!doctype html>x", "<?pi x?>y", "< b>not a tag</b>", "a < b > c", "3 <3 you", "</ x>", "</>", "x</",
    "<b>👍 emoji</b> after", "😀😀<i>x</i>😀", "<a href='single'>q</a>", "<a href=bare>q</a>", '<a href="x" href="y">q</a>',
    "<script>alert(1)</script>", "<title>t</title>x", "<textarea><b>x</b></textarea>", "<b", "x <b", "x &", "x &amp", "&#", "&#;",
    "**bold**", "__italic__", "--under--", "~~strike~~", "||spoiler||", "`code`", "```py\nprint(1)\n```", "```\nnolang\n```",
    "**unclosed", "**a __b** c__", "[text](https://url)", "![👍](tg://emoji?id=5368324170671202286)", "![img](https://x.png)",
    "![t](tg://time?unix=1647531900&format=wDT)", "> quote\n> line\nafter", "**> expandable\n**> more", ">q", "[](empty)", "[a](b) [c](d)",
    "`**not bold**`", "<b>html</b> and **md**", "a_b_c", "snake_case_name", "x**y**z", "1 < 2 && 3 > 2",
]

TOKENS = ["<b>", "</b>", "<i>", "</i>", "<u>", "</u>", "<s>", "</s>", "<code>", "</code>", "<pre>", "</pre>", '<pre language="c">',
          "<spoiler>", "</spoiler>", "<blockquote>", "<blockquote expandable>", "</blockquote>", '<a href="https://e.org/?a=1&amp;b=2">', "</a>",
          '<a href="tg://user?id=42">', '<emoji id="123">', "</emoji>", '<tg-time unix="1700000000" format="t">', "</tg-time>",
          "<x>", "</x>", "<", ">", "&", "&amp;", "&lt;", "&#65;", "&#x42;", "&nbsp;", "&eacute", "&bogus;", "**", "__", "--", "~~", "||", "`",
          "```", "[", "]", "(", ")", "](", "!", "\n", "\n>", "> ", "**>", " ", "  ", "a", "b", "word", "😀", "é", "👍🏽", "\t", "\"", "'",
          "<!--", "-->", "<br/>", "/", "="]


def entity_dict(e):
    d = {"type": type(e).__name__}
    for slot in e.__slots__:
        v = getattr(e, slot)
        if v is not None:
            d[slot] = v
    return d


async def parse_vectors(rng):
    html, md = HTML(None), Markdown(None)
    inputs = list(CORPUS) + ["".join(rng.choice(TOKENS) for _ in range(rng.randint(1, 14))) for _ in range(1500)]
    for text in inputs:
        for op in ("html", "markdown", "markdown_strict"):
            try:
                if op == "html":
                    r = await html.parse(text)
                else:
                    r = await md.parse(text, op == "markdown_strict")
                out = {"op": op, "input": text, "message": r["message"], "entities": [entity_dict(e) for e in (r["entities"] or [])]}
            except Exception as e:  # noqa: BLE001
                out = {"op": op, "input": text, "error": type(e).__name__}
            print(json.dumps(out, ensure_ascii=False))


TYPES = [enums.MessageEntityType.BOLD, enums.MessageEntityType.ITALIC, enums.MessageEntityType.UNDERLINE,
         enums.MessageEntityType.STRIKETHROUGH, enums.MessageEntityType.SPOILER, enums.MessageEntityType.CODE,
         enums.MessageEntityType.PRE, enums.MessageEntityType.BLOCKQUOTE, enums.MessageEntityType.TEXT_LINK,
         enums.MessageEntityType.TEXT_MENTION, enums.MessageEntityType.CUSTOM_EMOJI, enums.MessageEntityType.URL,
         enums.MessageEntityType.FORMATTED_DATE]


def unparse_vectors(rng):
    chars = "abcdefgh <>&\"'\n😀é👍*_[]"
    for _ in range(800):
        text = "".join(rng.choice(chars) for _ in range(rng.randint(1, 30)))
        units = len(text.encode("utf-16-le")) // 2
        entities, dicts = [], []
        for _ in range(rng.randint(0, 4)):
            t = rng.choice(TYPES)
            offset = rng.randint(0, max(units - 1, 0))
            length = rng.randint(1, max(units - offset, 1))
            kw = {}
            if t == enums.MessageEntityType.TEXT_LINK:
                kw["url"] = rng.choice(["https://e.org/", "http://x.y/?a=1&b=<2>", 'q"x'])
            if t == enums.MessageEntityType.TEXT_MENTION:
                kw["user"] = pyrogram.types.User(id=rng.randint(1, 10**9))
            if t == enums.MessageEntityType.PRE:
                kw["language"] = rng.choice([None, "", "python", "c<"])
            if t == enums.MessageEntityType.CUSTOM_EMOJI:
                kw["custom_emoji_id"] = rng.randint(1, 2**62)
            if t == enums.MessageEntityType.BLOCKQUOTE:
                kw["collapsed"] = rng.choice([None, False, True])
            if t == enums.MessageEntityType.FORMATTED_DATE:
                kw.update(date=rng.randint(1, 2**31 - 1), relative=rng.choice([None, True]), short_time=rng.choice([None, True]),
                          long_date=rng.choice([None, True]), day_of_week=rng.choice([None, True]))
            entities.append(pyrogram.types.MessageEntity(type=t, offset=offset, length=length, **kw))
            d = {"type": t.name, "offset": offset, "length": length}
            for k, v in kw.items():
                if k == "user":
                    d["user_id"] = v.id
                elif v is not None:
                    d[k] = v
            dicts.append(d)
        for op in ("unparse_html", "unparse_markdown"):
            ents = [pyrogram.types.MessageEntity(**{**e.__dict__}) for e in entities] if False else list(entities)
            try:
                out = (HTML.unparse if op == "unparse_html" else Markdown.unparse)(text, pyrogram.types.List(ents))
                print(json.dumps({"op": op, "text": text, "entities": dicts, "output": out}, ensure_ascii=False))
            except Exception as e:  # noqa: BLE001
                print(json.dumps({"op": op, "text": text, "entities": dicts, "error": type(e).__name__}, ensure_ascii=False))


rng = random.Random(0x7061)
asyncio.run(parse_vectors(rng))
unparse_vectors(rng)
