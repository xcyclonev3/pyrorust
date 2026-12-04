# PORTING.md — pyrorust porting ledger

Single source of truth for the port of pyrofork + tgcrypto-pyrofork to Rust.
Every session starts by reading this file and ends by updating it.

## Next session starts here

**State:** phase 1 (crypto) is done on branch `port/crypto` (PR open against `main`, not merged). Phase 0 is
waiting only on CI activation (D9).

1. Check whether `.github/workflows/ci.yml` exists on `main` (D9). If it still lives in
   `ci/github-actions/ci.yml`, remind the user to move it with a token that has the `workflow` scope; once it
   runs, check macOS (ARMv8 AES backend) and the MSRV job, then mark phase 0 and phase 1 **verified in CI**.
2. Check the `port/crypto` PR: answer review comments (receiving-code-review skill), merge only when the user
   (or an explicit standing instruction) approves.
3. Start **phase 2 (TL)** on branch `port/tl` from `main` (or from `port/crypto` if it is not merged yet):
   - Write `docs/superpowers/plans/<date>-phase2-tl.md`.
   - Read `compiler/api/compiler.py` (677 lines) and grep `compiler/api/source/main_api.tl` (layer 234); the
     TL primitives are in `pyrogram/raw/core/` (851 lines, hand-written, not generated).
   - First item: `pyrorust-tl-parser` — parse every line of main_api.tl, sys_msgs.tl, auth_key.tl; test that the
     constructor count and every `#id` matches the crc32 of the normalised line (as compiler.py does).
   - Golden vectors: install pyrofork in the venv (`.venv/bin/pip install -e /workspace/pyrofork`; the build
     generates `pyrogram/raw`) and write a fixed-seed script that serialises sample objects for byte-exact
     roundtrip tests (start from `benchmarks/tl_samples.py` and `tests/test_tl_*.py`).

## Reference versions

| Source | Commit | Notes |
|---|---|---|
| pyrofork (github.com/xcyclonev3/pyrofork) | `5e4788f8` | `2.3.72+layer234` (TL layer 234) |
| tgcrypto-pyrofork (github.com/xcyclonev3/tgcrypto-pyrofork) | `1e21ba6` | |

When the references move, re-run `python3 tools/porting_inventory.py <pyrofork> <tgcrypto>` and diff the
rows against the tables below.

## Phases

| # | Phase | Exit criteria | Status |
|---|---|---|---|
| 0 | Bootstrap | workspace, LICENSE/NOTICE/README, CI, this file | **ported** — everything verified locally; CI workflow written but not active yet (D9), so the stable+MSRV × Linux+macOS matrix has never run |
| 1 | Crypto | IGE/CTR/CBC pass every tgcrypto test vector + property tests; criterion bench vs tgcrypto | **verified locally** (x86_64 Linux, stable 1.97 + MSRV 1.89): every applicable tgcrypto test ported, 192 differential cases, benchmarks below. Not yet run in CI (macOS/ARMv8 backend untested). Branch `port/crypto`. |
| 2 | TL | parse full main_api.tl, generate all types; byte-exact roundtrip vs pyrofork golden vectors | **verified locally**: all 2681 combinators × 3 modes (8043 pyrofork vectors) roundtrip byte-exact; RPC errors generated. Branch `port/tl`. |
| 3 | MTProto + transports | offline fake-server tests (fake_network.py, test_mtproto.py, test_tcp.py, test_tl_*.py) | **verified locally**: encryption vs pyrofork vectors, all 5 transports byte-exact vs pyrofork's classes, TCP/proxy tests, key exchange vs a fake server. fake_network.py (a client-level fake) moves to phase 4. Branch `port/mtproto`. |
| 4 | Session | invoke, ack, resend, bad_msg / bad_server_salt, reconnect, migration; test_session_*.py | **verified locally** (except DC migration, which pyrofork does in the client: phase 6). Branch `port/session`. |
| 5 | Storage + file_id + session strings | test_storage_*.py, test_file_id.py | **verified locally**: pyrofork ↔ pyrorust session files and strings both ways; all pyrofork file ids + 120 random ones. MongoStorage not ported (D7). Branch `port/storage`. |
| 6 | Client core | auth, get_me, send/edit/delete, updates, dispatcher, handlers, filters, parser | todo |
| 7 | Remaining methods/types | category by category, each with ported tests | todo |
| 8 | Hardening for 1.0 | cargo-fuzz (TL, framing), no panics on malformed input, docs everywhere, examples, CHANGELOG, semver policy | todo |

Rows marked verified/ported for phase 1 live on branch `port/crypto` until its PR is merged.

Status values: **todo** / **in-progress** / **ported** (code + tests merged) / **verified** (exit criteria met,
differential tests green).

## Workspace status

