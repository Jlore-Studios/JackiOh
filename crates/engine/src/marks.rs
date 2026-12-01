//! R437: a card something pending is aimed at carries a mark in both views (#50 K-Pop Fanatic's steal target,
//! a sparkle in the mark's color; SPEC §10.8).
//!
//! The waiting effect makes it: `effects::delay`'s `delay({ …, watch, mark })` marks the watched card (R174);
//! a scope's delayed destroy (Classic #20's Radiant face, R750) marks its cards, kept in step by
//! `sync_marks`. A mark lives exactly as long as its entry: once the effect resolves (R62), fizzles or is
//! dropped (`zones::forget_watchers`, R76), `sweep_marks` emits `marked` (`added: false`), and `marks_on`
//! reads live entries only.
//!
//! Hidden information: a public play made it, so it reveals nothing (R437); the event follows R97
//! (`view_for::redact_event`), a face-down target's mark on the zone's back (R33). Written through
//! `EngineSink` (SURFACE §6.5).

use crate::script::EngineSink;
use crate::state::{DelayedEffect, GameState, MarkRecord};
use crate::wire::{CardMark, GameEvent};

fn marked_event(record: &MarkRecord, added: bool) -> GameEvent {
    GameEvent::Marked {
        instance_id: record.instance_id.clone(),
        mark: record.mark.clone(),
        color: record.color.clone(),
        added,
    }
}

/// R437: mark the watched card (`DelayedEffect.watch`) while the effect waits.
pub fn mark_delayed(sink: &mut EngineSink<'_>, entry: &DelayedEffect, mark: &CardMark) {
    let Some(watch) = entry.watch.as_ref() else {
        return;
    };
    let record = MarkRecord {
        instance_id: watch.clone(),
        mark: mark.mark.clone(),
        color: mark.color.clone(),
        delayed_id: entry.id.clone(),
    };
    sink.events.push(marked_event(&record, true));
    sink.state.marks.get_or_insert_with(Vec::new).push(record);
}

/// R750: match a scope delay's (`delayed_id`) marks to `ids`: removals, then additions, each `marked`; silent
/// when equal.
pub fn sync_marks(sink: &mut EngineSink<'_>, delayed_id: &str, mark: &CardMark, ids: &[String]) {
    let marks: Vec<MarkRecord> = sink.state.marks.clone().unwrap_or_default();
    let is_gone = |record: &MarkRecord| record.delayed_id == delayed_id && !ids.contains(&record.instance_id);
    let gone: Vec<MarkRecord> = marks.iter().filter(|record| is_gone(record)).cloned().collect();
    let added: Vec<MarkRecord> = ids
        .iter()
        .filter(|id| {
            !marks
                .iter()
                .any(|record| record.delayed_id == delayed_id && record.instance_id == **id)
        })
        .map(|instance_id| MarkRecord {
            instance_id: instance_id.clone(),
            mark: mark.mark.clone(),
            color: mark.color.clone(),
            delayed_id: delayed_id.to_string(),
        })
        .collect();
    if gone.is_empty() && added.is_empty() {
        return;
    }
    let mut kept: Vec<MarkRecord> = marks.into_iter().filter(|record| !is_gone(record)).collect();
    kept.extend(added.iter().cloned());
    for record in &gone {
        sink.events.push(marked_event(record, false));
    }
    for record in &added {
        sink.events.push(marked_event(record, true));
    }
    if kept.is_empty() {
        sink.state.marks = None;
    } else {
        sink.state.marks = Some(kept);
    }
}

/// R1141: a hand watch's mark lasts while the card stays in hand.
fn waiting(state: &GameState, record: &MarkRecord) -> bool {
    state.delayed.iter().any(|entry| {
        entry.id == record.delayed_id
            && entry
                .hand_watch
                .as_ref()
                .is_none_or(|ids| ids.contains(&record.instance_id))
    })
}

/// R437: drop marks whose delay stopped waiting, each `marked` (`added: false`), in mark order; called from
/// `triggers::collect_events`, so it follows the ending event.
pub fn sweep_marks(sink: &mut EngineSink<'_>) {
    let Some(marks) = sink.state.marks.clone() else {
        return;
    };
    let state: &GameState = sink.state;
    let still: Vec<bool> = marks.iter().map(|record| waiting(state, record)).collect();
    if still.iter().all(|kept| *kept) {
        return;
    }
    let mut kept: Vec<MarkRecord> = Vec::new();
    for (record, stays) in marks.into_iter().zip(still) {
        if stays {
            kept.push(record);
        } else {
            sink.events.push(marked_event(&record, false));
        }
    }
    if kept.is_empty() {
        sink.state.marks = None;
    } else {
        sink.state.marks = Some(kept);
    }
}

/// R437: a card's live marks, in order made.
pub fn marks_on(state: &GameState, instance_id: &str) -> Vec<CardMark> {
    state
        .marks
        .iter()
        .flatten()
        .filter(|record| record.instance_id == instance_id && waiting(state, record))
        .map(|record| CardMark {
            mark: record.mark.clone(),
            color: record.color.clone(),
        })
        .collect()
}
