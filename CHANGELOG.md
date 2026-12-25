# Changelog

Changes to pyrorust's main branch, newest first, by date. pyrorust is used from main (it is not
published on crates.io): read this before `cargo update -p pyrorust`. A change that needs code
changes is marked **Breaking**.

## Unreleased

### Added

- `Client::invoke_once` is public: a raw request without retries, for requests that must not reach
  Telegram twice (making a chat, for example). `Client::invoke` sends a request again after a
  timeout, a lost connection or a server error, when Telegram may already have done it.
- `Client::set_request_gate` (`RequestGate`, `RequestInfo`, `Internal`): a hook that is told about
  every request before it leaves, in every session of the client (the account's own, media, other
  data centers and business connections), and may refuse it with `Err(reason)`. A refused request
  fails with `ClientError::Invocation(InvocationError::Blocked { .. })` and never reaches Telegram.
  Session start, pings, acknowledgements and the key exchange of a new data center session are not
  gated, and a request already past the gate (waiting out a flood wait or a retry) is still sent. `RequestInfo::internal` says where pyrorust took part:
  `DcAuthorization` is a request pyrorust sends itself (authorization transfers); `ClientWrapper`
  (`no_updates`, takeout) and `BusinessConnection` vouch only for the wrapper in `wrappers`, and
  `id` is still the application's request. Do not allow a request just because `internal` is set.
  Without a gate nothing changes.
- `ClientConfig::method_sleep_threshold`: when set, replaces the fixed flood wait thresholds of
  these methods, so a client with a small `sleep_threshold` gets their flood waits as errors
  instead of waiting. Same meaning as `sleep_threshold`: a negative value always waits, 0 never
  waits. `None` (the default) keeps them (in seconds, in brackets):
  - `get_chat_history`, `search_messages`, `get_dialogs`, `get_chat_members`, `get_chat_gifts`,
    `search_gifts_for_resale`, `get_gifts_for_crafting`, `get_business_account_gifts`,
    `get_unread_poll_votes`, `get_call_members`, `get_community_chat_requests`,
    `get_story_album_stories` (60);
  - media groups and albums, and `send_paid_media` (60);
  - `get_forum_topics`, `get_forum_topics_by_id`, `get_forum_topics_count`, `get_stories`,
    `get_peer_stories`, `get_all_stories`, `get_stories_history`, `export_story_link`,
    `get_scheduled_messages`, `get_media_group`, `get_chat_photos` (always wait, -1);
  - the parts of file uploads and downloads (30).

  `GetMessagesOptions::sleep_threshold` is the caller's own and is not replaced.
- `InvocationError` is re-exported at the crate root, so `ClientError::Invocation(InvocationError::
  Blocked { .. })` can be matched without depending on `pyrorust-session`.
- `pyrorust-session`: `peel` (the id and wrappers of a request body), `internal`,
  `current_internal`, `GateSlot` and `SessionConfig::request_gate`; `Session::send` now consults
  the gate too, as `Session::invoke` does.

### Fixed

- Security: a text sent with the default or Markdown parse mode could exhaust the memory of the
  process. `{CODE_SECTION_1}` written inside a `<code>` section was taken for the parser's own
  placeholder and replaced by the next section, again and again: 12 sections in 741 characters
  became 13.5 MB, and a message has room for 64. What the user writes now stays text (pyrofork
  replaces it too).
- The Markdown and HTML parsers take time proportional to the text. Each delimiter and link copied
  the whole text, so 64 KiB of `||` took seconds. Placeholders aside, the results are the same for
  every text of up to 4096 characters. In longer ones they can differ only when links aren't where
  pyrofork looks for them (after a custom emoji or date whose tag is shorter than its Markdown, or
  an equal text left before the link) and finding them takes more than 16 million characters of
  work: the links after that are replaced where they are.

## 2026-12-12

### Added

- `ConsoleLogin`: a `LoginInput` that asks the phone number, the code and the password on the
  terminal, as pyrofork's `start` does: `client.start_with_login(&ConsoleLogin)`.
