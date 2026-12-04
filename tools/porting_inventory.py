#!/usr/bin/env python3
"""Print the PORTING.md status tables for a pyrofork / tgcrypto-pyrofork checkout.

Usage: python3 tools/porting_inventory.py /workspace/pyrofork /workspace/tgcrypto-pyrofork

Rows are derived from the directory listing, so a category added upstream shows
up as a new row the next time the script runs. Status always starts at "todo";
PORTING.md is edited by hand afterwards and this script is only a diff aid.
"""

import sys
from pathlib import Path


def lines(path: Path) -> int:
    if path.is_file():
        return sum(1 for _ in path.open(encoding="utf-8", errors="replace"))
    return sum(lines(p) for p in path.rglob("*") if p.is_file() and p.suffix in {".py", ".c", ".h", ".tl", ".tsv"})


def py_files(path: Path) -> int:
    return sum(1 for p in path.glob("*.py") if p.name != "__init__.py")


# pyrofork path (relative to the repo root) -> (target crate/module, phase, note)
CORE = [
    ("pyrogram/crypto/aes.py", "pyrorust-crypto::aes", 1, ""),
    ("pyrogram/crypto/prime.py", "pyrorust-crypto::prime", 1, "pq factorisation, DH prime checks"),
    ("pyrogram/crypto/rsa.py", "pyrorust-crypto::rsa", 1, "server public keys"),
    ("pyrogram/crypto/mtproto.py", "pyrorust-mtproto::crypto", 3, "MTProto 2.0 pack/unpack"),
    ("compiler/api/compiler.py", "pyrorust-tl-parser + pyrorust-tl-gen", 2, "generator, not runtime"),
    ("compiler/api/source/", "pyrorust-tl (schema copy)", 2, "main_api.tl, sys_msgs.tl, auth_key.tl"),
    ("pyrogram/raw/core/", "pyrorust-tl (primitives)", 2, "int/long/bytes/string/vector/gzip/msg_container"),
    ("compiler/errors/", "pyrorust-errors", 2, "generated from source/*.tsv"),
    ("pyrogram/errors/", "pyrorust-errors", 2, "RPCError base, pyromod errors"),
    ("pyrogram/connection/connection.py", "pyrorust-mtproto::connection", 3, ""),
    ("pyrogram/connection/transport/tcp/tcp.py", "pyrorust-mtproto::transport", 3, "socket + proxy"),
    ("pyrogram/connection/transport/tcp/tcp_abridged.py", "pyrorust-mtproto::transport", 3, ""),
    ("pyrogram/connection/transport/tcp/tcp_abridged_o.py", "pyrorust-mtproto::transport", 3, "obfuscated"),
    ("pyrogram/connection/transport/tcp/tcp_full.py", "pyrorust-mtproto::transport", 3, ""),
    ("pyrogram/connection/transport/tcp/tcp_intermediate.py", "pyrorust-mtproto::transport", 3, ""),
    ("pyrogram/connection/transport/tcp/tcp_intermediate_o.py", "pyrorust-mtproto::transport", 3, "obfuscated"),
    ("pyrogram/session/auth.py", "pyrorust-mtproto::auth", 3, "auth key generation"),
    ("pyrogram/session/internals/msg_id.py", "pyrorust-mtproto::msg_id", 3, ""),
    ("pyrogram/session/internals/seq_no.py", "pyrorust-mtproto::seq_no", 3, ""),
    ("pyrogram/session/internals/msg_factory.py", "pyrorust-mtproto::message", 3, ""),
    ("pyrogram/session/internals/data_center.py", "pyrorust-session::dc", 4, "DC addresses, test/prod, media"),
    ("pyrogram/session/session.py", "pyrorust-session::session", 4, "invoke, acks, salts, reconnect"),
    ("pyrogram/storage/storage.py", "pyrorust-storage::Storage", 5, "trait + session string"),
    ("pyrogram/storage/sqlite_storage.py", "pyrorust-storage::sqlite", 5, ""),
    ("pyrogram/storage/file_storage.py", "pyrorust-storage::sqlite (file)", 5, "schema migrations"),
    ("pyrogram/storage/memory_storage.py", "pyrorust-storage::memory", 5, ""),
    ("pyrogram/storage/mongo_storage.py", "pyrorust-storage::mongo (optional)", 5, "optional backend, decision pending"),
    ("pyrogram/storage/dummy_client.py", "-", 5, "helper for mongo storage"),
    ("pyrogram/file_id.py", "pyrorust::file_id", 5, "must stay byte-compatible"),
    ("pyrogram/client.py", "pyrorust::Client", 6, ""),
    ("pyrogram/dispatcher.py", "pyrorust::dispatcher", 6, ""),
    ("pyrogram/handlers/", "pyrorust::handlers", 6, ""),
    ("pyrogram/filters.py", "pyrorust::filters", 6, ""),
    ("pyrogram/parser/", "pyrorust::parser", 6, "HTML + Markdown"),
    ("pyrogram/utils.py", "pyrorust::utils", 6, "peer ids, helpers"),
    ("pyrogram/enums/", "pyrorust::enums", 6, ""),
    ("pyrogram/types/object.py", "pyrorust::types", 6, "base object"),
    ("pyrogram/types/update.py", "pyrorust::types", 6, ""),
    ("pyrogram/types/list.py", "pyrorust::types", 6, ""),
    ("pyrogram/mime_types.py", "pyrorust::mime", 7, "uploads"),
    ("pyrogram/emoji.py", "pyrorust::emoji", 7, "constants"),
    ("pyrogram/helpers/", "pyrorust::helpers", 7, "keyboard helpers"),
    ("pyrogram/nav/", "pyrorust::nav", 7, "pagination"),
    ("pyrogram/sync.py", "-", 7, "sync wrappers: Rust API is async-only, decision pending"),
]

