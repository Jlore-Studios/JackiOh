//! R8517000: each event's cause, stamped in the action's `Frontier` (never `GameState`) and handed to
//! `AppliedAction.causes` as `reduce` ends. A frame opens and closes where the fuzz run record opens and
//! closes a span (R5432000), so the innermost frame names an event's source as the innermost span does; its
//! parent is the anchor its runner passes, else (`open_card`) the fallbacks R8517000 lists. Lazy: each open
//! or close stamps the events pushed since with the top frame's cause. A dry run keeps none.

use indexmap::IndexMap;

use crate::script::EngineSink;
use crate::wire::{EventCause, GameEvent};

/// One running effect list or game step.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Frame {
    source: Option<String>,
    parent: Option<usize>,
    /// A Combat frame, re-anchored by `declared`.
    combat: bool,
    first_parent: Option<usize>,
}

/// An action's causes so far; dies with the sink.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Causes {
    stamped: Vec<EventCause>,
    frames: Vec<Frame>,
    /// A queue entry's `seq` to the event that queued it.
    trigger_parents: IndexMap<u32, usize>,
    played_at: IndexMap<String, usize>,
    /// First kept.
    doomed_by: IndexMap<String, usize>,
}

/// `view_for::recent_events`' markers, never an anchor.
pub fn is_marker(event: &GameEvent) -> bool {
    matches!(
        event,
        GameEvent::HookResolving { .. }
            | GameEvent::ArmorGained { .. }
            | GameEvent::ArmorWorn { .. }
            | GameEvent::DamageNullified { .. }
            | GameEvent::ResourceGained { .. }
    )
}

fn keeps(sink: &EngineSink<'_>) -> bool {
    !sink.dry_running
}

fn causes<'s>(sink: &'s mut EngineSink<'_>) -> &'s mut Causes {
    &mut sink.frontier.get_mut().causes
}

/// `parent` when it lies in the interaction, before `at`.
fn within(sink: &EngineSink<'_>, parent: Option<usize>, at: usize) -> Option<usize> {
    let start = sink.frontier.get().interaction_start;
    parent.filter(|&parent| parent >= start && parent < at)
}

fn stamp_one(sink: &mut EngineSink<'_>, at: usize, source: Option<String>, parent: Option<usize>) {
    let parent = within(sink, parent, at);
    let causes = causes(sink);
    let depth = parent
        .and_then(|parent| causes.stamped.get(parent))
        .map_or(0, |cause| cause.depth + 1);
    causes.stamped.push(EventCause {
        source_id: source,
        parent: parent.map(|parent| parent as u32),
        depth,
    });
}

fn stamp_to(sink: &mut EngineSink<'_>, end: usize) {
    let end = end.min(sink.events.len());
    if causes(sink).stamped.len() > end {
        return;
    }
    let top = causes(sink).frames.last().cloned();
    let (source, parent) = top.map_or((None, None), |frame| (frame.source, frame.parent));
    while causes(sink).stamped.len() < end {
        let at = causes(sink).stamped.len();
        stamp_one(sink, at, source.clone(), parent);
    }
}

pub fn stamp(sink: &mut EngineSink<'_>) {
    if keeps(sink) {
        stamp_to(sink, sink.events.len());
    }
}

fn latest_answerable(sink: &EngineSink<'_>) -> Option<usize> {
    let start = sink.frontier.get().interaction_start;
    (start..sink.events.len())
        .rev()
        .find(|&at| !is_marker(&sink.events[at]))
}

/// The interaction's latest event `matching` holds for.
pub fn latest(sink: &EngineSink<'_>, matching: impl Fn(&GameEvent) -> bool) -> Option<usize> {
    let start = sink.frontier.get().interaction_start;
    (start..sink.events.len())
        .rev()
        .find(|&at| matching(&sink.events[at]))
}

fn push_frame(sink: &mut EngineSink<'_>, frame: Frame) -> Option<usize> {
    stamp(sink);
    let frames = &mut causes(sink).frames;
    frames.push(frame);
    Some(frames.len() - 1)
}

/// A card's list begins; `anchor` is the event it answers, when its runner knows. `None` on a dry run.
pub fn open_card(sink: &mut EngineSink<'_>, source: Option<String>, anchor: Option<usize>) -> Option<usize> {
    if !keeps(sink) {
        return None;
    }
    let len = sink.events.len();
    let parent = match within(sink, anchor, len) {
        Some(parent) => Some(parent),
        None => match causes(sink).frames.last() {
            Some(top) if source.is_some() && top.source == source => top.parent,
            _ => latest_answerable(sink),
        },
    };
    push_frame(
        sink,
        Frame {
            source,
            parent,
            combat: false,
            first_parent: None,
        },
    )
}

/// How a game step's frame hangs (`open_game`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Its events are roots.
    Root,
    /// Hangs where its forcer hangs, then under its `attackDeclared`.
    Combat,
    /// Hangs where the draw hangs.
    Fatigue,
}

