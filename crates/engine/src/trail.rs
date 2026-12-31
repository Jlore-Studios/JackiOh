//! R10440000: the board after each effect of a long action, so a client keeps up with a chain that arrives as
//! one view (§10.8, §10.10). `reduce_watched` alone records: its `Recorder` rides the action's `Frontier`, as
//! `causes` does, and each step is what `view_for` shows a watched seat at that moment.
//!
//! A step is kept as the patch from the next step back to it, and `view_for` patches the last from the final
//! view, so rebuilding needs only the message in hand. No rule reads a trail: it is in no JSON of a state, no
//! hash and no comparison.

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::config::TRAIL_EFFECT_STEPS;
use crate::script::EngineSink;
use crate::state::GameState;
use crate::view_for::{PileFaces, board_at, may_withhold};
use crate::wire::{GameEvent, GlitchOutcome, PerPlayer, PlayerId, ViewPatch, ViewSplice, ViewStep};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
struct Recorded {
    /// How many of the action's events came before it.
    at: usize,
    /// From the next step back to this one; empty on the newest, which `SeatTrail.last` holds.
    undo: ViewPatch,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
struct SeatTrail {
    seat: PlayerId,
    /// The events the newest step had seen.
    seen: usize,
    /// The steps the cap counts.
    effects: usize,
    last: Value,
    steps: Vec<Recorded>,
}

impl SeatTrail {
    fn push(&mut self, at: usize, board: Value, counted: bool) {
        if let Some(newest) = self.steps.last_mut() {
            let undo = diff(&board, &self.last);
            // One that changes nothing this seat sees would tell of a hidden event, and so would a later look
            // passed over for it.
            if undo.is_empty() {
                return;
            }
            newest.undo = undo;
        }
        self.seen = at;
        self.effects += usize::from(counted);
        self.steps.push(Recorded {
            at,
            undo: ViewPatch::default(),
        });
        self.last = board;
    }

    fn truncate(&mut self, at: usize) {
        while self.steps.last().is_some_and(|step| step.at > at) {
            self.steps.pop();
            if let Some(newest) = self.steps.last_mut() {
                apply(&mut self.last, &std::mem::take(&mut newest.undo));
            }
        }
    }
}

/// An action's steps so far, in its `Frontier`.
#[derive(Clone, Debug, PartialEq)]
pub struct Recorder {
    seats: Vec<SeatTrail>,
    /// Each seat's look at the piles, which grow with the chain.
    faces: PerPlayer<PileFaces>,
    /// How many events the newest cast's end or turn's start had seen.
    marked: usize,
    /// Whether the seats stood swapped as the action began.
    swapped: bool,
}

/// A watched action's steps, on the state it left (`GameState.trail`) until the next.
#[derive(Clone, Default)]
pub struct Trail(Option<Arc<Kept>>);

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Kept {
    /// The action it is of: no other's events are counted against it.
    nonce: String,
    seats: Vec<SeatTrail>,
}

impl Trail {
    /// What a replay's checkpoints keep of it.
    pub fn kept(&self) -> Option<Kept> {
        self.0.as_deref().cloned()
    }

    pub fn of(kept: Kept) -> Trail {
        Trail(Some(Arc::new(kept)))
    }
}

impl PartialEq for Trail {
    fn eq(&self, _other: &Trail) -> bool {
        true
    }
}

impl std::fmt::Debug for Trail {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Trail")
    }
}

/// Where a step is taken; the two kinds the effect cap never drops are a cast's end and a turn's start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moment {
    Effect,
    CastResolved,
}

pub(crate) fn watch(sink: &mut EngineSink<'_>, seats: &[PlayerId]) {
    if seats.is_empty() {
        return;
    }
    let mut faces: PerPlayer<PileFaces> = PerPlayer::default();
    // The board it starts from, which no view is sent (`steps_on`): a first step that changes nothing would tell of
    // a hidden event too.
    let opened = seats
        .iter()
        .map(|seat| SeatTrail {
            seat: *seat,
            seen: 0,
            effects: 0,
            last: board_at(sink.state, *seat, &mut faces[*seat]),
            steps: vec![Recorded {
                at: 0,
                undo: ViewPatch::default(),
            }],
        })
        .collect();
    let swapped = crate::seats_swapped(sink.state);
    sink.frontier.get_mut().trail = Some(Box::new(Recorder {
        seats: opened,
        faces,
        marked: 0,
        swapped,
    }));
}

