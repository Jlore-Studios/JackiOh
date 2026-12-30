//! Echo (SPEC §6.3, §10.5 step 6, R30's Twinspell lifetime; BUILD M3-T2, R30, R70, R113): what a resolution
//! owes, where repeats wait, where the card lands.
//!
//! Repeats are state: one `EchoItem` per instance on `state.echoQueue` (§10.1), taken one at a time, so a
//! prompt inside one repeat pauses the rest (§9.3, R113). R169's badge reads the grant; a cast shares the
//! pipeline (R70); `play_steps.rs` asks a repeat's fresh prompts (§10.6, R81).

use indexmap::IndexSet;
use serde_json::Value;

use crate::faces::card_type_of;
use crate::mana::modifier_is_live;
use crate::modifiers::{install_lasting_modifiers, remove_modifier};
use crate::numbers::NumberedKey;
use crate::script::{EngineSink, HookArgs};
use crate::state::{
    CardInstance, EchoItem, GameState, ModifierKind, PlayerModifier, find_instance, find_instance_mut,
};
use crate::stays::{exit_mark, left_field_after};
use crate::subsystems::copied_text::copied_echo;
use crate::tuning::tuned_count;
use crate::wire::{CardType, GameEvent, PlayerId, Selection, Zone};
use crate::zones::{MoveToZoneOptions, OffFieldZone, exile_to_pile, move_to_zone, report_graveyard_landing};

/// A copy of the card, for a by-value call while the state is borrowed mutably.
fn snapshot(state: &GameState, instance_id: &str) -> Option<CardInstance> {
    find_instance(state, instance_id).cloned()
}

// The queue (§10.1 `echoQueue`)

/// This instance's queue entry (§10.1 `EchoItem`).
fn echo_entry(state: &GameState, instance_id: &str) -> Option<usize> {
    state
        .echo_queue
        .iter()
        .position(|item| item.instance_id == instance_id)
}

/// How many repeats this instance is still owed.
pub fn echo_repeats_owed(state: &GameState, instance_id: &str) -> i32 {
    let remaining = echo_entry(state, instance_id).map_or(0, |at| state.echo_queue[at].remaining);
    0.max(remaining)
}

/// Add repeats to this instance's entry, creating it if needed; ids from `nextId`/`nextSeq` keep replays
/// identical (R68).
pub fn add_echo_repeats(
    sink: &mut EngineSink<'_>,
    card: &CardInstance,
    controller: PlayerId,
    count: i32,
) -> i32 {
    let state = &mut *sink.state;
    if count <= 0 {
        return echo_repeats_owed(state, &card.id);
    }

    if let Some(at) = echo_entry(state, &card.id) {
        let existing = &mut state.echo_queue[at];
        existing.remaining += count;
        return existing.remaining;
    }
    state.echo_queue.push(EchoItem {
        id: format!("e{}", state.next_id),
        seq: state.next_seq,
        instance_id: card.id.clone(),
        controller,
        remaining: count,
    });
    state.next_id += 1;
    state.next_seq += 1;
    count
}

/// Take one repeat, dropping the entry once it owes nothing.
pub fn take_echo_repeat(state: &mut GameState, instance_id: &str) -> bool {
    let Some(at) = echo_entry(state, instance_id) else {
        return false;
    };
    if state.echo_queue[at].remaining <= 0 {
        return false;
    }
    state.echo_queue[at].remaining -= 1;
    if state.echo_queue[at].remaining <= 0 {
        state.echo_queue.remove(at);
    }
    true
}

/// Forget this instance's repeats: it is gone, and the entry would otherwise wait for ever.
pub fn drop_echo_repeats(state: &mut GameState, instance_id: &str) {
    state.echo_queue.retain(|item| item.instance_id != instance_id);
}

// What a resolution owes (§6.3, R30)

/// §6.1: printed Echo X (`staticFlags.echo`) plus a copied Spell's (B5 E14, Classic #57, R546; SURFACE §6.6).
/// R802: a computed `Script.echo_x` prints the larger, read once at play (§10.5 step 4).
pub fn printed_echo(card: &CardInstance, state: &GameState) -> i32 {
    let computed = crate::scripts::script_of(state, card)
        .echo_x
        .as_ref()
        .map_or(0, |hook| {
            hook(HookArgs {
                state,
                self_: card,
                radiant: card.radiant,
            })
        });
    let printed = crate::scripts::flags_of(state, card)
        .echo
        .unwrap_or(0)
        .max(computed);
    // B3.4: a numbered keyword Degrade and Upgrade move.
    let own = 0.max(tuned_count(card, NumberedKey::Echo.as_str(), printed));
    own + copied_echo(state, card)
}

