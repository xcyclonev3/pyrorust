#!/usr/bin/env python3
"""Golden requests of pyrofork's Telegram Stars methods (get_stars_balance,
get_stars_transactions, get_stars_transactions_by_id, refund_star_payment,
edit_user_star_subscription, send_paid_reaction,
get_currency_exchange_rates, get_user_chat_boosts): every request, the
answers given to them and what pyrofork returns or raises.

pyrofork's Client runs offline as a bot: resolve_peer answers inputPeerSelf
for "me", inputPeerChannel(400, 4) for the supergroup -1000000000400 and
inputPeerUser(id, 7 * id) for a user id.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_stars_vectors.py
"""
import asyncio
import json
from io import BytesIO
from pathlib import Path

from pyrogram import Client, raw, types
from pyrogram.raw.core import TLObject

OUT = Path(__file__).resolve().parent / "pyrofork_stars.json"
BOT_ID = 5000000001
DATE = 1_700_000_000
CHANNEL = -1000000000400
r = raw.types

BOB = r.User(id=8, access_hash=56, first_name="Bob", username="bob")
CID = r.User(id=9, access_hash=63, first_name="Cid")


def transaction(id="t1", peer=None, **kwargs):
    return r.StarsTransaction(id=id, amount=r.StarsAmount(amount=kwargs.pop("stars", 50), nanos=kwargs.pop("nanos", 0)),
                              date=DATE, peer=peer or r.StarsTransactionPeer(peer=r.PeerUser(user_id=8)), **kwargs)


def status(*history, balance=None, users=(BOB,)):
    return r.payments.StarsStatus(balance=balance or r.StarsAmount(amount=120, nanos=5), history=list(history) or None,
                                  chats=[], users=list(users))


def boost(id="b1", **kwargs):
    return r.Boost(id=id, date=DATE, expires=DATE + 86400, **kwargs)


def boosts(*items, users=(BOB, CID)):
    return r.premium.BoostsList(count=len(items), boosts=list(items), users=list(users))


def reactions_updates(updates):
    return r.Updates(updates=updates, users=[BOB], chats=[], date=DATE, seq=0)


REACTIONS = r.MessageReactions(results=[r.ReactionCount(reaction=r.ReactionPaid(), count=5, chosen_order=0)],
                               top_reactors=[r.MessageReactor(count=5, peer_id=r.PeerUser(user_id=8), my=True)])