/// Takes a step for each seat that may read something emitted since its last: a look after a withheld event alone
/// would tell of it.
pub(crate) fn note(sink: &mut EngineSink<'_>, moment: Moment) {
    let at = sink.events.len();
    let Some(recorder) = &sink.frontier.get().trail else {
        return;
    };
    if sink.dry_running || sink.state.result.is_some() {
        return;
    }
    let kept = moment == Moment::CastResolved
        || sink.events[recorder.marked.min(at)..]
            .iter()
            .any(|event| matches!(event, GameEvent::TurnStarted { .. }));
    let seats: Vec<PlayerId> = recorder
        .seats
        .iter()
        .filter(|trail| kept || trail.effects < TRAIL_EFFECT_STEPS)
        .filter(|trail| {
            sink.events[trail.seen.min(at)..]
                .iter()
                .any(|event| !may_withhold(event, trail.seat))
        })
        .map(|trail| trail.seat)
        .collect();
    if seats.is_empty() {
        return;
    }
    let mut faces = match &mut sink.frontier.get_mut().trail {
        Some(recorder) => std::mem::take(&mut recorder.faces),
        None => return,
    };
    // One set of unit views for the seats' looks.
    crate::views::hold_still(sink.state);
    let boards: Vec<(PlayerId, Value)> = seats
        .into_iter()
        .map(|seat| (seat, board_at(sink.state, seat, &mut faces[seat])))
        .collect();
    let _ = crate::views::stir(sink.state);
    let Some(recorder) = &mut sink.frontier.get_mut().trail else {
        return;
    };
    recorder.faces = faces;
    if kept {
        recorder.marked = at;
    }
    for (seat, board) in boards {
        if let Some(trail) = recorder.seats.iter_mut().find(|trail| trail.seat == seat) {
            trail.push(at, board, !kept);
        }
    }
}

/// The events from `at` on were taken back, and with them the steps that followed one.
pub(crate) fn truncate(sink: &mut EngineSink<'_>, at: usize) {
    if let Some(recorder) = &mut sink.frontier.get_mut().trail {
        recorder.marked = recorder.marked.min(at);
        for trail in &mut recorder.seats {
            trail.seen = trail.seen.min(at);
            trail.truncate(at);
        }
    }
}

/// The events from `from` on were filtered by `kept`.
pub(crate) fn retain_since(sink: &mut EngineSink<'_>, from: usize, kept: &[bool]) {
    if let Some(recorder) = &mut sink.frontier.get_mut().trail {
        let moved = |at: usize| match at.checked_sub(from) {
            Some(past) => from + kept.iter().take(past).filter(|keep| **keep).count(),
            None => at,
        };
        recorder.marked = moved(recorder.marked);
        for trail in &mut recorder.seats {
            trail.seen = moved(trail.seen);
            for step in &mut trail.steps {
                step.at = moved(step.at);
            }
        }
    }
}

/// The action's trail as it ends. None when it dealt the match again or swapped its seats (R676, R677): an
/// account would read its new seat's earlier hand.
pub(crate) fn take(sink: &mut EngineSink<'_>, nonce: &str) -> Trail {
    let Some(recorder) = sink.frontier.get_mut().trail.take() else {
        return Trail::default();
    };
    let swapped = crate::seats_swapped(sink.state) != recorder.swapped;
    let reseated = swapped
        || sink.events.iter().any(|event| {
            matches!(
                event,
                GameEvent::Glitched {
                    outcome: GlitchOutcome::Reset | GlitchOutcome::Swap,
                    ..
                }
            )
        });
    if reseated || recorder.seats.iter().all(|trail| trail.steps.len() <= 1) {
        return Trail::default();
    }
    Trail::of(Kept {
        nonce: nonce.to_string(),
        seats: recorder.seats,
    })
}

/// `seat`'s steps on the view whose board is `board`. `seen_before(n)` counts the view's events before the
/// newest action's `n`th.
pub(crate) fn steps_on(
    state: &GameState,
    seat: PlayerId,
    board: impl FnOnce() -> Value,
    seen_before: impl Fn(usize) -> usize,
) -> Vec<ViewStep> {
    let Some(kept) = &state.trail.0 else {
        return Vec::new();
    };
    if state.applied.last().is_none_or(|entry| entry.nonce != kept.nonce) {
        return Vec::new();
    }
    let Some(trail) = kept.seats.iter().find(|trail| trail.seat == seat) else {
        return Vec::new();
    };
    let opened = seen_before(0);
    let mut steps: Vec<ViewStep> = trail
        .steps
        .iter()
        .map(|step| ViewStep {
            at: crate::capped_i32(seen_before(step.at)),
            undo: step.undo.clone(),
        })
        // The board it started from, and one before the action's first event this seat reads, which would tell that
        // a hidden one came.
        .skip_while(|step| step.at <= crate::capped_i32(opened))
        .collect();
    if let Some(newest) = steps.last_mut() {
        newest.undo = diff(&board(), &trail.last);
    }
    steps
}

/// The boards `steps` tell of on a view whose board is `board`, oldest first: what the client's
/// `game/trail.ts` rebuilds.
pub fn rebuild(board: &Value, steps: &[ViewStep]) -> Vec<Value> {
    let mut at = board.clone();
    let mut boards: Vec<Value> = steps
        .iter()
        .rev()
        .map(|step| {
            apply(&mut at, &step.undo);
            at.clone()
        })
        .collect();
    boards.reverse();
    boards
}

// Patches

/// The patch that turns `from` into `to`, two objects or two lists.
fn diff(from: &Value, to: &Value) -> ViewPatch {
    match (from, to) {
        (Value::Object(from), Value::Object(to)) => diff_objects(from, to),
        (Value::Array(from), Value::Array(to)) => diff_lists(from, to),
        _ => ViewPatch::default(),
    }
}

