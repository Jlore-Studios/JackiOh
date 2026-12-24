//! Evolve and Evolves (§6.2, §6.3; R1849001, R3536000–R3536005): `Evolve:` text runs on first evolving;
//! `Evolves when …` is a state-check condition or the card's trigger; "evolve all cards in your deck" marks
//! library cards.

use crate::multipliers::{Multiplied, extra_runs};
use crate::script::{EngineSink, HookArgs};
use crate::state::{CardInstance, find_instance_mut};
use crate::wire::{GameEvent, PlayerId};

/// R3536000: unevolved, with an Evolve hook (Vanilla never). R5236030: Endless Evolve
/// (`StaticFlags.endless_evolve`) evolves repeatedly.
pub fn can_evolve(state: &crate::state::GameState, card: &CardInstance) -> bool {
    let script = crate::scripts::script_of(state, card);
    script.evolve.is_some() && (card.evolved != Some(true) || evolves_endlessly(state, card))
}

/// R5236030: whether the text has Endless Evolve.
pub fn evolves_endlessly(state: &crate::state::GameState, card: &CardInstance) -> bool {
    crate::scripts::flags_of(state, card).endless_evolve == Some(true)
}

/// R3536000, R3536003, R3536004, R3536005: mark, count and report; returns the runs, one plus the highest
/// multiplier (R3536003). Marked first, so a holding condition fires once.
fn begin(sink: &mut EngineSink<'_>, card: &CardInstance) -> usize {
    if let Some(live) = find_instance_mut(sink.state, &card.id) {
        live.evolved = Some(true);
        live.enters_evolved = None;
    }
    let evolutions = sink.state.players[card.controller].evolutions.unwrap_or(0);
    sink.state.players[card.controller].evolutions = Some(evolutions.saturating_add(1));
    sink.events.push(GameEvent::Evolved {
        player: card.controller,
        instance_id: card.id.clone(),
        def_id: card.def_id.clone(),
    });
    1 + extra_runs(sink.state, card.controller, Multiplied::Evolutions).max(0) as usize
}

/// R1849001, R3536000: the `evolve` verb: mark, run the Evolve text inline (resumable, so a question pauses
/// the list), queue extra runs. Only on the field or in a graveyard.
pub fn evolve_now(sink: &mut EngineSink<'_>, card: &CardInstance) {
    if !crate::zones::acts_on_field(sink.state, card) && card.zone.z() != crate::wire::ZoneName::Graveyard {
        return;
    }
    if !can_evolve(sink.state, card) {
        return;
    }
    let runs = begin(sink, card);
    for _ in 1..runs {
        crate::triggers::queue_evolve_run(sink, card);
    }
    if let Some(live) = crate::state::find_instance(sink.state, &card.id).cloned() {
        crate::prompts::run_evolve(sink, &live, live.controller);
    }
}

/// R3536002: mark `player`'s Evolve library cards to enter evolved; no event, the library is hidden
/// (CLAUDE.md rule 7).
pub fn mark_library(sink: &mut EngineSink<'_>, player: PlayerId) {
    let ids: Vec<String> = sink.state.players[player]
        .library
        .iter()
        .filter(|card| can_evolve(sink.state, card))
        .map(|card| card.id.clone())
        .collect();
    for id in ids {
        if let Some(live) = find_instance_mut(sink.state, &id) {
            live.enters_evolved = Some(true);
        }
    }
}

/// R3536001, R3536002: settled-board evolutions in R68's order; face-down or Dormant cards keep their mark
/// until their text acts.
pub fn evolve_standing(sink: &mut EngineSink<'_>) {
    // Only a marked card, or one still to evolve, is copied: each settled check walks the board.
    let waiting: Vec<CardInstance> = crate::state_check::permanents_in_play(sink.state)
        .into_iter()
        .filter(|card| {
            card.enters_evolved == Some(true)
                || (card.evolved != Some(true) && can_evolve(sink.state, card))
        })
        .cloned()
        .collect();
    for card in waiting {
        if !crate::zones::acts_on_field(sink.state, &card) {
            continue;
        }
        if crate::preview::lasting_text_off(sink.state, &card) {
            continue;
        }
        let marked = card.enters_evolved == Some(true);
        if marked && let Some(live) = find_instance_mut(sink.state, &card.id) {
            live.enters_evolved = None;
        }
        // R5236030: a condition fires once a stay; the card's own `evolve` trigger repeats.
        let holds = !marked
            && card.evolved != Some(true)
            && can_evolve(sink.state, &card)
            && crate::scripts::script_of(sink.state, &card)
                .evolves_when
                .as_ref()
                .is_some_and(|when| {
                    when(HookArgs {
                        state: sink.state,
                        self_: &card,
                        radiant: card.radiant,
                    })
                });
        if (marked && can_evolve(sink.state, &card)) || holds {
            let runs = begin(sink, &card);
            for _ in 0..runs {
                crate::triggers::queue_evolve_run(sink, &card);
            }
        }
    }
}
