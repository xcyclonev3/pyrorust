# PORTING.md — pyrorust porting ledger

Single source of truth for the port of pyrofork + tgcrypto-pyrofork to Rust.
Every session starts by reading this file and ends by updating it.

## Next session starts here

**State (session 5, 2026-12-05):** `main` has phases 0–6 and phase 7 up to the chat list: #35–#44 merged (merge
commits, in order), then folders (get_folders, get_folder, update_folder, delete_folder, export_folder_link, Folder,
D77) committed straight to `main`. **No more branches or PRs (D78):** work is committed on `main` and pushed after each
sub-task, once `tools/check.sh` is green; CI on `main` is watched after each push, and a red job (macOS and MSRV
included) is fixed by the next commit before any new feature.

1. Check CI on `main` (`gh run list --branch main`). The session runs on macOS arm64 since session 4, with `gh`
   (scopes `repo`, `workflow`); `cargo` is in `~/.cargo/bin` (stable 1.100) and the MSRV toolchain 1.89 is installed
   too (since session 5; `tools/check.sh` runs it). A macOS job can fail without running ("not acquired by Runner"):
   rerun it (`gh run rerun <id> --failed`).
2. Next work items, each committed to `main`:
   - The rest of the business methods: gifts (`get_business_account_gifts`, `delete_business_account_gift`,
     `set_business_account_gift_settings`, with the gift types), `set_business_account_profile_photo`,
     `confirm_business_connected_bot`; `business_connection_id` of methods not ported yet (send_chat_action, pin /
     unpin, polls, live locations, reply markup edits) comes with them.
   - Invoice and rich message contents with the payment and rich message types.
   - The rest of the chats category (update_color, ...) and the
     full chat fields D73 leaves out (stories, wallpaper, business info, reactions, bot verification, share theme, TON
     wallet card, community chats).
   - Then the remaining method categories in PORTING's tables.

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
| 6 | Client core | auth, get_me, send/edit/delete, updates, dispatcher, handlers, filters, parser | **verified locally** (branch `port/client`, PR #10; scope D44): parser verified vs pyrofork (6100+ cases); client start/stop, bot + user login (2FA SRP vs pyrofork vectors), DC migration, get_me, peers, send/edit/delete, updates (state, getDifference, min peers, gap recovery, watchdog), dispatcher with workers, message/edited/deleted/raw/error/disconnect handlers, every message filter but the keyboard ones, Message media/service classification identical to pyrofork on 206 parsed messages (D42); 93 tests. Handler kinds needing other categories' types → phase 7 (D44). |
| 7 | Remaining methods/types | category by category, each with ported tests | todo |
| 8 | Hardening for 1.0 | cargo-fuzz (TL, framing), no panics on malformed input, docs everywhere, examples, CHANGELOG, semver policy | todo |

Rows marked verified/ported for phase 1 live on branch `port/crypto` until its PR is merged.

Status values: **todo** / **in-progress** / **ported** (code + tests merged) / **verified** (exit criteria met,
differential tests green).

## Workspace status

| Crate | Status | Contents |
|---|---|---|
| `pyrorust-crypto` | **verified locally** | IGE/CTR/CBC, sha1/sha256, pq factorisation + DH prime, server RSA keys + raw RSA, DH checks, SRP 2FA check; 55 tests |
| `pyrorust-tl-parser` | **verified locally** | schema parser, crc32 id check; 10 tests |
| `pyrorust-tl-gen` | **verified locally** | code generator (+ `Peers` impls); 5 tests (+ the whole schema compiled by pyrorust-tl) |
| `pyrorust-tl` | **verified locally** | generated layer 234 + runtime + core objects + `Peers`; 21 tests, 8043 golden vectors |
| `pyrorust-errors` | **verified locally** | 720 error kinds with pyrofork class names; 8 tests |
| `pyrorust-mtproto` | **verified locally** | encryption, msg_id/seq_no, 5 transports, tokio connection + proxies, DC table, auth key exchange, fake auth server (feature `testing`); 31 tests (the earlier "37" was a miscount) |
| `pyrorust-session` | **verified locally** | Session (writer/reader/ping tasks), retry loop, auth key creation with retries, disconnection counter, fake server with key exchange (feature `testing`); 22 tests |
| `pyrorust-storage` | **verified locally** | Storage trait, SqliteStorage (file + memory, pyrofork schema), session strings; 14 tests |
| `pyrorust` | in-progress | file_id, parser, types (User + status, Chat, Message, MessageEntity, MessageOrigin, SentCode, keyboards, CallbackQuery), filters (generic), dispatcher, cache, Client (core, auth, utilities, get_messages, callbacks, file transfers, send_* media, albums, media edits, live photos), InputMedia types; see the session log for counts |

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
| `pyrogram/client.py` | 1476 | `pyrorust::Client` | 6 | in-progress | connect/start/stop/invoke/fetch_peers/resolve_peer/handle_updates/recover_gaps/watchdog/authorize ported; takeout, qrcode login, media sessions, plugins not yet (see gaps) |
| `pyrogram/dispatcher.py` | 612 | `pyrorust::dispatcher` | 6 | verified | groups, one pass for typed + raw handlers, propagation, workers, error handlers, reset on stop; update parsers for messages (incl. scheduled), edits, deletions; the other parsers come with their types (phase 7, D44); conversation handler → pyromod (phase 7) |
| `pyrogram/handlers/` | 2605 | `pyrorust::dispatcher::Handler` | 6/7 | in-progress | Message, EditedMessage, DeletedMessages, CallbackQuery, UserStatus, RawUpdate, Error, Disconnect; the rest with their types (D44) |
| `pyrogram/filters.py` | 1152 | `pyrorust::filters` | 6 | ported | sync filters (D37): every message filter (media/service types, senders, flags, forum topics, linked_channel, command, regex (D43)) but reply_keyboard / inline_keyboard (keyboard types, phase 7); callback/inline-query variants of regex/user/chat come with those updates |
| `pyrogram/parser/` | 950 | `pyrorust::parser` | 6 | verified | HTML + Markdown, parse + unparse identical to pyrofork on 6100+ cases except D32 |
| `pyrogram/utils.py` | 1147 | `pyrorust::utils` | 6 | in-progress | peer ids done; SRP → pyrorust-crypto::srp (verified); the rest goes with its users in phase 7 |
| `pyrogram/enums/` | 2128 | `pyrorust::types` / `parser` | 6 | in-progress | ChatType, MessageMediaType (subset), MessageEntityType, ParseMode, SentCodeType, NextCodeType; Rust enums live next to their types |
| `pyrogram/types/object.py` | 133 | `pyrorust::types` | 6 | todo | base object |
| `pyrogram/types/update.py` | 30 | `pyrorust::types` | 6 | todo |  |
| `pyrogram/types/list.py` | 31 | `pyrorust::types` | 6 | todo |  |
| `pyrogram/mime_types.py` | 1882 | `pyrorust::mime` | 7 | verified | `guess_mime_type` / `guess_extension` with the full table (generated by `tools/gen_mime_table.py`), identical to pyrofork on 3998 cases; URLs are not parsed (D51) |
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
| advanced | 3 | 546 | `pyrorust::Client` | 6/7 | ported (invoke, resolve_peer, save_file) |
| auth | 25 | 1684 | `pyrorust::methods::auth` | 6 | in-progress (connect, initialize/terminate (inside start/stop), sign_in_bot, send_code, resend_code, sign_in, check_password, get_password_hint, send_recovery_code, recover_password, log_out; qrcode, oauth, firebase, sessions, web tokens, external links → todo) |
| bots | 45 | 3610 | `pyrorust::methods::bots` | 7 | in-progress (answer_callback_query, answer_inline_query; set / get / delete_bot_commands: D88; get / set_bot_info, get / set_bot_default_privileges, get / set_chat_menu_button: D89; add / delete_bot_secondary_username, toggle_bot_username_is_active, check_bot_username, verify_chat / user, remove_chat / user_verification, set_user_emoji_status: D90; get_owned_bots, get_similar_bots, get_managed_bot_token, get / set_managed_bot_access_settings, create_bot, invite_users_to_bot: D91; answer_web_app_query, answer_guest_query, answer_chat_join_request_query, request_callback_answer: D92; get_inline_bot_results, send_inline_bot_result: D93; send_game, set_game_score, get_game_high_scores: D94; share_chat_with_bot, share_users_with_bot, get_collectible_item_info: D95) |
| business | 16 | 1320 | `pyrorust::methods::business` | 7 | in-progress (get_business_connection, routing, delete / read messages, name / bio / username / photo removal, Stars balance / transfer; gifts, profile photo, shipping / pre-checkout answers left) |
| chats | 55 | 4819 | `pyrorust::methods::chats` | 7 | in-progress (ban / unban / promote_chat_member, set_administrator_title, get_chat_member(s), get_chat_members_count: D70; get_chat (+ get_chat_preview), restrict_chat_member, set_chat_permissions: D73; set_chat_title, set_chat_description, delete_chat_photo, leave_chat, join_chat, pin / unpin_chat_message, unpin_all_chat_messages, set_slow_mode, set_chat_protected_content, mark_chat_unread, set_chat_username, archive / unarchive_chats, delete_channel / supergroup, set_chat_join_by_request: D74; create_group / channel / supergroup, add_chat_members, get_send_as_chats, set_send_as_chat, delete_user_history, get_chat_online_count, transfer_chat_ownership, set_chat_member_tag, get_chat_owner_after_leaving: D75; get_dialogs, get_dialogs_count in `pyrorust::methods::dialogs`: D76; get_folders, update_folder, delete_folder, export_folder_link in `pyrorust::methods::folders`: D77; add / edit / delete_chat_welcome_message, delete_all_chat_welcome_messages, get_chat_welcome_messages in `pyrorust::methods::welcome_messages`: D83; set_chat_photo, get_guard_bot_web_app_url, process_chat_protected_content_disable_request, get_chat_share_theme_backdrops in `pyrorust::methods::chat_extras`: D86; get_chat_event_log: D87) |
| communities | 13 | 836 | `pyrorust::methods::communities` | 7 | todo |
| contacts | 5 | 331 | `pyrorust::methods::contacts` | 7 | todo |
| decorators | 39 | 2703 | `Client::add_handler` | 6 | N/A in Rust (D41): `add_handler(Handler::…)` replaces `@app.on_*` |
| forums | 13 | 907 | `pyrorust::methods::forums` | 7 | todo |
| invite_links | 17 | 1261 | `pyrorust::methods::invite_links` | 7 | done (all 17: D71) |
| messages | 112 | 14424 | `pyrorust::methods::messages` / `media` / `files` / `input_media` | 7 | in-progress (send_message, edit_message_text, edit_message_caption, edit_message_media, delete_messages, get_messages, download_media (file id / media / message, pyrofork's paths and generated names), send_media_group, send_photo (+ live photos), send_video (+ covers), send_document, send_video, send_audio, send_voice, send_animation, send_video_note, send_sticker, send_cached_media (+ generic send_media), forward_messages, copy_message (+ `Message::copy`, rich messages: D81), get_media_group, copy_media_group, forward_media_group, edit_inline_text, edit_inline_caption, edit_inline_reply_markup, edit_inline_media, send_contact, send_location, send_venue, send_dice, send_poll, vote_poll, stop_poll, add / delete_poll_option, get_poll_vote_statistics, get_unread_poll_votes, read_all_chat_poll_votes (D69), send_rich_message, edit_message_rich_message, edit_inline_rich_message, get_full_rich_message (D80), send_rich_message_draft, translate_rich_message, translate_message_rich_message, create_rich_message_with_ai, fix_rich_message_with_ai (D82), send_ephemeral_message, edit_ephemeral_message, edit_ephemeral_message_caption, delete_ephemeral_message, report_ephemeral_message, request_ephemeral_callback_answer (D84)) |
| password | 3 | 267 | `pyrorust::methods::password` | 7 | todo |
| payments | 32 | 3227 | `pyrorust::methods::payments` | 7 | todo |
| phone | 1 | 128 | `pyrorust::methods::phone` | 7 | todo |
| pyromod | 12 | 908 | `pyrorust::methods::pyromod` | 7 | todo |
| stickers | 18 | 1463 | `pyrorust::methods::stickers` | 7 | todo |
| users | 30 | 2547 | `pyrorust::methods::users` | 7 | todo (get_me ported in phase 6) |
| utilities | 13 | 877 | `pyrorust::methods::utilities` | 6 | in-progress (start, stop, restart, add_handler, export_session_string, ping; run/idle/compose/run_sync/stop_transmission/remove_handler → todo) |
| wallet | 38 | 2527 | `pyrorust::methods::wallet` | 7 | todo |
| widgets | 6 | 697 | `pyrorust::methods::widgets` | 7 | todo |

### Types (`pyrogram/types/<category>`)

| category | types | lines | target | phase | status |
| --- | --- | --- | --- | --- | --- |
| authorization | 7 | 597 | `pyrorust::types` | 6 | in-progress (SentCode; TermsOfService, LoginToken, ActiveSession(s), ... → todo) |
| bots_and_keyboards | 50 | 4318 | `pyrorust::types::bots_and_keyboards` | 7 | in-progress (keyboards and CallbackQuery with messages; BotCommand, BotCommandScope in `pyrorust::types`: D88; BotInfo, MenuButton, WebAppInfo: D89; BotAccessSettings: D91; SentWebAppMessage, ChatJoinResultType: D92; GameHighScore: D94; CollectibleItemInfo: D95) |
| business | 6 | 619 | `pyrorust::types::business` | 7 | in-progress (BotBusinessConnection, BusinessBotRights) |
| inline_mode | 20 | 2464 | `pyrorust::types::inline_query`, `inline_query_result` | 7 | done (D65, D66) |
| input_media | 9 | 651 | `pyrorust::types::input_media` | 7 | in-progress (InputMedia, InputMediaPhoto, InputMediaVideo, InputMediaAnimation, InputMediaAudio, InputMediaDocument; InputMediaArea, InputMediaAreaChannelPost, InputPhoneContact → todo) |
| input_message_content | 11 | 851 | `pyrorust::types::inline_query_result` | 7 | in-progress (text, location, venue, contact, rich message (`tests/inline_results.rs`, D80); invoice left; reply_to types are send options, D56) |
| messages_and_media | 87 | 16520 | `pyrorust::types` | 7 | in-progress (Message with media objects: Photo, Thumbnail, Document, Video, VideoNote, Animation, Audio, Voice, Sticker (no set name), Contact, Location, Venue, Dice, live videos of photos, `invert_media`; WelcomeMessage (D83); EphemeralMessage, ReportResult, ReportOption (D84); MessageEntity, MessageOrigin, keyboards; Poll, PollOption (D68); Game, `Message.game` (D94); invoices, stories, gifts, paid media, ... → todo) |
| payments | 20 | 2262 | `pyrorust::types::payments` | 7 | todo |
| pyromod | 2 | 158 | `pyrorust::types::pyromod` | 7 | todo |
| rich_messages | 13 | 4583 | `pyrorust::types::rich_messages` | 7 | in-progress (RichMessage, RichText, PageBlock, PageBlockCaption / ListItem / RelatedArticle / TableCell, InlineButton as received: D79; InputRichMessage, InputPageBlock, InputRichMessageMedia, RichMedia sent: D80; copies: D81; drafts, translation, AI: D82; InputRichMessageContent; compose_rich_message_with_ai and pending messages left) |
| user_and_chats | 62 | 8157 | `pyrorust::types::user_and_chats` | 7 | in-progress (User in phase 6; Chat with the fields of pyrofork's `_parse_*_chat`, ChatPhoto, Username, Restriction, ChatColor: D72; ChatMember, ChatPermissions, ChatInviteLink, ChatMemberUpdated, ChatJoinRequest: D67; ChatJoiner, ChatAdminWithInviteLinks: D71; Dialog: D76; Folder, ExportedFolderLink: D77; ChatShareThemeBackdrop: D86; ChatEvent, ChatEventFilter, ForumTopic, Peer: D87) |
| wallet | 28 | 2241 | `pyrorust::types::wallet` | 7 | todo |
| widgets | 2 | 407 | `pyrorust::types::widgets` | 7 | todo |

### Handlers (`pyrogram/handlers`)

41 files, ported in phase 6 (core) / 7 (feature-specific, D44). Ported: `message_handler`, `edited_message_handler`, `deleted_messages_handler`, `raw_update_handler`, `error_handler`, `disconnect_handler` (as `Handler` variants); `ephemeral_message_handler`, `edited_ephemeral_message_handler`, `deleted_ephemeral_messages_handler` (D85). The rest: phase 7.

`bot_business_connect_handler`, `bot_business_message_handler`, `business_connected_bot_handler`, `callback_query_handler`, `chat_join_request_handler`, `chat_join_result_handler`, `chat_member_updated_handler`, `chosen_inline_result_handler`, `conversation_handler`, `deleted_bot_business_messages_handler`, `deleted_ephemeral_messages_handler`, `deleted_messages_handler`, `disconnect_handler`, `edited_bot_business_message_handler`, `edited_ephemeral_message_handler`, `edited_message_handler`, `ephemeral_message_handler`, `error_handler`, `guest_query_handler`, `handler`, `inline_query_handler`, `managed_bot_updated_handler`, `message_draft_stopped_handler`, `message_handler`, `message_reaction_count_updated_handler`, `message_reaction_updated_handler`, `pending_message_handler`, `poll_handler`, `pre_checkout_query_handler`, `purchased_paid_media_handler`, `raw_update_handler`, `shared_widget_query_handler`, `shipping_query_handler`, `story_handler`, `ton_connect_pending_disconnect_handler`, `ton_connect_session_handler`, `ton_wallet_gasless_transfers_info_handler`, `ton_wallet_state_handler`, `user_status_handler`, `user_subscription_updated_handler`, `widget_query_handler`

### Tests (`tests/`)

| pyrofork test | lines | phase | status |
| --- | --- | --- | --- |
| `tests/filters/test_command.py` | 148 | 6 | verified (`tests/filters.rs`) |
| `tests/parser/test_html.py` | 482 | 6 | verified (differential, `tests/parser.rs`; D32) |
| `tests/parser/test_markdown.py` | 178 | 6 | verified (differential, `tests/parser.rs`) |
| `tests/parser/test_parser_utils.py` | 172 | 6 | verified (`tests/parser.rs`) |
| `tests/test_cache.py` | 57 | 7 | verified (`tests/cache.rs`) |
| `tests/test_client_start.py` | 98 | 6 | verified (`tests/client.rs`: getState + get_me together, failures disconnect) |
| `tests/test_decorators.py` | 245 | 6 | N/A (no decorators/plugins in Rust, D41) |
| `tests/test_dispatcher_lifecycle.py` | 230 | 6 | ported (stop drops handlers, raw handler errors); conversation handler → phase 7 (pyromod); worker-lock cases N/A (sync handler registry) |
| `tests/test_download_failures.py` | 275 | 7 | ported: main-DC cases (`tests/transfers.rs`); CDN cases N/A (D64); failing-callback cases N/A (Rust callbacks cannot raise) |
| `tests/test_empty_messages.py` | 205 | 7 | ported: get_messages and update cases (`tests/messages_read.rs`); "message has no poll / to-do list" cases → with vote_poll / stop_poll / add_task_to_todo |
| `tests/test_errors.py` | 63 | 2 | verified |
| `tests/test_feature_ai.py` | 442 | 7 | todo |
| `tests/test_feature_bot_api_10_5.py` | 286 | 7 | todo |
| `tests/test_feature_bot_api_bots.py` | 469 | 7 | todo |
| `tests/test_feature_bots.py` | 511 | 7 | todo |
| `tests/test_feature_business.py` | 689 | 7 | todo |
| `tests/test_feature_communities.py` | 317 | 7 | todo |
| `tests/test_feature_ephemeral.py` | 394 | 7 | in-progress (welcome messages: `tests/welcome.rs`, D83; ephemeral messages sent, edited, deleted, reported, their callback answers, parsing and bound methods: `tests/ephemeral.rs`, D84; their updates, handlers and callback queries: `tests/ephemeral.rs`, `tests/dispatcher.rs`, D85; replies to ephemeral messages (`Message.reply_to_ephemeral_message_id`): `tests/ephemeral.rs`; `forward_messages(from_ephemeral)`: `tests/forward.rs`; ephemeral bot commands (with the bot commands methods) and the bound edits of callback queries left) |
| `tests/test_feature_fields.py` | 147 | 7 | todo |
| `tests/test_feature_gifts.py` | 410 | 7 | todo |
| `tests/test_feature_guard_bot.py` | 66 | 7 | todo |
| `tests/test_feature_media.py` | 1938 | 7 | in-progress: live photos of send_photo / send_cached_media / send_media_group / edit_message_media and the live video checks (`tests/input_media.rs`, as golden requests of pyrofork's own methods), the copy tests of single messages (`tests/copy.rs`: spoilers, captions kept unparsed / replaced / removed, quotes, keyboards, venues without id, unreachable mentions), media groups (`tests/media_group.rs`: reading windows, kept / new captions, spoilers, live photos, quotes); copy_media_group's mention / formatting edge cases beyond the golden ones, paid media, stories, topics, inline edits → todo |
| `tests/test_feature_message_edits.py` | 459 | 7 | todo |
| `tests/test_feature_misc.py` | 787 | 7 | todo |
| `tests/test_feature_polls.py` | 282 | 7 | todo |
| `tests/test_feature_rich.py` | 1356 | 7 | in-progress (the received rich messages: `tests/rich.rs`, D79; sending, editing, inline editing, reading in full, business uploads, the invalid ones: `tests/rich_send.rs`, D80; copies: `tests/rich_copy.rs`, D81; drafts, translation, AI: D82) |
| `tests/test_feature_stickers.py` | 686 | 7 | todo |
| `tests/test_feature_tags.py` | 107 | 7 | todo |
| `tests/test_feature_updates.py` | 271 | 7 | todo |
| `tests/test_feature_wallet.py` | 1069 | 7 | todo |
| `tests/test_feature_widgets.py` | 349 | 7 | todo |
| `tests/test_file_id.py` | 226 | 5 | ported (ChatPhoto._parse cases → phase 7 with types) |
| `tests/test_get_me.py` | 51 | 6 | verified (`tests/client.rs`) |
| `tests/test_handler_callbacks.py` | 189 | 6 | ported (propagation, `tests/dispatcher.rs`); sync-vs-async callback cases N/A in Rust; listener case → phase 7 (pyromod) |
| `tests/test_layer_roundtrip.py` | 874 | 6/7 | ported: entities, formatted dates, keyboards (`tests/keyboards.rs`); polls, gifts, chats, topics, scheduled → with their categories |
| `tests/test_lists.py` | 517 | 7 | todo |
| `tests/test_mtproto.py` | 263 | 3 | ported (pack/unpack/factory vs pyrofork vectors; the Session-level part is phase 4) |
| `tests/test_pyromod.py` | 221 | 7 | todo |
| `tests/test_sent_code.py` | 86 | 6 | verified (`tests/auth.rs`; unknown code types cannot exist: exhaustive match) |
| `tests/test_session_invoke.py` | 107 | 4 | verified |
| `tests/test_session_order.py` | 199 | 4 | verified (obfuscated keystream order holds by construction: one writer task) |
| `tests/test_session_restart.py` | 154 | 4/6 | verified (disconnect handler: `Session::watch_disconnects` + `Handler::disconnect`) |
| `tests/test_session_start.py` | 101 | 4 | verified |
| `tests/test_storage_accessors.py` | 100 | 5 | verified (Mongo case N/A, D7) |
| `tests/test_storage_commits.py` | 180 | 5 | verified |
| `tests/test_storage_vacuum.py` | 79 | 5 | verified |
| `tests/test_tcp.py` | 224 | 3 | verified |
| `tests/test_tl_primitives.py` | 139 | 2 | verified (short data is an error, see D24) |
| `tests/test_tl_serialization.py` | 125 | 2 | verified (as golden vectors) |
| `tests/test_transfers.py` | 416 | 7 | verified (`tests/transfers.rs`; the session-level cancellation case is covered by phase 4's PendingGuard tests) |
| `tests/test_update_errors.py` | 126 | 6 | verified (`tests/client.rs`) |
| `tests/test_update_reads.py` | 597 | 7 | in-progress: replied messages, flood-wait rule, callback-query cases (`tests/messages_read.rs`, `tests/callbacks.rs`); topic reads → with forums |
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
| D32 | 2026-12-04 | HTML unparse writes `<blockquote expandable>` only for expandable quotes; pyrofork writes it for every blockquote (its parse then turns plain quotes expandable). Every other parse/unparse output is identical to pyrofork (differential test). | Round-trips keep the entity type. | A user relying on pyrofork's output string sees a difference. |
| D33 | 2026-12-04 | The fake session server also runs auth key exchanges (test RSA key, D28) and accepts the exchanged keys; unknown keys get -404 as from Telegram. `ClientConfig::server_keys` sets the server's RSA keys (empty = Telegram's) and `server_address` overrides every DC's address. `ClientConfig`'s Debug hides api_hash, bot token and session string. | First logins and DC migrations are tested end to end; private/test servers have their own keys. | None for Telegram users (defaults unchanged). |
| D34 | 2026-12-04 | pyrofork's invoke caches the users/chats of every result: the generator emits a `Peers` impl per boxed type (users/chats/updates fields) and `RemoteCall::Return: Peers`. A cache failure after a request is logged, not returned. `no_updates` wraps requests in invokeWithoutUpdates. | Parity for raw invoke users; a request that ran must not look failed (no duplicate sends on retry). | A storage error goes unnoticed except in logs. |
| D35 | 2026-12-04 | 2FA: SRP in pyrorust-crypto (byte-exact vs pyrofork), stricter than pyrofork: p must be Telegram's DH prime, 1 < g < p−1, 0 < B < p. New dep `pbkdf2 0.13` (RustCrypto, MSRV 1.85). The crypto crates build with opt-level 3 in dev/test profiles (100000 PBKDF2 rounds took ~3 s unoptimised). | Same hostile-server stance as D16/D26. | A new server prime would need a release (as for the key exchange). |
| D36 | 2026-12-04 | No terminal prompts in the library: `Client::authorize` / `start_with_login` ask through a `LoginInput` trait (`StaticLogin` = pyrofork's phone_number/phone_code/password params); a 400 answer goes to `rejected()` and the question is asked again. Password recovery and QR login are separate methods / todo. `auth.sentCodeSuccess` / `sentCodePaymentRequired` are errors (pyrofork crashes on them). | Libraries should not own stdin; examples will provide a console `LoginInput`. | Users wanting pyrofork's exact console flow write ~20 lines. |
| D37 | 2026-12-04 | Filters are synchronous predicates on the parsed Message (pyrofork's are async and get the client); `command` takes the bot username in its options instead of reading client.me. Handlers are closures returning futures; `HandlerError::{StopPropagation, ContinuePropagation}` replace the exceptions. Typed and raw handlers share one pass over the groups, as in pyrofork. Workers: min(32, CPUs + 4) tasks, like pyrofork. | No filter in the core set needs I/O; sync filters compose without boxing futures. | Filters needing requests (e.g. pyromod listeners) need an async variant later. |
| D38 | 2026-12-04 | `stop()` drops the handlers, as pyrofork's Dispatcher.stop() (handlers are added again before a restart). `recover_gaps` errors at start are logged, not returned (pyrofork raises after connecting, leaving a half-started client). | Parity on the first; the second avoids a connected client whose start() failed. | Users who expect handlers to survive restart() must re-add them (documented). |
| D39 | 2026-12-04 | `tools/check.sh` builds with `CARGO_INCREMENTAL=0` unless set: incremental artifacts of the generated TL crate on two toolchains filled the sandbox disk (29 GB target dir). | Keeps the gate runnable; CI builds non-incrementally anyway. | Slower local rebuilds. |
| D40 | 2026-12-04 | Message (phase 6) is a subset of pyrofork's: ids, chat, sender, dates, text/caption, entities, flags, reply id, media kind, service/empty; the rest of `Message._parse` comes with the phase 7 categories. | The client core needs these fields; the 6000-line parser is ported with the types it uses. | Adding pub fields later breaks struct literals; make the struct `#[non_exhaustive]` before 1.0. |
| D41 | 2026-12-04 | Decorators (`@app.on_message`, plugins with `@Client.on_message` / load_plugins) have no Rust equivalent; `Client::add_handler(Handler::…, group)` is the API. Not a dropped feature: the same handlers are reachable. | Rust has no decorators or runtime module loading. | None functionally. |
| D42 | 2026-12-04 | Message parsing is pyrofork's (differential test on 220 raw messages) except where pyrofork is visibly wrong: invoices report `INVOICE` (pyrofork assigns it to the wrong variable and reports no media); a game score replying to a message is `GAME_HIGH_SCORE` without reading the reply (pyrofork only after a network read); the `web_page` filter tests the link preview (pyrofork reads a field that no longer exists); `supergroup_chat_created` is a channel-created service in a supergroup (pyrofork never sets it). | Fixing a bug is cheaper than porting it; each case is in the test as an explicit exception. | Code relying on pyrofork's wrong values sees the right ones. |
| D43 | 2026-12-04 | New dependency `regex 1` for `filters::regex` (Rust syntax: no look-around/backreferences; inline flags instead of `re.*` flags); the filter returns `regex::Error` for bad patterns. pyrofork's `message.matches` is not set (filters are pure). | The standard, maintained regex crate. | Python patterns using look-around must be rewritten. |
| D44 | 2026-12-04 | Phase 6 ends with the client core: message/edited/deleted/raw/error/disconnect handlers. CallbackQuery, InlineQuery, ChatMemberUpdated, ChatJoinRequest, UserStatus, Poll, Story, reactions and the other handler kinds move to phase 7 with the types and methods they need (callback queries read their message with get_messages, keyboards are bots_and_keyboards types). | The spec groups methods/types by category in phase 7; porting the handlers first would mean stub types. | The client is usable for message bots only until those categories land. |
| D45 | 2026-12-04 | Updates are parsed in the handler workers (pyrofork does it in its workers): the updates loop only queues raw updates, so reading a replied or pinned message never holds the other updates up. Related reads follow `read_related_message`: no wait above the client's flood threshold, and no read until such a wait is over. | Same behaviour as pyrofork; slow reads stay off the updates loop. | Handlers see updates slightly later (one read), as in pyrofork. |
| D46 | 2026-12-04 | `get_messages(chat, MessageIds::{Ids, RepliesTo}, GetMessagesOptions { replies, sleep_threshold })` always returns a `Vec` (pyrofork returns one message or a list depending on the argument); no ids is `ClientError::InvalidArgument` (pyrofork's ValueError). The message cache is keyed by (chat id, message id), capacity `ClientConfig::max_message_cache_size` (10000), and skips empty and poll messages as pyrofork. | Rust has no return-type overloading; an enum says which ids are meant. | A one-element Vec for single reads. |
| D47 | 2026-12-04 | Keyboard buttons hold one action as an enum (`InlineButtonAction`, `KeyboardButtonKind`) instead of pyrofork's one optional field per action; login buttons send an `InputUser` for the bot (pyrofork sends an `InputPeer`, which the schema does not allow). Filters are generic, `Filter<T = Message>`, so callback queries and users have filters too. | Invalid buttons cannot be built; the wire format is the schema's. | Code mirroring pyrofork's keyword arguments reads differently. |
| D48 | 2026-12-04 | Transfers return errors: a part that fails ends `get_file` / `save_file` / `download_media` with the error (pyrofork logs it, then returns a partial file, `None`, or an `InputFile` with missing parts). A stopping progress callback (returns `false`) gives `ClientError::TransmissionStopped` after handing out the current chunk (pyrofork's order). New dependency `md-5` for `InputFile.md5_checksum`. | Silent partial files are data loss. | Callers handle an error where pyrofork gave `None`. |
| D49 | 2026-12-04 | (Superseded by D78.) The agent may not merge pull requests (the sandbox refuses it): work goes into stacked PRs, each based on the previous branch, with the merge order in "Next session". The CI workflow is active since the user moved it; local `stable` follows CI (1.100). | The user keeps the merge decision. | Long stacks need retargeting after each merge. |
| D50 | 2026-12-04 | Replies leave `quote_text` out when there is no quote; pyrofork sends an empty `quote_text` (its parser's answer for `None`). Otherwise the send_* requests are byte-identical to pyrofork's (`tests/media_send.rs`, golden requests made by pyrofork's own send_* methods run offline). | The schema's flag means "a quote"; an empty one is noise. | A server that treated an empty quote differently would see a difference (none known). |
| D51 | 2026-12-04 | Media sending API: `InputFile::{Path, Bytes, Url, FileId}` replaces pyrofork's str/BinaryIO guessing; each kind's own parameters are a struct (`VideoAttributes`, `AudioAttributes`, ...; defaults = pyrofork's, e.g. supports_streaming true, video note length 1) passed to `send_video(chat, file, attributes, options)`; the common ones are `SendMediaOptions`. File ids must be of the method's type (pyrofork's check), thumbnails/chat photos are refused. Uploaded stickers get the sticker attribute from bytes too (pyrofork only from paths). FILE_PART_X_MISSING re-uploads each part at most once, then returns the error (pyrofork loops forever). `guess_mime_type` takes file names only (no URL parsing). Not yet: message_thread_id / business_connection_id / quotes / story replies, video covers, live photos, paid broadcasts beyond the flag. | Typed inputs instead of runtime guessing; a hostile server must not hang a send. | Different call shape from pyrofork's keyword arguments. |
| D52 | 2026-12-04 | Concurrency assertions of the fake server count one kind of request (`FakeServer::max_outstanding_of`); the server-wide count also counts unrelated requests answered from the same read, which made the upload test fail on macOS only. Upload tests also check each part is sent once. | Tests must measure what they claim, independent of loopback timing. | None (test code). |
| D53 | 2026-12-04 | `download_media(media, file_name, options)` takes a file id, a media object or a message (`Downloadable`, pyrofork's order of media) and writes where pyrofork does (462 golden paths), except: relative directories are relative to the current directory (pyrofork: the main script's, `PARENT_DIR`); generated names use the UTC date (pyrofork: local time; no time-zone dependency); backslashes in names separate components before the name is cleaned (pyrofork turns them into slashes afterwards, so a name like `..\\..\\x` from a server can leave the download directory on POSIX); the random number is a positive random i64 (pyrofork: a msg_id). `in_memory` / `block=False` are `download_to_memory` / `tokio::spawn`. | Same files for pyrofork users; no path traversal; no tz database. | Generated names differ in the hour for non-UTC users. |
| D54 | 2026-12-04 | Albums and media edits: `InputMediaPhoto` / `Video` / `Animation` / `Audio` / `Document` keep pyrofork's fields and defaults (`new(media)` + struct update; a caption of `None` keeps an edited message's caption, pyrofork's default `""` removes it), and the uploads + final requests are byte-identical to pyrofork's on 33 golden cases. Deviations: no MediaInfo (pyrofork reads the file and sends an album video without an audio track as an animation; here a video stays a video and an `InputMediaAnimation` is an animation); album animations from paths/bytes are sent (pyrofork: AttributeError on `file_name`) and take animation file ids as well as video ones (pyrofork: video only); file ids keep `has_spoiler` in albums and edits (pyrofork drops it); edits upload bytes under their name (pyrofork: TypeError) and use the media's `file_name` when the method's is not given (pyrofork ignores it); a non-photo uploadMedia answer is `UnexpectedAnswer`. `edit_message_caption` takes `SendOptions` (its `entities` are the caption's), which gained `invert_media`. | Same requests for every case pyrofork handles; no crash where it crashes. | A silent video in an album shows as a video, not a GIF, unless sent as `InputMediaAnimation`. |
| D55 | 2026-12-04 | `SendMediaOptions::cover` is send_video's `cover` (path, bytes, URL or photo file id; uploads and URLs go through messages.uploadMedia first), byte-identical to pyrofork on 4 golden cases. pyrofork also uploads the cover of a video sent by file id and then leaves it out (as it leaves out `start_timestamp`); here that cover is not uploaded, and the request is the same. | No upload whose result is thrown away. | None: the requests sent are pyrofork's minus one unused upload. |
| D56 | 2026-12-04 | Reply parameters are flat option fields named as pyrofork's keyword arguments (the user's choice over a shared `ReplyTo` enum): `message_thread_id`, `reply_to_story_id`, `reply_to_chat_id`, `reply_to_monoforum_id`, `quote_text`, `quote_entities`, `quote_parse_mode`, `reply_to_poll_option` (SendOptions); SendMediaOptions has all but the poll option, SendMediaGroupOptions has `parse_mode` for the quote as pyrofork. `quote_parse_mode` applies to every media send (pyrofork: send_cached_media only). Requests byte-identical to pyrofork on 19 golden cases (D50 aside). | Same names and precedence as pyrofork (monoforum, then message/thread, then story; id 0 is none). | Conflicting fields (story + message) are accepted and resolved by pyrofork's precedence instead of being refused. |
| D57 | 2026-12-04 | Forwarding and copying: `forward_messages` returns a `Vec` (D46) and refuses an empty id list (pyrofork sends the empty request); `send_contact` / `send_location` / `send_venue` / `send_dice` take their own parameters as structs (`ContactAttributes`, `LocationAttributes`, `VenueAttributes`) plus `SendMediaOptions` (caption, spoiler, timer and upload fields are ignored, as pyrofork has none); a NaN accuracy is none. `copy_message` / `Message::copy(&client, chat, options)` (bound methods take the client first) with `CopyOptions` and `CopyReplyMarkup::{Keep, Remove, Set}` for pyrofork's not-given / `None` / markup. Copies byte-identical to pyrofork on 28 golden cases (texts, media by file id, live photos, contacts, locations, venues, dice, quotes, keyboards copied from another bot's message). Deviations: service, empty and not-yet-sendable messages (polls, games, own link previews, stories, to-do lists) are `InvalidArgument` errors (pyrofork returns `None` with a warning for the first ones and sends the others); a copied text keeps its link preview as Telegram chooses it (pyrofork resends a manual or resized preview with `send_web_page`, not ported); text mentions of users the session doesn't know are left out without asking Telegram (pyrofork asks `users.getUsers` first); mentions and profile buttons send `inputUser` as the schema says (pyrofork: `inputPeerUser`, as D47). `SendOptions` gained `allow_paid_broadcast` (send_message). | Same requests wherever pyrofork's own path is ported; an error instead of a silent `None`. | A copy of a manually previewed link may show another preview or size. |
| D58 | 2026-12-04 | Media groups: `copy_media_group` takes `CopyMediaGroupOptions` with `captions: GroupCaptions::{First, Each}` and `has_spoilers: GroupSpoilers::{All, Each}` for pyrofork's string-or-list / bool-or-list arguments, and `media_group` for a group read already; `forward_media_group` takes `ForwardOptions` (pyrofork's `hide_sender_name` / `hide_captions` are `drop_author` / `remove_caption`) and has no `media_group` (forward the ids with `forward_messages`). Replies gained `quote_offset` (copy_media_group only, as pyrofork). `channels.*` requests send `inputChannel` where pyrofork sends `resolve_peer`'s inputPeerChannel (as D47 for users). Requests byte-identical to pyrofork on 9 golden cases (get_media_group's reading windows of 9 / 49 ids, copies with kept / first / per-media captions, spoilers, live photos, story replies, forwards). | Typed arguments instead of Union types; same requests. | None known. |
| D59 | 2026-12-04 | Inline message edits: `edit_inline_text` / `edit_inline_caption` take `SendOptions` (its `parse_mode`, `entities`, `disable_web_page_preview`, `invert_media`, `reply_markup`), `edit_inline_reply_markup` an `Option<InlineKeyboardMarkup>`, `edit_inline_media` an `InputMedia`; they return pyrofork's `bool`, run on the inline message's data center (the client's session at home, else a kept session with the exported authorization: `dc_sessions`, stopped with the client) and refuse a malformed id with `InvalidArgument`. `edit_inline_media` uploads as pyrofork does (uploadMedia for inputPeerSelf, live video attached before the photo upload, animations without sound with the file name after the animated attribute, documents as files, no MIME guess for bytes); requests byte-identical on 19 golden cases. Deviations: MEDIA_EMPTY alone is tried again (3 times, 1 s apart; pyrofork tries any RPC error 3 times and waits only after MEDIA_EMPTY); a caption of `None` keeps the current one and `caption_entities` are used (pyrofork always sends the caption, `""` by default, and ignores the entities); file ids keep their spoiler (as D54). | Same requests; an error that can't change is not sent 3 times. | None known. |
| D60 | 2026-12-04 | Business connections: `BotBusinessConnection` / `BusinessBotRights` (pyrofork's fields), a cache of `ClientConfig::max_business_user_connection_cache_size` (10000) filled by `get_business_connection` and by `updateBotBusinessConnect` (new `Update::BotBusinessConnection`, `Handler::bot_business_connect`), and `Client::invoke_with_business_connection(id, request)` for pyrofork's `invoke(..., business_connection_id=...)`: wrapped in invokeWithBusinessConnection and sent to the connection's data center (the client's session at home, or when the connection can't be read, which isn't asked again for 60 s; one read for all the requests waiting for it). Deviation: a connection whose user didn't come along has a user with only its id (pyrofork asks `get_users` first). | Same routing as pyrofork / TDLib. | A connection's user may lack its name until an update brings it. |
| D61 | 2026-12-04 | Business messages: `Update::BotBusinessMessage` / `EditedBotBusinessMessage` / `DeletedBotBusinessMessages` and `Handler::bot_business_message`, `edited_bot_business_message`, `deleted_bot_business_messages` (pyrofork's three business handlers); the messages carry `business_connection_id` (also on send results through a connection) and `sender_business_bot` (`via_business_bot_id`, when the bot came along). Deviation: deleted business messages come as `DeletedBusinessMessages { business_connection_id, chat_id, ids }` (pyrofork: messages with only id and connection, no chat; the update's peer is kept). | The other deleted-messages handler gets ids too (D44); the chat costs nothing and pyrofork drops it only because its parser is shared. | Code written for pyrofork's list of messages reads `ids` instead. |
| D62 | 2026-12-04 | `business_connection_id` of the sends and edits: a field of `SendOptions` (send_message, edit_message_text / caption), `SendMediaOptions` (send_photo ... send_sticker, send_contact / location / venue / dice), `SendMediaGroupOptions` and `EditMessageMediaOptions`. The request goes in invokeWithBusinessConnection to the connection's data center (D60); a file to upload or a URL of a send is made a photo or document first with messages.uploadMedia(business_connection_id) (`utils.get_business_media`), as is the video of a live photo; album uploads and covers stay plain, as pyrofork. Sent messages carry the connection. Deviations: `send_cached_media` honours the field too (its options are shared; pyrofork's has no such parameter); edits through a connection return the message of `updateBotEditBusinessMessage` (pyrofork's edit_message_text / edit_message_media find none and return None). | One options type per family keeps the flat fields (session choice). | — |
| D63 | 2026-12-04 | Business account methods: `delete_business_messages(id, Vec<i32>)` (pyrofork also takes one int), `read_business_message`, `set_business_account_name(id, first, Option<last>)`, `set_business_account_bio(id, Option)`, `set_business_account_username(id, Option)`, `remove_business_account_profile_photo(id, is_public: bool)`, `get_business_account_star_balance` (reads the connection, as pyrofork), `transfer_business_account_stars` (pays only Telegram's price equal to the count). pyrofork's ValueErrors are `ClientError::InvalidArgument`, a refused price included. The invoice's bot is the inputUser the schema wants (pyrofork: inputPeerUser, D47). | Same requests as pyrofork (golden). | — |
| D64 | 2026-12-04 | No CDN downloads: pyrofork's `upload.getFile` never sets `cdn_supported`, so Telegram never answers `upload.fileCdnRedirect` and pyrofork's CDN branch (Ping-started CDN session, CTR decryption, `upload.getCdnFileHashes` checks, `reuploadCdnFile`) cannot run; pyrorust keeps `cdn_supported` unset as well and a redirect stays an `UnexpectedAnswer`. | Porting a branch the reference never reaches; the session layer can start CDN sessions (ping) if it is ever needed. | Downloads go through the file's data center, as pyrofork's do. |
| D65 | 2026-12-04 | `InlineQuery` / `ChosenInlineResult` (pyrofork's fields), `Update::InlineQuery` / `ChosenInlineResult`, `Handler::inline_query` / `chosen_inline_result`. Deviations: `InlineQuery.id` is the i64 query id (pyrofork: its string, as CallbackQuery's); `from_user` is a `User` with only its id when it didn't come along (pyrofork `_parse_id`); a chosen result's `inline_message_id` packs 64-bit message ids too (pyrofork packs only inputBotInlineMessageID and leaves 64-bit ones `None`); an empty point is no location (pyrofork would fail on it). | What answer_inline_query and the inline edits take. | Ids compared as strings in pyrofork code are numbers here. |
| D66 | 2026-12-04 | `answer_inline_query(query_id: i64, results, AnswerInlineQueryOptions)` (pyrofork defaults: cache_time 300) with `InlineQueryResult` (an enum of pyrofork's 17 result classes, flat fields, `id: None` → a random UUID as `str(uuid4())`) and `InputMessageContent` (text, location, venue, contact). The six cached file results share `InlineQueryResultCachedFile`; the fields pyrofork's class lacks are not sent (audio: title / description; sticker: caption). Deviations: pyrofork's `InputLocationMessageContent.write` uses `utils` without importing it and always fails: pyrorust sends the request it means (the generator injects the import); an article without content, a venue or contact content without its optional fields and a web file id are errors or empty strings instead of pyrofork's crashes. | One result type per pyrofork class, Rust enums for the Python class hierarchy. | Invoice and rich message contents are left for the payment / rich message phases. |
| D67 | 2026-12-04 | `Update::ChatMemberUpdated` (updateChatParticipant, updateChannelParticipant, updateBotStopped) and `Update::ChatJoinRequest` (updateBotChatInviteRequester), boxed, with `Handler::chat_member_updated` / `chat_join_request`, parse as pyrofork's `_parse`: `ChatMember` (status `ChatMemberStatus`; `chat` for banned or left chats), `ChatPermissions` (`all_perms: Option<bool>` over pyrofork's 20 counted rights), `ChatInviteLink` (`None` for anything but `chatInviteExported`), the existing `ChatPrivileges`. Times are unix seconds, `None` for 0 (pyrofork `timestamp_to_datetime`). Deviations: a chat missing from the update's chats (pyrofork: KeyError) or a stopping user missing from its users (pyrofork: fails in `_parse_chat(None)`) becomes a chat with only its id and kind; a deleted user is a user with only its id (as D65). | Updates carry their peers; failing the whole update for a missing one loses it. | The member methods (get_chat_member, ban, restrict, promote, invite links) come with the chats category. |
| D68 | 2026-12-05 | `Poll` / `PollOption` / `PollMedia` parse as pyrofork's `Poll._parse` (`Message.poll` for a message's poll; results matched to options by their bytes) and `Poll._parse_update` (`Update::Poll`, boxed, with `Handler::poll`; a poll known by its results only has options of their bytes and votes, and `None` for what pyrofork leaves out). `id: i64` (pyrofork `str`, as D65); `kind: Option<PollType>` reuses the keyboard `PollType`; option, explanation and attached media are a `PollMedia` enum of pyrofork's `_parse_media` objects (a round video is a `Video` there). Deviations: pyrofork keeps a `None` in `recent_voters` for a voter missing from the users, pyrorust leaves it out; link previews in polls are not parsed until `WebPagePreview` is ported; an `inputPollAnswer` (pyrofork: AttributeError) is an option with its text and no bytes. pyrofork's update parser passes no chats, so option authors there are users only, kept as is. `Message.poll` is boxed: an 800-byte inline `Poll` made a test's futures overflow the stack on 1.89. | One Rust type per pyrofork class; the vectors keep pyrofork's own quirks visible. | The methods (send_poll, vote_poll, stop_poll, ...) come next. |
| D69 | 2026-12-05 | Poll methods as pyrofork: `send_poll(chat, question, Vec<InputPollOption>, SendPollOptions)` (pyrofork's defaults: anonymous, regular; only quizzes keep correct options, explanation and explanation media; the description is the message text; `parse_mode` is the quote's), `vote_poll(chat, id, &[usize])`, `stop_poll(chat, id, Option<ReplyMarkup>, business_connection_id)`, `add_poll_option(chat, id, impl Into<InputPollOption>)`, `delete_poll_option(chat, id, &[u8])`, `get_poll_vote_statistics` (`PollVoteStatistics` with a `StatisticalGraph` enum), `read_all_chat_poll_votes`. Poll media goes through `utils.get_input_poll_media` (file ids and URLs as they are, files uploaded with messages.uploadMedia, live photos). Deviations: options to send are `InputPollOption` (pyrofork reuses its `PollOption` class); `get_unread_poll_votes` returns the messages collected in a `Vec` (pyrofork's async generator, the same requests); `vote_poll` / `stop_poll` parse an answer's poll update without its poll too (pyrofork fails), and a missing option index is an error instead of an IndexError. | The parsed `PollOption` holds parsed media, not media to send. | Generator methods elsewhere (chat history, search) may want a stream type; this one is small enough to collect. |
| D70 | 2026-12-05 | Chat member methods as pyrofork: `ban_chat_member(chat, user, until_date, revoke_messages)` (channels.editBanned for supergroups and channels, messages.deleteChatUser for basic groups; the service message as `Some`, pyrofork's `True` as `None`), `unban_chat_member`, `promote_chat_member(chat, user, Option<ChatPrivileges>, Option<&str>)` (`ChatPrivileges::default()` is now pyrofork's: can manage the chat), `set_administrator_title`, `get_chat_member` (USER_NOT_PARTICIPANT for a basic group's non-member, as pyrofork), `get_chat_members(chat, GetChatMembersOptions { query, limit, filter: ChatMembersFilter })`, `get_chat_members_count(chat, join_request) -> Option<i32>`. pyrorust sends the InputChannel / InputUser the schema wants where pyrofork puts resolve_peer's InputPeer (as D57). Deviations: `get_chat_members` returns a `Vec` (pyrofork's async generator, the same requests); the count is `None` where pyrofork fails (a basic group's join requests, which `chat` doesn't carry). | One method per pyrofork method; generators collected as D69. | restrict_chat_member / set_chat_permissions wait for get_chat (they merge the chat's current permissions). |
| D71 | 2026-12-05 | Invite link methods as pyrofork: `create_chat_invite_link(chat, CreateChatInviteLinkOptions)` (a subscription only with a non-zero period and a price; the link without its creator, as pyrofork), `edit_chat_invite_link(chat, link, EditChatInviteLinkOptions)` (`None` keeps a value), `revoke_chat_invite_link` (the new link of a replaced primary one), `export_chat_invite_link -> String`, `get_chat_invite_link`, `delete_chat_invite_link`, `delete_chat_admin_invite_links`, `get_chat_admin_invite_links(_count)`, `get_chat_admins_with_invite_links -> Vec<ChatAdminWithInviteLinks>`, `get_chat_invite_link_joiners(_count)`, `get_chat_join_requests(chat, limit, query) -> Vec<ChatJoiner>`, `approve` / `decline_chat_join_request`, `approve` / `decline_all_chat_join_requests(chat, Option<link>)`, and the bound `ChatJoinRequest::approve(&client)` / `decline(&client)` (as D57). Expiry dates are unix seconds. InputUser where pyrofork sends resolve_peer's InputPeerUser (as D57). Deviations: the listings return a `Vec` (as D70); an answer with chatInvitePublicJoinRequests where a link is expected is an `InvalidArgument` error (pyrofork returns `None` or fails with AttributeError), such an entry of a listing is left out, and a page ending with one ends the listing (pyrofork fails reading its date). | One method per pyrofork method. | A listing ending with a public join request link stops early. |
| D72 | 2026-12-05 | `Chat` gets every field pyrofork's `_parse_user_chat`, `_parse_chat_chat`, `_parse_channel_chat` and `_parse_community_chat` set: the `is_*` flags, `usernames: Vec<Username>` (the editable one is `username`, as pyrofork), `photo: Option<Box<ChatPhoto>>` (pyrofork's chat photo file ids), `dc_id`, `has_protected_content`, `members_count`, `join_requests_count`, `restrictions: Vec<Restriction>`, `permissions: Option<ChatPermissions>`, `reply_color: Option<ChatColor<ReplyColor>>`, `profile_color: Option<ChatColor<ProfileColor>>`, `subscription_until_date`, `community_id`. `Chat::new(id, kind)` is pyrofork's `Chat(id=..., type=...)`; `Chat::from_raw_user` is `_parse_user_chat`, and `from_peer` uses it (`from_user` keeps what a parsed `User` has). pyrofork's `None` for a flag it didn't find, or for no usernames or restrictions, is `false` or an empty `Vec`; color 0 has no color, as pyrofork (its value is falsy). Deviations: `ReplyColor` / `ProfileColor` keep a value pyrofork's enum lacks as `Other(n)` (pyrofork: ValueError, so the whole message fails); a channel or user without an access hash gets photo file ids with hash 0 (pyrofork fails packing `None`). A bigger `Chat` made `Message` overflow a test's stack on 1.89 (as D68), so `Message.sender_chat` and `Message.forward_origin` are boxed too. | The fields of the full chat (description, invite link, linked chat, ...) come with get_chat. | Adding fields breaks struct literals of `Chat` in user code; `Chat::new` is the way to build one. |
| D73 | 2026-12-05 | `get_chat` as pyrofork's `get_chat` and `Chat._parse_full`: users (users.getFullUser, then the personal channel with channels.getChannels and the pinned message with get_messages), groups, supergroups and channels (the pinned message), communities, and invite links of chats the account is in (messages.checkChatInvite). `Chat` gets the full chat's fields flat, as pyrofork (bio, description, folder_id, invite_link, pinned_message, sticker set, slow mode, linked chat / forum, send-as chat, personal chat, `Birthday`, reaction limit, gift / admin / banned / request counts, welcome messages, guard and manager bots, the `is_*` flags); `Chat::from_user_full` / `from_chat_full` parse without the requests. `Message.chat` is boxed now (a `Chat` holds a `Message`, and `Message` stays under its stack budget). `restrict_chat_member(chat, user, InputChatPermissions, until_date)` and `set_chat_permissions(chat, InputChatPermissions)` send pyrofork's rights, merging the chat's current permissions (read with get_chat) for rights left `None`. Deviations: the permissions to set are `InputChatPermissions` with `Option<bool>` rights (pyrofork reuses `ChatPermissions`, whose parsed rights pyrorust keeps as plain bools); `get_chat` with a link to a chat the account isn't in is an `InvalidArgument` error and `get_chat_preview(link) -> ChatPreview` returns the preview (pyrofork's `get_chat` returns either; `ChatPreview.kind` is a `ChatType`, pyrofork's the strings "group" / "channel" / "supergroup"); a full chat whose chat or default send-as peer didn't come along is a chat with only its id (pyrofork: KeyError). Not ported yet: stories, wallpaper, business info, share theme, TON wallet card, available reactions, bot verification, community chats. | Same requests as pyrofork; one return type per method. | A community can't be resolved by id (pyrofork's fetch_peers caches none either), so get_chat of one by id fails as in pyrofork. |
| D74 | 2026-12-05 | Chat settings as pyrofork: `set_chat_title`, `set_chat_description`, `delete_chat_photo` (an `InvalidArgument` for a user, pyrofork's ValueError), `leave_chat(chat, delete)` (a group's history deleted too with `delete`; the chat's update state dropped first unless `skip_updates`), `join_chat` (id, username or invite link; a guard bot's approval is the new `ClientError::GuardBotApprovalRequired { bot_id, query_id, bot }`, pyrofork's exception), `pin_chat_message(chat, id, disable_notification, both_sides, business_connection_id) -> Option<Message>`, `unpin_chat_message`, `unpin_all_chat_messages -> i32` (pyrofork returns the answer's `pts_count` despite its `bool` annotation), `set_slow_mode(chat, Option<i32>)`, `set_chat_protected_content`, `mark_chat_unread`, `set_chat_username(chat, Option<&str>)`, `archive_chats` / `unarchive_chats` (any iterator of chats), `delete_channel` / `delete_supergroup`, `set_chat_join_by_request(chat, enabled, guard_bot, apply_to_invite_links)`. InputChannel / InputUser where pyrofork sends resolve_peer's InputPeer (as D57). Deviations: `leave_chat` returns `()` (pyrofork returns the raw answer, `None` for a user); `mark_chat_unread` sends the inputDialogPeer the schema wants (pyrofork sends a bare InputPeer, which Telegram can't read). | Same requests where pyrofork's are valid. | pyrorust asks for a business connection's data center before the first request through it (pyrofork too, outside its patched invoke). |
| D75 | 2026-12-05 | Chat creation and members as pyrofork: `create_group(title, users) -> Chat`, `create_channel` / `create_supergroup(title, description) -> Chat`, `add_chat_members(chat, users, forward_limit) -> bool` (one messages.addChatUser a user for a basic group, one channels.inviteToChannel otherwise; pyrofork's default `forward_limit` is 100), `get_send_as_chats -> Vec<Chat>`, `set_send_as_chat`, `delete_user_history -> bool` (false when nothing was deleted), `get_chat_online_count -> i32`, `transfer_chat_ownership(chat, user, password) -> bool` (the SRP check of `check_password`, now a shared `password_check`), `set_chat_member_tag`, `get_chat_owner_after_leaving -> Option<User>`; pyrofork's ValueErrors are `InvalidArgument`. Deviation: `create_group` reads the new chat from the updates in messages.invitedUsers (pyrofork reads `.chats` of the answer, which messages.invitedUsers doesn't have, and fails with AttributeError). | Same requests as pyrofork, InputUser / InputChannel where the schema wants them (D57). | — |
| D76 | 2026-12-05 | The chat list as pyrofork: `get_dialogs(limit) -> Vec<Dialog>` (its generator collected, as D70; 0 for all), pages of 100 with pyrofork's offsets (the last dialog whose top message came along; pinned dialogs only on the first page; a dialog seen again or without its chat left out; the end at a full list, a page without top messages or the same page again), each top message parsed as pyrofork's `Message._parse` with one level of replies; `get_dialogs_count(pinned_only) -> usize`. `Dialog` and `DraftMessage` (`types`) with pyrofork's fields, except `DraftMessage.rich_message`, which comes with the rich message types. The methods live in `methods/dialogs.rs` (the chats module is long), still pyrofork's chats category. | Same requests as pyrofork. | — |
| D77 | 2026-12-05 | Folders as pyrofork's chats methods: `get_folders`, `update_folder(id, title, UpdateFolderOptions)`, `delete_folder`, `export_folder_link`, with `Folder` (its bound methods delete / update / include_chat / exclude_chat / update_color / pin_chat / remove_chat / export_link), `FolderColor`, `ExportedFolderLink` (`types`). The chats of the folders are read as pyrofork's `read_peer_dialogs`: one peer a chat (the last one seen in the first one's place), pages of 100, and on a 400 / 403 / 406 error the page asked for again in halves, so only the chats Telegram refuses are left out. Kept 1:1: `Folder.update` with only included chats keeps the given included chats for the excluded and pinned ones as well (pyrofork tests `included_chats` three times), and `export_folder_link` sends the included chats again for a folder with excluded or pinned chats. Deviations: pyrofork's `get_folders` returns a list or one folder; pyrorust has `get_folders(Option<&[i32]>) -> Vec<Folder>` (empty where pyrofork gives `None`) and `get_folder(id) -> Option<Folder>` (it reads all folders, as pyrofork; a falsy id 0 finds none, where pyrofork returns them all); a chatlist folder's filter flags are `false` (pyrofork: `None`); `export_folder_link` returns the link (pyrofork raises NameError after the request, and would read `None` link and title from the answer's wrapper). The methods live in `methods/folders.rs`. | Same requests as pyrofork; one return type per method. | — |
| D78 | 2026-12-05 | Workflow change by the user: no more branches or pull requests. Work is committed on `main` and pushed to `origin main` after each sub-task; `tools/check.sh` (fmt --check, clippy -D warnings, test --workspace, on stable and 1.89) must be green before every commit. After each push CI on `main` is watched, and a red job (macOS and MSRV included) is fixed by the next commit before new work starts. D49 (the agent doesn't merge; stacked PRs) and the one-branch-and-PR-per-phase rule no longer apply. The open PRs #38–#44 were merged in order with merge commits; folders (D77) went to `main` without a PR. | The user's call: fewer moving parts than a stack of PRs. | A red `main` blocks new work until fixed. |
| D79 | 2026-12-05 | Rich messages as received (pyrofork `types/rich_messages`, the parse side): `RichMessage::from_raw` (blocks, `is_rtl`, `is_full`), with pyrofork's anchors (collected over the raw blocks in its walk order, the first of a name winning; `#name` links read as anchor or reference links, the name also percent-decoded as `urllib.parse.unquote`) and its media lookups (photos and documents by id; a rich message's documents are animations, videos, voice notes, audio files or files, a round video a video). `Message.rich_message` and `DraftMessage.rich_message` (boxed). Deviations: pyrofork's `RichText*` and `PageBlock*` subclasses are the variants of the enums `RichText` and `PageBlock`, named without the prefix (`RichTexts` is `RichText::Texts`); `InlineButton.action` is an `Option<InlineButtonAction>` (pyrofork has one field per action; `None` where pyrofork reads no action: games, payments, input-only types); `PageBlockListItem.type` is `kind`; dates are unix times (`i32`); the alignments are `PageBlockHorizontalAlignment` / `PageBlockVerticalAlignment`; `ButtonStyle::Link` is added (pyrofork's `ButtonStyle.LINK`; a keyboard button with it is sent as pyrofork sends it, without a color). The raw rich message pyrofork keeps for copying (`_raw`) comes with copying. | One enum per pyrofork base class keeps matching exhaustive. | — |
| D80 | 2026-12-05 | Rich messages sent (pyrofork `InputRichMessage`, `InputPageBlock*`, `InputRichMessageMedia`, `send_rich_message`, `edit_message_rich_message`, `edit_inline_rich_message`, `get_full_rich_message`): requests byte-identical to pyrofork's, uploads included (`tests/rich_send.rs`, D50 aside). Deviations: pyrofork's `InputPageBlock*` classes are the variants of the enum `InputPageBlock`, named without the prefix; `RichMessageSourceBlocks` / `Markdown` / `Html` are the variants of the enum `RichMessageSource` (`InputRichMessage::blocks` for the first); a media is a `RichMedia` (a file: path, URL, bytes or file id; or an `InputMedia*` with its attributes) instead of pyrofork's `str | BinaryIO | InputMedia`; pyrofork's `ValueError`s at construction (an expandable block quote with both or neither text and blocks, a heading size outside 1-6, an empty list or button row, a mixed list, map limits, a negative span, a media id) are `ClientError::InvalidArgument` when the message is written, before any request that comes after the failing block; a rich button with a game or payment action is refused as having no action; `send_rich_message` takes a `SendRichMessageOptions` (D56's reply fields), the edits take the markup and the business connection as positional options. | Enums keep the one-of rules in the types; one place validates what is sent. | A wrong block is found when sending, not when it is built (as pyrofork's `write`-time checks already are for most of them). |
| D81 | 2026-12-05 | Rich messages copied (pyrofork `Message.copy` / `copy_message` of a rich message, `RichMessageCopy`, `get_reachable_users`): the received rich message is kept as Telegram sent it (`RichMessage` holds it privately, as pyrofork's `_raw`) and written again as pyrofork writes it (web page blocks as dividers, automatic texts as their text, unreachable mentions as text, bot buttons disabled unless a bot copies its own message, login buttons as links, profiles of unreachable users as `tg://user?id=` links); a partial one, or one whose file references expired, is read in full first; one Telegram refuses is forwarded without its author unless the caller gave the keyboard; the mentioned users the session doesn't know are asked for with one users.getUsers, up to five one by one if refused. Requests byte-identical to pyrofork's on 25 golden cases (`tests/rich_copy.rs`, D50 aside). Deviations: the unknown users are asked for in increasing id order (pyrofork: its set's order, the same for small ids); a forward answered without a message is `UnexpectedAnswer` (pyrofork returns `None`); a message without its chat is `InvalidArgument`. | Same requests as pyrofork. | — |
| D82 | 2026-12-05 | Rich drafts, translation and AI: `send_rich_message_draft(chat, draft_id, &InputRichMessage, SendRichMessageDraftOptions)` (pyrofork's optional `message_thread_id`, `can_stop`, `keep_on_stop`), `translate_rich_message(&InputRichMessage, to_language_code, tone: Option<&str>) -> Option<RichMessage>`, `translate_message_rich_message(chat, message_id, to_language_code, tone)`, `create_rich_message_with_ai(prompt, language_code: Option<&str>, add_emojis: bool)`, `fix_rich_message_with_ai(&InputRichMessage)`; requests byte-identical to pyrofork's, uploads included. A tone other than formal, neutral or casual is `InvalidArgument` (pyrofork `ValueError`), after the uploads as in pyrofork; an empty text translates to a rich message without blocks. `compose_rich_message_with_ai` is not ported yet: its style is pyrofork's `TextCompositionStyle`, which comes with the AI text methods. | Same requests as pyrofork. | — |
| D83 | 2026-12-05 | Welcome messages: `add_chat_welcome_message(chat, WelcomeMessageOptions)`, `edit_chat_welcome_message(chat, welcome_message_id, WelcomeMessageOptions)`, `delete_chat_welcome_message(chat, welcome_message_id)`, `delete_all_chat_welcome_messages(chat)`, `get_chat_welcome_messages(chat) -> Vec<WelcomeMessage>`; requests byte-identical to pyrofork's (ephemeral.sendMessage / editMessage with `welcome`, uploads included). `WelcomeMessageOptions` holds pyrofork's keyword arguments (`text`, `media`, `rich_message`, `parse_mode`, `entities`, `invert_media`); none of the three, or more than one, is `InvalidArgument` (pyrofork `ValueError`). The content is pyrofork's `utils.get_input_message_content` (`Client::input_message_content`, kept for the ephemeral messages): media are uploaded as a rich message's media are and sent by id, a photo with a live video becomes a live photo. `WelcomeMessage` is parsed as pyrofork's, through `Message::from_raw` on a placeholder message, with pyrorust's `Message` content fields: one `entities` list for the text or the caption (pyrofork: `entities` and `caption_entities`), and no `web_page_preview` (pyrorust's `Message` has none; the media kind is `WebPagePreview`). The placeholder user pyrofork adds is not needed: pyrorust's parser doesn't require the chat's user. | Same requests as pyrofork; the content fields of pyrorust's `Message`. | — |
| D84 | 2026-12-05 | Ephemeral messages: `send_ephemeral_message(chat, receiver, SendEphemeralMessageOptions)`, `edit_ephemeral_message(chat, receiver, id, EditEphemeralMessageOptions)`, `edit_ephemeral_message_caption(chat, receiver, id, caption, EditEphemeralMessageCaptionOptions)` (all `-> Option<EphemeralMessage>`: the first new / edited ephemeral message of the answer, as pyrofork's `utils.parse_ephemeral_message_updates`), `delete_ephemeral_message`, `report_ephemeral_message(chat, id, option_id, text) -> ReportResult` (with `ReportOption` and `ReportResultType`), `request_ephemeral_callback_answer(chat, id, callback_data, timeout)` (sent once, failing after `timeout`, pyrofork's `retries=0`; `EPHEMERAL_CALLBACK_ANSWER_TIMEOUT` is pyrofork's default 10 s; the raw `messages.BotCallbackAnswer`, as pyrofork returns it), and `EphemeralMessage::reply / edit / delete(&client, ...)`; requests byte-identical to pyrofork's, uploads included. `EphemeralMessage` is parsed as pyrofork's (welcome templates and messages without a chat are `None`; an unknown chat has only its id and most likely type, an unknown receiver only its id), with the content fields of pyrorust's `Message` (one `entities` list, no `web_page_preview`, as D83). Deviations: `callback_query_id` is an `i64` (pyrofork: int or str); `date` is unix time and `receiver` an `Option` (`EphemeralMessage::deleted`, for deleted messages, has neither, as pyrofork's); the bound methods take the options of their method (`reply` sets `reply_to_ephemeral_message_id` and `message_thread_id`, as pyrofork; pyrofork's take fewer arguments); editing or deleting a deleted message (no receiver) is `InvalidArgument` (pyrofork: AttributeError). | Same requests as pyrofork; one options struct per method. | — |
| D85 | 2026-12-05 | Ephemeral updates: `Update::EphemeralMessage`, `Update::EditedEphemeralMessage` and `Update::DeletedEphemeralMessages(Vec<EphemeralMessage>)` (each with only its id and chat), with `Handler::ephemeral_message`, `edited_ephemeral_message` and `deleted_ephemeral_messages` (pyrofork's three handlers; the deleted one runs when at least one message passes its filter, as pyrofork's `check`). Welcome templates and messages without a chat are dropped, and so are the callback queries of such messages, as pyrofork's parsers (TDLib). `CallbackQuery.ephemeral_message` holds the message of a button of an ephemeral message; `CallbackQuery::reply_with_ephemeral_message(&client, SendEphemeralMessageOptions)` sends in the chat and topic of the button's message, answering the query (pyrofork's `replace_message` is the options' `replace_callback_query_message`). `filters::ephemeral::{chat, user, text}` filter ephemeral messages (pyrofork's message filters, which take them too). `Message.reply_to_ephemeral_message_id` is the id of the ephemeral message a message replies to (its `reply_to_message_id` is then `None`, as pyrofork's). Not ported yet: the bound edits of callback queries (`edit_message_text` and the like, which pyrorust's `CallbackQuery` doesn't have yet) and `BotCommand.is_ephemeral` (bot commands aren't ported yet). | pyrofork's parsers; filters typed per update. | — |
| D86 | 2026-12-05 | More chat methods: `set_chat_photo(chat, SetChatPhotoOptions)` (pyrofork's keyword arguments `photo`, `emoji`, `emoji_background`, `video`, `video_start_ts`; a photo first, then a video, then an emoji, white by default) returns the service message announcing the photo, or `None` when the answer has none (pyrofork: True); `get_guard_bot_web_app_url(query_id, platform, theme_params)`, `process_chat_protected_content_disable_request(chat, request_message_id, approve)`, `get_chat_share_theme_backdrops() -> Vec<ChatShareThemeBackdrop>`; requests byte-identical to pyrofork's (`tests/chat_misc.rs`), but for the inputChannel of channels.editPhoto (pyrofork sends its inputPeerChannel, D57). Deviations: `theme_params` are name and value pairs (`&[(&str, &str)]`, in pyrofork's dict order; Telegram's theme parameters are colors), sent as Python's `json.dumps` writes them (`utils::py_json_dumps`), where pyrofork takes any dict; `platform` is `Option<&str>`, pyrofork's "unknown" by default; a photo given as a URL is `InvalidArgument` (pyrofork reads any string that isn't a file as a file id, and fails to decode it). | Same requests as pyrofork; no serde_json in the public API. | — |
| D87 | 2026-12-05 | `get_chat_event_log(chat, GetChatEventLogOptions)` (pyrofork's keyword arguments `query`, `offset_id`, `limit`, `filters`, `user_ids`) collects pyrofork's generator into a `Vec<ChatEvent>` (as D70): at most `limit` events (0: all, a negative limit its absolute value), 100 a request, each page from the last event's id, stopping at an empty page; an empty `user_ids` is no filter, as pyrofork's unset flag. `ChatEvent` has pyrofork's flat fields (`old_*` / `new_*` and the others, `None` when the action has none) and `action: ChatEventAction`, whose `Unknown(constructor)` stands for pyrofork's string `"ChatEventAction.UNKNOWN-types.<constructor>"`; a deleted topic is in `created_forum_topic`, as pyrofork. Its messages are parsed and completed (replied message, ...) as `Message._parse`. `ChatEventFilter` (12 flags, `to_raw` as pyrofork's `write`); `ForumTopic` (pyrofork's fields, a `ForumTopicDeleted` is a topic with only its id and `is_deleted`) and `Peer` (pyrofork's PeerUser / PeerChannel). Requests byte-identical to pyrofork's (`tests/chat_event.rs`), but for the inputChannel and the admins' inputUser (pyrofork sends its InputPeers, D57). Deviations: a basic group, a user or a non-user in `user_ids` is `InvalidArgument` (pyrofork sends the request); a linked chat that didn't come along is `None` (pyrofork: KeyError, also for an empty previous linked chat); a pin of a service message is an unpin (pyrofork: AttributeError); a topic created by a basic group has `Peer::Chat` (pyrofork: UnboundLocalError). | Same requests and events as pyrofork, without its errors on answers it can't read. | — |
| D88 | 2026-12-05 | Bot commands: `set_bot_commands(&[BotCommand], &BotCommandScope, language_code)`, `get_bot_commands(&scope, language_code) -> Vec<BotCommand>`, `delete_bot_commands(&scope, language_code)` (pyrofork's defaults are `BotCommandScope::Default` and `""`); `BotCommand {command, description, is_ephemeral}` (`new`, `to_raw` / `from_raw` as pyrofork's `write` / `read`; `is_ephemeral` is a bool, False when unset as pyrofork reads it from Telegram); pyrofork's seven scope classes are the variants of `BotCommandScope` (`Default`, `AllPrivateChats`, `AllGroupChats`, `AllChatAdministrators`, `Chat`, `ChatAdministrators`, `ChatMember`). Requests byte-identical to pyrofork's (`tests/bot_commands.rs`), but for the inputUser of a member's scope (pyrofork sends its inputPeerUser, D47); a non-user there is `InvalidArgument`. | One enum for pyrofork's scope classes, as D70's filters. | — |
| D89 | 2026-12-05 | Bot settings: `get_bot_info(lang_code, bot) -> BotInfo`, `set_bot_info(lang_code, SetBotInfoOptions {bot, name, about, description})` (what is `None` stays), `get_bot_default_privileges(for_channels) -> Option<ChatPrivileges>`, `set_bot_default_privileges(Option<&ChatPrivileges>, for_channels)` (`None`: no rights; the rights of topics and stories are left out, as pyrofork), `get_chat_menu_button(Option<PeerRef>) -> Option<MenuButton>` (the default button, from the bot's full user, with `None`), `set_chat_menu_button(Option<PeerRef>, Option<&MenuButton>)` (`MenuButton::Default` without one; True whatever Telegram answers, as pyrofork). pyrofork's `MenuButton` classes are the variants of `MenuButton` (`Commands`, `Default`, `WebApp {text, web_app: WebAppInfo}`); `BotInfo.privacy_policy_url` is always `None`, as pyrofork reads it from an answer without it. Requests byte-identical to pyrofork's (`tests/bot_settings.rs`), but for the inputUser of bots and chats (pyrofork sends its inputPeerUser / inputPeerSelf, D47). Deviations: a non-user there is `InvalidArgument`; a full user without bot info gives no default menu button (pyrofork: AttributeError). | Same requests and results as pyrofork. | — |
| D90 | 2026-12-05 | Bot usernames, verifications, emoji statuses: `add_bot_secondary_username(bot, username)`, `delete_bot_secondary_username(bot)` (the first username Telegram marks as deletable, read with users.getUsers; True when there is none), `toggle_bot_username_is_active(bot, username, is_active)`, `check_bot_username(username, is_secondary)` (USERNAME_OCCUPIED and USERNAME_PURCHASE_AVAILABLE are False, as pyrofork and TDLib); `verify_chat` / `verify_user(peer, VerifyOptions {custom_description, parse_mode, custom_description_entities})` (only the text links of the parsed description; an empty text is no description) and `remove_chat_verification` / `remove_user_verification(peer)`; `set_user_emoji_status(user, emoji_status_custom_emoji_id, emoji_status_expiration_date)` (unix time; no emoji or 0 clears it, an expiration alone is `InvalidArgument`, as pyrofork's ValueError). Requests byte-identical to pyrofork's (`tests/bot_usernames.rs`), but for the inputUser of bots and users (pyrofork sends its inputPeerUser, D47); a non-user there is `InvalidArgument`. | Same requests and results as pyrofork. | — |
| D91 | 2026-12-05 | Managed bots: `get_owned_bots()` and `get_similar_bots(bot)` (`Vec<User>`), `get_managed_bot_token(bot, revoke) -> String`, `get_managed_bot_access_settings(bot) -> BotAccessSettings {is_restricted, added_users}` (`None` for no users, as pyrofork), `set_managed_bot_access_settings(bot, is_restricted, added_user_ids)` (no users leaves the flag unset), `create_bot(manager_bot, name, username, via_link) -> Option<User>` (the new bot is cached, as pyrofork's fetch_peers), `invite_users_to_bot(bot, user_ids)`. Requests byte-identical to pyrofork's (`tests/managed_bots.rs`), but for the inputUser of bots and users (pyrofork sends its inputPeerUser, D47; invite_users_to_bot already sends inputUser). Deviations: a deleted user in a list is left out (pyrofork: `None` in the list); a non-user is `InvalidArgument`. | Same requests and results as pyrofork. | — |
| D92 | 2026-12-05 | Query answers: `answer_web_app_query(id, &InlineQueryResult) -> SentWebAppMessage {inline_message_id}` (`None` when Telegram gives no message id; pyrofork fails to pack it), `answer_guest_query(id: i64, &InlineQueryResult) -> String` (the packed inline message id), `answer_chat_join_request_query(query_id: i64, ChatJoinResultType, url)` (`Approved`, `Declined`, `Queued`, `WebApp`; a web app needs a non-empty URL, the others take none: `InvalidArgument`, as pyrofork's ValueError), `request_callback_answer(chat, message_id, data, password, timeout) -> enums::messages::BotCallbackAnswer` (the raw answer, as pyrofork; sent once, `REQUEST_CALLBACK_ANSWER_TIMEOUT` = 10 s as pyrofork's default; a password is proved with SRP after account.getPassword, as pyrofork). Ids that pyrofork accepts as int or str are `i64`. Requests byte-identical to pyrofork's (`tests/bot_queries.rs`; a password's random SRP proof is not compared). Deviation: an empty password is none (pyrofork sends the empty string as the SRP object and fails to write the request). | Same requests and results as pyrofork. | — |
| D93 | 2026-12-05 | Inline bot results: `get_inline_bot_results(bot, query, offset, latitude, longitude) -> enums::messages::BotResults` (the raw answer, as pyrofork; a location only with both coordinates; a bot that doesn't answer in time is the RPC error Timeout, retried as a 503 first: pyrofork's TimeoutError for it is never raised, the -503 being errors.Timeout and not an UnknownError), `send_inline_bot_result(chat, query_id, result_id, SendInlineBotResultOptions)` (pyrofork's keyword arguments; the message sent, `None` when the answer has none). Requests byte-identical to pyrofork's (`tests/inline_bot.rs`), but for the bot's inputUser (pyrofork sends its inputPeerUser, D47). Deviations: a quote is parsed once (pyrofork parses it again in get_reply_to and fails when it has entities); a story reply replies to the story of the chat (pyrofork doesn't give get_reply_to the chat and fails). | Same requests and results as pyrofork where pyrofork works. | — |
| D94 | 2026-12-05 | Games: `send_game(chat, game_short_name, SendGameOptions)` (pyrofork's keyword arguments, through a business connection too; the message sent, `None` when the answer has none), `set_game_score(user, score, force, disable_edit_message, chat, message_id)` (the edited message, `None` where pyrofork returns True; the chat and message are required: pyrofork fails to write the request without them), `get_game_high_scores(user, chat, message_id) -> Vec<GameHighScore {user, score, position}>` (a player who didn't come along is a user with only its id, as `User._parse_id`). `Message.game: Option<Game {id, title, short_name, description, photo, animation}>` as pyrofork's `Game._parse` (the last attribute of each kind, as pyrofork's dict of them). Requests byte-identical to pyrofork's (`tests/games.rs`), but for the player's inputUser (pyrofork sends its inputPeerUser, D47). The keyboards have no game button yet (pyrofork `CallbackGame`). | Same requests and results as pyrofork. | — |
| D95 | 2026-12-05 | Peers shared with bots: `share_chat_with_bot(chat, button_id, shared_chat, message_id, prepared_button_id)` and `share_users_with_bot(chat, button_id, user_ids, message_id, prepared_button_id)` (pyrofork's `send_bot_requested_peers` behind both: exactly one of `message_id` and `prepared_button_id`, else `InvalidArgument` before any request, as pyrofork's ValueError; true once sent). `get_collectible_item_info(username, phone_number) -> CollectibleItemInfo {purchase_date, currency, amount, cryptocurrency, cryptocurrency_amount, url}` (the username when given and not empty, else the phone number, else `InvalidArgument`, as pyrofork; `purchase_date` is unix time where pyrofork gives a datetime, as the other dates of this port). Requests byte-identical to pyrofork's (`tests/bot_share.rs`). | Same requests and results as pyrofork. | — |
| D8 | 2026-12-04 | Phase plans live in `docs/superpowers/plans/`; agent scratch (`.superpowers/`) is git-ignored. | Superpowers skill convention. | None. |

## Known gaps

- CI is active (Linux + macOS, stable + 1.89) since session 3; its first run found three issues (clippy 1.100, an
  ignored test vector, an unused dependency), fixed in PR #13. The MSRV toolchain has no clippy locally.
- **No live tests:** nothing has run against Telegram (no test-DC credentials were provided). All client tests use the
  fake server, which is written from pyrofork's behaviour, not from Telegram's.
- **Not constant-time:** RSA encryption, the DH `g^b mod p` and the SRP exponentiations use num-bigint (variable time),
  as pyrofork uses Python ints. A constant-time bigint (crypto-bigint) is possible later.
- pyrofork's auth flow uses the legacy RSA padding (`sha1 + data + padding`), not `RSA_PAD`; ported as-is for parity.
- Not ported from tgcrypto tests (not applicable in Rust, D13): wrong argument count/type, key/IV size errors,
  buffer-release-after-error checks.
- Performance vs tgcrypto on the same VM: IGE and CBC-encrypt on par; CTR ~0.6–1.2×, CBC-decrypt ~0.55–0.7×.
- Client gaps: Message misses polls, games, invoices, stories, gifts, paid media and most service payloads (D40);
  handlers: message/edited/deleted/callback query/user status/raw/error/disconnect only (D44); no takeout session,
  QR-code login, OAuth/firebase logins; no CDN downloads (unreachable in pyrofork, D64); no copies of polls / games / stories / own link previews (D57); send options lack business connections and paid stars (D51, D56); no `run()` / `idle()` helpers;
  handlers are removed by group only (`Dispatcher::remove_group`).
- Undecided (D7): sync wrappers (`pyrogram/sync.py`) and MongoStorage.
- Reviews were self-reviews (no subagent tool); the PRs have had no human review yet.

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

### 2026-12-04 — session 2 (phases 2–6)

- Phases 2–5 ported and verified locally on stacked branches (PRs #2–#5; see the phase table). PORTING.md's "Next
  session" and "Known gaps" sections had not been updated since phase 1: fixed in this session.
- Phase 6 on `port/client` (PR #6): parser (differential vs pyrofork), client core, user login with SRP, update
  handling (state, getDifference, min peers, gap recovery, watchdog), dispatcher + handlers + core filters, utilities.
  The fake server gained key exchanges, so first logins and DC migrations run end to end.
- Verified with `tools/check.sh` (fmt, clippy -D warnings, tests on stable 1.97 and 1.89): 259 tests per toolchain
  (crypto 55, tl-parser 10, tl-gen 5, tl 21, errors 8, mtproto 31, session 22, storage 14, pyrorust 93).
- Message parsing: differential test against pyrofork's `Message._parse` (220 raw messages: every media and
  action constructor, documents of each kind, optional fields), identical on the 206 pyrofork parses except D42.
  Key behaviours were checked by mutation (migration, short-update pts, filters, stop, SRP, watchdog, min peers):
  each mutation made a test fail.
- The disk filled up (29 GB of incremental artifacts): `cargo clean` and D39.
- Phase 7 started (`port/messages`): message cache (test_cache.py), `get_messages` with pyrofork's read rules,
  reads completing update messages (replied, pinned, to-do), workers parse updates (D45, D46). Chat types and topic
  fields were fixed after extending the Message differential test to channels, groups and forums (232 vectors).
  `tools/check.sh` green: 274 tests per toolchain (pyrorust 108; session 22).

### 2026-12-04 — session 3 (phase 7)

- The user merged #10 and moved the CI workflow (CI active); #11 had been merged into `port/client`, so #12 brings it
  to `main`. The first CI run failed: clippy 1.100, a git-ignored test vector (`pyrofork.session`, fake values), an
  unused dependency → PR #13. Local stable updated to 1.100.1.
- Keyboards and callback queries (#14), user statuses and file transfers with media sessions, download_media (#15).
- Slip (D18 again): one commit was made with clippy red (gate chained with `;`); amended before any push.
- `tools/check.sh` green: 307 tests per toolchain (pyrorust 141, session 22, others unchanged).
- Media (#16): Message media objects (file ids identical to pyrofork in the 250-vector Message differential test),
  send_photo / send_document / send_video / send_audio / send_voice / send_animation / send_video_note / send_sticker /
  send_cached_media with requests byte-identical to pyrofork's on 24 golden cases (D50, D51), `pyrorust::mime`.
- `tools/check.sh` green: 314 tests per toolchain (pyrorust 148).
- The user merged #12–#16. CI on macOS was red since #15 (upload test, D52) → PR #17; the media work goes in #18.
- download_media of messages and media objects with pyrofork's paths (462 golden cases, D53) → #19.
  `tools/check.sh` green: 319 tests per toolchain (pyrorust 153).

### 2026-12-04 — session 4 (phase 7)

- New environment: macOS arm64 with `gh` (scopes `repo`, `workflow`); `cargo` in `~/.cargo/bin` (stable 1.100), no
  local MSRV toolchain (CI runs 1.89). pyrofork runs from `.venv` (`uv venv -p python3.12`, `uv pip install -e
  ../pyrofork`); the existing generators reproduce their vectors byte for byte.
- Found #19 (download_media) merged into `port/media` after `port/media` had been merged into `main`: brought to
  `main` by PR #20, with the retarget-before-merge rule in "Next session".
- Albums and media edits (send_media_group, edit_message_media, edit_message_caption, InputMedia types) and live
  photos (send_photo / send_cached_media / albums / edits): 33 golden cases of uploads + requests made by pyrofork's
  own methods offline; the golden test was checked by mutation (default MIME, an animation's `nosound_video`: both
  fail it). D54 → PR #21.
- `tools/check.sh` green: 323 tests (pyrorust 157) on stable 1.100; MSRV skipped locally.
- Video covers of send_video (4 golden cases, D55) → PR #22. `tools/check.sh` green: 324 tests (pyrorust 158).
- The user chose flat reply fields, then asked to continue on the agent's recommendations without approval.
  Reply parameters (19 golden cases, D56) → PR #23. `tools/check.sh` green: 325 tests (pyrorust 159).
- Forwarding and copying: forward_messages (2 golden cases), send_contact / send_location / send_venue / send_dice,
  Photo.live_video and Message.invert_media (3 new message vectors, 253 rows), copy_message / Message::copy (28 golden
  cases by pyrofork's own copy_message run offline; checked by mutation: login buttons, unknown users, outgoing and
  via-bot keyboards, web-app reply buttons, link previews, invert_media, spoilers all fail it). D57 → PR #24. `tools/check.sh` green: 332 tests.
- Media groups: get_media_group / copy_media_group / forward_media_group (9 golden cases with the reading requests;
  checked by mutation: window, order, first caption, spoiler fallback, invert_media, quote offset, send_as). D58 →
  PR #25. `tools/check.sh` green: 334 tests.
- Inline message edits: edit_inline_text / caption / reply_markup / media on the inline message's data center (19
  golden cases added to `tests/input_media.rs`, 56 in all; `tests/inline_edit.rs` for the other data center's session,
  MEDIA_EMPTY tries and malformed ids; checked by mutation: force_file, bytes MIME, nosound, the inline photo path, the
  home data center). D59 → PR #26. `tools/check.sh` green: 338 tests.
- Send and edit results are parsed as pyrofork's `Message._parse(replies=1)`: the replied message is read (cache
  first) and scheduled messages are marked (`tests/replies.rs`, which fails on the old code). → PR #27.
  `tools/check.sh` green: 339 tests.
- Business connections: `BotBusinessConnection`, the connection cache, `get_business_connection`, the
  `bot_business_connect` handler and `invoke_with_business_connection` routing (`tests/business.rs`: data center of the
  connection, one shared read, the unreadable minute, connections from updates; checked by mutation). D60 → PR #28.
  `tools/check.sh` green: 344 tests.
- #21–#25 were found merged into stacked bases only (not on `main`): PR #29 brings `port/media-groups` to main, and
  #26–#28 were retargeted to `main`; from now on every PR targets `main`.
- Business messages (`port/business-messages`): the three business message handlers, `Message.business_connection_id`
  and `sender_business_bot` (2 message vectors added, 255 rows), `tests/business.rs` (only the business handlers see
  them; checked by mutation). D61 → PR #30.
- Business sends (`port/business-sends`): `business_connection_id` of send_message, the send_* media methods,
  send_media_group and the edits, `utils.get_business_media` (`tests/business_sends.rs`: 18 cases from
  `gen_business_vectors.py`, every request compared, uploads included; checked by mutation). D62 → PR #31.
- Business account methods (`port/business-account`): delete / read business messages, name, bio, username, profile
  photo removal, Stars balance and transfer (`tests/business_account.rs`: 13 cases from
  `gen_business_account_vectors.py`, argument checks; 10 mutations caught). D63 → PR #32.
- CDN downloads checked against pyrofork: unreachable there (`cdn_supported` never set), not ported (D64).
- Inline updates (`port/inline-updates`): InlineQuery, ChosenInlineResult and their handlers (`tests/inline_updates.rs`:
  14 parses from `gen_inline_update_vectors.py`, handlers through the fake server; checked by mutation). D65 → PR #33.
- Inline results (`port/inline-results`): answer_inline_query, the 17 InlineQueryResult* and 4 InputMessageContent
  types (`tests/inline_results.rs`: 15 requests from `gen_inline_result_vectors.py`, UUID ids; 14 mutations caught).
  Found a pyrofork bug (InputLocationMessageContent misses `utils`). D66 → PR #34.
- Chat member updates (`port/chat-members`): ChatMemberUpdated, ChatJoinRequest, ChatMember, ChatPermissions,
  ChatInviteLink and their handlers (`tests/chat_members.rs`: 23 parses from `gen_chat_member_vectors.py`, the D67
  fallbacks, handlers through the fake server; 20 mutations caught). D67 → PR #35.
- Polls (`port/polls`): Poll, PollOption, PollMedia, `Message.poll`, `Update::Poll` and its handler (`tests/polls.rs`: 12
  parses from `gen_poll_vectors.py` through Message::from_raw and Update::parse, every option media kind, the empty
  vectors pyrofork drops; 23 mutations caught). D68 → PR #36.
- Poll methods (`port/poll-methods`): send_poll (every option, media and quiz rule), vote_poll, stop_poll,
  add / delete_poll_option, get_poll_vote_statistics, get_unread_poll_votes, read_all_chat_poll_votes
  (`tests/poll_methods.rs`: 20 cases from `gen_poll_method_vectors.py`, every request byte for byte with pyrofork's
  answers replayed, uploads included; 37 mutations caught). D69 → PR #37.
- Chat member methods (`port/chat-member-methods`): ban / unban / promote_chat_member, set_administrator_title,
  get_chat_member, get_chat_members (every filter), get_chat_members_count (`tests/chat_member_methods.rs`: 24 cases
  from `gen_chat_member_method_vectors.py`, requests byte for byte, results and pyrofork's errors; 21 mutations
  caught). D70 → PR #38.
- Invite links (`port/invite-links`): the 17 methods of pyrofork's `methods/invite_links` with `ChatJoiner` and
  `ChatAdminWithInviteLinks` (`tests/invite_links.rs`: 27 cases from `gen_invite_link_vectors.py`, requests byte for
  byte with pyrofork's answers replayed, paging included; 20 mutations caught). D71 → PR #39.
- Chat fields (`port/chat-fields`): Chat as pyrofork's `_parse_*_chat` with ChatPhoto, Username, Restriction,
  ChatColor (`tests/chats.rs`: 19 users, groups, channels and communities from `gen_chat_vectors.py`, every field
  and photo file id; 18 mutations caught). D72 → PR #40.
- get_chat (`port/get-chat`): get_chat with the full chat, get_chat_preview, restrict_chat_member, set_chat_permissions
  (`tests/chat_methods.rs`: 18 cases from `gen_chat_method_vectors.py`, requests byte for byte with pyrofork's answers
  replayed, the personal channel and pinned message requests included; 31 mutations caught). D73 → PR #41.
- Chat settings (`port/chat-settings`): titles, descriptions, photo removal, join / leave, pins, slow mode, protected
  content, unread mark, usernames, archive, channel deletion, join requests (`tests/chat_settings.rs`: 38 cases from
  `gen_chat_setting_vectors.py`, requests and errors as pyrofork's; 15 mutations caught). D74 → PR #42.
- Chat creation (`port/chat-create`): create_group / channel / supergroup, add_chat_members, send-as chats,
  delete_user_history, online count, ownership transfer, member tags, owner after leaving (`tests/chat_create.rs`: 18
  cases from `gen_chat_create_vectors.py`, requests byte for byte, the password proof's random A and M1 aside; 12
  mutations caught). D75 → PR #43.
- Dialogs (`port/dialogs`): get_dialogs with pyrofork's paging and offsets, get_dialogs_count, Dialog, DraftMessage
  (`tests/dialogs.rs`: 12 cases from `gen_dialog_vectors.py`, requests byte for byte; 27 of 29 mutations caught, the
  other two equivalent: the offset peer read from the answer or from the storage is the same, as pyrorust stores the
  answer's peers first). D76 → PR #44.
- Folders (on `main`, D78): get_folders, get_folder, update_folder, delete_folder, export_folder_link, Folder and its
  bound methods, FolderColor, ExportedFolderLink (`tests/folders.rs`: 21 cases from `gen_folder_vectors.py`, requests
  byte for byte, read_peer_dialogs' halving on errors included; 42 mutations caught). D77. The user merged #38–#44;
  PRs are dropped (D78).
- Rich messages as received (on `main`): RichMessage, RichText, PageBlock and their parts, InlineButton,
  `Message.rich_message`, `DraftMessage.rich_message` (`tests/rich.rs`: 10 cases from `gen_rich_vectors.py`, pyrofork's
  received rich messages of `test_feature_rich.py` and the parser's corners, every field as pyrofork's classes; 40
  mutations caught). D79.
- Rich messages sent (on `main`): InputRichMessage (blocks, Markdown, HTML), InputPageBlock, InputRichMessageMedia,
  RichMedia, send_rich_message, edit_message_rich_message, edit_inline_rich_message, get_full_rich_message
  (`tests/rich_send.rs`: 38 cases from `gen_rich_send_vectors.py`, every request byte for byte, the 13 uploads of
  every input block included; 56 mutations caught). D80.
- Rich messages copied (on `main`): `Message::copy` and `copy_message` of rich messages, with pyrofork's
  `RichMessageCopy` and `get_reachable_users` (`tests/rich_copy.rs`: 25 cases from `gen_rich_copy_vectors.py`, every
  request byte for byte: users.getUsers, messages.getRichMessage, the send, the forward made instead; 57
  mutations, 56 caught, the other equivalent: a cache of resolved users). D81.
- Rich drafts, translation and AI (on `main`): send_rich_message_draft, translate_rich_message,
  translate_message_rich_message, create_rich_message_with_ai, fix_rich_message_with_ai (`tests/rich_send.rs`, now 49
  cases; 13 more mutations caught). compose_rich_message_with_ai waits for `TextCompositionStyle`. D82.
- InputRichMessageContent (on `main`): rich messages as inline results (`tests/inline_results.rs`: one more golden
  request of answer_inline_query, a rich article and an HTML photo result; 2 mutations caught). D80.
- Welcome messages (on `main`): add / edit / delete_chat_welcome_message, delete_all_chat_welcome_messages,
  get_chat_welcome_messages, WelcomeMessage, `utils.get_input_message_content` (`tests/welcome.rs`: 28 cases from
  `gen_welcome_vectors.py`, every request byte for byte, the uploads of photos, videos, animations, audios, documents
  and live photos included; 29 mutations, 27 caught, the other 2 equivalent: the empty message of a rich content). D83.
- Ephemeral messages (on `main`): send / edit / delete / report_ephemeral_message, edit_ephemeral_message_caption,
  request_ephemeral_callback_answer, EphemeralMessage with reply / edit / delete, ReportResult (`tests/ephemeral.rs`:
  42 cases from `gen_ephemeral_vectors.py`, every request byte for byte, the messages parsed from the answers as
  pyrofork's; 38 mutations, 37 caught, the other equivalent: the topic of a reply to an ephemeral message). D84.
- Ephemeral updates (on `main`): the new / edited / deleted ephemeral message updates and handlers,
  `CallbackQuery.ephemeral_message`, `CallbackQuery::reply_with_ephemeral_message`, `filters::ephemeral`
  (`tests/ephemeral.rs`: 12 more cases, the dispatcher's handler and parsed update as pyrofork's;
  `tests/dispatcher.rs`: the handlers and their filters; 13 mutations caught). D85.
- More chat methods (on `main`): set_chat_photo, get_guard_bot_web_app_url,
  process_chat_protected_content_disable_request, get_chat_share_theme_backdrops, ChatShareThemeBackdrop
  (`tests/chat_misc.rs`: 19 cases from `gen_chat_misc_vectors.py`, every request byte for byte, uploads included;
  28 mutations, 27 caught, the other equivalent: the expected type of a photo's file id). D86.
- Chat event log (on `main`): get_chat_event_log, ChatEvent, ChatEventAction, ChatEventFilter, ForumTopic, Peer
  (`tests/chat_event.rs`: 10 cases from `gen_chat_event_vectors.py`, every action pyrofork reads, pages, limits,
  filters, a replied message, every request byte for byte; 52 mutations, 51 caught, the other equivalent: how the
  constructor of an unknown action is cut from its Debug form). D87.
- Bot commands (on `main`): set / get / delete_bot_commands, BotCommand, BotCommandScope (`tests/bot_commands.rs`:
  32 cases from `gen_bot_command_vectors.py`, every scope with each method, every request byte for byte; 17 mutations
  caught). D88.
- Bot settings (on `main`): get / set_bot_info, get / set_bot_default_privileges, get / set_chat_menu_button,
  BotInfo, MenuButton, WebAppInfo (`tests/bot_settings.rs`: 23 cases from `gen_bot_settings_vectors.py`, every request
  byte for byte; 37 mutations caught). D89.
- Bot usernames and verifications (on `main`): add / delete_bot_secondary_username, toggle_bot_username_is_active,
  check_bot_username, verify_chat / user, remove_chat / user_verification, set_user_emoji_status
  (`tests/bot_usernames.rs`: 26 cases from `gen_bot_username_vectors.py`, RPC errors included, every request byte for
  byte; 21 mutations caught; skipping an empty description before parsing it was equivalent, and is gone). D90.
- Managed bots (on `main`): get_owned_bots, get_similar_bots, get_managed_bot_token,
  get / set_managed_bot_access_settings, create_bot, invite_users_to_bot, BotAccessSettings (`tests/managed_bots.rs`:
  16 cases from `gen_managed_bot_vectors.py`, every request byte for byte; 12 mutations caught). D91.
- Query answers (on `main`): answer_web_app_query, answer_guest_query, answer_chat_join_request_query,
  request_callback_answer, SentWebAppMessage, ChatJoinResultType (`tests/bot_queries.rs`: 14 cases from
  `gen_bot_query_vectors.py`, every request byte for byte; 12 mutations caught). D92.
- Inline bot results (on `main`): get_inline_bot_results, send_inline_bot_result (`tests/inline_bot.rs`: 8 cases
  from `gen_inline_bot_vectors.py`, every request byte for byte, and the -503 Timeout; 12 mutations caught). D93.
- Games (on `main`): send_game, set_game_score, get_game_high_scores, Game, `Message.game`, GameHighScore
  (`tests/games.rs`: 7 cases from `gen_game_vectors.py`, every request byte for byte; 20 mutations caught). D94.
- Peers shared with bots (on `main`): share_chat_with_bot, share_users_with_bot, get_collectible_item_info, CollectibleItemInfo
  (`tests/bot_share.rs`: 11 cases from `gen_bot_share_vectors.py`, every request byte for byte; 10 mutations caught). D95.
