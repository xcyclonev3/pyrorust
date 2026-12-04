#!/usr/bin/env python3
"""Golden vectors of pyrofork's Client.guess_mime_type / guess_extension.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_mime_vectors.py
"""
import json
from pathlib import Path

from pyrogram import Client

OUT = Path(__file__).resolve().parent / "pyrofork_mime_types.json"


def guess_mime_type(name):
    return Client.guess_mime_type(Client, name)


def guess_extension(mime):
    return Client.guess_extension(Client, mime)


def main():
    db = Client.mimetypes
    exts = sorted(db.types_map[True])
    names = []
    for ext in exts:
        names += ["file" + ext, "FILE" + ext.upper(), "dir/a.b" + ext]
    names += [
        "", "noext", ".bashrc", "..hidden", "a.", "a..jpg", "dir.d/noext", "dir.d/.jpg",
        "/abs/path/photo.JPG", "archive.tar.gz", "archive.tgz", "archive.TGZ", "x.taz",
        "x.tz", "x.tbz2", "x.txz", "x.svgz", "x.gz", "x.Z", "x.z", "x.bz2", "x.xz", "x.br",
        "x.jpg.gz", "x.jpg.GZ", "x.unknownext", "x.tar.Z", "x.json.br", "voice.oga",
        "sticker.tgs", "sticker.webp", "video.webm", "a b.mp4", "naïve.png", "x.Jpeg",
    ]
    mimes = sorted(db.types_map_inv[True])
    mime_cases = [[m, guess_extension(m)] for m in mimes]
    mime_cases += [[m.upper(), guess_extension(m.upper())] for m in mimes[::7]]
    mime_cases += [[m, guess_extension(m)] for m in ["", "unknown/type", "image", "IMAGE/JPEG"]]
    data = {
        "guess_mime_type": [[n, guess_mime_type(n)] for n in names],
        "guess_extension": mime_cases,
    }
    OUT.write_text(json.dumps(data, indent=0, ensure_ascii=False) + "\n")
    print(f"{OUT}: {len(data['guess_mime_type'])} names, {len(mime_cases)} types")


if __name__ == "__main__":
    main()
