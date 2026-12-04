#!/usr/bin/env python3
"""Golden TL vectors from pyrofork's own serializer (port of tests/test_tl_serialization.py).

Usage (venv with pyrofork installed: `pip install -e /workspace/pyrofork`):

    python gen_pyrofork_tl_vectors.py /workspace/pyrofork | gzip -9n > pyrofork_combinators.txt.gz

Every combinator of auth_key.tl, sys_msgs.tl and main_api.tl is built three times, as in pyrofork's test:
with every optional field set ("set"), with none ("unset"), and with only the optional vectors, empty
("empty-vectors"). Each line: `<section>.<name> <mode> <hex of obj.write()>`. Deterministic: no randomness.
"""

import importlib
import re
import sys
from pathlib import Path

from pyrogram.raw.all import objects

COMBINATOR_RE = re.compile(r"^([\w.]+)#([0-9a-f]+)\s*(.*?)\s*=\s*([\w<>.]+);")
FLAG_RE = re.compile(r"^flags\d?\.\d+\?(.+)$")
RENAMED = {"from": "from_peer", "self": "is_self"}
CORE_VALUES = {
    "int": 7, "long": 7, "int128": 7, "int256": 7, "double": 1.5,
    "string": "s", "bytes": b"b", "Bool": True, "true": True,
}
SKIPPED = ("vector", "true", "boolTrue", "boolFalse", "error", "null")


def parse_schema(source: Path):
    combinators, by_type = {}, {}
    section = "types"
    for name in ("auth_key.tl", "sys_msgs.tl", "main_api.tl"):
        section = "types"
        for line in (source / name).read_text(encoding="utf-8").splitlines():
            line = line.strip()
            if line.startswith("---"):
                section = line.strip("-")
                continue
            match = COMBINATOR_RE.match(line)
            if not match or match.group(1) in SKIPPED:
                continue
            name_, cid, args, result = match.groups()
            fields = [tuple(arg.split(":", 1)) for arg in args.split() if ":" in arg and not arg.startswith("{")]
            combinators[(section, name_)] = (fields, result, int(cid, 16))
            if section == "types":
                by_type.setdefault(result, []).append(name_)
    return combinators, by_type


def main() -> None:
    combinators, by_type = parse_schema(Path(sys.argv[1]) / "compiler" / "api" / "source")

    def resolve(section, name):
        obj = objects[combinators[(section, name)][2]]
        if isinstance(obj, str):
            module, _, cls = obj.rpartition(".")
            obj = getattr(importlib.import_module(module), cls)
        return obj

    def value(tl_type, mode, depth):
        tl_type = tl_type.lstrip("!")
        if tl_type in CORE_VALUES:
            return CORE_VALUES[tl_type]
        if tl_type.lower().startswith("vector<"):
            inner = tl_type[7:-1]
            return [] if mode == "empty-vectors" or depth > 3 else [value(inner, mode, depth)]
        if tl_type == "X":
            return resolve("functions", "help.getConfig")()
        if tl_type == "Object":
            return resolve("types", "inputPeerEmpty")()
        candidates = by_type.get(tl_type) or by_type[tl_type[0].upper() + tl_type[1:]]
        name = min(candidates, key=lambda n: len(combinators[("types", n)][0]))
        return build("types", name, mode, depth + 1)

    def build(section, name, mode, depth=0):
        fields, _, _ = combinators[(section, name)]
        kwargs = {}
        for field, tl_type in fields:
            if tl_type == "#":
                continue
            flag = FLAG_RE.match(tl_type)
            if flag:
                if mode == "unset" or depth > 2:
                    continue
                tl_type = flag.group(1)
                if mode == "empty-vectors" and not tl_type.lower().startswith("vector<"):
                    continue
            kwargs[RENAMED.get(field, field)] = value(tl_type, mode, depth)
        return resolve(section, name)(**kwargs)

    for section, name in combinators:
        for mode in ("set", "unset", "empty-vectors"):
            data = build(section, name, mode).write()
            print(f"{section}.{name} {mode} {data.hex()}")


if __name__ == "__main__":
    main()
