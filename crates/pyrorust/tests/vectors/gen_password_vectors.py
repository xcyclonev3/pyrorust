#!/usr/bin/env python3
"""Golden requests of pyrofork's enable_cloud_password,
change_cloud_password and remove_cloud_password: every request, the answers
given to them and what pyrofork returns or raises.

The new salt and the SRP proof are random: the test checks their shape and
the verifier, then compares the rest byte for byte.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_password_vectors.py
"""
import asyncio
import json
from io import BytesIO
from pathlib import Path

from pyrogram import Client, raw, types
from pyrogram.crypto.prime import CURRENT_DH_PRIME
from pyrogram.raw.core import TLObject

OUT = Path(__file__).resolve().parent / "pyrofork_password.json"
ME_ID = 5000000001
r = raw.types
P = CURRENT_DH_PRIME.to_bytes(256, "big")


def algo(salt1):
    return r.PasswordKdfAlgoSHA256SHA256PBKDF2HMACSHA512iter100000SHA256ModPow(
        salt1=salt1, salt2=b"salt2-" + salt1, g=3, p=P)


def password(has_password):
    return r.account.Password(
        has_password=has_password or None,
        current_algo=algo(b"current") if has_password else None,
        srp_B=pow(3, 1234567, CURRENT_DH_PRIME).to_bytes(256, "big") if has_password else None,
        srp_id=99 if has_password else None, hint="old" if has_password else None,
        new_algo=algo(b"new"), new_secure_algo=r.SecurePasswordKdfAlgoUnknown(), secure_random=b"r")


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
    cases = [
        ("enable", lambda: client.enable_cloud_password("secret", hint="hint", email="a@b.c"),
         [password(False), True]),
        ("enable plain", lambda: client.enable_cloud_password("secret"), [password(False), False]),
        ("enable again", lambda: client.enable_cloud_password("secret"), [password(True)]),
        ("change", lambda: client.change_cloud_password("secret", "newer", new_hint="h2"), [password(True), True]),
        ("change none", lambda: client.change_cloud_password("secret", "newer"), [password(False)]),
        ("remove", lambda: client.remove_cloud_password("secret"), [password(True), True]),
        ("remove none", lambda: client.remove_cloud_password("secret"), [password(False)]),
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