| Crate | Status | Contents |
|---|---|---|
| `pyrorust-crypto` | **verified locally** | IGE/CTR/CBC, sha1/sha256, pq factorisation + DH prime, server RSA keys + raw RSA, DH checks; 49 tests |
| `pyrorust-tl-parser` | **verified locally** | schema parser, crc32 id check; 10 tests |
| `pyrorust-tl-gen` | **verified locally** | code generator; 4 tests (+ the whole schema compiled by pyrorust-tl) |
| `pyrorust-tl` | **verified locally** | generated layer 234 + runtime + core objects; 18 tests, 8043 golden vectors |
| `pyrorust-errors` | **verified locally** | 720 error kinds with pyrofork class names; 8 tests |
| `pyrorust-mtproto` | **verified locally** | encryption, msg_id/seq_no, 5 transports, tokio connection + proxies, DC table, auth key exchange, fake auth server (feature `testing`); 37 tests |
| `pyrorust-session` | **verified locally** | Session (writer/reader/ping tasks), retry loop, auth key creation with retries, fake server (feature `testing`); 21 tests |
| `pyrorust-storage` | **verified locally** | Storage trait, SqliteStorage (file + memory, pyrofork schema), session strings; 14 tests |
| `pyrorust` | in-progress | `file_id` (14 tests) + `tests/workspace_policy.rs` (4 tests) |

## Module status

Generated by `tools/porting_inventory.py` at the reference commits above, then maintained by hand.

### Core modules (pyrofork)