fn diff_objects(from: &Map<String, Value>, to: &Map<String, Value>) -> ViewPatch {
    let mut patch = ViewPatch {
        gone: from
            .keys()
            .filter(|key| !to.contains_key(*key))
            .cloned()
            .collect(),
        ..ViewPatch::default()
    };
    for (key, value) in to {
        put(&mut patch, key.clone(), from.get(key), value);
    }
    patch
}

/// Files under `key` how `old` becomes `new`.
fn put(patch: &mut ViewPatch, key: String, old: Option<&Value>, new: &Value) {
    match old {
        Some(old) if old == new => {}
        Some(old) if may_patch(old, new) => {
            patch.within.insert(key, diff(old, new));
        }
        _ => {
            patch.set.insert(key, new.clone());
        }
    }
}

/// Two lists, or two objects that are the same card (or name none).
fn may_patch(old: &Value, new: &Value) -> bool {
    match (old, new) {
        (Value::Array(_), Value::Array(_)) => true,
        (Value::Object(old), Value::Object(new)) => old.get("instanceId") == new.get("instanceId"),
        _ => false,
    }
}

fn diff_lists(from: &[Value], to: &[Value]) -> ViewPatch {
    let mut patch = ViewPatch::default();
    let alike = |old: &Value, new: &Value| old == new || may_patch(old, new);
    let lanes = from.len() == to.len() && from.iter().chain(to).any(Value::is_null);
    let (head, tail) = if lanes {
        (from.len(), 0)
    } else {
        let head = from
            .iter()
            .zip(to)
            .take_while(|(old, new)| alike(old, new))
            .count();
        let tail = from[head..]
            .iter()
            .rev()
            .zip(to[head..].iter().rev())
            .take_while(|(old, new)| alike(old, new))
            .count();
        (head, tail)
    };
    let (cut, put_in) = (from.len() - head - tail, &to[head..to.len() - tail]);
    if cut > 0 || !put_in.is_empty() {
        patch.splice = Some(ViewSplice {
            at: crate::capped_i32(head),
            cut: crate::capped_i32(cut),
            put: put_in.to_vec(),
        });
    }
    let ends = (0..head).map(|at| (at, at)).chain(
        (0..tail)
            .rev()
            .map(|back| (from.len() - 1 - back, to.len() - 1 - back)),
    );
    for (old, new) in ends {
        put(&mut patch, new.to_string(), Some(&from[old]), &to[new]);
    }
    patch
}

fn apply(value: &mut Value, patch: &ViewPatch) {
    match value {
        Value::Object(fields) => {
            for key in &patch.gone {
                fields.remove(key);
            }
            for (key, new) in &patch.set {
                fields.insert(key.clone(), new.clone());
            }
            for (key, inner) in &patch.within {
                if let Some(old) = fields.get_mut(key) {
                    apply(old, inner);
                }
            }
        }
        Value::Array(items) => {
            if let Some(splice) = &patch.splice {
                let at = usize::try_from(splice.at).unwrap_or(0).min(items.len());
                let end = (at + usize::try_from(splice.cut).unwrap_or(0)).min(items.len());
                items.splice(at..end, splice.put.iter().cloned());
            }
            let place = |key: &String| key.parse::<usize>().ok();
            for (key, new) in &patch.set {
                if let Some(old) = place(key).and_then(|at| items.get_mut(at)) {
                    *old = new.clone();
                }
            }
            for (key, inner) in &patch.within {
                if let Some(old) = place(key).and_then(|at| items.get_mut(at)) {
                    apply(old, inner);
                }
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn round_trip(from: Value, to: Value) -> ViewPatch {
        let patch = diff(&from, &to);
        let mut rebuilt = from;
        apply(&mut rebuilt, &patch);
        assert_eq!(rebuilt, to);
        patch
    }

    #[test]
    fn r10440000_an_absent_key_and_a_null_one_rebuild_apart() {
        let absent = json!({ "you": { "hp": 1 } });
        let null = json!({ "you": { "hp": 1, "mark": null } });
        round_trip(absent.clone(), null.clone());
        let back = round_trip(null, absent);
        assert_eq!(back.within["you"].gone, ["mark"]);
    }

    #[test]
    fn r10440000_a_pile_sends_only_what_changed() {
        let card = |id: &str, cost: i32| json!({ "instanceId": id, "cost": cost });
        let patch = round_trip(
            json!([card("a", 1), card("b", 1), card("c", 1), card("d", 1)]),
            json!([card("a", 1), card("c", 2), card("d", 1)]),
        );
        assert_eq!(
            patch.splice,
            Some(ViewSplice {
                at: 1,
                cut: 1,
                put: vec![]
            })
        );
        assert_eq!(patch.within.len(), 1);
        assert_eq!(patch.within["1"].set["cost"], json!(2));

        // Lanes keep their places.
        let lanes = round_trip(
            json!([null, card("a", 1), null, card("b", 1)]),
            json!([card("c", 1), card("a", 3), null, null]),
        );
        assert_eq!(lanes.splice, None);
        assert_eq!(lanes.set.len(), 2);
        assert_eq!(lanes.within.len(), 1);
    }
}
