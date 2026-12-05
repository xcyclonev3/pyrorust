#!/usr/bin/env python3
"""Golden QR code logins of pyrofork's sign_in_qrcode: the requests it
sends (on the data center it moves to as well), the answers it gets, what it
gives (a login token, with the link it shows as a QR code, or the account)
and what it stores. pyrofork needs the `qrcode` package to print the QR
code: a stub here keeps the link it gets. Its move to another data center
is followed with a fake session and key.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_qrcode_vectors.py
"""
import asyncio
import json
import sys
import types as pytypes
from io import BytesIO
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

links = []


class QRCode:
    def __init__(self, **kwargs):
        pass

    def add_data(self, data):
        links.append(data)

    def make(self, fit):
        pass

    def print_ascii(self):
        pass


qrcode = pytypes.ModuleType("qrcode")
qrcode.QRCode = QRCode
qrcode.constants = pytypes.SimpleNamespace(ERROR_CORRECT_L=1)
sys.modules["qrcode"] = qrcode

from pyrogram import Client, raw, types  # noqa: E402
from pyrogram.methods.auth import sign_in_qrcode as module  # noqa: E402
from pyrogram.raw.core import TLObject  # noqa: E402

import gen_story_vectors as g  # noqa: E402
import gen_wallet_vectors as w  # noqa: E402

OUT = Path(__file__).resolve().parent / "pyrofork_qrcode.json"
r = raw.types

USER = r.User(id=4242, access_hash=1, first_name="Qr", is_self=True)
SUCCESS = r.auth.LoginTokenSuccess(authorization=r.auth.Authorization(user=USER))


async def main():
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    await client.storage.open()
    await client.storage.dc_id(2)
    await client.storage.test_mode(False)
    captured, answers, queue = [], [], []

    class FakeSession:
        def __init__(self, *args, **kwargs):
            pass

        async def invoke(self, query, *args, **kwargs):
            captured.append(query)
            answer = queue.pop(0)
            answers.append(answer.write().hex())
            return TLObject.read(BytesIO(answer.write()))

        async def start(self):
            pass

        async def stop(self):
            pass

    class FakeAuth:
        def __init__(self, *args, **kwargs):
            pass

        async def create(self):
            return b"k" * 256

    module.Session = FakeSession
    module.Auth = FakeAuth
    client.session = FakeSession()
    cases = [
        ("token", [r.auth.LoginToken(expires=g.DATE, token=b"\xfb\xef\xff-token")]),
        ("token short", [r.auth.LoginToken(expires=0, token=b"ab")]),
        ("success", [SUCCESS]),
        ("migrate", [r.auth.LoginTokenMigrateTo(dc_id=4, token=b"moved"), SUCCESS]),
        ("migrate no success", [r.auth.LoginTokenMigrateTo(dc_id=5, token=b"m"),
                                r.auth.LoginToken(expires=1, token=b"t")]),
    ]

    out = []
    for name, answer_queue in cases:
        captured.clear()
        answers.clear()
        links.clear()
        queue[:] = answer_queue
        await client.storage.dc_id(2)
        await client.storage.user_id(None)
        await client.storage.is_bot(None)
        try:
            result = w.describe(await client.sign_in_qrcode())
        except Exception as e:  # pyrofork's RPCError("Unknown response type ...")
            result = f"error: {type(e).__name__}"
        assert not queue, name
        out.append({"case": name, "result": result, "links": list(links),
                    "requests": [q.write().hex() for q in captured], "answers": list(answers),
                    "stored": [await client.storage.dc_id(), await client.storage.user_id(),
                               await client.storage.is_bot()]})

    OUT.write_text(json.dumps({"cases": out}, indent=1, ensure_ascii=False) + "\n")
    print(f"{len(out)} cases -> {OUT}")


if __name__ == "__main__":
    asyncio.run(main())
