#!/usr/bin/env python3
"""Golden requests of pyrofork's TON Connect and on-ramp payment methods:
every request, the answers given to them and what pyrofork gives
(gen_wallet_vectors.py's `describe`).

pyrofork's Client runs offline as gen_story_vectors.py's.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_wallet_connect_vectors.py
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

OUT = Path(__file__).resolve().parent / "pyrofork_wallet_connect.json"
r = raw.types
DATE = g.DATE

MANIFEST = r.TonConnectManifest(url="https://app.org", name="App",
                                icon=w.doc("https://app.org/i.png", True, r.DocumentAttributeImageSize(w=64, h=64)))


def session(id=1, **kwargs):
    return r.TonConnectSession(id=id, dapp_client_id="dapp", nonce=b"nonce", date=DATE, **kwargs)


SESSIONS = [
    session(1, pending=True, manifest=MANIFEST, client_id="wallet"),
    session(2, closing=True, closed=True, manifest_error=0),
    session(3, closed=True, manifest_error=5),
    session(4, manifest=r.TonConnectManifest(url="https://b.org", name="B")),
]


def request(msg_id=1, **kwargs):
    return r.TonConnectRequest(session_id=1, msg_id=msg_id, body=b"body", expires=DATE, **kwargs)


def pending(*requests):
    return r.wallet.TonConnectPending(session=SESSIONS[0], requests=list(requests))


def provider(id="ramp", **kwargs):
    return r.OnrampProviderInfo(id=id, name="Ramp", crypto_currencies=["TON", "USDT"], **kwargs)


QUOTE = r.OnrampQuote(base_currency="USD", base_amount="10", crypto_currency="TON", crypto_amount="3",
                      crypto_price="3.3", fee_amount="0.1", extra_fee_amount="0.2", network_fee_amount="0.3",
                      total_amount="10.6", payment_method="card", expires_date=DATE)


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
        if isinstance(answer, list):
            if answer and isinstance(answer[0], str):
                answers.append(g.vector([raw.core.primitives.String(s) for s in answer]))
                return list(answer)
            answers.append(g.vector([u.write() for u in answer]))
            return [TLObject.read(BytesIO(u.write())) for u in answer]
        answers.append(answer.write().hex())
        return TLObject.read(BytesIO(answer.write()))

    client.invoke = invoke

    c = client
    options = dict(payment_method_name="card", base_currency="USD", cryptocurrency_amount="3",
                   base_currency_amount="10", memo="m", theme="dark", success_return_url="https://ok",
                   fail_return_url="https://fail")
    cases = [
        ("create session", lambda: c.create_ton_connect_session("dapp", "https://app.org/m.json"), [SESSIONS[0]]),
        ("sessions", lambda: c.get_ton_connect_sessions(), [r.wallet.TonConnectSessions(sessions=SESSIONS)]),
        ("register key", lambda: c.set_ton_connect_session_wallet_client_id(1, "wallet"),
         [r.wallet.TonConnectChallenge(challenge=b"challenge", event_id=9)]),
        ("connect result", lambda: c.send_ton_connect_session_connect_result(1, b"answer", b"body", True, "trace"),
         [True]),
        ("connect result plain", lambda: c.send_ton_connect_session_connect_result(1, b"a", b"b", trace_id=""),
         [False]),
        ("next event id", lambda: c.get_ton_connect_session_next_event_id(1),
         [r.TonConnectNextEventId(event_id=12345678901)]),
        ("session pending", lambda: c.get_ton_connect_session_pending_requests(1),
         [pending(request(1, topic="t", trace_id="x"), request(2))]),
        ("dapp pending", lambda: c.get_ton_connect_dapp_pending_requests("dapp"), [pending()]),
        ("claim", lambda: c.claim_ton_connect_request(1, 2, "req", True, b"answer"), [True]),
        ("claim plain", lambda: c.claim_ton_connect_request(1, 2, "req", challenge_answer=b""), [True]),
        ("answer", lambda: c.answer_ton_connect_request(1, 2, b"body", "trace"), [True]),
        ("answer refused", lambda: c.answer_ton_connect_request(1, 2, b"body", ""), [False]),
        ("disconnect", lambda: c.disconnect_ton_connect_session(1, b"bye"), [True]),
        ("disconnect plain", lambda: c.disconnect_ton_connect_session(1, b""), [True]),
        ("providers", lambda: c.get_on_ramp_providers(),
         [[provider(supports_limits=True), provider("other", supports_base_currencies=True, supports_quote=True)]]),
        ("providers of", lambda: c.get_on_ramp_providers("TON"), [[]]),
        ("base currencies", lambda: c.get_on_ramp_provider_base_currencies("ramp", "TON"), [["USD", "EUR"]]),
        ("availability", lambda: c.get_on_ramp_payment_availability("ramp", "TON", "USD"),
         [r.OnrampAvailability(allowed=True, country_code="US", state="CA",
                               methods=[r.OnrampMethodAvailability(available=True, payment_method="card"),
                                        r.OnrampMethodAvailability(payment_method="bank")])]),
        ("availability plain", lambda: c.get_on_ramp_payment_availability("ramp", "TON", ""),
         [r.OnrampAvailability(buy_allowed=True, country_code="DE", methods=[])]),
        ("limits", lambda: c.get_on_ramp_payment_limits("ramp", "TON", "USD", "card"),
         [r.OnrampLimits(base_currency="USD", base_min_amount="1", base_max_amount="9", crypto_min_amount="2",
                         crypto_max_amount="8", payment_method="card")]),
        ("limits plain", lambda: c.get_on_ramp_payment_limits("ramp", "TON", "USD"),
         [r.OnrampLimits(base_currency="USD", base_min_amount="1", base_max_amount="9", crypto_min_amount="2",
                         crypto_max_amount="8", payment_method="")]),
        ("quote", lambda: c.get_on_ramp_payment_quote("ramp", "TON", "USD", "3", "10", "card"), [QUOTE]),
        ("quote plain", lambda: c.get_on_ramp_payment_quote("ramp", "TON", "USD", "", None, ""), [QUOTE]),
        ("payment session", lambda: c.create_on_ramp_payment_session("ramp", "TON", "EQme", **options),
         [r.OnrampSession(provider="ramp", session_id="s1", url="https://pay", expires_date=DATE)]),
        ("payment session plain", lambda: c.create_on_ramp_payment_session("ramp", "TON", "EQme", memo=""),
         [r.OnrampSession(provider="ramp", session_id="s2", url="https://pay", expires_date=0)]),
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
