//! §10.7's judge (R9991000): how good a position is for a seat, asked of the practice AI's own evaluation, so
//! what makes the AI stronger makes every card that ranks, picks or plays for a player stronger. The engine
//! holds the facts (what is legal, what a seat may read, a win, a lethal board); the judge holds the opinion.
//! `jackioh_cards::register_all()` registers it, since `crates/ai` depends on the engine and not the reverse.
//!
//! R9991001: an opinion is no rule and changes with every change to the AI, so what the judge decided inside an
//! action is kept with the action (`Action.judged`, `recorded`) and a fold reads it back instead of asking
//! again (`ask`). Views, hints and a search's world decide nothing a log keeps and ask afresh.

use std::sync::{Arc, OnceLock};

use crate::duos::DuosState;
use crate::state::GameState;
use crate::wire::{Action, DuosAction, JudgeVerdict, PlayerId};

/// What `crates/ai` lends the engine.
#[derive(Clone, Copy, Debug)]
pub struct Judge {
    /// How good `state` is for the seat, higher better; it reads a state its seat may read whole.
    pub value: fn(&GameState, PlayerId) -> f64,
}

static JUDGE: OnceLock<Judge> = OnceLock::new();

/// Set once, by `jackioh_cards::register_all()`.
pub fn register_judge(judge: Judge) {
    let _ = JUDGE.set(judge);
}

/// The judge's value of `state` for `seat`. Panics when no judge is registered: a build that forgot it would
/// play other games than the rest.
pub fn value(state: &GameState, seat: PlayerId) -> f64 {
    let judge = JUDGE
        .get()
        .expect("no judge is registered: call jackioh_cards::register_all() first (R9991000)");
    (judge.value)(state, seat)
}

/// R9991001: the verdicts of the action in flight: those its log gives, in the order they were asked, and
/// those it reached. Like the other derived fields it is never serialized, hashed or compared.
#[derive(Clone, Debug, Default)]
pub struct JudgeTape {
    /// An action is in flight, so a verdict is one its log keeps.
    open: bool,
    given: Arc<[JudgeVerdict]>,
    next: usize,
    reached: Vec<JudgeVerdict>,
}

impl PartialEq for JudgeTape {
    fn eq(&self, _other: &JudgeTape) -> bool {
        true
    }
}

impl JudgeTape {
    /// The tape `action` starts on; an action reduced inside another (R44's playout) stays on that one's.
    /// Whether it started, for `close`.
    pub(crate) fn open(state: &mut GameState, action: &Action) -> bool {
        if state.judged.open {
            return false;
        }
        state.judged = JudgeTape {
            open: true,
            given: Arc::from(action.judged.as_slice()),
            next: 0,
            reached: Vec::new(),
        };
        true
    }

    pub(crate) fn close(&mut self) {
        self.open = false;
        self.given = Arc::default();
        self.next = 0;
    }
}

/// R9991001: a verdict of the action in flight: the one its log gives next, when `read` can read it, else what
/// `work` reaches, kept as `write` writes it.
pub(crate) fn ask<T>(
    state: &mut GameState,
    read: impl FnOnce(&JudgeVerdict) -> Option<T>,
    work: impl FnOnce(&GameState) -> T,
    write: impl FnOnce(&T) -> JudgeVerdict,
) -> T {
    if !state.judged.open {
        return work(state);
    }
    let given = state.judged.given.get(state.judged.next).cloned();
    if let Some(verdict) = given {
        state.judged.next += 1;
        if let Some(answer) = read(&verdict) {
            state.judged.reached.push(verdict);
            return answer;
        }
    }
    let answer = work(state);
    let verdict = write(&answer);
    state.judged.reached.push(verdict);
    answer
}

/// `ask` for cards by id, best first (Zephrys's three, a perfect hand, a helpful cast's one).
pub fn ask_cards(state: &mut GameState, work: impl FnOnce(&GameState) -> Vec<String>) -> Vec<String> {
    ask(
        state,
        |verdict| match verdict {
            // A log a browser sent may name anything; an unknown card is no answer.
            JudgeVerdict::Cards { ids } => ids
                .iter()
                .all(|id| crate::catalog::find_def(None, id).is_some())
                .then(|| ids.clone()),
            _ => None,
        },
        work,
        |ids| JudgeVerdict::Cards { ids: ids.clone() },
    )
}

/// R9991001: `action` as a log keeps it: with the verdicts reducing it to `after` reached.
pub fn recorded(mut action: Action, after: &GameState) -> Action {
    action.judged = after.judged.reached.clone();
    action
}

/// R9991001: `recorded`, of a Duos action, whose two duels' verdicts are one list (§13).
pub fn recorded_duos(mut action: DuosAction, after: &DuosState) -> DuosAction {
    action.judged = after.judged.reached.clone();
    action
}

/// The verdicts reducing an action to this state reached: what the client's bridge hands a log it keeps.
pub fn verdicts_of(after: &GameState) -> &[JudgeVerdict] {
    &after.judged.reached
}

/// `verdicts_of`, of a Duos action.
pub fn duos_verdicts_of(after: &DuosState) -> &[JudgeVerdict] {
    &after.judged.reached
}

/// R9991001: a Duos action's verdicts, given and reached, across the duel actions it makes.
#[derive(Clone, Debug, Default)]
pub struct DuosTape {
    given: Vec<JudgeVerdict>,
    reached: Vec<JudgeVerdict>,
}

impl PartialEq for DuosTape {
    fn eq(&self, _other: &DuosTape) -> bool {
        true
    }
}

impl DuosTape {
    pub(crate) fn start(action: &DuosAction) -> DuosTape {
        DuosTape {
            given: action.judged.clone(),
            reached: Vec::new(),
        }
    }

    /// `action` carrying the verdicts given and not yet read.
    pub(crate) fn hand(&self, mut action: Action) -> Action {
        action.judged = self.given.get(self.reached.len()..).unwrap_or_default().to_vec();
        action
    }

    pub(crate) fn take(&mut self, after: &GameState) {
        self.reached.extend_from_slice(&after.judged.reached);
    }
}
