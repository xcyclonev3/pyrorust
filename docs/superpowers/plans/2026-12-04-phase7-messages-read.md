# Phase 7 (messages, part 1): reading messages — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Read messages like pyrofork: `get_messages` (by id and by reply), replied and pinned messages, the message cache, and update parsing that completes messages with requests.

**Architecture:** `Message::from_raw` stays pure; `Client::parse_messages` / `Client::complete_message` add what needs requests (reply_to_message, pinned_message) through `read_related_message` (never waits long: a long flood wait pauses all related reads). Workers parse updates (pyrofork parses in its handler workers), so a slow read does not block the updates loop. The message cache is pyrofork's `Cache` (insertion-ordered, drops the oldest half when full).

**Tech Stack:** Rust 2021, tokio, pyrorust-tl generated types, the fake session server of pyrorust-session (feature `testing`).

**Spec:** the system prompt of the porting project and PORTING.md (phase 7; D40, D42, D44). Reference code: pyrofork `pyrogram/client.py` (`Cache`), `pyrogram/methods/messages/get_messages.py`, `pyrogram/utils.py` (`read_messages`, `parse_messages`, `keep_chat`, `reply_chat`, `read_related_message`), `pyrogram/types/messages_and_media/message.py` (pin / to-do / reply parts of `_parse`).

## Global Constraints

- MSRV 1.89, edition 2021, `#![forbid(unsafe_code)]`, no `unwrap`/`expect`/`panic` on network or user data.
- Every ported unit ships with tests; port the pyrofork test when one exists (tests/test_cache.py, tests/test_empty_messages.py, parts of tests/test_update_reads.py).
- All tests offline (fake server); `tools/check.sh` green before every commit.

## Review Focus

- A reply chain longer than `replies` must stop (no unbounded recursion) — test with replies = 0, 1, 2.
- A flood wait above the sleep threshold while reading a related message must not block the update: the update is handled without it, and later reads are skipped until the wait is over (test_update_reads).
- Messages of another chat returned by messages.getMessages (ids are global outside channels) must come back empty with the asked chat (test_empty_messages).
- An empty answer list (fewer messages than ids) must not panic or misalign replies.
- The cache must stay bounded under many inserts (test_cache: 1000 rounds, capacity 100).

---

### Task 1: Message cache

**Files:** Create `crates/pyrorust/src/cache.rs`; Test: `crates/pyrorust/tests/cache.rs`.

**Interfaces:** Produces `pub struct Cache<K, V>` with `new(capacity)`, `get(&K) -> Option<&V>`, `insert(K, V)`, `keys() -> impl Iterator<Item=&K>` (insertion order), `len()`.

- [ ] Port the 4 tests of tests/test_cache.py (oldest half + 1 dropped above capacity; re-insert moves to newest; bounded over 1000 rounds; capacity 0 keeps nothing); run, see them fail.
- [ ] Implement with a `HashMap<K, (u64, V)>` + `BTreeMap<u64, K>` order index; run, pass; commit.

### Task 2: get_messages

**Files:** Create `crates/pyrorust/src/methods/messages.rs` (move send/edit/delete there); Modify `types/message.rs` (`reply_to_message: Option<Box<Message>>`, `pinned_message`); Test: `crates/pyrorust/tests/messages_read.rs`.

**Interfaces:** `Client::get_messages(chat, MessageIds::Ids(Vec<i32>) | MessageIds::RepliesTo(Vec<i32>), replies: i32) -> Result<Vec<Message>>` (negative replies = unbounded as pyrofork's `(1 << 31) - 1`); `Client::parse_messages(raw: enums::messages::Messages, replies) -> Vec<Message>`.

- [ ] Tests (fake server): by id in a channel (channels.getMessages) and in a private chat (messages.getMessages); a message of another chat comes back empty with the asked chat; empty messages keep the chat; replies read with replies = 1 and not with 0; a reply to another chat keeps that chat (keep_chat/reply_chat); results are cached.
- [ ] Implement read_messages / parse_messages as pyrofork; run, pass; commit.

### Task 3: Completing messages from updates

**Files:** Modify `dispatcher.rs` (workers parse), `client.rs` (`read_related_message`, `reads_flood_until`); Test: `crates/pyrorust/tests/client.rs` additions.

- [ ] Tests: an update replying to a message gets reply_to_message; a pin service gets pinned_message (empty with id and chat when deleted); to-do completion keeps reply id and reply message; a FLOOD_WAIT above the threshold while reading skips the read, the update is still handled, and reads pause until the wait is over.
- [ ] Implement; run, pass; commit; update PORTING.md (rows, decisions, next step); push; PR.
