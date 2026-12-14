//! Animated (docs/classic-sets.md B3.1, R383): a Field Spell, Trap or Field Trap stepping into a unit zone as
//! a Unit; "on your turn" cards go back at cleanup. `turn.rs` animates after the Brittle tick, before delayed
//! effects, and returns after every end-of-turn step (§2.2, R62).
//!
//! The keyword is layered (§10.4; R115: Vanilla loses it). An animated card is a Unit that keeps its text (a
//! Field Trap still fires: traps read `face_type_of`). Moving is not leaving (no R78 reset, R174), but
//! entering a unit zone is an entry (R83, R171). R445: animating is no summon (§6.3): it emits `animated`.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::catalog::def_of;
use crate::layers::{has_stat_line, unit_view};
use crate::preview::is_face_down;
use crate::script::EngineSink;
use crate::state::{
    CardInstance, Exertion, GameState, Position, active_first, find_instance, find_instance_mut, is_turn_of,
};
use crate::wire::{CardType, GameEvent, KeywordKind, PlayerId, Row, Zone, has_keyword};
use crate::zones::{
    ZoneSlot, acts_on_field, card_at, first_entry_zone, home_of, is_carried, is_open, live_or, release_home,
    reserve_home, slot_of, slots_of, stands_in_backrow, step_into_backrow, step_into_unit_zone,
};

/// The state and event list the moves need (an effect's context derefs to it).
pub type FieldSink<'a> = EngineSink<'a>;

/// B3.1 rule 1: the two printings.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AnimatedKind {
    Animated,
    #[serde(rename = "Animated on your turn")]
    AnimatedOnYourTurn,
}

const ON_YOUR_TURN: KeywordKind = KeywordKind::AnimatedOnYourTurn;

/// R2280001: marks a backrow card owed its animation at the next state check; cleared by R78's reset, the
/// animation or the check.
pub const ANIMATE_OWED_KEY: &str = "__animateOwed";

/// `animate_card`'s options: its position (Attack by default).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct AnimateOptions {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<Position>,
}

/// B2.7: the type the card's running face is printed as, which the trap machinery reads (R383).
pub fn face_type_of(state: &GameState, card: &CardInstance) -> CardType {
    if let Some(became) = card.became {
        return became;
    }
    if let Some(set) = crate::alt_play::set_type_of(state, card) {
        return set;
    }
    let def = def_of(Some(state), &card.def_id);
    let face = if card.radiant { &def.radiant } else { &def.base };
    face.type_.unwrap_or(def.type_)
}

/// B3.1 rule 1: the card's layered Animated (§10.4), if any; "on your turn" wins when it has both.
pub fn animated_kind_of(state: &GameState, card: &CardInstance) -> Option<AnimatedKind> {
    let keywords = unit_view(state, card).keywords;
    if has_keyword(&keywords, ON_YOUR_TURN) {
        return Some(AnimatedKind::AnimatedOnYourTurn);
    }
    if has_keyword(&keywords, KeywordKind::Animated) {
        return Some(AnimatedKind::Animated);
    }
    None
}

/// R2280000: the card's Animated only when it also has stats: it becomes a Unit only with both.
pub fn animated_with_stats(state: &GameState, card: &CardInstance) -> Option<AnimatedKind> {
    if !has_stat_line(state, card) {
        return None;
    }
    animated_kind_of(state, card)
}

/// R2280001: whether the card would animate at a state check now: face-up, acting atop its backrow zone, no
/// Unit there (R1728000), a Trap once fired, with stats and plain Animated (R1087).
fn ready_in_backrow(state: &GameState, card: &CardInstance) -> bool {
    let Some(at) = slot_of(state, card) else {
        return false;
    };
    if at.row != Row::Backrow
        || !acts_on_field(state, card)
        || is_carried(state, card)
        || stands_in_backrow(state, card)
        || is_face_down(state, card)
    {
        return false;
    }
    if matches!(face_type_of(state, card), CardType::Trap | CardType::FieldTrap) && card.face_up != Some(true)
    {
        return false;
    }
    animated_with_stats(state, card) == Some(AnimatedKind::Animated)
}

/// R2280001: `ready_in_backrow` for the card of this id as it stands.
pub(crate) fn ready_to_animate(state: &GameState, card_id: &str) -> bool {
    find_instance(state, card_id).is_some_and(|card| ready_in_backrow(state, card))
}