- `Proxy`, `ProxyKind`, `TransportKind` and `InitParams` are re-exported at the crate root, so the
  connection fields of `ClientConfig` can be set without depending on `pyrorust-mtproto` or
  `pyrorust-session`.

### Documentation

- The guide has a new look (light and dark), an Examples section of eleven complete programs, a
  FAQ, and new chapters: calling methods, text formatting, debugging, proxies, test servers,
  scheduled tasks, the raw API, and MTProto compared with the Bot API. Every example is compiled
  with the library.

## 2026-12-06

### Added

- `Client::set_update_gate` (`UpdateGate`): a filter in front of the updates, as a pyrofork subclass
  overriding `handle_updates` before `super().handle_updates`. It sees every updates container
  first and returns what to handle, or None; what it drops caches no peer, saves no update state
  and costs no request (the difference of a short message, the full peers of a min one).
- `Client::set_full_min_peers`: off, a new channel message that came with "min" peers is handled
  with them, without `updates.getChannelDifference` (a pyrofork subclass whose `fetch_peers`
  returns False). On by default.
- `Client::update_color`, pyrofork's `update_color`: the reply or profile color of the account,
  or the color of a channel, with `ColorChoice` (from a `ReplyColor` or a `ProfileColor`).
- **Breaking**: `AnimationAttributes::unsave`, pyrofork's `unsave` of `send_animation`: the sent
  animation is removed from the saved animations (`messages.saveGif`). An `AnimationAttributes`
  written field by field needs `unsave: false` or `..Default::default()`.
- `ClientConfig::max_concurrent_transmissions`, pyrofork's: how many uploads, and how many
  downloads, run at once.
- `filters::compile_regex` and `filters::find_matches`: a regular expression of Python's `re`, and
  its matches as `finditer` gives them, pyrofork's `message.matches`. `filters::command_of`:
  pyrofork's `message.command`. `Filter::with_client` makes a filter that reads the client, as the
  functions of pyrofork's `filters.create` do; `Filter::check_with` checks one with a client.
- **Breaking**: `Dice::stake_gram_amount` and `Dice::prize_gram_amount`, pyrofork's: the Toncoin
  staked and won by a stake dice (`send_stake_dice`), from its game outcome. A `Dice` written
  field by field needs them (`None` for other dice).

### Changed

- **Breaking**: the `regex` filters take Python's regular expressions, as pyrofork's: lookarounds,
  backreferences, `(?P=name)`, `\Z` and `{,n}` work, and `$`, `\s`, `\w`, `\b` and
  case-insensitive matching mean what they mean in Python (`$` before a final line break, `\s` with
  `\x1c`-`\x1f`, `\w` without combining marks, `İ` and `ı` as `i`). A pattern Python refuses is
  refused. They return `filters::RegexError` instead of `regex::Error`. Checked against Python's
  `re` on 52000 random patterns and texts: the same errors, matches and first match positions.
- **Breaking**: the `command` filter is pyrofork's: `/cmd@username` takes the account's usernames
  (`CommandOptions::username` replaces them), `/cmdusername` and `/cmd@` work as in pyrofork, no
  prefixes (or `""`) take commands without a prefix (they matched nothing), the arguments are split
  as pyrofork splits them (`it's` stays one word, `\"` is a quote), `\x1c` separates, and commands
  are Python patterns. `Command::name` is in lowercase unless the filter is case-sensitive. The
  same as pyrofork on 26000 random commands, prefixes, usernames and texts.
- **Breaking**: uploads and downloads run one at a time by default, as in pyrofork
  (`max_concurrent_transmissions: 1`); they all ran at once. A download keeps its turn until it
  ends or is dropped.
- Callback queries with empty data never match `filters::callback::regex`, as in pyrofork.
- **Breaking**: pyrorust needs Rust 1.100 or newer (it was 1.89).
- **Breaking**: the media fields of `Message` (`photo`, `document`, `video`, `audio`, `voice`,
  `animation`, `video_note`, `sticker`, `contact`, `venue`, `todo`) are boxed, as `sender_chat`
  already was: a message has one at most, and `Message` shrinks from 3.4 KB to 1.6 KB. Reading
  them is unchanged (`if let Some(photo) = &message.photo`); building a `Message` takes
  `Some(Box::new(photo))`, and `as_deref()` gives an `Option<&Photo>`.
