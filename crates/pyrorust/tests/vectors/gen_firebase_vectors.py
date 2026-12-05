#!/usr/bin/env python3
"""Golden Firebase phone number verification logins of pyrofork:
init_firebase_pnv_login, finish_firebase_pnv_login and firebase_pnv_sign_up:
the requests it sends, the answers it gets, what it makes of them
(gen_wallet_vectors.py's `describe`; entities by type, offset and length)
and the account it stores.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_firebase_vectors.py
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

OUT = Path(__file__).resolve().parent / "pyrofork_firebase.json"
r = raw.types

USER = r.User(id=4242, access_hash=1, first_name="New", phone="15550000000", is_self=True)
TERMS = r.help.TermsOfService(id=r.DataJSON(data="tos-1"), text="Be nice", popup=True, entities=[
    r.MessageEntityBold(offset=0, length=2), r.MessageEntityTextUrl(offset=3, length=4, url="https://t.org")])
PLAIN_TERMS = r.help.TermsOfService(id=r.DataJSON(data="tos-2"), text="", entities=[])
INTENT = r.auth.FirebasePnvIntent(nonce="n0nce", digital_credential_payload="{\"p\": 1}")


def describe(o):
    if isinstance(o, types.MessageEntity):
        return [o.type.name, o.offset, o.length]
    if isinstance(o, list):
        return [describe(x) for x in o]
    if isinstance(o, types.TermsOfService):
        return {k: describe(v) for k, v in vars(o).items() if not k.startswith("_")}
    return w.describe(o)


async def main():
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    await client.storage.open()
    await client.storage.dc_id(2)
    captured, answers, queue = [], [], []

    async def invoke(query, *args, **kwargs):
        captured.append(query)
        answer = queue.pop(0)
        answers.append(answer.write().hex())
        return TLObject.read(BytesIO(answer.write()))

    client.invoke = invoke
    c = client
    cases = [
        ("intent", lambda: c.init_firebase_pnv_login(), [INTENT]),
        ("intent except", lambda: c.init_firebase_pnv_login(except_ids=[1, -2]), [INTENT]),
        ("intent except none", lambda: c.init_firebase_pnv_login(except_ids=[]), [INTENT]),
        ("finish", lambda: c.finish_firebase_pnv_login("g-token"), [r.auth.Authorization(user=USER)]),
        ("finish terms", lambda: c.finish_firebase_pnv_login("g"),
         [r.auth.AuthorizationSignUpRequired(terms_of_service=TERMS)]),
        ("finish plain terms", lambda: c.finish_firebase_pnv_login("g"),
         [r.auth.AuthorizationSignUpRequired(terms_of_service=PLAIN_TERMS)]),
        ("finish no terms", lambda: c.finish_firebase_pnv_login(""), [r.auth.AuthorizationSignUpRequired()]),
        ("sign up", lambda: c.firebase_pnv_sign_up("New", "User", disable_notification=True),
         [r.auth.Authorization(user=USER)]),
        ("sign up short", lambda: c.firebase_pnv_sign_up("New"), [r.auth.AuthorizationSignUpRequired()]),
    ]

    out = []
    for name, call, answer_queue in cases:
        captured.clear()
        answers.clear()
        queue[:] = answer_queue
        await client.storage.user_id(None)
        await client.storage.is_bot(None)
        result = describe(await call())
        assert not queue, name
        out.append({"case": name, "result": result, "requests": [q.write().hex() for q in captured],
                    "answers": list(answers),
                    "stored": [await client.storage.user_id(), await client.storage.is_bot()]})

    OUT.write_text(json.dumps({"cases": out}, indent=1, ensure_ascii=False) + "\n")
    print(f"{len(out)} cases -> {OUT}")


if __name__ == "__main__":
    asyncio.run(main())