/// R2280001: mark the card owed its animation when it has just become ready (`was` is before the change).
pub(crate) fn owe_animation(state: &mut GameState, card_id: &str, was: bool) {
    if was || !ready_to_animate(state, card_id) {
        return;
    }
    if let Some(card) = find_instance_mut(state, card_id) {
        card.memory
            .insert(ANIMATE_OWED_KEY.to_string(), Value::Bool(true));
    }
}

/// R2280001: the state check animates each owed card, active side first, lane 1 to 5, as an entry (R383,
/// R64); the mark goes first, so one with no open zone is owed nothing more. True when one moved.
pub(crate) fn animate_owed(sink: &mut FieldSink<'_>) -> bool {
    let mut moved = false;
    for player in active_first(sink.state) {
        for slot in slots_of(player, Row::Backrow) {
            let Some(id) = card_at(sink.state, slot)
                .filter(|card| card.memory.contains_key(ANIMATE_OWED_KEY))
                .map(|card| card.id.clone())
            else {
                continue;
            };
            let Some(owed) = find_instance_mut(sink.state, &id) else {
                continue;
            };
            owed.memory.shift_remove(ANIMATE_OWED_KEY);
            let owed = owed.clone();
            if ready_in_backrow(sink.state, &owed) && animate_card(sink, &owed, AnimateOptions::default()) {
                moved = true;
            }
        }
    }
    moved
}

/// B3.1 rule 3, R383: a card that is not a Unit by its face, standing in a unit zone as one.
pub fn is_animated(state: &GameState, card: &CardInstance) -> bool {
    matches!(card.zone, Zone::Field { row: Row::Units, .. }) && face_type_of(state, card) != CardType::Unit
}

/// B3.1 rule 2: its lane's unit zone when open, else R64's leftmost.
pub(crate) fn unit_zone_for(state: &GameState, player: PlayerId, lane: i32) -> Option<ZoneSlot> {
    let same = ZoneSlot {
        player,
        row: Row::Units,
        lane,
    };
    if is_open(state, same) {
        Some(same)
    } else {
        first_entry_zone(state, player, Row::Units)
    }
}

/// B3.1 rules 2, 4 and 5 (R383): animate a card with stats (R2280000) from its backrow as a face-up,
/// summoning sick Unit; an "on your turn" card's zone is held (rule 6). Emits `animated` (R445). True when it
/// stands in a unit zone (rule 4) or is a Unit in its backrow zone (R1728000); false, changing nothing, when
/// it cannot (rule 2).
pub fn animate_card(sink: &mut FieldSink<'_>, card: &CardInstance, options: AnimateOptions) -> bool {
    step_into_units(sink, card, options, true)
}

/// B3.1 rules 2, 4 and 5 for `animate_card` (an entry) and `animate_at_turn_start` (none, R1062).
fn step_into_units(
    sink: &mut FieldSink<'_>,
    card: &CardInstance,
    options: AnimateOptions,
    entry: bool,
) -> bool {
    let card = live_or(sink.state, card);
    // R1728000: a Unit in its backrow zone (Flying, R1081000) stays put and enters nothing.
    if (is_animated(sink.state, &card) || stands_in_backrow(sink.state, &card))
        && acts_on_field(sink.state, &card)
    {
        return true;
    }
    // R2280000: a card with no stats never becomes a Unit.
    if !has_stat_line(sink.state, &card) {
        return false;
    }
    let Some(from) = slot_of(sink.state, &card) else {
        return false;
    };
    // A carried Unit stays on its carrier (R446).
    if is_carried(sink.state, &card) {
        return false;
    }
    let Some(to) = unit_zone_for(sink.state, from.player, from.lane) else {
        return false;
    };
    if !step_into_unit_zone(sink.state, &card, to) {
        return false;
    }

    let turn = sink.state.turn;
    let Some(animated) = find_instance_mut(sink.state, &card.id) else {
        return false;
    };
    animated.position = Some(options.position.unwrap_or(Position::Atk));
    if entry {
        animated.summoned_turn = Some(turn);
    }
    animated.exertion = Exertion {
        attacked: false,
        switched: false,
        attacks: None,
    };
    animated.face_up = Some(true);
    animated.memory.shift_remove(ANIMATE_OWED_KEY);
    let animated = animated.clone();
    if animated_kind_of(sink.state, &animated) == Some(AnimatedKind::AnimatedOnYourTurn) {
        reserve_home(sink.state, from, &animated.id);
    }
    sink.events.push(GameEvent::Animated {
        player: from.player,
        instance_id: animated.id.clone(),
        def_id: animated.def_id.clone(),
        backrow_lane: from.lane,
        unit_lane: to.lane,
        carried: None,
    });
    true
}

