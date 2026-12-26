//! Duos co-op (#936, fullsend SPEC S4): two v two as two 1v1 games, duel 0 A1 (`p1`) v B1 (`p2`), duel 1 A2 v
//! B2, so no script changes. The wrapper adds a life pool (`duos_life.rs`, B12–B18, synced, B15, judged,
//! B16), passing to a teammate (B19–B22), and turn sync: a round is a turn per duel, End turn reaching duel 0
//! then 1 once both seats ended (B4–B9; the wrapper applies R82, B9).
//!
//! `legal` shares refusals with the reducer (§9.3). 1v1 is untouched: Duos fields are `Option`s absent
//! outside a duel (B3).

mod legal;
mod reduce;
mod replay;
mod state;
mod view;

pub use legal::{duos_legal_actions, duos_seats_to_act};
pub use reduce::{DUOS_NONCE_PREFIX, duos_begin, duos_reduce, passed_card};
pub use replay::{DuosReplayInput, DuosReplayResult, duos_fold, duos_fold_from, duos_hash};
pub use state::{
    DuosBegunTurn, DuosReduceResult, DuosState, DuosTeam, duos_create, duos_create_recorded, duos_duel_seed,
};
pub use view::duos_view_for;
#[cfg(feature = "testkit")]
pub(crate) use view::duos_view_of;

/// S4's testkit helper: a begun Duos game with every mulligan kept and round 1 open.
#[cfg(feature = "testkit")]
pub use crate::testkit::duos_scenario::duos_scenario;
