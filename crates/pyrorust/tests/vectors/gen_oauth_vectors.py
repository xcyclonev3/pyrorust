#!/usr/bin/env python3
"""Golden OAuth requests of pyrofork: get_oauth_link_info (its link
normalization included), accept_oauth_request, decline_oauth_request and
check_oauth_request_match_code: the requests it sends, the answers it gets
and what it makes of them (gen_wallet_vectors.py's `describe`), or its
error.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_oauth_vectors.py
"""
import asyncio
import json
import sys
from io import BytesIO
from pathlib import Path

from pyrogram import Client, errors, raw, types
from pyrogram.raw.core import TLObject

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gen_story_vectors as g  # noqa: E402
import gen_wallet_vectors as w  # noqa: E402

OUT = Path(__file__).resolve().parent / "pyrofork_oauth.json"
r = raw.types

BOT = r.User(id=21, access_hash=3, first_name="Auth", username="auth_bot", bot=True, bot_info_version=1)
REQUEST = r.UrlAuthResultRequest(
    bot=BOT, domain="example.org", request_write_access=True, request_phone_number=True, match_codes_first=True,
    is_app=True, browser="Firefox", platform="Linux", ip="1.2.3.4", region="Jakarta, ID",
    match_codes=["12", "34"], user_id_hint=8, verified_app_name="Example")
PLAIN = r.UrlAuthResultRequest(bot=r.UserEmpty(id=5), domain="plain.org", match_codes=[], user_id_hint=0)

LINKS = [
    "tg://oauth?token=abc",
    "TG:oauth?token=a b&token=second",
    "tg:///oauth/?token=x%2By#frag",
    "tg://oauth?token=",
    "tg://resolve?domain=oauth&startapp=app+1",
    "tg://resolve?domain=oauth&startapp=s&post=1",
    "tg://resolve?domain=oauth&startapp=s&post=",
    "tg://resolve?domain=other&startapp=s",
    "tg://resolve/?startapp=%2Fx&domain=oauth",
    "https://t.me/oauth?token=x",
    "tg://o%61uth?token=t",
    "tg://oauth/extra?token=t",
    "tg://oauth?=v&token=ü&b",
    "tg:/oauth?token=a%26b",
    "tg://join?domain=oauth&startapp=s",
    "tg://oauth?t%6Fken=k",
    "",
]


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
    accepted = r.UrlAuthResultAccepted(url="https://example.org/done")
    cases = [(f"link {i}", (lambda link: lambda: c.get_oauth_link_info(link))(link), [REQUEST])
             for i, link in enumerate(LINKS)]
    cases += [
        ("info", lambda: c.get_oauth_link_info("tg://oauth?token=t", in_app_origin="https://app.org"), [REQUEST]),
        ("info plain", lambda: c.get_oauth_link_info("tg://oauth?token=t", in_app_origin=""), [PLAIN]),
        ("info accepted", lambda: c.get_oauth_link_info("tg://oauth?token=t"), [accepted]),
        ("info default", lambda: c.get_oauth_link_info("tg://oauth?token=t"), [r.UrlAuthResultDefault()]),
        ("accept", lambda: c.accept_oauth_request("tg://oauth?token=t", match_code="12", allow_write_access=True,
                                                  allow_phone_number_access=True), [accepted]),
        ("accept toast", lambda: c.accept_oauth_request("tg://oauth?token=t"), [r.UrlAuthResultAccepted()]),
        ("accept default", lambda: c.accept_oauth_request("u", match_code=""), [r.UrlAuthResultDefault()]),
        ("accept request", lambda: c.accept_oauth_request("u"), [PLAIN]),
        ("decline", lambda: c.decline_oauth_request("tg://oauth?token=t"), [True]),
        ("match code", lambda: c.check_oauth_request_match_code("tg://oauth?token=t", "34"), [True]),
        ("wrong match code", lambda: c.check_oauth_request_match_code("u", ""), [False]),
    ]

    out = []
    for name, call, answer_queue in cases:
        captured.clear()
        answers.clear()
        queue[:] = answer_queue
        try:
            result = w.describe(await call())
        except ValueError as e:
            result = f"ValueError: {e}"
        except errors.RPCError as e:
            result = f"error:{e.CODE}:{e.ID}"
        if captured:
            assert not queue, name
        out.append({"case": name, "result": result, "requests": [q.write().hex() for q in captured],
                    "answers": list(answers)})

    OUT.write_text(json.dumps({"links": LINKS, "cases": out}, indent=1, ensure_ascii=False) + "\n")
    print(f"{len(out)} cases -> {OUT}")


if __name__ == "__main__":
    asyncio.run(main())
