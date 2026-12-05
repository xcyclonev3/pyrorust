#!/usr/bin/env python3
"""Golden answers of pyrofork's set filters (user, chat, topic) and of its
regex filter on inline and pre-checkout queries: every filter of a list
against every update of a list, and the sets changed while in use.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_filter_set_vectors.py
"""
import asyncio
import json
from pathlib import Path

from pyrogram import enums, filters, types

OUT = Path(__file__).resolve().parent / "pyrofork_filter_sets.json"


def user(u):
    if u is None:
        return None
    return types.User(id=u["id"], username=u.get("username"), is_self=u.get("is_self"),
                      usernames=[types.Username(username=n) for n in u.get("usernames", [])] or None)


def chat(c):
    if c is None:
        return None
    return types.Chat(id=c["id"], type=enums.ChatType.SUPERGROUP, username=c.get("username"),
                      usernames=[types.Username(username=n) for n in c.get("usernames", [])] or None)


MESSAGES = [
    {"from_user": None, "chat": None},
    {"from_user": {"id": 8}, "chat": {"id": 8}},
    {"from_user": {"id": 9, "username": "Bob"}, "chat": {"id": -100400, "username": "Group"}},
    {"from_user": {"id": 10, "username": "", "usernames": ["Alt", "second"]},
     "chat": {"id": -100500, "usernames": ["Chan", "other"]}},
    {"from_user": {"id": 11, "is_self": True}, "chat": {"id": 11}},
    {"from_user": {"id": 11, "is_self": True}, "chat": {"id": 11}, "outgoing": True},
    {"from_user": {"id": 12}, "chat": {"id": -100500, "usernames": ["Chan"]}, "outgoing": True},
    {"from_user": {"id": 13, "username": "me"}, "chat": {"id": 13, "username": "ME"}},
    {"from_user": {"id": 14}, "chat": {"id": -100600}, "is_topic_message": True, "message_thread_id": 3},
    {"from_user": {"id": 14}, "chat": {"id": -100600}, "is_topic_message": False, "message_thread_id": 3},
    {"from_user": {"id": 14}, "chat": {"id": -100600}, "is_topic_message": True, "message_thread_id": 1},
]

USER_FILTERS = [[], [8], [8, 9], ["bob"], ["@BOB"], ["Bob@"], ["alt"], ["ALT"], ["second"], ["me"], ["self"],
                ["Me"], ["SELF"], [-100400], ["group"], ["chan"], [13]]
CHAT_FILTERS = [[], [8], [-100400], ["group"], ["@Group"], ["chan"], ["other"], ["me"], ["self"], [11],
                ["ME"], [-100500], [13]]
TOPIC_FILTERS = [[], [3], [1], [1, 3], [4]]


async def main():
    messages = []
    for d in MESSAGES:
        m = types.Message(id=1, from_user=user(d["from_user"]), chat=chat(d["chat"]),
                          outgoing=d.get("outgoing"), is_topic_message=d.get("is_topic_message"),
                          message_thread_id=d.get("message_thread_id"))
        messages.append(m)

    async def answers(make, items_list, updates):
        out = []
        for items in items_list:
            f = make(items)
            row = []
            for u in updates:
                try:
                    row.append(bool(await f(None, u)))
                except AttributeError:
                    # A pre-checkout query without payload has no `matches`.
                    row.append("AttributeError")
            out.append([items, row])
        return out

    result = {"messages": MESSAGES}
    result["user"] = await answers(filters.user, USER_FILTERS, messages)
    result["chat"] = await answers(filters.chat, CHAT_FILTERS, messages)
    result["topic"] = await answers(filters.topic, TOPIC_FILTERS, messages)

    # The set changed while in use.
    f = filters.user([8])
    steps = [bool(await f(None, messages[2]))]
    f.add("bob")
    steps.append(bool(await f(None, messages[2])))
    f.discard("bob")
    steps.append(bool(await f(None, messages[2])))
    f.add(9)
    steps.append(bool(await f(None, messages[2])))
    f.clear()
    steps.append(bool(await f(None, messages[1])))
    result["changes"] = steps

    # Inline queries and pre-checkout queries: users and regex.
    queries = [("", 8, "bob"), ("hello", 8, "bob"), ("say hello", 9, None), ("bye", 10, "x")]
    inline = [types.InlineQuery(id="1", from_user=user({"id": i, "username": n}), query=q, offset="", chat_type=enums.ChatType.PRIVATE)
              for q, i, n in queries]
    result["inline_queries"] = queries
    result["inline_regex"] = await answers(lambda p: filters.regex(p), ["hello", "^h", "", "b.e"], inline)
    result["inline_user"] = await answers(filters.user, [[8], ["bob"], [10], []], inline)
    payloads = ["", "order-1", "x"]
    checkouts = [types.PreCheckoutQuery(id="1", from_user=user({"id": 8}), currency="XTR", total_amount=1,
                                        payload=p) for p in payloads]
    result["payloads"] = payloads
    result["checkout_regex"] = await answers(lambda p: filters.regex(p), ["order", "^x$", ""], checkouts)

    OUT.write_text(json.dumps(result) + "\n")
    print(f"-> {OUT}")


if __name__ == "__main__":
    asyncio.run(main())
