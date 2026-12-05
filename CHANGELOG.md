# Changelog

All notable changes to pyrorust are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/); versions follow the
policy in [README.md](README.md#versioning). Every deviation from pyrofork is
a numbered decision (D1, D2, ...) in [PORTING.md](PORTING.md).

## [Unreleased]

The first release will be 0.1.0. Nothing has been published yet.

### Added

- `pyrorust-crypto`: AES-256 IGE, CTR and CBC, SHA-1/256, RSA, pq factorisation,
  Diffie-Hellman checks and the SRP check of two-step verification, checked
  against every test vector of tgcrypto-pyrofork.
- `pyrorust-tl-parser`, `pyrorust-tl-gen`, `pyrorust-tl`: TL layer 234, every
  combinator read and written byte for byte as pyrofork does.
- `pyrorust-errors`: the 720 RPC errors of pyrofork, with its class names.
- `pyrorust-mtproto`: MTProto 2.0 encryption, the five TCP transports of
  pyrofork, proxies and the auth key exchange.
- `pyrorust-session`: sessions with acks, resends, salts, reconnects and
  data center migration.
- `pyrorust-storage`: the `Storage` trait, SQLite storage with pyrofork's
  schema, and session strings that pyrofork reads and writes.
- `pyrorust`: the `Client` with pyrofork's methods, types, updates, handlers,
  filters, HTML and Markdown parsers, file ids, pyromod's conversations and
  synchronous calls.
- Fuzz targets (`fuzz/`) and tests on damaged input for everything read from
  the network or from users.
- Benchmarks of pyrofork's `benchmarks/` (TCP, send, receive, update
  pipeline, transfers over a simulated network) and of the crypto, TL and
  MTProto layers.

### Not ported

- pyrofork's MongoStorage: a MongoDB backend implements the `Storage` trait
  (D187).

### Fixed

- HTML of entities whose length is `i32::MIN`, and peer ids out of range,
  no longer panic in debug builds.
- File ids with more than 255 zero bytes in a row are encoded correctly
  (D185).
