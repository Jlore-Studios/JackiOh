//! §10.7's judge (R9991000): how good a position is for a seat, by the practice AI's evaluation, and what it
//! would do next there, by its search. `jackioh_cards::register_all()` lends the engine both. R9991001: what it
//! decides inside an action is kept with the action (`Action.judged`, `recorded`), and a fold reads it back
//! (`ask`).

use std::sync::{Arc, OnceLock};

use crate::duos::DuosState;
use crate::state::GameState;
use crate::wire::{Action, ActionBody, DuosAction, JudgeVerdict, PlayerId};

#[derive(Clone, Copy, Debug)]
pub struct Judge {
    /// Higher is better; the state is one its seat may read whole.
    pub value: fn(&GameState, PlayerId) -> f64,
    /// R1183003: the seat's next action, no prompt open: pure, and by what the seat may know.
    pub next_action: fn(&GameState, PlayerId) -> Option<ActionBody>,
}

static JUDGE: OnceLock<Judge> = OnceLock::new();

pub fn register_judge(judge: Judge) {
    let _ = JUDGE.set(judge);
}

/// Panics when no judge is registered: such a build would play other games than the rest.
fn judge() -> &'static Judge {
    JUDGE
        .get()
        .expect("no judge is registered: call jackioh_cards::register_all() first (R9991000)")
}

pub fn value(state: &GameState, seat: PlayerId) -> f64 {
    (judge().value)(state, seat)
}

/// On a copy without the open tape, whose verdicts a step would read (R9991001), marked for R9665000.
pub fn next_action(state: &GameState, seat: PlayerId) -> Option<ActionBody> {
    let mut asked = state.clone();
    asked.judged = JudgeTape::default();
    asked.searched.1 = true;
    (judge().next_action)(&asked, seat)
}

/// R9991001: the verdicts of the action in flight, those its log gives and those it reached, in the order asked.
#[derive(Clone, Debug, Default)]
pub struct JudgeTape {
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
    /// Whether `action` started a tape: one reduced inside another (R44's playout) stays on that one's.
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

pub fn ask_cards(state: &mut GameState, work: impl FnOnce(&GameState) -> Vec<String>) -> Vec<String> {
    ask(
        state,
        |verdict| match verdict {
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

pub fn recorded_duos(mut action: DuosAction, after: &DuosState) -> DuosAction {
    action.judged = after.judged.reached.clone();
    action
}

pub fn verdicts_of(after: &GameState) -> &[JudgeVerdict] {
    &after.judged.reached
}

pub fn duos_verdicts_of(after: &DuosState) -> &[JudgeVerdict] {
    &after.judged.reached
}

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

    pub(crate) fn hand(&self, mut action: Action) -> Action {
        action.judged = self.given.get(self.reached.len()..).unwrap_or_default().to_vec();
        action
    }

    pub(crate) fn take(&mut self, after: &GameState) {
        self.reached.extend_from_slice(&after.judged.reached);
    }
}