/// B3.1 rule 6: an animated "on your turn" card goes home if held on this side, Locked or not (R688), else to
/// its new controller's leftmost open backrow zone, else stays a Unit; one dormant under a Stack stays. Emits
/// `deanimated`; true when it went back.
pub fn return_home(sink: &mut FieldSink<'_>, card: &CardInstance) -> bool {
    let card = live_or(sink.state, card);
    let Some(from) = slot_of(sink.state, &card) else {
        return false;
    };
    if from.row != Row::Units || !acts_on_field(sink.state, &card) || !is_animated(sink.state, &card) {
        return false;
    }

    let home = home_of(sink.state, &card.id).cloned();
    let at_home = home.as_ref().is_some_and(|home| home.zone.player == from.player);
    let to: ZoneSlot = match &home {
        Some(home) if at_home => ZoneSlot {
            player: home.zone.player,
            row: home.zone.row,
            lane: home.zone.lane,
        },
        _ => {
            // The home on the other side is free again.
            if home.is_some() {
                release_home(sink.state, &card.id);
            }
            match first_entry_zone(sink.state, from.player, Row::Backrow) {
                Some(to) => to,
                None => return false,
            }
        }
    };

    // Only a card dormant in its home (its pile, B5 E21) shares it; it goes back on top.
    release_home(sink.state, &card.id);
    if !step_into_backrow(sink.state, &card, to, at_home) {
        if let Some(home) = &home
            && at_home
        {
            let zone = ZoneSlot {
                player: home.zone.player,
                row: home.zone.row,
                lane: home.zone.lane,
            };
            reserve_home(sink.state, zone, &card.id);
        }
        return false;
    }
    if let Some(returned) = find_instance_mut(sink.state, &card.id) {
        returned.position = None;
    }
    sink.events.push(GameEvent::Deanimated {
        player: from.player,
        instance_id: card.id.clone(),
        def_id: card.def_id.clone(),
        unit_lane: from.lane,
        backrow_lane: to.lane,
    });
    true
}

/// B3.1 rule 4: a card entering a backrow zone with stats (R2280000) animates at once if an Animated Field
/// Spell, or "on your turn" on its controller's turn; never face-down (rule 8). Called after the placing
/// event by §10.5 step 4 and every summon.
pub fn animate_on_entry(sink: &mut FieldSink<'_>, card: &CardInstance) -> bool {
    let card = live_or(sink.state, card);
    if is_face_down(sink.state, &card) {
        return false;
    }
    match animated_kind_of(sink.state, &card) {
        Some(AnimatedKind::AnimatedOnYourTurn) => {
            is_turn_of(sink.state, card.controller) && animate_card(sink, &card, AnimateOptions::default())
        }
        Some(AnimatedKind::Animated) if face_type_of(sink.state, &card) == CardType::FieldSpell => {
            animate_card(sink, &card, AnimateOptions::default())
        }
        _ => false,
    }
}

/// B3.1 rule 4: `player`'s "on your turn" cards with stats (R2280000) step into open unit zones, lane 1 to 5
/// (R68), pile tops only (B5 E21), face-down ones hidden (rule 8); no entry (R1062).
pub fn animate_at_turn_start(sink: &mut FieldSink<'_>, player: PlayerId) {
    for slot in slots_of(player, Row::Backrow) {
        let Some(card) = card_at(sink.state, slot).cloned() else {
            continue;
        };
        if is_face_down(sink.state, &card) {
            continue;
        }
        if animated_kind_of(sink.state, &card) != Some(AnimatedKind::AnimatedOnYourTurn) {
            continue;
        }
        step_into_units(sink, &card, AnimateOptions::default(), false);
    }
}

/// B3.1 rules 4 and 6: after every end-of-turn step (their text ran as Units), `player`'s animated "on your
/// turn" cards go home, lane 1 to 5; one that lost the keyword stays a Unit and lets its zone go.
pub fn return_at_cleanup(sink: &mut FieldSink<'_>, player: PlayerId) {
    for slot in slots_of(player, Row::Units) {
        let Some(card) = card_at(sink.state, slot).cloned() else {
            continue;
        };
        if !is_animated(sink.state, &card) {
            continue;
        }
        if animated_kind_of(sink.state, &card) != Some(AnimatedKind::AnimatedOnYourTurn) {
            release_home(sink.state, &card.id);
            continue;
        }
        return_home(sink, &card);
    }
}