TGCRYPTO = [
    ("tgcrypto/aes256.c", "pyrorust-crypto (aes crate)", 1, "replaced by RustCrypto aes"),
    ("tgcrypto/aes256_x86.c", "pyrorust-crypto (aes crate)", 1, "AES-NI via aes crate"),
    ("tgcrypto/aes256_arm.c", "pyrorust-crypto (aes crate)", 1, "ARMv8 via aes crate"),
    ("tgcrypto/ige256.c", "pyrorust-crypto::ige", 1, ""),
    ("tgcrypto/ctr256.c", "pyrorust-crypto::ctr", 1, ""),
    ("tgcrypto/cbc256.c", "pyrorust-crypto::cbc", 1, ""),
    ("tgcrypto/tgcrypto.c", "pyrorust-crypto (public API)", 1, "Python bindings -> Rust API"),
    ("tests/ige/test_ige.py", "pyrorust-crypto tests", 1, ""),
    ("tests/ctr/test_ctr.py", "pyrorust-crypto tests", 1, ""),
    ("tests/cbc/test_cbc.py", "pyrorust-crypto tests", 1, "NIST CAVP vectors"),
]

# pyrofork tests -> phase in which they are ported
TEST_PHASE = {
    "test_tl_primitives.py": 2, "test_tl_serialization.py": 2, "test_layer_roundtrip.py": 2,
    "test_vector_results.py": 2, "test_errors.py": 2,
    "test_mtproto.py": 3, "test_tcp.py": 3,
    "test_session_invoke.py": 4, "test_session_order.py": 4, "test_session_restart.py": 4,
    "test_session_start.py": 4,
    "test_storage_accessors.py": 5, "test_storage_commits.py": 5, "test_storage_vacuum.py": 5,
    "test_file_id.py": 5,
    "test_client_start.py": 6, "test_get_me.py": 6, "test_sent_code.py": 6, "test_dispatcher_lifecycle.py": 6,
    "test_handler_callbacks.py": 6, "test_decorators.py": 6, "test_update_errors.py": 6,
    "test_update_reads.py": 6, "test_cache.py": 6, "test_empty_messages.py": 6,
    "filters/test_command.py": 6, "parser/test_html.py": 6, "parser/test_markdown.py": 6,
    "parser/test_parser_utils.py": 6,
}

