#!/usr/bin/env python3
"""Golden requests of pyrofork's AI text composition methods
(compose_text_with_ai, fix_text_with_ai, compose_rich_message_with_ai and the
text composition style methods): every request, the answers given to them
and what pyrofork returns or raises.

pyrofork's Client runs offline as the user 5000000001.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_text_composition_vectors.py
"""
import asyncio
import json
from io import BytesIO
from pathlib import Path

from pyrogram import Client, enums, raw, types
from pyrogram.raw.core import TLObject

OUT = Path(__file__).resolve().parent / "pyrofork_text_composition.json"
ME_ID = 5000000001
r = raw.types

BOB = r.User(id=8, access_hash=56, first_name="Bob")


def text(t, *entities):
    return r.TextWithEntities(text=t, entities=list(entities))


EXAMPLE = r.AiComposeToneExample(from_peer=text("hello"), to=text("ahoy", r.MessageEntityItalic(offset=0, length=4)))
MINE = r.AiComposeTone(creator=True, id=900, access_hash=901, slug="my-style", title="Mine", emoji_id=66,
                       prompt="Be brief", installs_count=3, author_id=ME_ID, example_english=EXAMPLE)
BOBS = r.AiComposeTone(id=910, access_hash=911, slug="bobs", title="Bob's", installs_count=40, author_id=8)
HIDDEN = r.AiComposeTone(id=920, access_hash=921, slug="hidden", title="Hidden")
TONES = r.aicompose.Tones(hash=1, tones=[
    r.AiComposeToneDefault(tone="formal", emoji_id=0, title="Formal"),
    r.AiComposeToneDefault(tone="pirate", emoji_id=55, title="Pirate"), MINE, BOBS, HIDDEN], users=[BOB])
NOT_MODIFIED = r.aicompose.TonesNotModified()


