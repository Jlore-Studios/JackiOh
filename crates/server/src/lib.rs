//! The JackiOh server (SURFACE §11): one process that runs the HTTP API (`api`) and one match actor per
//! live match (`actor`), over one store (`db`). Its routes, statuses, headers, bodies, frames, close codes
//! and rows are SURFACE §11.3's.
//!
//! Module tree (SURFACE §11.1):
//!
//! - `env`: every environment variable. `config`: every server constant. `auth`: the `Auth` enum.
//! - `app`: `App`, the route table, boot and the background loops. `loops`: their supervisor.
//! - `api`: the routes. `actor`: the match lifecycle. `cli`: the tools `main.rs` dispatches to.
//! - `bots`: the ladder bots' personas, seat, fallback, pool (§9.12, R1451, R1452, R1453, R1454).
//! - `ranked`: the ladder's pure rules, `jackioh-shared`'s. `db`: the store and migrations.
//! - `seats`: the seat ledger, the one game each profile holds (R1523000).
//! - `username`: a username's checks, stored form and key (SPEC §9.4, R1432–R1434).
//! - `bug_reports`: a match its own log does not reproduce, filed as a GitHub issue for the night bot.
//! - `alerts`: every alert log line told to people, as a GitHub issue and a Resend email.
//! - `cosmetics`: the cosmetics registry and its check (R1295000). `loadout`: the cosmetics each seat
//!   wears, frozen as it starts, and when a card's own picks may be sent (R1834002, R1834003).
//! - `economy`: holdings and ledgers (SPEC §14, §14.11), the writing of an outcome and the packs.
//! - `lobby`: the private lobbies, a friend game's pre-game stage (SPEC §9.5, §13.9; R3730000 to R3730006).
//! - `admin`: the dev dashboard's store (SPEC §14.10, §14.13): the audit, the hand-set ratings and their
//!   ledger, and the news posts (R3074000, R3074001, R3074003).
//! - `notifications`: the in-game feed, pushed over `/ws/social` (SPEC §9.4, §9.13; R4039000).
//! - `battlegrounds`: the Battlegrounds mode, behind `BATTLEGROUNDS` (R9249050). `jlards`: what is Jlore
//!   Jlards' alone, behind `JLARDS` (R10375003).
//! - `bot_api`: bot tokens and the `/api/bot/v1` facade (SPEC §9.14, R7858000 to R7858006).
//! - `device_accounts`: a visitor's account with no sign-up, behind `GUEST_PLAY` (R10417000 to R10417004).

#![warn(clippy::large_futures)]

pub mod actor;
pub mod admin;
pub mod api;
pub mod app;
pub mod auth;
pub mod aws;
pub mod battlegrounds;
pub mod bot_api;
pub mod bots;
// Alerts told to people: a GitHub issue and an email.
pub mod alerts;
pub mod bug_reports;
pub mod cli;
pub mod config;
pub mod cosmetics;
// Daily games (SPEC §9.13).
pub mod daily;
pub mod db;
// Device accounts (SPEC §9.4, #10417).
pub mod device_accounts;
pub mod economy;
// Duos co-op (Fullsend SPEC S6).
pub mod duos;
pub mod env;
pub mod jlards;
pub mod jlore;
pub mod loadout;
pub mod lobby;
pub mod loops;
pub mod networks;
pub mod notifications;
pub mod puzzles;
pub mod runs;
pub use jackioh_shared::ranked;
// A live game's seed and checkpoints, sealed at rest (#5717, R5717000).
pub mod seal;
pub mod seats;
// Social (SPEC S7).
pub mod social;
pub mod username;
