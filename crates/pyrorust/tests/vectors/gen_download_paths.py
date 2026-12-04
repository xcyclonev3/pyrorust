#!/usr/bin/env python3
"""Golden download paths of pyrofork's download_media: where it writes a
file for a file_name argument and a media (file id type, file name, MIME
type, date).

pyrofork's handle_download is stubbed to record (directory, file_name),
rnd_id answers 1234567890, PARENT_DIR is /PARENT (stripped from the
results, so relative results are relative to it) and TZ is UTC.

    TZ=UTC .venv/bin/python crates/pyrorust/tests/vectors/gen_download_paths.py
"""
import asyncio
import json
import os
import time
from datetime import datetime
from pathlib import Path
from types import SimpleNamespace

os.environ["TZ"] = "UTC"
time.tzset()

from pyrogram import Client  # noqa: E402
from pyrogram.file_id import FileId, FileType, ThumbnailSource  # noqa: E402

OUT = Path(__file__).resolve().parent / "pyrofork_download_paths.json"
PARENT = Path("/PARENT")


def file_id(file_type):
    if file_type in (FileType.PHOTO, FileType.THUMBNAIL, FileType.WALLPAPER):
        return FileId(
            file_type=file_type, dc_id=2, file_reference=b"r", media_id=1, access_hash=2,
            volume_id=0, thumbnail_source=ThumbnailSource.THUMBNAIL,
            thumbnail_file_type=FileType.PHOTO, thumbnail_size="y", local_id=0,
        ).encode()
    return FileId(file_type=file_type, dc_id=2, file_reference=b"r", media_id=1,
                  access_hash=2).encode()


async def main():
    Client.PARENT_DIR = PARENT
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    client.rnd_id = lambda: 1234567890
    recorded = []

    async def handle_download(packet):
        _, directory, file_name, *_ = packet
        recorded.append(os.path.join(str(directory), file_name))
        return None

    client.handle_download = handle_download

    kinds = [FileType.PHOTO, FileType.VOICE, FileType.VIDEO, FileType.DOCUMENT, FileType.STICKER,
             FileType.AUDIO, FileType.ANIMATION, FileType.VIDEO_NOTE, FileType.WALLPAPER,
             FileType.DOCUMENT_AS_FILE]
    mimes = ["", "audio/ogg", "video/x-matroska", "application/pdf", "image/webp", "audio/mpeg",
             "unknown/type", "IMAGE/PNG"]
    media_names = [None, "", "report.pdf", "../../etc/passwd", "a\0b.txt", ".", "..", "dir/x.mp4"]
    targets = ["downloads/", "", "x.bin", "dir/x.bin", "dir/", "/abs/dir/x.bin", "/abs/dir/",
               "./x", "dir/.", "dir/..", "a//b", "../up/x.bin", "nested/dir/", "/"]
    cases = []
    date = 1_700_000_123
    for i, kind in enumerate(kinds):
        for j, mime in enumerate(mimes):
            name = media_names[(i + j) % len(media_names)]
            for target in targets if j == 0 else ["downloads/", "", "dir/"]:
                cases.append((kind, mime, name, target, date if (i + j) % 3 else None))
    for name in media_names:
        for target in targets:
            cases.append((FileType.DOCUMENT, "application/zip", name, target, date))

    vectors = []
    for kind, mime, name, target, when in cases:
        media = SimpleNamespace(
            file_id=file_id(kind), file_size=10, mime_type=mime,
            date=datetime.fromtimestamp(when) if when else datetime.fromtimestamp(date),
        )
        if name is not None:
            media.file_name = name
        recorded.clear()
        await client.download_media(media, file_name=target)
        (path,) = recorded
        if path.startswith(str(PARENT) + "/"):
            path = path[len(str(PARENT)) + 1:]
        elif path == str(PARENT):
            path = "."
        vectors.append({
            "file_id": media.file_id, "file_type": kind.name.lower(), "mime_type": mime,
            "file_name": name, "date": when or date, "target": target, "path": path,
        })
    OUT.write_text(json.dumps(vectors, indent=0, ensure_ascii=False) + "\n")
    print(f"{OUT}: {len(vectors)} paths")


if __name__ == "__main__":
    asyncio.run(main())