/// One rider's Echo now. A permanent's rider (`sourceId`) grants only while that permanent is on its player's
/// field, at its face's current number (§5.1, R209, §5.2); a sourceless one (#79's Activate, R3044000) grants
/// its `amount`.
pub fn echo_grant_of(state: &GameState, player: PlayerId, modifier: &PlayerModifier) -> i32 {
    let ModifierKind::EchoNextSpell { amount, source_id } = &modifier.kind else {
        return 0;
    };
    let Some(source_id) = source_id else {
        return 0.max(*amount);
    };
    let Some(source) = find_instance(state, source_id) else {
        return 0;
    };
    if !matches!(source.zone, Zone::Field { .. }) || source.controller != player {
        return 0;
    }
    // R386: the permanent's declared `echoGain`, where it has one.
    0.max(
        crate::scripts::flags_of(state, source)
            .echo_grant
            .map(|printed| crate::params::declared_or(state, source, "echoGain", printed))
            .unwrap_or(*amount),
    )
}

/// R30, R209: the Echo `player`'s next Spell would take from the one-shot grants waiting now, one per source:
/// what `granted_echo` grants, read without spending (R5865456: #54's Radiant Note).
pub fn pending_echo_grant(state: &GameState, player: PlayerId) -> i32 {
    let mut sources: IndexSet<&str> = IndexSet::new();
    let mut total = 0;
    for modifier in &state.players[player].mods {
        let ModifierKind::EchoNextSpell { source_id, .. } = &modifier.kind else {
            continue;
        };
        if !modifier_is_live(state, modifier) {
            continue;
        }
        let amount = echo_grant_of(state, player, modifier);
        match source_id {
            None => total += amount,
            Some(source) if amount > 0 && sources.insert(source.as_str()) => total += amount,
            Some(_) => {}
        }
    }
    total
}

/// R30: Twinspell's grant goes to the next Spell (a cast one too, R70; a permanent leaves it armed), spent as
/// it applies; the Field Spell then goes to the GY.
///
/// R209: every rider a permanent owns is spent but only the first counts, so a Twinspell that left and came
/// back still echoes once.
pub fn granted_echo(sink: &mut EngineSink<'_>, player: PlayerId, card: &CardInstance) -> i32 {
    if card_type_of(sink.state, card) != CardType::Spell {
        return 0;
    }
    // R209: install riders first, for a Twinspell summoned mid-effect since the last state check.
    install_lasting_modifiers(sink);

    let mut granted = 0;
    let mut spent: IndexSet<String> = IndexSet::new();
    let mods: Vec<PlayerModifier> = sink.state.players[player].mods.clone();
    for modifier in &mods {
        let ModifierKind::EchoNextSpell { source_id, .. } = &modifier.kind else {
            continue;
        };
        if !modifier_is_live(sink.state, modifier) {
            continue;
        }
        let amount = echo_grant_of(sink.state, player, modifier);
        remove_modifier(sink, player, &modifier.id);
        let Some(source_id) = source_id else {
            granted += amount;
            continue;
        };
        if amount <= 0 || spent.contains(source_id) {
            continue;
        }
        spent.insert(source_id.clone());
        granted += amount;

        let Some(mut source) = snapshot(sink.state, source_id) else {
            continue;
        };
        if !matches!(source.zone, Zone::Field { .. }) {
            continue;
        }
        // B5 E5: to its graveyard, or wherever a replacement sends it.
        let moved = move_to_zone(
            sink.state,
            &mut source,
            OffFieldZone::Graveyard,
            MoveToZoneOptions::default(),
        );
        let landed = snapshot(sink.state, &source.id).unwrap_or(source);
        report_graveyard_landing(sink, &landed, moved);
    }
    granted
}

/// Declared number tuning a "Spells gain Echo +N" aura (R3556001).
pub const SPELL_ECHO_PARAM: &str = "spellEcho";

/// R3556001: Echo from `spellEchoAura` texts on `player`'s side (the opponent's too when `both`). Plays and
/// casts only: a Reveal keeps its stamped Echo (R1045).
pub fn aura_echo(state: &GameState, player: PlayerId, card: &CardInstance) -> i32 {
    if card_type_of(state, card) != CardType::Spell {
        return 0;
    }
    let mut total = 0;
    for side in crate::wire::PLAYER_IDS {
        for acting in crate::damage::acting_texts_with(state, side, crate::texts::Feature::spell_echo_aura) {
            for text in crate::scripts::texts_of(state, acting) {
                let Some(aura) = text.flags.spell_echo_aura else {
                    continue;
                };
                if side == player || aura.both == Some(true) {
                    total += crate::params::declared_or(state, acting, SPELL_ECHO_PARAM, aura.amount).max(0);
                }
            }
        }
    }
    total
}

/// Queue this resolution's repeats (printed, R30's grant, R3556001's aura) and return them. Once per
/// resolution, at §10.5 step 4 (R178's `echoQueued`), since it *consumes* the grant.
pub fn queue_echo_repeats(sink: &mut EngineSink<'_>, card: &CardInstance, player: PlayerId) -> i32 {
    let printed = printed_echo(card, sink.state);
    let granted = granted_echo(sink, player, card);
    add_echo_repeats(
        sink,
        card,
        player,
        printed + granted + aura_echo(sink.state, player, card),
    )
}

