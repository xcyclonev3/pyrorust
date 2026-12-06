# Changelog

All notable changes to pyrorust are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/); versions follow the
policy in [README.md](README.md#versioning).

## [Unreleased]

### Changed

- `Client::reachable_users` and `Client::reachable_entities` are public, so a caller that builds
  rich text from parsed entities can drop the mentions of users it cannot reach, as the parser of
  pyrofork does.
- The public enums that follow Telegram's growing sets (`Handler`, `ChatEventAction`,
  `ChatMemberStatus`, `UserStatus`, `MessageSender`, `FileType` and 25 more) are
  `#[non_exhaustive]`, so that new variants can come in patch releases: match them with a `_`
  arm.
- New session files are readable by their owner only (mode 0600 on Unix): they hold the auth key.
- The minimum versions of the dependencies are the ones tested (tokio 1.54.1, regex 1.13.2, ...);
  CI builds the workspace with each of them.

### Fixed

- `Pagination::create` with huge `lines` or `columns` panicked in debug builds.

## [0.1.0] - Unreleased

The first release.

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

### Not included

- pyrofork's MongoStorage: sessions are kept in SQLite files, in memory or in session strings.

[Unreleased]: https://github.com/xcyclonev3/pyrorust/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/xcyclonev3/pyrorust/releases/tag/v0.1.0
