#!/usr/bin/env python3
"""Golden requests of pyrofork's TON wallet methods that change it or send:
delete_ton_wallet, replace_ton_wallet, enable_ton_wallet_backup,
disable_ton_wallet_backup(_with_proof), export_ton_wallet_secret_phrase,
get_ton_wallet_encrypted_secret_phrase_part, send_ton_wallet_transfer and
send_ton_center_api_request: every request, the answers given to them and
what pyrofork gives (gen_wallet_vectors.py's `describe`).

The SRP proof of a password and the random id of a transfer are random:
they are zeroed in the requests written (the test zeroes pyrorust's).
get_session is the client's: every data center answers from the queue, and
the data center asked for is written.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_wallet_admin_vectors.py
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
from gen_password_vectors import password  # noqa: E402

import pyrogram.methods.wallet.get_ton_wallet_encrypted_secret_phrase_part as part_module  # noqa: E402
import pyrogram.methods.wallet.send_ton_center_api_request as center_module  # noqa: E402

OUT = Path(__file__).resolve().parent / "pyrofork_wallet_admin.json"
r = raw.types
DATE = g.DATE
KEY = w.KEY
SIGNATURE = bytes(range(64))
PROOF = types.TonWalletOwnershipProof(public_key=KEY, timestamp=DATE, signature=SIGNATURE)
STATE = r.WalletState(backup_enabled=True, address="EQme", public_key=KEY, balance=5)


def config(webfile_dc_id):
    return r.Config(date=DATE, expires=DATE, test_mode=False, this_dc=2, dc_options=[], dc_txt_domain_name="",
                    chat_size_max=0, megagroup_size_max=0, forwarded_count_max=0, online_update_period_ms=0,
                    offline_blur_timeout_ms=0, offline_idle_timeout_ms=0, online_cloud_timeout_ms=0,
                    notify_cloud_delay_ms=0, notify_default_delay_ms=0, push_chat_period_ms=0, push_chat_limit=0,
                    edit_time_limit=0, revoke_time_limit=0, revoke_pm_time_limit=0, rating_e_decay=0,
                    stickers_recent_limit=0, channels_read_media_period=0, call_receive_timeout_ms=0,
                    call_ring_timeout_ms=0, call_connect_timeout_ms=0, call_packet_timeout_ms=0, me_url_prefix="",
                    caption_length_max=0, message_length_max=0, webfile_dc_id=webfile_dc_id)


def sent(gasless=False, transaction=None):
    return r.UpdateSentWalletTransaction(gasless=gasless, msg_hash="hash", transaction=transaction)


def written(query):
    """The request as written, its random parts zeroed."""
    password = getattr(query, "password", None)
    if isinstance(password, r.InputCheckPasswordSRP):
        query.password = r.InputCheckPasswordSRP(srp_id=password.srp_id, A=bytes(len(password.A)),
                                                 M1=bytes(len(password.M1)))
    if isinstance(query, raw.functions.wallet.SendTransfer):
        query.random_id = 0
    return query.write().hex()


async def main():
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    await client.storage.open()
    await client.storage.dc_id(2)
    await client.storage.user_id(g.BOT_ID)
    await client.storage.is_bot(False)
    client.me = types.User(id=g.BOT_ID, first_name="Me", is_bot=False)
    captured, answers, queue, dcs = [], [], [], []

    async def resolve_peer(peer_id):
        if peer_id in ("me", "self"):
            return r.InputPeerSelf()
        peer_id = int(peer_id)
        if peer_id <= -1000000000000:
            channel_id = -peer_id - 1000000000000
            return r.InputPeerChannel(channel_id=channel_id, access_hash=channel_id // 100)
        return r.InputPeerUser(user_id=peer_id, access_hash=7 * peer_id)

    async def invoke(query, *args, **kwargs):
        captured.append(query)
        answer = queue.pop(0)
        if isinstance(answer, errors.RPCError):
            answers.append(f"error:{answer.CODE}:{answer.ID}")
            raise answer
        if isinstance(answer, list):
            answers.append(g.vector([u.write() for u in answer]))
            return [TLObject.read(BytesIO(u.write())) for u in answer]
        answers.append(answer.write().hex())
        return TLObject.read(BytesIO(answer.write()))

    class Session:
        def __init__(self, dc_id):
            self.dc_id = dc_id

        async def invoke(self, query, *args, **kwargs):
            dcs.append(self.dc_id)
            return await invoke(query)

    async def get_session(client, dc_id, is_media=False):
        return Session(dc_id)

    client.resolve_peer = resolve_peer
    client.invoke = invoke
    part_module.get_session = get_session
    center_module.get_session = get_session

    c = client
    short = r.UpdateShort(update=sent(True), date=DATE)
    full = r.Updates(updates=[r.UpdateConfig(), sent(False, w.TRANSACTIONS[0]), sent(True)], users=[g.BOB],
                     chats=[], date=DATE, seq=0)
    data = r.toncenter.ApiResponse(response=r.DataJSON(data='{"ok": true}'))
    bad_key = types.TonWalletOwnershipProof(public_key=KEY[:31], timestamp=DATE, signature=SIGNATURE)
    bad_signature = types.TonWalletOwnershipProof(public_key=KEY, timestamp=DATE, signature=SIGNATURE + b"x")
    cases = [
        ("delete", lambda: c.delete_ton_wallet(), [r.WalletStateEmpty()]),
        ("delete with password", lambda: c.delete_ton_wallet("secret"), [password(True), r.WalletStateEmpty()]),
        ("delete empty password", lambda: c.delete_ton_wallet(""), [r.WalletStateEmpty(creating=True)]),
        ("replace", lambda: c.replace_ton_wallet(PROOF, b"anchor", "secret"), [password(True), STATE]),
        ("replace no anchor", lambda: c.replace_ton_wallet(PROOF, b""), [STATE]),
        ("replace bad key", lambda: c.replace_ton_wallet(bad_key, password="secret"), []),
        ("enable backup", lambda: c.enable_ton_wallet_backup([b"one", b"two"]), [STATE]),
        ("enable backup with proof", lambda: c.enable_ton_wallet_backup([b"p"], PROOF), [STATE]),
        ("enable backup bad signature", lambda: c.enable_ton_wallet_backup([b"p"], bad_signature), []),
        ("disable backup", lambda: c.disable_ton_wallet_backup(), [STATE]),
        ("disable backup with password", lambda: c.disable_ton_wallet_backup("secret"), [password(True), STATE]),
        ("disable backup with proof", lambda: c.disable_ton_wallet_backup_with_proof(PROOF), [STATE]),
        ("disable backup bad key", lambda: c.disable_ton_wallet_backup_with_proof(bad_key), []),
        ("export phrase", lambda: c.export_ton_wallet_secret_phrase("secret"),
         [password(True), r.wallet.SecretPhraseParts(token="tok", dcs=[1, 3])]),
        ("export phrase no password", lambda: c.export_ton_wallet_secret_phrase(),
         [r.wallet.SecretPhraseParts(token="tok", dcs=[])]),
        ("phrase part", lambda: c.get_ton_wallet_encrypted_secret_phrase_part("tok", KEY, 2),
         [r.wallet.EncryptedSecretPhrasePart(data=b"encrypted")]),
        ("transfer", lambda: c.send_ton_wallet_transfer(b"normal", b"gasless", 8), [full]),
        ("transfer short", lambda: c.send_ton_wallet_transfer(b"normal", b""), [short]),
        ("transfer none", lambda: c.send_ton_wallet_transfer(b"normal", user_id="me"),
         [r.Updates(updates=[r.UpdateConfig()], users=[], chats=[], date=DATE, seq=0)]),
        ("transfer channel", lambda: c.send_ton_wallet_transfer(b"normal", user_id=g.CHANNEL), []),
        ("toncenter get", lambda: c.send_ton_center_api_request("getBalance", query="a=1"), [config(2), data]),
        ("toncenter post", lambda: c.send_ton_center_api_request("send", payload="{}"), [data]),
        ("toncenter empty", lambda: c.send_ton_center_api_request("x", query="", payload=None), [data]),
        ("toncenter empty payload", lambda: c.send_ton_center_api_request("x", payload=""), [data]),
        ("toncenter both", lambda: c.send_ton_center_api_request("x", query="q", payload="p"), []),
    ]

    out = []
    for name, call, answer_queue in cases:
        captured.clear()
        answers.clear()
        dcs.clear()
        queue[:] = answer_queue
        try:
            result = w.describe(await call())
        except ValueError as e:
            result = f"ValueError: {e}"
        assert not queue, name
        out.append({"case": name, "result": result, "requests": [written(q) for q in captured],
                    "answers": list(answers), "dcs": list(dcs)})

    OUT.write_text(json.dumps({"cases": out}, indent=1, ensure_ascii=False) + "\n")
    print(f"{len(out)} cases -> {OUT}")


if __name__ == "__main__":
    asyncio.run(main())