// Where the card lands afterwards, and saying so (§10.5 step 7, R17)

/// R178: the mark of a resolving Spell's own "exile this" (#39, …), kept in its JSON `memory` (§10.1): it
/// stays resolving through step 6's repeats (§6.2) until §10.5 step 7 exiles it and clears the mark.
pub const EXILE_ON_LANDING: &str = "@exileOnLanding";

/// R178: send this resolving Spell to exile when §10.5 step 7 lands it, rather than now.
pub fn exile_on_landing(card: &mut CardInstance) {
    card.memory
        .insert(EXILE_ON_LANDING.to_string(), Value::Bool(true));
}

/// A finishing resolution, so its event can name a card that no longer exists.
#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedCard {
    pub instance_id: String,
    pub def_id: String,
    /// The player who played or cast it, which `cardResolved` reports.
    pub player: PlayerId,
    /// Mana charged, as `cardPlayed` reports it (R65's X and embiggen; 0 for a cast, R70). R89: answers read
    /// it here, as the instance may reset between steps 4 and 7 (#60's R56).
    pub cost_paid: i32,
    /// The face played (after §10.5 step 3's hook), for a card gone by step 7 (R34, R57).
    pub radiant: bool,
    /// R174, R61: the field's departures once §10.5 step 4 placed a permanent; a unit back through Reborn is
    /// a new stay (R83).
    pub placed_from: Option<u32>,
    /// R119: the permanents that arrived on the field while the play resolved, which do not answer it.
    pub arrived_during: Option<Vec<String>>,
    /// R1180005: the enemies the Spell targeted, in order.
    pub targeted: Vec<Selection>,
    /// R2179002: the card was cast on draw, a cast that is no play, which `cardResolved` reports.
    pub on_draw: bool,
}

// §10.5 step 7 (R70): land the card only after the script and every repeat, then `cardResolved` once (R17;
// R61: after a played permanent's Cry).

/// R61, R174: whether the card the play put on the field is still in play, on that same stay.
fn still_in_play(sink: &EngineSink<'_>, resolved: &ResolvedCard) -> bool {
    let Some(card) = find_instance(sink.state, &resolved.instance_id) else {
        return false;
    };
    if !matches!(card.zone, Zone::Field { .. }) {
        return false;
    }
    match resolved.placed_from {
        None => true,
        Some(from) => !left_field_after(sink.state, from, &card.id),
    }
}

pub fn land_after_resolution(sink: &mut EngineSink<'_>, resolved: &ResolvedCard) {
    let card = snapshot(sink.state, &resolved.instance_id);
    let resolving = card
        .as_ref()
        .is_some_and(|card| matches!(card.zone, Zone::Resolving { .. }));
    let exiles = card
        .as_ref()
        .is_some_and(|card| card.memory.get(EXILE_ON_LANDING) == Some(&Value::Bool(true)));

    if let Some(mut card) = card
        && resolving
    {
        if exiles {
            // R178: the Spell's own "exile this", carried out at the step §10.5 gives it.
            if let Some(live) = find_instance_mut(sink.state, &card.id) {
                live.memory.shift_remove(EXILE_ON_LANDING);
            }
            exile_to_pile(sink, snapshot(sink.state, &card.id).unwrap_or(card));
        } else {
            // B5 E5: its graveyard, or wherever a replacement sends it.
            let moved = move_to_zone(
                sink.state,
                &mut card,
                OffFieldZone::Graveyard,
                MoveToZoneOptions::default(),
            );
            let landed = snapshot(sink.state, &card.id).unwrap_or(card);
            report_graveyard_landing(sink, &landed, moved);
        }
    }

    let permanent = still_in_play(sink, resolved);
    let radiant =
        find_instance(sink.state, &resolved.instance_id).map_or(resolved.radiant, |card| card.radiant);
    let arrived_during = match &resolved.arrived_during {
        Some(arrived) if !arrived.is_empty() => Some(arrived.clone()),
        _ => None,
    };
    // R174, R212: a cast's event waits for its effect's loop (R70), so responses judge the stay from here.
    let exits_from = exit_mark(sink.state);
    // R1180005: the card answering an enemy-targeting Spell; R1180006 bounds the chain.
    let answer = crate::targeted::name_spell_answer(
        sink.state,
        resolved.player,
        &resolved.instance_id,
        &resolved.targeted,
    );
    sink.events.push(GameEvent::CardResolved {
        player: resolved.player,
        instance_id: resolved.instance_id.clone(),
        def_id: resolved.def_id.clone(),
        permanent,
        cost_paid: resolved.cost_paid,
        radiant: Some(radiant),
        arrived_during,
        exits_from: Some(exits_from),
        answer,
        on_draw: resolved.on_draw.then_some(true),
    });
    crate::trail::note(sink, crate::trail::Moment::CastResolved);
}