async def main():
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    await client.storage.open()
    await client.storage.dc_id(2)
    await client.storage.user_id(ME_ID)
    await client.storage.is_bot(False)
    client.me = types.User(id=ME_ID, first_name="Me")
    captured, answers, queue = [], [], []

    async def invoke(query, *args, **kwargs):
        captured.append(query)
        answer = queue.pop(0)
        if isinstance(answer, bool):
            answers.append("b5757299" if answer else "379779bc")
            return answer
        answers.append(answer.write().hex())
        return TLObject.read(BytesIO(answer.write()))

    client.invoke = invoke
    divider = types.InputRichMessage(types.RichMessageSourceBlocks([types.InputPageBlockDivider()]))
    composed = r.messages.ComposedMessageWithAI(result_text=text("Hello there", r.MessageEntityBold(offset=0, length=5)))
    rich = r.messages.ComposedRichMessageWithAI(result=r.RichMessage(
        blocks=[r.PageBlockDivider(), r.PageBlockDivider()], photos=[], documents=[]))
    formal = types.TextCompositionStyle(name="formal", title="Formal", is_custom=False)
    custom = types.TextCompositionStyle(name="abc", title="Abc", is_custom=True)

    cases = [
        ("compose", lambda: client.compose_text_with_ai("**hi** there"), [composed]),
        ("compose every option", lambda: client.compose_text_with_ai(
            "<b>a</b> **b**", translate_to_language_code="es", style="pirate", add_emojis=True,
            parse_mode=enums.ParseMode.HTML), [TONES, composed]),
        ("compose custom style", lambda: client.compose_text_with_ai("x", style="my-style"), [TONES, composed]),
        ("compose slug", lambda: client.compose_text_with_ai("x", style="cool_one-2"), [NOT_MODIFIED, composed]),
        ("compose unknown style", lambda: client.compose_text_with_ai("x", style="no way"), [TONES]),
        ("compose style object", lambda: client.compose_text_with_ai("x", style=formal), [composed]),
        ("compose empty entities", lambda: client.compose_text_with_ai(
            "**x**", entities=[], translate_to_language_code="", style=""), [composed]),
        ("fix", lambda: client.fix_text_with_ai("teh **cat**"), [r.messages.ComposedMessageWithAI(
            result_text=text("the cat"), diff_text=text("the cat", r.MessageEntityStrike(offset=0, length=3)))]),
        ("fix entities", lambda: client.fix_text_with_ai(
            "ab", entities=[types.MessageEntity(type=enums.MessageEntityType.BOLD, offset=0, length=2)]),
         [composed]),
        ("compose rich", lambda: client.compose_rich_message_with_ai(
            divider, translate_to_language_code="fr", style="formal", custom_prompt="Make it fun",
            add_emojis=True), [rich]),
        ("compose rich custom style", lambda: client.compose_rich_message_with_ai(divider, style=custom), [rich]),
        ("compose rich named style", lambda: client.compose_rich_message_with_ai(divider, style="formal"),
         [TONES, rich]),
        ("compose rich plain", lambda: client.compose_rich_message_with_ai(divider), [rich]),
        ("styles", lambda: client.get_text_composition_styles(), [TONES]),
        ("styles not modified", lambda: client.get_text_composition_styles(), [NOT_MODIFIED]),
        ("search", lambda: client.search_text_composition_style("my-style"), [TONES, r.aicompose.Tones(
            hash=0, tones=[BOBS], users=[BOB])]),
        ("search several", lambda: client.search_text_composition_style(custom), [TONES]),
        ("search not modified", lambda: client.search_text_composition_style("zz"), [NOT_MODIFIED, NOT_MODIFIED]),
        ("search no style", lambda: client.search_text_composition_style(""), []),
        ("add", lambda: client.add_text_composition_style(custom), [True]),
        ("remove", lambda: client.remove_text_composition_style("formal"), [TONES, True]),
        ("create", lambda: client.create_text_composition_style("T", 66, "prompt", show_creator=True), [MINE]),
        ("create hidden", lambda: client.create_text_composition_style("T", 66, "prompt"), [HIDDEN]),
        ("edit", lambda: client.edit_text_composition_style(
            "my-style", title="New", custom_emoji_id=7, prompt="p", show_creator=False), [TONES, MINE]),
        ("edit nothing", lambda: client.edit_text_composition_style(custom), [BOBS]),
        ("delete", lambda: client.delete_text_composition_style("cool_one"), [NOT_MODIFIED, False]),
        ("example", lambda: client.get_text_composition_style_example("formal", 2), [TONES, EXAMPLE]),
        ("example first", lambda: client.get_text_composition_style_example(custom), [EXAMPLE]),
    ]

    def entities(es):
        return es and [[e.type.name, e.offset, e.length] for e in es]

    def formatted(t):
        return t and [str(t.text), entities(t.entities)]

    def style(s):
        return s and [s.name, s.title, s.is_custom, s.custom_emoji_id, s.is_creator, s.install_count, s.prompt,
                      s.creator and s.creator.id,
                      s.english_example and [formatted(s.english_example.source_text),
                                             formatted(s.english_example.result_text)], s.link]

    def described(result):
        if isinstance(result, bool):
            return {"value": result}
        if result is None or isinstance(result, types.TextCompositionStyle):
            return {"style": style(result)}
        if isinstance(result, list):
            return {"styles": [style(s) for s in result]}
        if isinstance(result, types.FixedText):
            return {"fixed": [formatted(result.text), formatted(result.diff_text)]}
        if isinstance(result, types.TextCompositionStyleExample):
            return {"example": [formatted(result.source_text), formatted(result.result_text)]}
        if isinstance(result, types.RichMessage):
            return {"rich": len(result.blocks)}
        return {"text": formatted(result)}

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

    OUT.write_text(json.dumps({"cases": out}, indent=1) + "\n")
    print(f"{len(out)} cases -> {OUT}")


if __name__ == "__main__":
    asyncio.run(main())
