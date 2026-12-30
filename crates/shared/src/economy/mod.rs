//! The collection economy's decisions (SPEC §14, #3104), pure: what card and cosmetic packs grant, how pity
//! and the token bars move, what a set-track level pays, what a finished game pays and how a quest moves,
//! each over plain records the store read, answered as grants and new records to write. No store, clock or
//! I/O (CLAUDE.md rule 4); `crates/shared/README.md`'s host contract binds every module here.
//!
//! - [`open`]: [`open::open_card_pack`] and [`open::open_cosmetic_pack`], `decide(records, inputs, seed,
//!   now_ms) -> outcome` (§14.3, §14.6; R1301003, R1306003).
//! - [`roll`]: the card pack roll (§14.3, §14.4; #1301, #1339): pool, holdings and seed to each slot's grant
//!   and the next pity counters (R1301003, R1339002).
//! - [`cosmetic_pack`]: the cosmetic pack roll (§14.6; #1306), on the cosmetics' scale.
//! - [`shop`]: what the Shop sells by name for Jlore (§14.6): a cosmetic's price, the featured section at a time
//!   and the hero bundles (R10042001, R10042002).
//! - [`tiers`]: the tiered roll every drop goes through (§14.3, §14.6; R1339000).
//! - [`math`]: pity (§14.4, R1298000, R1339001) and the set-track level curve (§14.7).
//! - [`bars`]: the token bars (§14.5; R1305000, R1953000, R2728000): slot points, a bar settled into its
//!   tokens, the cosmetic cycle's steps and a dev account's fill (R1310003).
//! - [`track_rewards`]: what reaching a set-track level pays (§14.7, #1302).
//! - [`fleet`]: the Fleet track (§14.15, #3335): what a recorded game pays it under its daily cap, and each
//!   level's cosmetic (R3335001).
//! - [`rewards`]: what a finished game pays (§14.7 to §14.9, R1483000, R1302006): [`rewards::pay_game`],
//!   [`rewards::pay_xp`], [`rewards::starting_rewards`], [`rewards::complete_quest`], and the rates, cap and
//!   track curve they decide with.
//! - [`quests`]: the quest pool (`quests.json`, compiled in), what a game counts toward each quest and the
//!   decisions over an account's quests: top-up, replace, dev give (R1304000, R2210000).
//! - [`ledger`]: the rows an outcome names: counters, inventory items, a track, a quest and the
//!   [`ledger::LedgerGrant`]s.
//! - [`boundary`]: [`boundary::apply`], [`boundary::EconomyCall`] in and
//!   [`boundary::EconomyAnswer`] out as JSON.

pub mod bars;
pub mod boundary;
pub mod cosmetic_pack;
pub mod fleet;
pub mod ledger;
pub mod math;
pub mod open;
pub mod quests;
pub mod rewards;
pub mod roll;
pub mod shop;
#[cfg(test)]
mod test_support;
pub mod tiers;
pub mod track_rewards;
