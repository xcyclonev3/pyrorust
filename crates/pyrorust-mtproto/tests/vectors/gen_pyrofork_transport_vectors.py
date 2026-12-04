#!/usr/bin/env python3
"""Transport framing vectors from pyrofork's connection/transport/tcp classes.

Usage (venv with pyrofork installed): python gen_pyrofork_transport_vectors.py | gzip -9n > pyrofork_transport.txt.gz

The real classes run with the socket layer replaced: TCP.connect does nothing, TCP.send records the bytes,
TCP.recv serves a prepared stream, and os.urandom returns a fixed nonce for the obfuscated ones.
Lines (hex):
    <kind> nonce <64-byte nonce or ->
    <kind> init <bytes sent on connect>
    <kind> send <payload> <bytes on the wire>
    <kind> recv <payload> <bytes the server sent>
"""

import asyncio
import random

from pyrogram.connection.transport.tcp import tcp, tcp_abridged_o, tcp_intermediate_o
from pyrogram.connection.transport import TCPAbridged, TCPAbridgedO, TCPFull, TCPIntermediate, TCPIntermediateO
from pyrogram.crypto import aes

KINDS = {
    "abridged": TCPAbridged,
    "intermediate": TCPIntermediate,
    "full": TCPFull,
    "abridged_o": TCPAbridgedO,
    "intermediate_o": TCPIntermediateO,
}


async def main():
    rng = random.Random(0x7470)
    sent = []
    incoming = bytearray()

    async def fake_connect(self, address):
        pass

    async def fake_send(self, data):
        sent.append(bytes(data))

    async def fake_recv(self, length=0):
        chunk = bytes(incoming[:length])
        del incoming[:length]
        return chunk

    tcp.TCP.connect = fake_connect
    tcp.TCP.send = fake_send
    tcp.TCP.recv = fake_recv

    for name, cls in KINDS.items():
        nonce = None
        if name.endswith("_o"):
            while True:
                candidate = rng.randbytes(64)
                if candidate[0] != 0xEF and candidate[:4] not in cls.RESERVED and candidate[4:8] != bytes(4):
                    nonce = candidate
                    break
            module = tcp_abridged_o if name == "abridged_o" else tcp_intermediate_o
            module.os.urandom = lambda n, nonce=nonce: nonce

        transport = cls(ipv6=False, proxy=None)
        transport.loop = asyncio.get_running_loop()
        sent.clear()
        await transport.connect(("0.0.0.0", 0))
        print(name, "nonce", nonce.hex() if nonce else "-")
        print(name, "init", b"".join(sent).hex() or "-")

        for size in (4, 8, 100, 504, 508, 512, 1024):
            payload = rng.randbytes(size)
            sent.clear()
            await transport.send(payload)
            print(name, "send", payload.hex(), b"".join(sent).hex())

        # What a server sends: framed, then (obfuscated) encrypted with the client's decrypt state.
        for size in (4, 8, 100, 504, 508, 512, 1024):
            payload = rng.randbytes(size)
            if name in ("abridged", "abridged_o"):
                n = len(payload) // 4
                framed = (bytes([n]) if n <= 126 else b"\x7f" + n.to_bytes(3, "little")) + payload
            elif name in ("intermediate", "intermediate_o"):
                framed = len(payload).to_bytes(4, "little") + payload
            else:
                from binascii import crc32
                head = (len(payload) + 12).to_bytes(4, "little") + (0).to_bytes(4, "little") + payload
                framed = head + crc32(head).to_bytes(4, "little")
            if name.endswith("_o"):
                key, iv, state = transport.decrypt
                wire = aes.ctr256_encrypt(framed, bytes(key), bytearray(iv), bytearray(state))
            else:
                wire = framed
            incoming[:] = wire
            got = await transport.recv()
            assert got == payload, name
            print(name, "recv", payload.hex(), wire.hex())


asyncio.run(main())
