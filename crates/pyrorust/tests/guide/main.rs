//! The code of the guide in `docs/`. Each file is included in a chapter of the guide, so the
//! examples there are compiled with the crate; `readme` holds the code of README.md and checks that
//! the README shows it. Only that check runs: the examples need a Telegram account.

#![allow(dead_code)]

mod authorization;
mod calling;
mod client;
mod connection;
mod errors;
mod examples;
mod files;
mod filters;
mod formatting;
mod messages;
mod pyromod;
mod quick_start;
mod raw_api;
mod readme;
mod scale;
mod scheduling;
mod storage;
mod sync;
mod updates;
