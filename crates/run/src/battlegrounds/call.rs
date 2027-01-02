//! The mode as one call and one answer, for a client that crosses to this crate by JSON (`crates/wasm`,
//! `battlegrounds`): what a host in the browser needs of the functions beside it.

use jackioh_engine::PlayerId;
use serde::{Deserialize, Serialize};

use super::combat::{CombatInput, CombatReplay, replay_combat};
use super::{
    BgAction, BgConstants, BgContent, BgEntry, BgFightView, BgPuzzle, BgPuzzleTable, BgPuzzleVerdict,
    BgPuzzleVersion, BgSetup, BgState, BgStep, BgView, bg_all_ready, bg_bot_step, bg_constants, bg_create,
    bg_puzzle_fight, bg_puzzle_judge, bg_puzzle_table, bg_puzzle_turn, bg_puzzle_version, bg_step, bg_view,
};

/// One call of the mode. A lobby's content is the caller's to keep, so it crosses once, in `Content`'s answer.
///
/// Named from outside (`{"step": {…}}`), not by a tag within: serde reads an inner tag through a buffer whose map keys
/// stay strings, and a fight in a `BgState` is keyed by lane number.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum BgCall {
    Content,
    Constants,
    Create {
        setup: BgSetup,
    },
    Step {
        state: Box<BgState>,
        entry: BgEntry,
    },
    /// Every action the lobby's bots take before a person or the host has to: never the end of a phase.
    Bots {
        state: Box<BgState>,
        /// The entries' salts are this one numbered, so it is new for each call.
        salt: String,
    },
    View {
        state: Box<BgState>,
        seat: usize,
    },
    AllReady {
        state: Box<BgState>,
    },
    /// The fight `seat` is in this round.
    Fight {
        state: Box<BgState>,
        seat: usize,
    },
    ReplayCombat {
        input: Box<CombatInput>,
        seat: PlayerId,
    },
    /// The version of a puzzle made on this build.
    PuzzleVersion,
    /// A puzzle's shop after a log, for `View` to show to seat 0.
    PuzzleTurn {
        puzzle: Box<BgPuzzle>,
        log: Vec<BgAction>,
    },
    /// What a puzzle's screen draws after a log.
    PuzzleTable {
        puzzle: Box<BgPuzzle>,
        log: Vec<BgAction>,
    },
    /// Submit.
    PuzzleVerdict {
        puzzle: Box<BgPuzzle>,
        log: Vec<BgAction>,
    },
    /// The combat after a log, in the puzzle's fight of `seed`.
    PuzzleFight {
        puzzle: Box<BgPuzzle>,
        log: Vec<BgAction>,
        seed: String,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(tag = "answer", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum BgAnswer {
    Content {
        content: BgContent,
    },
    Constants {
        constants: BgConstants,
    },
    /// `Create`, `Step`, `Bots`, `PuzzleTurn` and `PuzzleFight`.
    State {
        state: Box<BgState>,
    },
    View {
        view: Box<BgView>,
    },
    AllReady {
        ready: bool,
    },
    Fight {
        fight: Option<Box<BgFightView>>,
    },
    Replay {
        replay: CombatReplay,
    },
    PuzzleVersion {
        version: BgPuzzleVersion,
    },
    PuzzleTable {
        table: Box<BgPuzzleTable>,
    },
    PuzzleVerdict {
        verdict: Box<BgPuzzleVerdict>,
    },
    /// A sentence the player can read; the state is as it was.
    Refused {
        refusal: String,
    },
}

/// Answers `call` on `content`, which is `bg_content()`'s.
pub fn bg_call(call: BgCall, content: &BgContent) -> BgAnswer {
    let stated = |state| BgAnswer::State {
        state: Box::new(state),
    };
    let answer = match call {
        BgCall::Content => Ok(BgAnswer::Content {
            content: content.clone(),
        }),
        BgCall::Constants => Ok(BgAnswer::Constants {
            constants: bg_constants(),
        }),
        BgCall::Create { setup } => bg_create(&setup, content).map(stated),
        BgCall::Step { state, entry } => bg_step(&state, content, &entry).map(stated),
        BgCall::Bots { state, salt } => bots(*state, content, &salt).map(stated),
        BgCall::View { state, seat } => Ok(BgAnswer::View {
            view: Box::new(bg_view(&state, content, seat)),
        }),
        BgCall::AllReady { state } => Ok(BgAnswer::AllReady {
            ready: bg_all_ready(&state),
        }),
        BgCall::Fight { state, seat } => Ok(BgAnswer::Fight {
            fight: BgFightView::of(&state, seat).map(Box::new),
        }),
        BgCall::ReplayCombat { input, seat } => {
            replay_combat(&input, seat).map(|replay| BgAnswer::Replay { replay })
        }
        BgCall::PuzzleVersion => Ok(BgAnswer::PuzzleVersion {
            version: bg_puzzle_version(content),
        }),
        BgCall::PuzzleTurn { puzzle, log } => bg_puzzle_turn(&puzzle, &log, content).map(stated),
        BgCall::PuzzleTable { puzzle, log } => {
            bg_puzzle_table(&puzzle, &log, content).map(|table| BgAnswer::PuzzleTable {
                table: Box::new(table),
            })
        }
        BgCall::PuzzleFight { puzzle, log, seed } => {
            bg_puzzle_fight(&puzzle, &log, &seed, content).map(stated)
        }
        BgCall::PuzzleVerdict { puzzle, log } => {
            bg_puzzle_judge(&puzzle, &log, content).map(|verdict| BgAnswer::PuzzleVerdict {
                verdict: Box::new(verdict),
            })
        }
    };
    answer.unwrap_or_else(|refusal| BgAnswer::Refused { refusal })
}

fn bots(mut state: BgState, content: &BgContent, salt: &str) -> Result<BgState, String> {
    let mut count = 0;
    while let Some(step @ BgStep::Act { .. }) = bg_bot_step(&state, content) {
        count += 1;
        let entry = BgEntry {
            salt: format!("{salt}-{count}"),
            step,
        };
        state = bg_step(&state, content, &entry)?;
    }
    Ok(state)
}