- The message cache keeps each message boxed. With the smaller `Message`, a cached message of text
  takes about 2.6 KiB instead of 9 KiB (the cache table held whole messages, and a hash table has
  up to twice as many slots as entries): 10000 cached messages, the default, are about 26 MiB.
- `Client::reachable_users` and `Client::reachable_entities` are public, so a caller that builds
  rich text from parsed entities can drop the mentions of users it cannot reach, as the parser of
  pyrofork does.
- **Breaking**: the public enums that follow Telegram's growing sets (`Handler`,
  `ChatEventAction`, `ChatMemberStatus`, `UserStatus`, `MessageSender`, `FileType` and 25 more)
  are `#[non_exhaustive]`, so that new variants don't break code: match them with a `_` arm.
- New session files are readable by their owner only (mode 0600 on Unix): they hold the auth key.
- The minimum versions of the dependencies are the ones tested (tokio 1.54.1, regex 1.13.2, ...);
  CI builds the workspace with each of them.
- Session files use SQLite's write-ahead log with `synchronous = NORMAL`: a commit no longer waits
  for an fsync, so thousands of sessions committing every second don't hold the runtime's threads
  on the disk (4x more commits per second on a laptop SSD; more where fsync is slow). A `-wal` file
  sits next to an open session file.
- Idle clients take less memory: an idle update worker no longer holds the state of parsing and
  dispatching, and connections read into their buffer instead of a new 64 KiB chunk per packet
  (712 KiB to about 290 KiB resident per idle client, measured with `tests/scale.rs`).
- Each update takes the handlers with one atomic increment instead of a copy of the dispatcher.
- A warning is logged when 1000 updates wait for the handlers, then 10000, and so on: the queue
  has no limit, and handlers slower than the updates used to fill the memory silently.
- Sessions reconnect within a second of a drop, at a random moment, and retry a failed start after
  1 to 2 seconds, then twice as long each time up to 8 to 16 seconds (it was 1 second, forever):
  thousands of clients no longer reconnect at the same instant, nor hammer Telegram during an
  outage.

### Fixed

- The update state (pts) is saved for every update that carries one, as pyrofork does: read
  history, web pages, pinned messages, folder peers, `updateChannelTooLong` and the rest, 17 kinds
  in all. Only new, edited and deleted messages were, so with `skip_updates: false` the recovery
  after a restart started from an older pts and handled again what had been handled.
- New channel service messages that came with "min" peers get their full peers, as text messages
  did (pyrofork fetches them for every message but an empty one).
- File ids, file unique ids and session strings are read as pyrofork reads them: standard base64
  (`+` and `/`) works as well as url-safe base64, and characters that aren't base64 (spaces, line
  breaks) are skipped. They were refused. `pyrorust_storage::urlsafe_b64decode` decodes the same
  way.
- A web `file_unique_id` (which keeps only one byte of its URL) is read, as pyrofork reads it,
  with an empty URL. It was refused, even the ids pyrorust writes.
- A connection that died left the requests waiting on it, and a start in progress, to wait out
  their timeout (`start_timeout`: a start hung that long on each try). They fail at once now and
  are retried. Seen with 10000 clients starting at once.
- A handler, filter or error handler that panicked killed its update worker: after `workers`
  panics a client handled no update again, and its queue grew without end. Panics are caught now;
  error handlers get them as `HandlerPanic`, and the update goes on to the next group.
- Users and chats cached by requests (`resolve_peer`, `get_users`, ...) stayed in an uncommitted
  transaction until the next update, so a crash of a quiet account lost them. They are committed a
  second later now.
- `Pagination::create` with huge `lines` or `columns` panicked in debug builds.
- Business connection ids that couldn't be read were remembered forever; they are now forgotten
  once expired. The lock that lets one request read a connection for all was also kept forever
  when that request returned early or was cancelled.

## The library

What main has had since the first commits:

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

Not included:

- pyrofork's MongoStorage: sessions are kept in SQLite files, in memory or in session strings.

