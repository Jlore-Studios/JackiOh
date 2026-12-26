//! The seams inside `actor`: socket transport, the match clock's types and results writer.
//!
//! Separated so the actor never imports a WebSocket library, the clock never imports a timer (the
//! machine's timers are data, `jackioh_shared::host::timer`), and the results writer never imports the
//! actor (SURFACE §11.2, §11.3).

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use jackioh_engine::{GameResult, LastBoardEntry};

use crate::db::store::MatchSeat;

pub struct SocketHandlers {
    pub message: Box<dyn Fn(String) + Send + Sync>,
    pub close: Box<dyn Fn() + Send + Sync>,
}

// ---- Clock (SPEC §9.5, R79) ----

// The clock is the match host's, pure (`jackioh_shared::host`, #3101): the actor only names its types in
// logs and tests.
pub use jackioh_shared::host::clock::{ClockExpiry, ClockView, SequenceClockView};

// ---- Results (SPEC §9.5, M7-T2) ----

pub type TerminalOutcome = GameResult;

pub type SeatBoards = (Vec<LastBoardEntry>, Vec<LastBoardEntry>);

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RecordResultInput {
    pub match_id: String,
    pub seats: (MatchSeat, MatchSeat),
    pub outcome: TerminalOutcome,
    pub turns: i32,
    pub at: i64,
    /// R417, R565: each seat's board as this game ended, from that seat's own side. Absent when the writer
    /// could not read the game: the reaper (R112).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_boards: Option<SeatBoards>,
    /// R768: `hash_state` of the final state, which its replay's fold is held to. Absent when the writer
    /// could not read the game: the reaper (R112).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub final_hash: Option<String>,
    /// R7860001: each bot token's conduct in this game, written in the result's transaction (a repeat
    /// writes none). Empty for a game no token drove, and from the reaper and the daily games.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub conduct: Vec<crate::bot_api::store::BotConductRow>,
}

/// R679: input for `void_match`: forgets a voided match (no result, no rating, row and log cleared). A
/// voided game of a Conquest series is played again.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct VoidMatchInput {
    pub match_id: String,
    pub players: (String, String),
    pub at: i64,
}

pub type ActorDeps = Arc<crate::app::App>;

/// `one_tx!(db, |t| expr)`: a single store call (SURFACE §11.2) with `begin` … `commit`; `expr` returns
/// `Result<_, StoreError>`. An error rolls back. It begins as nobody; `one_tx!(db, subject, |t| expr)` begins
/// as `subject` (`Option<&str>`): the one `expr`'s first statement runs as, whoever asked (`pg::begin`, #9429).
macro_rules! one_tx {
    ($db:expr, |$t:ident| $body:expr) => {
        $crate::actor::contracts::one_tx!($db, None, |$t| $body)
    };
    ($db:expr, $subject:expr, |$t:ident| $body:expr) => {
        async {
            let mut $t = $db.begin($subject).await?;
            let _ = &mut $t;
            let out = $body;
            $t.commit().await?;
            Ok::<_, $crate::db::store::StoreError>(out)
        }
        .await
    };
}

pub(crate) use one_tx;
