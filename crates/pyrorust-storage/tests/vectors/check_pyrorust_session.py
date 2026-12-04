#!/usr/bin/env python3
"""Opens with pyrofork a session file written by pyrorust (examples/write_session.rs).

Usage: S=$(cargo run -q -p pyrorust-storage --example write_session -- /tmp/x) && python check_pyrorust_session.py /tmp/x "$S"
Prints the values pyrofork reads and True if its export_session_string equals the one pyrorust printed.
"""
import asyncio, sys
from pathlib import Path
from pyrogram.storage import FileStorage
async def main():
    s = FileStorage("rust", Path(sys.argv[1]))
    await s.open()
    print(await s.dc_id(), await s.api_id(), await s.user_id(), await s.is_bot(), (await s.auth_key())[:4].hex())
    print(await s.get_peer_by_id(-1000000000123))
    print(await s.update_state())
    print(await s.export_session_string() == sys.argv[2])
    await s.close()
asyncio.run(main())