/// A game step begins: no source.
pub fn open_game(sink: &mut EngineSink<'_>, step: Step) -> Option<usize> {
    if !keeps(sink) {
        return None;
    }
    let combat = step == Step::Combat;
    let parent = match step {
        Step::Root => None,
        Step::Combat | Step::Fatigue => causes(sink).frames.last().and_then(|top| top.parent),
    };
    push_frame(
        sink,
        Frame {
            source: None,
            parent,
            combat,
            first_parent: parent,
        },
    )
}

/// Ends a frame and any left open above it.
pub fn close(sink: &mut EngineSink<'_>, frame: Option<usize>) {
    let Some(frame) = frame else {
        return;
    };
    stamp(sink);
    causes(sink).frames.truncate(frame);
}

/// R3182000: a frame whose card is gone names it.
pub fn name_source(sink: &mut EngineSink<'_>, frame: Option<usize>, source: Option<String>) {
    let Some(frame) = frame else {
        return;
    };
    if let Some(open) = causes(sink).frames.get_mut(frame) {
        open.source = source;
    }
}

/// The event just pushed answers `anchor`, else its frame's parent.
pub fn anchor_last(sink: &mut EngineSink<'_>, anchor: Option<usize>) {
    if !keeps(sink) || sink.events.is_empty() {
        return;
    }
    let at = sink.events.len() - 1;
    stamp_to(sink, at);
    if causes(sink).stamped.len() != at {
        return;
    }
    let top = causes(sink).frames.last().cloned();
    let (source, parent) = top.map_or((None, None), |frame| (frame.source, frame.parent));
    let parent = within(sink, anchor, at).or(parent);
    stamp_one(sink, at, source, parent);
}

/// Inside a Combat frame, the attack's later events answer its `attackDeclared` at `at`.
pub fn declared(sink: &mut EngineSink<'_>, at: usize) {
    if !keeps(sink) || at >= sink.events.len() {
        return;
    }
    if !causes(sink).frames.last().is_some_and(|top| top.combat) {
        return;
    }
    stamp_to(sink, at);
    if causes(sink).stamped.len() == at {
        let top = causes(sink).frames.last().cloned();
        let (source, parent) = top.map_or((None, None), |frame| (frame.source, frame.first_parent));
        stamp_one(sink, at, source, parent);
    }
    if let Some(top) = causes(sink).frames.last_mut() {
        top.parent = Some(at);
    }
}

pub fn note_played(sink: &mut EngineSink<'_>, instance_id: &str, at: usize) {
    if keeps(sink) {
        causes(sink).played_at.insert(instance_id.to_string(), at);
    }
}

pub fn played_at(sink: &EngineSink<'_>, instance_id: &str) -> Option<usize> {
    sink.frontier.get().causes.played_at.get(instance_id).copied()
}

/// Entry `seq` answers the event at `at`, else the latest.
pub fn note_trigger(sink: &mut EngineSink<'_>, seq: u32, at: Option<usize>) {
    if !keeps(sink) {
        return;
    }
    let at = at
        .filter(|&at| at < sink.events.len())
        .or(latest_answerable(sink));
    if let Some(at) = at {
        causes(sink).trigger_parents.insert(seq, at);
    }
}

pub fn trigger_parent(sink: &EngineSink<'_>, seq: u32) -> Option<usize> {
    sink.frontier.get().causes.trigger_parents.get(&seq).copied()
}

pub fn note_doomed(sink: &mut EngineSink<'_>, unit_id: &str, at: usize) {
    if keeps(sink) {
        causes(sink).doomed_by.entry(unit_id.to_string()).or_insert(at);
    }
}

/// A Destroy mark's death answers what the marking list answers.
pub fn note_marked(sink: &mut EngineSink<'_>, unit_id: &str) {
    if !keeps(sink) {
        return;
    }
    let parent = causes(sink).frames.last().and_then(|top| top.parent);
    if let Some(parent) = parent {
        note_doomed(sink, unit_id, parent);
    }
}

pub fn doomed_by(sink: &EngineSink<'_>, unit_id: &str) -> Option<usize> {
    sink.frontier.get().causes.doomed_by.get(unit_id).copied()
}

pub fn forget_doomed(sink: &mut EngineSink<'_>, unit_id: &str) {
    causes(sink).doomed_by.shift_remove(unit_id);
}

pub fn forget_all_doomed(sink: &mut EngineSink<'_>) {
    causes(sink).doomed_by.clear();
}

/// The list was cut back to `at`.
pub fn truncate(sink: &mut EngineSink<'_>, at: usize) {
    let causes = causes(sink);
    causes.stamped.truncate(at);
    causes.trigger_parents.retain(|_, event| *event < at);
    causes.played_at.retain(|_, event| *event < at);
    causes.doomed_by.retain(|_, event| *event < at);
    for frame in &mut causes.frames {
        frame.parent = frame.parent.filter(|parent| *parent < at);
        frame.first_parent = frame.first_parent.filter(|parent| *parent < at);
    }
}

