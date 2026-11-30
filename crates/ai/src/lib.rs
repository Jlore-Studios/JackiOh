//! `jackioh_ai`: the practice opponent (SPEC §9.9, https://github.com/Jlore-Studios/JackiOh/blob/636d34b9a749d069264b438f761b82c9238e2bd7/docs/polish/3-ai.md; SURFACE §9). Pure and seeded
//! like the engine (CLAUDE.md rule 4, SURFACE §3): every exported name below is unique across the
//! crate, because this root re-exports every module whole.
//!
//! The R645 emote personas are presentation and live in `jackioh-shared` (`bots::persona`, which the
//! practice page and the ladder bots both roll, R5269000), so they are not a module here. The module tree
//! is SURFACE §1's.

pub mod baselines;
pub mod candidates;
pub mod config;
pub mod decide;
pub mod deck;
pub mod determinize;
pub mod dev_run;
pub mod duos;
pub mod evaluate;
pub mod gate;
pub mod lethal;
pub mod match_;
pub mod mulligan;
pub mod observe;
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
pub use config::*;
pub use decide::*;
pub use deck::*;
pub use determinize::*;
pub use dev_run::*;
pub use duos::*;
pub use evaluate::*;
pub use gate::*;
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
