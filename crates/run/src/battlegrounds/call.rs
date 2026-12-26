//! The mode as one call and one answer, for a client that crosses to this crate by JSON (`crates/wasm`,
//! `battlegrounds`): what a host in the browser needs of the functions beside it.

use jackioh_engine::PlayerId;
use serde::{Deserialize, Serialize};

use super::combat::{CombatInput, CombatReplay, replay_combat};
use super::{
    BgConstants, BgContent, BgEntry, BgFight, BgSetup, BgState, BgStep, BgView, bg_all_ready, bg_bot_step,
    bg_constants, bg_create, bg_step, bg_view,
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
        input: CombatInput,
        seat: PlayerId,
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
    /// `Create`, `Step` and `Bots`.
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
        fight: Option<Box<BgFight>>,
    },
    Replay {
        replay: CombatReplay,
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
            fight: state
                .fights
                .into_iter()
                .find(|fight| fight.pair.a == seat || (fight.pair.b == seat && !fight.pair.ghost))
                .map(Box::new),
        }),
        BgCall::ReplayCombat { input, seat } => {
            replay_combat(&input, seat).map(|replay| BgAnswer::Replay { replay })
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