/// The events from `from` on were filtered by `kept`; a dropped parent hands its children to its own.
pub fn retain_since(sink: &mut EngineSink<'_>, from: usize, kept: &[bool]) {
    if !keeps(sink) {
        return;
    }
    let causes = causes(sink);
    if causes.stamped.len() != from + kept.len() {
        causes.stamped.truncate(from);
        return;
    }
    let mut moved: Vec<Option<usize>> = (0..from).map(Some).collect();
    let mut out: Vec<EventCause> = causes.stamped[..from].to_vec();
    for (offset, keep) in kept.iter().enumerate() {
        let at = from + offset;
        if !keep {
            moved.push(None);
            continue;
        }
        let mut parent = causes.stamped[at].parent.map(|parent| parent as usize);
        while let Some(old) = parent {
            match moved.get(old).copied().flatten() {
                Some(_) => break,
                None => {
                    parent = causes
                        .stamped
                        .get(old)
                        .and_then(|cause| cause.parent.map(|p| p as usize))
                }
            }
        }
        let parent = parent.and_then(|old| moved.get(old).copied().flatten());
        let depth = parent
            .and_then(|parent| out.get(parent))
            .map_or(0, |cause| cause.depth + 1);
        moved.push(Some(out.len()));
        out.push(EventCause {
            source_id: causes.stamped[at].source_id.clone(),
            parent: parent.map(|parent| parent as u32),
            depth,
        });
    }
    let remap = |event: &mut usize| match moved.get(*event).copied().flatten() {
        Some(now) => {
            *event = now;
            true
        }
        None => false,
    };
    causes.trigger_parents.retain(|_, event| remap(event));
    causes.played_at.retain(|_, event| remap(event));
    causes.doomed_by.retain(|_, event| remap(event));
    for frame in &mut causes.frames {
        frame.parent = frame
            .parent
            .and_then(|parent| moved.get(parent).copied().flatten());
        frame.first_parent = frame
            .first_parent
            .and_then(|parent| moved.get(parent).copied().flatten());
    }
    causes.stamped = out;
}

/// A nested step's events were appended at `base`: its causes follow, moved there, else roots.
pub fn adopt_nested(sink: &mut EngineSink<'_>, base: usize, nested: &[EventCause]) {
    if !keeps(sink) {
        return;
    }
    stamp_to(sink, base);
    let len = sink.events.len();
    let causes = causes(sink);
    if causes.stamped.len() != base {
        return;
    }
    if nested.len() == len - base {
        causes.stamped.extend(nested.iter().map(|cause| EventCause {
            parent: cause.parent.map(|parent| parent + base as u32),
            ..cause.clone()
        }));
    } else {
        causes.stamped.resize(len, EventCause::default());
    }
}

pub fn take(sink: &mut EngineSink<'_>) -> Vec<EventCause> {
    if !keeps(sink) {
        return Vec::new();
    }
    stamp(sink);
    let mut stamped = std::mem::take(&mut causes(sink).stamped);
    stamped.truncate(sink.events.len());
    stamped
}

/// R8517001: the causes of the events at `kept` (ascending) in `all`, parents moved into `kept`; an unreadable
/// source goes with its parent, as does a parent not kept. Empty when all are roots.
pub fn view_causes(
    all: &[Option<EventCause>],
    kept: &[usize],
    readable: impl Fn(usize, &str) -> bool,
) -> Vec<EventCause> {
    let mut place: IndexMap<usize, usize> = IndexMap::new();
    for (index, at) in kept.iter().enumerate() {
        place.insert(*at, index);
    }
    let mut out: Vec<EventCause> = Vec::with_capacity(kept.len());
    for &at in kept {
        let cause = all.get(at).cloned().flatten().unwrap_or_default();
        let source_read = cause
            .source_id
            .as_deref()
            .is_none_or(|source| readable(at, source));
        let shown = if source_read {
            let parent = cause
                .parent
                .and_then(|parent| place.get(&(parent as usize)).copied())
                .filter(|parent| *parent < out.len());
            let depth = parent
                .and_then(|parent| out.get(parent))
                .map_or(0, |up| up.depth + 1);
            EventCause {
                source_id: cause.source_id,
                parent: parent.map(|parent| parent as u32),
                depth,
            }
        } else {
            EventCause::default()
        };
        out.push(shown);
    }
    if out.iter().all(|cause| *cause == EventCause::default()) {
        return Vec::new();
    }
    out
}

/// `applied`'s causes over its flattened events; `None` where an entry kept none.
pub fn flatten(applied: &[crate::state::AppliedAction]) -> Vec<Option<EventCause>> {
    let mut out: Vec<Option<EventCause>> = Vec::new();
    for entry in applied {
        let base = out.len() as u32;
        if entry.causes.len() == entry.events.len() {
            out.extend(entry.causes.iter().map(|cause| {
                Some(EventCause {
                    parent: cause.parent.map(|parent| parent + base),
                    ..cause.clone()
                })
            }));
        } else {
            out.extend(entry.events.iter().map(|_| None));
        }
    }
    out
}
