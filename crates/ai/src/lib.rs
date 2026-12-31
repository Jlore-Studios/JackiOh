//! `jackioh_ai`: the practice opponent (SPEC §9.9, SURFACE §9). See
//! https://github.com/Jlore-Studios/JackiOh/blob/636d34b9a749d069264b438f761b82c9238e2bd7/docs/polish/3-ai.md
//! Pure and seeded like the engine (CLAUDE.md rule 4, SURFACE §3): every exported name is unique across
//! the crate, because this root re-exports every module whole.
//!
//! The R645 emote personas live in `jackioh-shared` (`bots::persona`, R5269000), not here. The module tree
//! is SURFACE §1's.

pub mod baselines;
pub mod candidates;
pub mod competence;
pub mod config;
pub mod crits;
pub mod decide;
pub mod deck;
pub mod defense_items;
pub mod determinize;
pub mod dev_run;
pub mod duos;
pub mod evaluate;
pub mod gate;
pub mod jlards;
pub mod jlards_play;
pub mod judge;
pub mod lethal;
pub mod match_;
pub mod mulligan;
pub mod observe;
pub mod price_auras;
mod rank_order;
pub mod reply;
pub mod search;
pub mod shadow_ban;
pub mod simulate;
pub mod skill;
pub mod sweep;
pub mod swing_turns;
pub mod types;
pub mod unstoppable;

pub use baselines::*;
pub use candidates::*;
pub use competence::*;
pub use config::*;
pub use crits::*;
pub use decide::*;
pub use deck::*;
pub use determinize::*;
pub use dev_run::*;
pub use duos::*;
pub use evaluate::*;
pub use gate::*;
pub use jlards::*;
pub use jlards_play::*;
pub use judge::*;
pub use lethal::*;
pub use match_::*;
pub use mulligan::*;
pub use observe::*;
pub use reply::*;
pub use search::*;
pub use shadow_ban::*;
pub use simulate::*;
pub use skill::*;
pub use sweep::*;
pub use swing_turns::*;
pub use types::*;
pub use unstoppable::*;
