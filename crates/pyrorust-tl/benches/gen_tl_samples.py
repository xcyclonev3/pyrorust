#!/usr/bin/env python3
"""Dump pyrofork's benchmarks/tl_samples.py objects (date fixed) for benches/tl_read.rs, and time pyrofork reading them.

Usage: python gen_tl_samples.py /workspace/pyrofork > tl_samples.txt    (timings go to stderr)
"""

import sys
import time
import timeit
from io import BytesIO

sys.path.insert(0, f"{sys.argv[1]}/benchmarks")
time.time = lambda: 1_700_000_000  # fixed dates: deterministic bytes

from pyrogram import raw  # noqa: E402
from pyrogram.raw.core import TLObject  # noqa: E402
from tl_samples import HISTORY, UPDATE, channel, message, user  # noqa: E402

BIG = raw.types.messages.ChannelMessages(pts=1, count=1000, messages=[message(i) for i in range(1, 1001)],
                                         topics=[], chats=[channel(777)], users=[user(i) for i in range(1, 201)])
for name, obj in (("update", UPDATE), ("history100", HISTORY), ("history1000", BIG)):
    data = obj.write()
    print(name, data.hex())
    n = 200 if len(data) < 100_000 else 20
    best = min(timeit.repeat(lambda: TLObject.read(BytesIO(data)), number=n, repeat=5)) / n
    print(f"pyrofork {name:<12} {len(data):>7} B read {best * 1e6:9.1f} us", file=sys.stderr)