async def main():
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    await client.storage.open()
    await client.storage.dc_id(2)
    await client.storage.user_id(BOT_ID)
    await client.storage.is_bot(True)
    client.me = types.User(id=BOT_ID, first_name="Bot", is_bot=True)
    captured, answers, queue = [], [], []

    async def resolve_peer(peer_id):
        if peer_id in ("me", "self"):
            return r.InputPeerSelf()
        if peer_id == CHANNEL:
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
    no_updates = r.Updates(updates=[], users=[], chats=[], date=DATE, seq=0)
    tx = types.InputStarsTransaction

    cases = [
        ("balance", lambda: client.get_stars_balance(), [status()]),
        ("balance chat", lambda: client.get_stars_balance(CHANNEL), [status(balance=r.StarsAmount(amount=7, nanos=0))]),
        ("balance ton", lambda: client.get_stars_balance(8), [status(balance=r.StarsTonAmount(amount=99))]),
        ("transactions empty", lambda: client.get_stars_transactions(), [status()]),
        ("transactions", lambda: client.get_stars_transactions(CHANNEL, limit=5, offset="o", is_inbound=True,
                                                               is_ascending=True),
         [status(transaction())]),
        ("transactions outbound", lambda: client.get_stars_transactions(is_outbound=True, is_inbound=False),
         [status()]),
        ("by id", lambda: client.get_stars_transactions_by_id(tx(id="t1")), [status()]),
        ("by ids", lambda: client.get_stars_transactions_by_id([tx(id="t1", is_refund=True), tx(id="t2")], 8),
         [status()]),
        ("refund", lambda: client.refund_star_payment(8, "charge"), [no_updates]),
        ("cancel subscription", lambda: client.edit_user_star_subscription(8, "charge", True), [True]),
        ("restore subscription", lambda: client.edit_user_star_subscription(8, "charge", False), [False]),
        ("paid reaction", lambda: client.send_paid_reaction(CHANNEL, 5, 10),
         [reactions_updates([r.UpdateMessageReactions(peer=r.PeerChannel(channel_id=400), msg_id=5,
                                                      reactions=REACTIONS)])]),
        ("paid reaction nothing", lambda: client.send_paid_reaction(8, 5, 1), [reactions_updates([])]),
        ("paid reaction anonymous", lambda: client.send_paid_reaction(8, 5, 1, anonymous=True), [no_updates]),
        ("paid reaction not anonymous", lambda: client.send_paid_reaction(8, 5, 1, anonymous=False), [no_updates]),
        ("rates", lambda: client.get_currency_exchange_rates(),
         [r.payments.CurrencyRates(rates=[r.CurrencyRate(currency="USD", rate=1.5),
                                          r.CurrencyRate(currency="EUR", rate=0.25)])]),
        ("rates empty", lambda: client.get_currency_exchange_rates(), [r.payments.CurrencyRates(rates=[])]),
        ("boosts", lambda: client.get_user_chat_boosts(CHANNEL, 8),
         [boosts(boost("p", user_id=8), boost("g", gift=True, user_id=9), boost("w", giveaway=True, user_id=8,
                                                                                 giveaway_msg_id=3, stars=100,
                                                                                 unclaimed=True),
                 boost("none"), boost("unknown", user_id=77))]),
        ("boosts empty", lambda: client.get_user_chat_boosts(CHANNEL, 8), [boosts()]),
    ]
    # The transactions pyrofork can't read: it reads `stars`, the layer's field is `amount`.
    broken = [
        ("transactions read", lambda: client.get_stars_transactions(), [status(transaction())]),
    ]

    def user(u):
        return u and [u.id, u.first_name, u.username]

    def described(result, name):
        if isinstance(result, bool):
            return {"value": result}
        if isinstance(result, int):
            return {"balance": result}
        if isinstance(result, types.StarsStatus):
            b = result.balance
            return {"status": [type(b).__name__, b.amount, getattr(b, "nanos", None), len(result.history)]}
        if isinstance(result, types.MessageReactions):
            return {"reactions": [[x.type and str(x.type), x.count, x.chosen_order] for x in result.reactions],
                    "top": [[t.amount, t.from_user and t.from_user.id, t.is_top, t.is_my, t.is_anonymous] for t in
                            result.top_reactors]}
        if result is None:
            return {"none": True}
        items = list(result)
        if name.startswith("rates"):
            return {"rates": [[x.currency, x.rate] for x in items]}
        return {"boosts": [[b.boost_id, b.add_date.timestamp(), b.expiration_date.timestamp(),
                            type(b.source).__name__, user(getattr(b.source, "user", None)),
                            getattr(b.source, "giveaway_message_id", None),
                            getattr(b.source, "prize_star_count", None),
                            getattr(b.source, "is_unclaimed", None)] for b in items]}

    out = []
    for name, call, answer_queue in cases + broken:
        captured.clear()
        answers.clear()
        queue[:] = answer_queue
        case = {"case": name}
        try:
            case.update(described(await call(), name))
        except AttributeError as e:
            case["error"] = f"AttributeError: {e}"
        assert not queue or "error" in case, name
        try:
            case["requests"] = [q.write().hex() for q in captured]
            case["answers"] = list(answers)
        except AttributeError as e:
            # Telegram would never get it: invoke writes the request first
            case = {"case": name, "error": f"AttributeError: {e}", "requests": [], "answers": []}
        out.append(case)
        continue
        out.append(case)
    OUT.write_text(json.dumps({"cases": out}, indent=1, ensure_ascii=False) + "\n")
    print(f"{len(out)} cases -> {OUT}")


if __name__ == "__main__":
    asyncio.run(main())