# methods/types categories needed for phase 6 (client core); the rest is phase 7
CORE_METHOD_CATEGORIES = {"auth", "decorators", "advanced"}
CORE_TYPE_CATEGORIES = {"authorization"}


def row(cells):
    return "| " + " | ".join(str(c) for c in cells) + " |"


def main() -> None:
    pyrofork = Path(sys.argv[1])
    tgcrypto = Path(sys.argv[2])

    print("### Core modules (pyrofork)\n")
    print(row(["pyrofork path", "lines", "target", "phase", "status", "notes"]))
    print(row(["---"] * 6))
    for rel, target, phase, note in CORE:
        path = pyrofork / rel
        if not path.exists():
            raise SystemExit(f"missing in pyrofork: {rel}")
        print(row([f"`{rel}`", lines(path), f"`{target}`", phase, "todo", note]))

    print("\n### tgcrypto-pyrofork\n")
    print(row(["tgcrypto path", "lines", "target", "phase", "status", "notes"]))
    print(row(["---"] * 6))
    for rel, target, phase, note in TGCRYPTO:
        path = tgcrypto / rel
        if not path.exists():
            raise SystemExit(f"missing in tgcrypto: {rel}")
        print(row([f"`{rel}`", lines(path), f"`{target}`", phase, "todo", note]))

    print("\n### Methods (`pyrogram/methods/<category>`)\n")
    print(row(["category", "methods", "lines", "target", "phase", "status"]))
    print(row(["---"] * 6))
    for cat in sorted(p for p in (pyrofork / "pyrogram/methods").iterdir() if p.is_dir() and p.name != "__pycache__"):
        phase = 6 if cat.name in CORE_METHOD_CATEGORIES else 7
        print(row([cat.name, py_files(cat), lines(cat), f"`pyrorust::methods::{cat.name}`", phase, "todo"]))

    print("\n### Types (`pyrogram/types/<category>`)\n")
    print(row(["category", "types", "lines", "target", "phase", "status"]))
    print(row(["---"] * 6))
    for cat in sorted(p for p in (pyrofork / "pyrogram/types").iterdir() if p.is_dir() and p.name != "__pycache__"):
        count = sum(1 for p in cat.rglob("*.py") if p.name != "__init__.py")
        phase = 6 if cat.name in CORE_TYPE_CATEGORIES else 7
        print(row([cat.name, count, lines(cat), f"`pyrorust::types::{cat.name}`", phase, "todo"]))

    print("\n### Handlers (`pyrogram/handlers`)\n")
    handlers = sorted(p.stem for p in (pyrofork / "pyrogram/handlers").glob("*.py") if p.name != "__init__.py")
    print(f"{len(handlers)} files, ported in phase 6 (core) / 7 (feature-specific); status: todo.\n")
    print(", ".join(f"`{h}`" for h in handlers))

    print("\n### Tests (`tests/`)\n")
    print(row(["pyrofork test", "lines", "phase", "status"]))
    print(row(["---"] * 4))
    tests = sorted(p.relative_to(pyrofork / "tests").as_posix()
                   for p in (pyrofork / "tests").rglob("test_*.py"))
    for rel in tests:
        print(row([f"`tests/{rel}`", lines(pyrofork / "tests" / rel), TEST_PHASE.get(rel, 7), "todo"]))

    print("\n### Benchmarks (`benchmarks/`)\n")
    print(row(["pyrofork benchmark", "lines", "phase", "status"]))
    print(row(["---"] * 4))
    bench_phase = {"fake_network.py": 3, "bench_tl_read.py": 2, "tl_samples.py": 2, "bench_mtproto.py": 3,
                   "bench_tcp.py": 3, "common.py": 3}
    for p in sorted((pyrofork / "benchmarks").glob("*.py")):
        print(row([f"`benchmarks/{p.name}`", lines(p), bench_phase.get(p.name, 4), "todo"]))


if __name__ == "__main__":
    main()
