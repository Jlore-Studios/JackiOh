//! The ladder bots' I/O (SPEC §9.5, §9.12, R1453, R1454, R1451, R1452, R641000, R1834005; #638, #3103): what
//! the server does for the bots the queue seats when no person is free. What a bot decides is
//! `jackioh_shared::bots` (at its seat, `jackioh_shared::host`), pure; this module does the store I/O.
//!
//! - `pool`: the bot lifecycle (R1454): pool size, decks, trios, grinders, cosmetics.
//! - `calibrate`: seed ratings (R748000).
//!
//! Cosmetics (R1834005): `jackioh_shared::bots::cosmetics`. Nothing a client reads tells a bot's
//! seat from a person's (CLAUDE.md rule 7, R1452); R610 rating.

pub mod calibrate;
pub mod pool;

pub use jackioh_shared::bots::cosmetics;
