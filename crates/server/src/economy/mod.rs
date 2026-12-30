//! The economy (SPEC §14): Jlore, packs and tokens, pity and the bars, set tracks, daily quests and
//! the cosmetics an account owns. The ladder's payout (`rewards`), practice's (`practice`) and a new
//! account's starting rewards run only while `App::economy_live` is on (`ECONOMY_LIVE`, §14.12;
//! #1310, R1310000). The dev tools (`api/dev.rs`, §14.10) write a dev account's own, live or not.
//!
//! The rolls, pity, the token bars, the set-track curve and its reward table, and the cosmetics registry are
//! decided in `jackioh_shared` (`economy`, `cosmetics`; #3104): each is `decide(records, inputs, seed, now_ms)
//! -> outcome` over plain records, and this module reads the records from the store and writes the outcome.
//!
//! Each module's doc says what it holds: the quests (§14.9), the store (§14.11, §14.8), grants, rewards
//! (§14.8), practice, packs, tokens (§14.5), cosmetic packs (§14.6), the Shop's
//! featured section and bundles (§14.6, R10042001), idempotency (R2124000), spend slots
//! (R2378000), news (R2875000) and proficiency (§14.14, R3013000).

pub mod cosmetic_packs;
pub mod game_packs;
pub mod grants;
pub mod idempotency;
pub mod news;
pub mod packs;
pub mod practice;
pub mod proficiency;
pub mod quests;
pub mod rewards;
pub mod shop;
pub mod spend_slots;
pub mod store;
pub mod tokens;
