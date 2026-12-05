#!/usr/bin/env python3
"""Golden requests of pyrofork's translate_message_text, transcribe_audio,
summarize_message and listen_to_audio: every request, the answers given to
them and what pyrofork returns or raises.

pyrofork's Client runs offline as a user: resolve_peer answers
inputPeerChannel(400, 4) for -1000000000400 and inputPeerUser(id, 7 * id) for
a user id.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_translation_vectors.py
"""
import asyncio
import json
from io import BytesIO
from pathlib import Path

from pyrogram import Client, enums, raw, types
from pyrogram.file_id import FileId, FileType
from pyrogram.raw.core import TLObject

OUT = Path(__file__).resolve().parent / "pyrofork_translations.json"
ME_ID = 5000000001
SUPERGROUP = -1000000000400
r = raw.types

AUDIO_ID = FileId(file_type=FileType.AUDIO, dc_id=2, file_reference=b"ref", media_id=111,
                  access_hash=222).encode()
VOICE_ID = FileId(file_type=FileType.VOICE, dc_id=2, file_reference=b"ref", media_id=111,
                  access_hash=222).encode()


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
        if isinstance(answer, bool):
            answers.append("b5757299" if answer else "379779bc")
            return answer
        answers.append(answer.write().hex())
        return TLObject.read(BytesIO(answer.write()))

    client.resolve_peer = resolve_peer
    client.invoke = invoke
    bold = types.MessageEntity(type=enums.MessageEntityType.BOLD, offset=0, length=2)

    def text(t, *entities):
        return r.TextWithEntities(text=t, entities=list(entities))

    def translated(*texts):
        return r.messages.TranslateResult(result=list(texts))

    hola = text("hola mundo", r.MessageEntityBold(offset=0, length=4),
                r.MessageEntityMentionName(offset=5, length=5, user_id=8))

    cases = [
        ("translate text", lambda: client.translate_message_text("es", text="**hello** world"),
         [translated(hola)]),
        ("translate text every option", lambda: client.translate_message_text(
            "de", text="<b>a</b> **b**", parse_mode=enums.ParseMode.HTML, tone="formal"), [translated(text(""))]),
        ("translate text entities", lambda: client.translate_message_text(
            "fr", text="ab", entities=[bold], tone="neutral"), [translated(text("xy"))]),
        ("translate text empty entities", lambda: client.translate_message_text(
            "fr", text="**ab**", entities=[], tone=""), [translated(text("xy"))]),
        ("translate messages", lambda: client.translate_message_text(
            "es", chat_id=SUPERGROUP, message_ids=[4, 5], tone="casual"), [translated(hola, text("dos"))]),
        ("translate message", lambda: client.translate_message_text("es", chat_id=8, message_ids=[4]),
         [translated(text("uno"))]),
        ("translate nothing", lambda: client.translate_message_text("es", chat_id=8), []),
        ("translate none", lambda: client.translate_message_text("es", text="x"), [translated()]),
        ("transcribe", lambda: client.transcribe_audio(8, 40), [r.messages.TranscribedAudio(
            transcription_id=77, text="hello there", pending=True, trial_remains_num=2,
            trial_remains_until_date=1_800_000_000)]),
        ("transcribe done", lambda: client.transcribe_audio(SUPERGROUP, 41), [r.messages.TranscribedAudio(
            transcription_id=78, text="done")]),
        ("summarize", lambda: client.summarize_message(8, 40), [hola]),
        ("summarize every option", lambda: client.summarize_message(
            SUPERGROUP, 41, translate_to_language_code="it", tone="casual"), [text("riassunto")]),
        ("summarize neutral", lambda: client.summarize_message(
            8, 40, translate_to_language_code="", tone="neutral"), [text("")]),
        ("listen", lambda: client.listen_to_audio(AUDIO_ID, 30), [True]),
        ("listen short", lambda: client.listen_to_audio(AUDIO_ID, 2), []),
        ("listen minimum", lambda: client.listen_to_audio(AUDIO_ID, 3), [False]),
        ("listen negative", lambda: client.listen_to_audio(AUDIO_ID, -1), []),
        ("listen voice", lambda: client.listen_to_audio(VOICE_ID, 30), []),
    ]

    def entities(es):
        return es and [[e.type.name, e.offset, e.length] for e in es]

    def described(result):
        if isinstance(result, bool):
            return {"value": result}
        if isinstance(result, types.TranslatedText):
            result = [result]
        if isinstance(result, list):
            return {"translations": [[t.text, entities(t.entities)] for t in result]}
        if isinstance(result, types.TranscribedAudio):
            return {"transcription": [result.transcription_id, result.text, result.pending,
                                      result.trial_remains_num, result.trial_remains_until_date]}
        return {"text": [str(result.text), entities(result.entities)]}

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

    OUT.write_text(json.dumps({"audio_file_id": AUDIO_ID, "voice_file_id": VOICE_ID, "cases": out}, indent=1) + "\n")
    print(f"{len(out)} cases -> {OUT}")


if __name__ == "__main__":
    asyncio.run(main())