| pyrofork path | lines | target | phase | status | notes |
| --- | --- | --- | --- | --- | --- |
| `pyrogram/crypto/aes.py` | 131 | `pyrorust-crypto` (`ige`, `ctr`) | 1 | verified | pure-Python pyaes fallback not needed |
| `pyrogram/crypto/prime.py` | 83 | `pyrorust-crypto::prime` | 1 | verified | + Miller-Rabin rejects prime pq; `split_pq` |
| `pyrogram/crypto/rsa.py` | 260 | `pyrorust-crypto::rsa` | 1 | verified | 9 keys, fingerprints recomputed |
| `pyrogram/crypto/mtproto.py` | 124 | `pyrorust-mtproto::encryption` | 3 | verified | rejects negative lengths (pyrofork accepts) |
| `compiler/api/compiler.py` | 677 | `pyrorust-tl-parser + pyrorust-tl-gen` | 2 | verified | generator, not runtime |
| `compiler/api/source/` | 3463 | `pyrorust-tl (schema copy)` | 2 | verified | main_api.tl, sys_msgs.tl, auth_key.tl |
| `pyrogram/raw/core/` | 851 | `pyrorust-tl (primitives)` | 2 | verified | int/long/bytes/string/vector/gzip/msg_container |
| `compiler/errors/` | 977 | `pyrorust-errors` | 2 | verified | generated from source/*.tsv |
| `pyrogram/errors/` | 224 | `pyrorust-errors` | 2 | ported | RPCError → `RpcError`; BadMsgNotification/SecurityError → phase 3/4; pyromod ListenerStopped/Timeout → phase 7 |
| `pyrogram/connection/connection.py` | 84 | `pyrorust-mtproto::connection` | 3 | verified |  |
| `pyrogram/connection/transport/tcp/tcp.py` | 195 | `pyrorust-mtproto::connection` | 3 | verified | SOCKS5 + HTTP tested with local fakes; SOCKS4 via tokio-socks, untested |
| `pyrogram/connection/transport/tcp/tcp_abridged.py` | 58 | `pyrorust-mtproto::transport` | 3 | verified |  |
| `pyrogram/connection/transport/tcp/tcp_abridged_o.py` | 87 | `pyrorust-mtproto::transport` | 3 | verified | obfuscated |
| `pyrogram/connection/transport/tcp/tcp_full.py` | 65 | `pyrorust-mtproto::transport` | 3 | verified |  |
| `pyrogram/connection/transport/tcp/tcp_intermediate.py` | 46 | `pyrorust-mtproto::transport` | 3 | verified |  |
| `pyrogram/connection/transport/tcp/tcp_intermediate_o.py` | 80 | `pyrorust-mtproto::transport` | 3 | verified | obfuscated |
| `pyrogram/session/auth.py` | 299 | `pyrorust-mtproto::auth` | 3 | verified | state machine; checks before g_b; retries (MAX_RETRIES=5, new connection) are the session's job (phase 4) |
| `pyrogram/session/internals/msg_id.py` | 36 | `pyrorust-mtproto::message` | 3 | verified | monotonic even if the clock goes back |
| `pyrogram/session/internals/seq_no.py` | 31 | `pyrorust-mtproto::message` | 3 | verified |  |
| `pyrogram/session/internals/msg_factory.py` | 45 | `pyrorust-mtproto::message` | 3 | verified |  |
| `pyrogram/session/internals/data_center.py` | 83 | `pyrorust-mtproto::dc` | 3 | verified | DC addresses, test/prod, media |
| `pyrogram/session/session.py` | 525 | `pyrorust-session::session` | 4 | verified | see D29 for the differences |
| `pyrogram/storage/storage.py` | 111 | `pyrorust-storage::Storage` | 5 | verified | sync trait (D31) |
| `pyrogram/storage/sqlite_storage.py` | 357 | `pyrorust-storage::SqliteStorage` | 5 | verified |  |
| `pyrogram/storage/file_storage.py` | 96 | `pyrorust-storage::SqliteStorage::open_file` | 5 | verified | migrations 1→4, vacuum |
| `pyrogram/storage/memory_storage.py` | 74 | `pyrorust-storage::SqliteStorage::in_memory` | 5 | verified | + all 3 session string formats |
| `pyrogram/storage/mongo_storage.py` | 259 | `pyrorust-storage::mongo (optional)` | 5 | todo | optional backend, decision pending |
| `pyrogram/storage/dummy_client.py` | 62 | `-` | 5 | todo | helper for mongo storage |
| `pyrogram/file_id.py` | 482 | `pyrorust::file_id` | 5 | verified | byte-compatible incl. pyrofork's quirks |
| `pyrogram/client.py` | 1476 | `pyrorust::Client` | 6 | todo |  |
| `pyrogram/dispatcher.py` | 612 | `pyrorust::dispatcher` | 6 | todo |  |
| `pyrogram/handlers/` | 2605 | `pyrorust::handlers` | 6 | todo |  |
| `pyrogram/filters.py` | 1152 | `pyrorust::filters` | 6 | todo |  |
| `pyrogram/parser/` | 950 | `pyrorust::parser` | 6 | todo | HTML + Markdown |
| `pyrogram/utils.py` | 1147 | `pyrorust::utils` | 6 | todo | peer ids, helpers |
| `pyrogram/enums/` | 2128 | `pyrorust::enums` | 6 | todo |  |
| `pyrogram/types/object.py` | 133 | `pyrorust::types` | 6 | todo | base object |
| `pyrogram/types/update.py` | 30 | `pyrorust::types` | 6 | todo |  |
| `pyrogram/types/list.py` | 31 | `pyrorust::types` | 6 | todo |  |
| `pyrogram/mime_types.py` | 1882 | `pyrorust::mime` | 7 | todo | uploads |
| `pyrogram/emoji.py` | 4020 | `pyrorust::emoji` | 7 | todo | constants |
| `pyrogram/helpers/` | 165 | `pyrorust::helpers` | 7 | todo | keyboard helpers |
| `pyrogram/nav/` | 118 | `pyrorust::nav` | 7 | todo | pagination |
| `pyrogram/sync.py` | 118 | `-` | 7 | todo | sync wrappers: Rust API is async-only, decision pending |

### tgcrypto-pyrofork

| tgcrypto path | lines | target | phase | status | notes |
| --- | --- | --- | --- | --- | --- |
| `tgcrypto/aes256.c` | 635 | `pyrorust-crypto (aes crate)` | 1 | verified | replaced by RustCrypto aes |
| `tgcrypto/aes256_x86.c` | 320 | `pyrorust-crypto (aes crate)` | 1 | verified | AES-NI via aes crate |
| `tgcrypto/aes256_arm.c` | 309 | `pyrorust-crypto (aes crate)` | 1 | ported | ARMv8 via aes crate; untested until the macOS (Apple Silicon) CI job runs |
| `tgcrypto/ige256.c` | 49 | `pyrorust-crypto::ige` | 1 | verified |  |
| `tgcrypto/ctr256.c` | 69 | `pyrorust-crypto::ctr` | 1 | verified |  |
| `tgcrypto/cbc256.c` | 58 | `pyrorust-crypto::cbc` | 1 | verified |  |
| `tgcrypto/tgcrypto.c` | 306 | `pyrorust-crypto (public API)` | 1 | verified | Python bindings -> Rust API |
| `tests/ige/test_ige.py` | 158 | `pyrorust-crypto tests` | 1 | verified |  |
| `tests/ctr/test_ctr.py` | 290 | `pyrorust-crypto tests` | 1 | verified |  |
| `tests/cbc/test_cbc.py` | 256 | `pyrorust-crypto tests` | 1 | verified | NIST CAVP vectors |

### Methods (`pyrogram/methods/<category>`)

| category | methods | lines | target | phase | status |
| --- | --- | --- | --- | --- | --- |
| advanced | 3 | 546 | `pyrorust::methods::advanced` | 6 | todo |
| auth | 25 | 1684 | `pyrorust::methods::auth` | 6 | todo |
| bots | 45 | 3610 | `pyrorust::methods::bots` | 7 | todo |
| business | 16 | 1320 | `pyrorust::methods::business` | 7 | todo |
| chats | 55 | 4819 | `pyrorust::methods::chats` | 7 | todo |
| communities | 13 | 836 | `pyrorust::methods::communities` | 7 | todo |
| contacts | 5 | 331 | `pyrorust::methods::contacts` | 7 | todo |
| decorators | 39 | 2703 | `pyrorust::methods::decorators` | 6 | todo |
| forums | 13 | 907 | `pyrorust::methods::forums` | 7 | todo |
| invite_links | 17 | 1261 | `pyrorust::methods::invite_links` | 7 | todo |
| messages | 112 | 14424 | `pyrorust::methods::messages` | 7 | todo |
| password | 3 | 267 | `pyrorust::methods::password` | 7 | todo |
| payments | 32 | 3227 | `pyrorust::methods::payments` | 7 | todo |
| phone | 1 | 128 | `pyrorust::methods::phone` | 7 | todo |
| pyromod | 12 | 908 | `pyrorust::methods::pyromod` | 7 | todo |
| stickers | 18 | 1463 | `pyrorust::methods::stickers` | 7 | todo |
| users | 30 | 2547 | `pyrorust::methods::users` | 7 | todo |
| utilities | 13 | 877 | `pyrorust::methods::utilities` | 7 | todo |
| wallet | 38 | 2527 | `pyrorust::methods::wallet` | 7 | todo |
| widgets | 6 | 697 | `pyrorust::methods::widgets` | 7 | todo |

### Types (`pyrogram/types/<category>`)

| category | types | lines | target | phase | status |
| --- | --- | --- | --- | --- | --- |
| authorization | 7 | 597 | `pyrorust::types::authorization` | 6 | todo |
| bots_and_keyboards | 50 | 4318 | `pyrorust::types::bots_and_keyboards` | 7 | todo |
| business | 6 | 619 | `pyrorust::types::business` | 7 | todo |
| inline_mode | 20 | 2464 | `pyrorust::types::inline_mode` | 7 | todo |
| input_media | 9 | 651 | `pyrorust::types::input_media` | 7 | todo |
| input_message_content | 11 | 851 | `pyrorust::types::input_message_content` | 7 | todo |
| messages_and_media | 87 | 16520 | `pyrorust::types::messages_and_media` | 7 | todo |
| payments | 20 | 2262 | `pyrorust::types::payments` | 7 | todo |
| pyromod | 2 | 158 | `pyrorust::types::pyromod` | 7 | todo |
| rich_messages | 13 | 4583 | `pyrorust::types::rich_messages` | 7 | todo |
| user_and_chats | 62 | 8157 | `pyrorust::types::user_and_chats` | 7 | todo |
| wallet | 28 | 2241 | `pyrorust::types::wallet` | 7 | todo |
| widgets | 2 | 407 | `pyrorust::types::widgets` | 7 | todo |

### Handlers (`pyrogram/handlers`)

41 files, ported in phase 6 (core) / 7 (feature-specific); status: todo.

`bot_business_connect_handler`, `bot_business_message_handler`, `business_connected_bot_handler`, `callback_query_handler`, `chat_join_request_handler`, `chat_join_result_handler`, `chat_member_updated_handler`, `chosen_inline_result_handler`, `conversation_handler`, `deleted_bot_business_messages_handler`, `deleted_ephemeral_messages_handler`, `deleted_messages_handler`, `disconnect_handler`, `edited_bot_business_message_handler`, `edited_ephemeral_message_handler`, `edited_message_handler`, `ephemeral_message_handler`, `error_handler`, `guest_query_handler`, `handler`, `inline_query_handler`, `managed_bot_updated_handler`, `message_draft_stopped_handler`, `message_handler`, `message_reaction_count_updated_handler`, `message_reaction_updated_handler`, `pending_message_handler`, `poll_handler`, `pre_checkout_query_handler`, `purchased_paid_media_handler`, `raw_update_handler`, `shared_widget_query_handler`, `shipping_query_handler`, `story_handler`, `ton_connect_pending_disconnect_handler`, `ton_connect_session_handler`, `ton_wallet_gasless_transfers_info_handler`, `ton_wallet_state_handler`, `user_status_handler`, `user_subscription_updated_handler`, `widget_query_handler`

### Tests (`tests/`)

| pyrofork test | lines | phase | status |
| --- | --- | --- | --- |
| `tests/filters/test_command.py` | 148 | 6 | todo |
| `tests/parser/test_html.py` | 482 | 6 | todo |
| `tests/parser/test_markdown.py` | 178 | 6 | todo |
| `tests/parser/test_parser_utils.py` | 172 | 6 | todo |
| `tests/test_cache.py` | 57 | 6 | todo |
| `tests/test_client_start.py` | 98 | 6 | todo |
| `tests/test_decorators.py` | 245 | 6 | todo |
| `tests/test_dispatcher_lifecycle.py` | 230 | 6 | todo |
| `tests/test_download_failures.py` | 275 | 7 | todo |
| `tests/test_empty_messages.py` | 205 | 6 | todo |
| `tests/test_errors.py` | 63 | 2 | verified |
| `tests/test_feature_ai.py` | 442 | 7 | todo |
| `tests/test_feature_bot_api_10_5.py` | 286 | 7 | todo |
| `tests/test_feature_bot_api_bots.py` | 469 | 7 | todo |
| `tests/test_feature_bots.py` | 511 | 7 | todo |
| `tests/test_feature_business.py` | 689 | 7 | todo |
| `tests/test_feature_communities.py` | 317 | 7 | todo |
| `tests/test_feature_ephemeral.py` | 394 | 7 | todo |
| `tests/test_feature_fields.py` | 147 | 7 | todo |
| `tests/test_feature_gifts.py` | 410 | 7 | todo |
| `tests/test_feature_guard_bot.py` | 66 | 7 | todo |
| `tests/test_feature_media.py` | 1938 | 7 | todo |
| `tests/test_feature_message_edits.py` | 459 | 7 | todo |
| `tests/test_feature_misc.py` | 787 | 7 | todo |
| `tests/test_feature_polls.py` | 282 | 7 | todo |
| `tests/test_feature_rich.py` | 1356 | 7 | todo |
| `tests/test_feature_stickers.py` | 686 | 7 | todo |
| `tests/test_feature_tags.py` | 107 | 7 | todo |
| `tests/test_feature_updates.py` | 271 | 7 | todo |
| `tests/test_feature_wallet.py` | 1069 | 7 | todo |
| `tests/test_feature_widgets.py` | 349 | 7 | todo |
| `tests/test_file_id.py` | 226 | 5 | ported (ChatPhoto._parse cases → phase 7 with types) |
| `tests/test_get_me.py` | 51 | 6 | todo |
| `tests/test_handler_callbacks.py` | 189 | 6 | todo |
| `tests/test_layer_roundtrip.py` | 874 | 6 | todo (client-level helpers: offline_client, parse_message) |
| `tests/test_lists.py` | 517 | 7 | todo |
| `tests/test_mtproto.py` | 263 | 3 | ported (pack/unpack/factory vs pyrofork vectors; the Session-level part is phase 4) |
| `tests/test_pyromod.py` | 221 | 7 | todo |
| `tests/test_sent_code.py` | 86 | 6 | todo |
| `tests/test_session_invoke.py` | 107 | 4 | verified |
| `tests/test_session_order.py` | 199 | 4 | verified (obfuscated keystream order holds by construction: one writer task) |
| `tests/test_session_restart.py` | 154 | 4 | ported (disconnect-handler part → phase 6 client) |
| `tests/test_session_start.py` | 101 | 4 | verified |
| `tests/test_storage_accessors.py` | 100 | 5 | verified (Mongo case N/A, D7) |
| `tests/test_storage_commits.py` | 180 | 5 | verified |
| `tests/test_storage_vacuum.py` | 79 | 5 | verified |
| `tests/test_tcp.py` | 224 | 3 | verified |
| `tests/test_tl_primitives.py` | 139 | 2 | verified (short data is an error, see D24) |
| `tests/test_tl_serialization.py` | 125 | 2 | verified (as golden vectors) |
| `tests/test_transfers.py` | 416 | 7 | todo |
| `tests/test_update_errors.py` | 126 | 6 | todo |
| `tests/test_update_reads.py` | 597 | 6 | todo |
| `tests/test_vector_results.py` | 152 | 2 | ported (TL parts; typed `RemoteCall::Return` replaces RESULT_VECTOR; session parts N/A) |

### Benchmarks (`benchmarks/`)

| pyrofork benchmark | lines | phase | status |
| --- | --- | --- | --- |
| `benchmarks/bench_mtproto.py` | 57 | 3 | verified (`benches/mtproto.rs`) |
| `benchmarks/bench_pipeline.py` | 108 | 8 | todo (performance, not an exit criterion) |
| `benchmarks/bench_recv.py` | 66 | 8 | todo |
| `benchmarks/bench_send.py` | 53 | 8 | todo |
| `benchmarks/bench_tcp.py` | 77 | 8 | todo |
| `benchmarks/bench_tl_read.py` | 31 | 2 | verified (`benches/tl_read.rs`) |
| `benchmarks/bench_transfer.py` | 83 | 8 | todo |
| `benchmarks/common.py` | 61 | 3 | verified (helpers inlined in the benches) |
| `benchmarks/fake_network.py` | 130 | 8 | todo (client-level fake for transfer benchmarks) |
| `benchmarks/tl_samples.py` | 50 | 2 | verified (dumped by `benches/gen_tl_samples.py`) |

## Decisions log

| # | Date | Decision | Why | Cost if wrong |
|---|---|---|---|---|
| D1 | 2026-12-04 | References come from github.com/xcyclonev3/{pyrofork,tgcrypto-pyrofork}, cloned read-only into /workspace; pinned commits above. | They were not mounted in the session; the user pointed at that GitHub account. | Low: re-pin if the user wants another upstream. |
| D2 | 2026-12-04 | MSRV = 1.85 (`workspace.package.rust-version`), edition 2021. | Recent enough for current tokio/rusqlite/RustCrypto releases, ~2 years behind stable 1.97 so distro toolchains work. A policy test keeps CI's MSRV job in sync. | Medium: a dependency may need a newer rustc; then bump MSRV and log it. |
| D3 | 2026-12-04 | Workspace lints: `unsafe_code = forbid`, `missing_docs = warn`, clippy `unwrap_used/expect_used/panic = warn`, `todo/unimplemented = deny`; CI runs clippy with `-D warnings`. `clippy.toml` allows unwrap/expect/panic inside `#[test]`; integration-test files opt out at file level. Every `lib.rs` also carries `#![forbid(unsafe_code)]` and `#![warn(missing_docs)]`, enforced by `crates/pyrorust/tests/workspace_policy.rs`. | Turns the stability rules (no unwrap on network data, no stubs, no unsafe, docs) into build failures from day one instead of a phase-8 cleanup. | Low: a legitimate `expect` on an invariant needs a local `#[allow]` with a comment. |
| D4 | 2026-12-04 | `publish = false` for all crates until phase 8. | Nothing is usable; avoid accidental crates.io releases and name squatting debates. | None. |
| D5 | 2026-12-04 | `LICENSE` holds the LGPL-3.0 text, `COPYING` the GPL-3.0 text it supplements (same files as pyrofork's COPYING.lesser / COPYING). `NOTICE` credits Pyrogram (Dan), pyrofork (Mayuri-Chan) and TgCrypto. | LGPL-3.0 requires shipping both texts; spec requires LGPL-3.0-or-later with attribution. | None. |
| D6 | 2026-12-04 | `Cargo.lock` is committed. | Reproducible CI and examples; current cargo guidance for libraries. | None. |
| D7 | 2026-12-04 | `pyrogram/sync.py` (sync wrappers) and `mongo_storage.py` are **not dropped**: kept as rows marked "decision pending". | Dropping a feature is the user's call; conservative default until asked (phase 5 for mongo, phase 7 for sync). | None until those phases. |
| D9 | 2026-12-04 | The CI workflow is committed at `ci/github-actions/ci.yml`, not `.github/workflows/ci.yml`. The policy test reads whichever exists. | The push token only has the `repo` scope; GitHub rejects workflow files without `workflow` scope, and the GitHub MCP integration got 403 too. | CI does not run until the user moves the file (one `git mv`). |
| D10 | 2026-12-04 | Commits use the sandbox git identity; pushes go over HTTPS with the token the user supplied, kept only in the sandbox credential store (never in the repo or remote URL). | Only credential that can push to xcyclonev3/pyrorust. | The token was pasted in chat: it should be revoked and replaced. |
| D11 | 2026-12-04 | MSRV raised 1.85 → **1.89** (supersedes D2). | Current RustCrypto majors need it: aes 0.9.4 (1.89), sha2 0.11 (1.88), proptest 1.12 (1.88), criterion 0.8 (1.86). Starting on the current majors avoids a breaking migration later; 1.89 is >1 year old vs stable 1.97. | Users on older distro rustc cannot build; acceptable pre-1.0. |
| D12 | 2026-12-04 | pyrorust-crypto deps: `aes 0.9` (AES-NI/VAES/ARMv8 with runtime detection, constant-time soft fallback — replaces tgcrypto's hand-written C), `sha1 0.11` / `sha2 0.11` (auth key + MTProto 2.0 msg_key), `num-bigint 0.5` (RSA with server keys and DH arithmetic; the full `rsa` crate is not used because MTProto needs raw textbook RSA, not PKCS#1/OAEP), `thiserror 2`. Dev: `proptest 1` (replaces tgcrypto's 2×500 exec-generated random tests), `criterion 0.8`, `hex 0.4`. | All RustCrypto / rust-num / dtolnay crates, widely used and maintained. | Low. |
| D13 | 2026-12-04 | Key/IV sizes are typed (`&[u8; 32]`, `&mut [u8; 16]`); tgcrypto's "Key/IV size must be exactly N bytes" and "wrong argument count/type" tests become compile-time guarantees and are not ported as runtime tests. Data checks (empty, not a multiple of 16, CTR state > 15) are kept as `CryptoError` values, matching tgcrypto even where Rust could accept empty input. | Parity with tgcrypto behaviour; impossible states unrepresentable. | Low. |
| D14 | 2026-12-04 | Phase 1 started while phase 0 is "ported" (only CI activation left). | The only open phase-0 item is blocked on a user action (D9); the user asked to keep working without waiting. | None: phase 0 closes as soon as CI is moved and green. |
| D15 | 2026-12-04 | Public crypto API takes/returns byte arrays (`CURRENT_DH_PRIME: [u8; 256]`, DH checks on big-endian `&[u8]`), never `num_bigint` types. Deviates from the phase-1 plan (`fn current_dh_prime() -> &'static BigUint`). | Keeps num-bigint out of the semver surface; the wire form is bytes anyway. | Low. |
| D16 | 2026-12-04 | `decompose` rejects prime/0/1 pq and bounds every loop; RSA rejects input ≥ modulus. Both are stricter than pyrofork (which loops forever / silently reduces). | Hostile-server input must not hang or panic the client. | None for honest servers. |
| D17 | 2026-12-04 | Serial AES modes (IGE, CBC encrypt) run inside `encrypt_with_backend`/`decrypt_with_backend` closures. | Per-block `encrypt_block` paid the aes crate's CPU dispatch each block (~285 MiB/s); the closure gives ~1 GiB/s, on par with tgcrypto. No unsafe. | None. |
| D18 | 2026-12-04 | `tools/check.sh` is the pre-commit gate (fmt, clippy -D warnings, tests on stable and, if installed, the MSRV); commits are made only as `tools/check.sh && git commit`. | One commit was made red during this session (clippy) and amended before it was pushed; the script removes that failure mode. | None. |
| D19 | 2026-12-04 | New deps: `crc32fast 1` (tl-parser: verify constructor ids; later the TCP full transport), `flate2 1` (gzip_packed). | Both widely used and maintained. | Low. |
| D20 | 2026-12-04 | Generated API shape: `types::X` structs with pub fields, `enums::T` with one variant per constructor **named exactly like the struct** (`enums::InputPeer::InputPeerUser`), unit variants for constructors without fields, `From`/`TryFrom` between them; flags → `Option<T>`/`bool`; `{X:Type}` functions → generic structs with `Return = X::Return`; TL names kept (`r#type`, `A`, `srp_B`; `self` → `is_self` like pyrofork). No `Default` (enums have no natural default). | Predictable 1:1 mapping from the schema; no prefix-stripping collisions. | API is verbose; a builder/default layer can be added later without breaking it. |
| D21 | 2026-12-04 | The generated code is produced by `build.rs` (175k lines, ~35 s debug build of pyrorust-tl). | Spec requires build.rs; keeps the schema the single source of truth. | Slower clean builds; revisit (checked-in output) only if CI time becomes a problem. |
| D22 | 2026-12-04 | RPC errors: one `RpcErrorKind` variant per (code, id), named like pyrofork's classes; duplicates across codes get the code suffix except the one pyrofork exports. Unknown errors are **not** appended to `unknown_errors.txt` (pyrofork does); the session logs them with tracing. | Typed matching without losing pyrofork's names; no surprising file writes from a library. | Low. |
| D23 | 2026-12-04 | Pull requests are opened through the GitHub REST API with the user's token: the GitHub MCP integration gets 403 on PR creation. | The user asked to continue without waiting; PRs keep the review/merge decision with the user. | None. |
| D24 | 2026-12-04 | TL reading is stricter than pyrofork: truncated ints/bytes, unknown Bool ids, negative vector counts and nesting > 64 are `DeserializeError`s (pyrofork reads partial values / treats unknown Bool as false). Vector items are read by declared type, never guessed from the remaining size. | Stability rule: no silent misparse of hostile or corrupted input. | A server sending odd but valid-for-pyrofork data would now fail loudly; none known. |
| D25 | 2026-12-04 | New deps for pyrorust-mtproto: `getrandom 0.3` (padding, nonces; OS RNG), `subtle 2.6` (constant-time msg_key / key compare), `tokio 1` (net, io-util, time), `tokio-socks 0.5` (SOCKS4/5), `tracing 0.1`, `crc32fast` (full transport). HTTP CONNECT and its base64 are hand-written (30 lines) instead of adding an HTTP client. | Small, maintained, standard choices for async networking and crypto hygiene. | Low. |
| D26 | 2026-12-04 | The key exchange is stricter than pyrofork (D16 spirit): nonces checked immediately, DH params / g_a checked before g_b is sent, answer hash over received bytes, new_nonce_hash1 verified, dh_gen_retry/fail are errors. Legacy RSA padding and p_q_inner_data (no `_dc`) kept for parity. | Security guidelines; pyrofork defers its checks. | A server that pyrofork tolerates but these checks reject: none expected for honest servers. |
| D27 | 2026-12-04 | Transports are sans-I/O codecs split into encoder/decoder; the connection is split into reader/writer halves; read timeout / EOF / bad framing are errors, not `None`. | Lets the session send while it receives; makes failure reasons explicit. | None. |
| D28 | 2026-12-04 | A throwaway 2048-bit RSA key (tests/vectors/test_rsa_key.txt, private exponent included) plays the server in key exchange tests. It is not a secret and protects nothing. | Telegram's private keys are unknown; the client is tested against a server that holds a key. | Secret scanners may flag it; it is labelled as a test key. |
| D29 | 2026-12-04 | Session differences from pyrofork: one writer task (msg_id order and no half-written packets on cancellation); bad_msg_notification 16/17 sets a server time offset from the notification's msg_id; bad_server_salt resends bounded to 5; a lost connection fails pending requests at once with `ConnectionLost` (retried by invoke) instead of letting them time out; transport error -404 → `AuthKeyNotFound`, no restart; new_session_created updates the salt; session start retries 1 s apart (pyrofork: immediately, forever) and `start_attempts` can bound it; updates leave as raw `Updates` bodies on a channel. | Same protocol behaviour, fewer stuck states. | Low. |
| D30 | 2026-12-04 | DC migration (PHONE_MIGRATE/USER_MIGRATE/NETWORK_MIGRATE) and media/other-DC sessions (export/import authorization) are client logic in pyrofork (send_code, sign_in_bot, inline_session.get_session) and are ported with the client in phase 6. | Follows pyrofork's layering. | None. |
| D31 | 2026-12-04 | `Storage` is a synchronous, object-safe trait (`&mut self` setters); `SqliteStorage` uses rusqlite with bundled SQLite and pyrofork's exact schema; peer/state changes are batched in a transaction committed by save(), any setter, drop, or `flush_due()` after the commit delay (the client calls it periodically instead of an event-loop timer). The usernames table is created on open if missing. MongoStorage stays unported (D7). New dep: `rusqlite 0.43` (bundled). | SQLite calls are microseconds; pyrofork also runs them on the event loop. Same files, same strings. | An async backend (Mongo, remote) would need an async trait later. |
| D8 | 2026-12-04 | Phase plans live in `docs/superpowers/plans/`; agent scratch (`.superpowers/`) is git-ignored. | Superpowers skill convention. | None. |

## Known gaps

- Phases 0–2 have code (crypto, TL, errors). Everything from phase 3 on is listed below with its status.
- **Not constant-time:** RSA encryption (`num-bigint` modpow) runs on a secret message (it contains `new_nonce`), as in
  pyrofork (Python ints). Phase 3 will also need `g^b mod p` with secret `b`: decide then between num-bigint
  (parity with pyrofork) and a constant-time bigint (e.g. crypto-bigint); log the decision.
- pyrofork's auth flow uses the legacy RSA padding (`sha1 + data + padding`), not `RSA_PAD`; ported as-is for
  parity. Revisit in phase 3 (Telegram documents RSA_PAD for new clients).
- Not ported from tgcrypto tests (not applicable in Rust, D13): wrong argument count/type, key/IV size errors,
  buffer-release-after-error checks.
- Performance vs tgcrypto on the same VM: IGE and CBC-encrypt on par; CTR ~0.6–1.2×, CBC-decrypt ~0.55–0.7×.
- CI is not active (D9): `ci/github-actions/ci.yml` must be moved to `.github/workflows/ci.yml` by someone with the `workflow` scope.
- The MSRV toolchain has no clippy in the local sandbox; clippy runs on stable only (local and CI).
- macOS and the MSRV job have never run in CI; only Linux stable + 1.85 were checked locally.

## Benchmarks

Phase 1, x86_64 Linux VM with AES-NI + VAES (4 vCPU, shared, noisy), `cargo bench -p pyrorust-crypto --bench aes_modes`
vs `tests/vectors/bench_tgcrypto.py` (tgcrypto-pyrofork, same VM), MiB/s:

| mode | size | pyrorust | tgcrypto |
|---|---|---|---|
| ige_encrypt | 1 KiB / 64 KiB / 1 MiB | 898 / 1024 / 898 | 922 / 1060 / 1054 |
| ige_decrypt | 1 KiB / 64 KiB / 1 MiB | 874 / 1017 / 976 | 903 / 1061 / 1025 |
| ctr | 1 KiB / 64 KiB / 1 MiB | 2864 / 2951 / 3289 | 2272 / 5576 / 4206 |
| cbc_encrypt | 1 KiB / 64 KiB / 1 MiB | 895 / 1016 / 1011 | 880 / 1057 / 1034 |
| cbc_decrypt | 1 KiB / 64 KiB / 1 MiB | 2065 / 4334 / 3201 | 2884 / 6162 / 5888 |

## Benchmarks — phase 2 (TL read)

`cargo bench -p pyrorust-tl --bench tl_read` vs pyrofork `TLObject.read`, same VM (samples of benchmarks/tl_samples.py):

| sample | size | pyrorust | pyrofork |
|---|---|---|---|
| update | 548 B | 0.75 µs | 23.1 µs |
| history 100 | 30 KB | 62 µs | 953 µs |
| history 1000 | 301 KB | 632 µs | 10 233 µs |

## Benchmarks — phase 3 (MTProto pack/unpack)

`cargo bench -p pyrorust-mtproto --bench mtproto` vs pyrofork `benchmarks/bench_mtproto.py` (with tgcrypto), same VM, µs per message:

| body | pyrorust pack / unpack | pyrofork pack / unpack |
|---|---|---|
| 64 B | 0.9 / 0.5 | 5.1 / 6.1 |
| 4 KiB | 6.5 / 6.0 | 12.7 / 12.7 |
| 64 KiB | 91 / 95 | 99 / 101 |
| 512 KiB | 792 / 751 | 1823 / 1105 |
| 1 MiB | 2735 / 1531 | 3739 / 2270 |

## Session log

### 2026-12-04 — session 1 (phase 0)

- Repos were not mounted; cloned from github.com/xcyclonev3 (D1).
- Done: workspace with 9 crates, workspace lints (D3), policy test (4 tests), LICENSE/COPYING/NOTICE/README,
  `.gitignore` (session files and `.env` never committed), CI workflow (pending activation, D9), inventory script, this file.
- Verified locally: `cargo fmt --all --check` clean, `cargo clippy --workspace --all-targets --all-features -- -D warnings`
  clean, `cargo test --workspace` 4 passed / 0 failed on stable 1.97 and on 1.85.
- Phase 1 (branch `port/crypto`): IGE, CTR, CBC (830 NIST CAVP cases), sha1/sha256, pq factorisation, DH prime,
  9 server RSA keys + raw RSA, DH checks, differential vectors from tgcrypto (192 cases) and pyrofork (24 pq, 18 RSA),
  criterion benchmarks. MSRV raised to 1.89 (D11). `tools/check.sh` green: 53 tests (4 policy + 49 crypto; the
  proptests run 256 cases each) on stable 1.97 and on 1.89.
- Slip: one commit was created with clippy red (gate chained with `;`); it was amended before any push (D18).
- Final review: self-review (no subagent tool). One question (Brent `k += m` overflow) checked with a test and found
  not to be a bug; comment + regression test added. Deferred minors: CTR allocates its 64-block batch on the heap per
  call; `SERVER_PUBLIC_KEYS` is a fixed-size array (adding a key changes its type); `InvalidPq` message mentions
  32-bit even when `decompose` alone fails.
