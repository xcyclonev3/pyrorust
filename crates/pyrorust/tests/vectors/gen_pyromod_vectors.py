#!/usr/bin/env python3
"""What pyrofork's pyromod Identifier.matches and count_populated give, and
which listener get_listener_matching_with_data chooses.

pyrofork's identifier fields are a value, a list of values or None; an
update's lists can hold None (a chat or user without username). pyrorust's
fields are lists without None.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_pyromod_vectors.py
"""
import itertools
import json
import random
from pathlib import Path

from pyrogram import Client, enums, types

OUT = Path(__file__).resolve().parent / "pyrofork_pyromod.json"
FIELDS = ["inline_message_id", "chat_id", "message_id", "from_user_id"]

# The values of each field: patterns (as users give them) and updates' data.
PATTERNS = {
    "inline_message_id": [None, "AAA", ["AAA"], ["BBB", "AAA"], ["BBB"], []],
    "chat_id": [None, 7, "bob", [7], [8, "bob"], [8], [], -1001, ["alice"]],
    "message_id": [None, 5, [5], [6, 5], [6], []],
    "from_user_id": [None, 9, "carol", [9, "dave"], [10], []],
}
DATA = {
    "inline_message_id": [None, "AAA", "BBB"],
    "chat_id": [None, [7, "bob"], [7, None], [None, None], [8, None], 7, [-1001, "chan"], "bob"],
    "message_id": [None, 5, 6, [5]],
    "from_user_id": [None, [9, "carol"], [9, None], [None, None], [10, "dave"], 9],
}


def identifier(values):
    return types.Identifier(**values)


def main():
    cases = []
    # Every pattern against every update value of each field, the others unset.
    for field in FIELDS:
        for pattern, data in itertools.product(PATTERNS[field], DATA[field]):
            p = identifier({field: pattern})
            d = identifier({field: data})
            cases.append([{field: pattern}, {field: data}, p.matches(d), p.count_populated()])
    # Every field at once.
    rng = random.Random(7)
    for _ in range(300):
        pattern = {f: rng.choice(PATTERNS[f]) for f in FIELDS}
        data = {f: rng.choice(DATA[f]) for f in FIELDS}
        cases.append([pattern, data, identifier(pattern).matches(identifier(data)),
                      identifier(pattern).count_populated()])

    # The listener get_listener_matching_with_data chooses: the first with the most fields set.
    client = Client("pyromod", api_id=1, api_hash="x", in_memory=True)
    listeners = [
        {"chat_id": 7},
        {"chat_id": 7, "from_user_id": 9},
        {"from_user_id": [9, 10]},
        {"chat_id": [7, 8], "from_user_id": 9},
        {"message_id": 5, "chat_id": 7, "from_user_id": "carol"},
        {},
        {"chat_id": "bob", "message_id": [5, 6], "from_user_id": 10},
    ]
    for i, values in enumerate(listeners):
        client.listeners[enums.ListenerTypes.MESSAGE].append(types.Listener(
            listener_type=enums.ListenerTypes.MESSAGE, filters=None, unallowed_click_alert=True,
            identifier=identifier(values), callback=i))
    choices = []
    for data in [
        {"chat_id": [7, "bob"], "message_id": 5, "from_user_id": [9, "carol"]},
        {"chat_id": [7, None], "message_id": 1, "from_user_id": [9, None]},
        {"chat_id": [8, "bob"], "message_id": 6, "from_user_id": [10, "dave"]},
        {"chat_id": [8, None], "message_id": 1, "from_user_id": [11, None]},
        {"chat_id": [7, None], "message_id": 1, "from_user_id": [None, None]},
        {"chat_id": [None, None], "message_id": 1, "from_user_id": [10, None]},
    ]:
        listener = client.get_listener_matching_with_data(identifier(data), enums.ListenerTypes.MESSAGE)
        many = client.get_many_listeners_matching_with_data(identifier(data), enums.ListenerTypes.MESSAGE)
        choices.append(["data", data, listener and listener.callback, [m.callback for m in many]])
    for pattern in [{"chat_id": 7}, {"from_user_id": 9}, {"chat_id": [8, "bob"]}, {}, {"message_id": 6}]:
        listener = client.get_listener_matching_with_identifier_pattern(
            identifier(pattern), enums.ListenerTypes.MESSAGE)
        many = client.get_many_listeners_matching_with_identifier_pattern(
            identifier(pattern), enums.ListenerTypes.MESSAGE)
        choices.append(["pattern", pattern, listener and listener.callback, [m.callback for m in many]])

    OUT.write_text(json.dumps({"listeners": listeners, "matches": cases, "choices": choices}, indent=0) + "\n")
    print(f"{len(cases)} cases, {len(choices)} choices -> {OUT}")


if __name__ == "__main__":
    main()
