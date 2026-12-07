//! `jackioh_engine::testkit` (feature `testkit`, SURFACE §8): `scenario` (the harness), `invariants` (the
//! fuzz's I1–I23 monitor), `glow`, `played_attack` (the one reading of an attack, R3100000) and more, plus
//! the whole engine (`pub use crate::*`). `preview.rs` is R1420's set preview, `unique_draws.rs` R3563000's
//! switch, `pool_probe.rs` (#3117) the guard against tests that pin a pool's roll, `seed_search.rs` (#848)
//! the search they use instead.
//!
//! `golden.rs` (§13.3) and `pick.rs` are not globbed in; `must`, `nonempty`, `plays_in` and `is_play_of` are,
//! the effects library (its verbs share engine names) is not.

pub mod duos_scenario;
pub mod glow;
pub mod golden;
pub mod invariants;
pub mod loop_peak;
pub mod pick;
pub mod played_attack;
pub mod pool_probe;
pub mod preview;
pub mod scenario;
pub mod seams;
pub mod seed_search;
pub mod stand_in;
pub mod unique_draws;

pub use crate::*;

pub use duos_scenario::*;
pub use glow::*;
pub use invariants::*;
pub use played_attack::*;
pub use pool_probe::*;
pub use preview::*;
pub use scenario::*;
pub use seams::*;
pub use seed_search::*;
pub use stand_in::*;
pub use unique_draws::*;
// The thread-local override wins over `crate::*`'s registries.
pub use scenario::{register_catalog, register_scripts, register_shipped};

pub use crate::prelude::json_as;
pub use indexmap::{IndexMap, IndexSet};
pub use serde_json::{self, Value, json};

/// The events of one shape, mapped, as a `Vec`: `collect_events!(events, GameEvent::Damage { amount, .. } =>
/// *amount)` is `events.iter().filter_map(|event| match event { … => Some(*amount), _ => None }).collect()`.
/// An arm may take a guard (`… if target_id == id => …`); several arms match in order (#5320).
#[macro_export]
macro_rules! collect_events {
    ($events:expr, $($pattern:pat $(if $guard:expr)? => $value:expr),+ $(,)?) => {
        $events
            .iter()
            .filter_map(|event| match event {
                $($pattern $(if $guard)? => Some($value),)+
                _ => None,
            })
            .collect::<Vec<_>>()
    };
}

/// A fresh event list and the state's rng at its cursor, as reduce's: `let (mut events, mut rng) =
/// events_and_rng(&state);`, then `EngineSink::new(&mut state, &mut events, &mut rng)` (#5320).
pub fn events_and_rng(state: &GameState) -> (Vec<GameEvent>, Rng) {
    (Vec::new(), Rng::new(&state.seed, state.rng_cursor))
}
