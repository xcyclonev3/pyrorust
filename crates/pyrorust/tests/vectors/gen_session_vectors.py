#!/usr/bin/env python3
"""Golden requests and results of pyrofork's get_active_sessions and
dismiss_web_token: the requests it sends, the answers it gets and what it
makes of them (gen_wallet_vectors.py's `describe`).

    .venv/bin/python crates/pyrorust/tests/vectors/gen_session_vectors.py
"""
import asyncio
import json
import sys
from io import BytesIO
from pathlib import Path

from pyrogram import Client, raw, types
from pyrogram.raw.core import TLObject

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gen_story_vectors as g  # noqa: E402
import gen_wallet_vectors as w  # noqa: E402

OUT = Path(__file__).resolve().parent / "pyrofork_sessions.json"
r = raw.types


def session(hash, **kwargs):
    fields = dict(device_model="Pixel", platform="Android", system_version="14", api_id=6, app_name="Telegram",
                  app_version="11.0", date_created=g.DATE, date_active=g.DATE + 60, ip="10.0.0.1", country="ID",
                  region="Jakarta")
    fields.update(kwargs)
    return r.Authorization(hash=hash, **fields)


async def main():
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    await client.storage.open()
    await client.storage.dc_id(2)
    await client.storage.user_id(g.BOT_ID)
    await client.storage.is_bot(False)
    client.me = types.User(id=g.BOT_ID, first_name="Me", is_bot=False)
    captured, answers, queue = [], [], []

    async def invoke(query, *args, **kwargs):
        captured.append(query)
        answer = queue.pop(0)
        if isinstance(answer, bool):
            answers.append(raw.core.primitives.Bool(answer).hex())
            return answer
        answers.append(answer.write().hex())
        return TLObject.read(BytesIO(answer.write()))

    client.invoke = invoke
    c = client
    cases = [
        ("sessions", lambda: c.get_active_sessions(), [r.account.Authorizations(authorization_ttl_days=180, authorizations=[
            session(0, current=True, official_app=True),
            session(-5, password_pending=True, unconfirmed=True, encrypted_requests_disabled=True,
                    call_requests_disabled=True, date_created=0, date_active=0, app_name="Bot", api_id=99),
            session(77, encrypted_requests_disabled=True, region="", country=""),
        ])]),
        ("no sessions", lambda: c.get_active_sessions(),
         [r.account.Authorizations(authorization_ttl_days=7, authorizations=[])]),
        ("dismiss", lambda: c.dismiss_web_token("token-1"), [True]),
        ("dismiss refused", lambda: c.dismiss_web_token(""), [False]),
    ]

    out = []
    for name, call, answer_queue in cases:
        captured.clear()
        answers.clear()
        queue[:] = answer_queue
        result = w.describe(await call())
        assert not queue, name
        out.append({"case": name, "result": result, "requests": [q.write().hex() for q in captured],
                    "answers": list(answers)})

    OUT.write_text(json.dumps({"cases": out}, indent=1, ensure_ascii=False) + "\n")
    print(f"{len(out)} cases -> {OUT}")


if __name__ == "__main__":
    asyncio.run(main())
