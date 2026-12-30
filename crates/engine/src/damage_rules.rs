//! Vainglorious engine I's damage rules (#7772, E30; R7772000 to R7772003), read at §4.4's steps.

use serde_json::Value;

use crate::config::{HALF_HOLD_DIVISOR, MULTIPLIED_STAT_CAP, NEAR_ATTACK_LANES};
use crate::damage::{DamageFlags, acting_texts_of, acting_texts_with};
use crate::script::EngineSink;
use crate::state::{CardInstance, GameState, find_instance, find_instance_mut};
use crate::wire::{GameEvent, KeywordKind, PlayerId, Zone, opponent_of};

/// R7772000; R78 clears it.
const HALF_HELD_KEY: &str = "@halfHeld";

const HALF_HOLD_CREDITS_PARAM: &str = "credits";

const NEAR_ARMOR_PARAM: &str = "nearArmor";

/// R7772000: each acting hold's Credits.
fn half_holders(state: &GameState, player: PlayerId) -> Vec<i32> {
    acting_texts_with(state, player, crate::texts::Feature::holds_at_half)
        .into_iter()
        .filter_map(|card| {
            let credits = crate::scripts::flags_of(state, card).holds_at_half?;
            Some(crate::params::declared_or(
                state,
                card,
                HALF_HOLD_CREDITS_PARAM,
                credits,
            ))
        })
        .collect()
}

/// R7772000: a hold has cut a hit on it.
pub fn half_held(unit: &CardInstance) -> bool {
    unit.memory.contains_key(HALF_HELD_KEY)
}

/// R7772000, §4.4 step 3: its Health less half its max, while a hold acts and it is unheld.
pub fn half_hold_cap(state: &GameState, unit: &CardInstance) -> Option<i32> {
    if half_held(unit) || half_holders(state, unit.controller).is_empty() {
        return None;
    }
    let view = crate::layers::unit_view(state, unit);
    if crate::wire::has_keyword(&view.keywords, KeywordKind::Indestructible) {
        return None;
    }
    let half = view.max_health / HALF_HOLD_DIVISOR;
    (view.health >= half).then_some(view.health - half)
}

/// R7772000: note the hold; each hold gains its Credits.
pub(crate) fn spend_half_hold(sink: &mut EngineSink<'_>, unit_id: &str) {
    let Some(card) = find_instance_mut(sink.state, unit_id) else {
        return;
    };
    card.memory.insert(HALF_HELD_KEY.to_string(), Value::Bool(true));
    let controller = card.controller;
    for credits in half_holders(sink.state, controller) {
        if credits > 0 {
            crate::resources::add_market_credits(sink, controller, credits);
        }
    }
}

/// R9663010: the declared multiple of a `takesFriendlyDamage` card.
const FRIENDLY_DAMAGE_MULTIPLE_PARAM: &str = "multiple";

/// R9663010, §4.4 step 4: the first card in board order (R68) that takes the damage `unit` would take: never
/// `unit` itself, nor one killed and not yet collected (R42).
pub fn friendly_damage_taker<'a>(state: &'a GameState, unit: &CardInstance) -> Option<&'a CardInstance> {
    acting_texts_with(
        state,
        unit.controller,
        crate::texts::Feature::takes_friendly_damage,
    )
    .into_iter()
    .find(|card| {
        card.id != unit.id
            && crate::scripts::flags_of(state, card)
                .takes_friendly_damage
                .is_some()
            && !crate::damage::already_killed(state, card)
    })
}

/// R9663010: `taker_id` gains its multiple of the `prevented` damage as Attack and Health, for good (§10.4
/// layer 4), each shown stat no higher than `MULTIPLIED_STAT_CAP` (R9966009).
pub(crate) fn gain_prevented(sink: &mut EngineSink<'_>, taker_id: &str, prevented: i32) {
    let Some(taker) = find_instance(sink.state, taker_id) else {
        return;
    };
    let flags = crate::scripts::flags_of(sink.state, taker);
    let Some(times) = flags.takes_friendly_damage else {
        return;
    };
    let times = crate::params::declared_or(sink.state, taker, FRIENDLY_DAMAGE_MULTIPLE_PARAM, times);
    let gain = prevented.saturating_mul(times.max(0));
    let (attack, health) = if flags.gains_past_stat_cap == Some(true) {
        (gain, gain)
    } else {
        let now = crate::layers::unit_view(sink.state, taker);
        let left = |stat: i32| gain.min(MULTIPLIED_STAT_CAP - stat).max(0);
        (left(now.attack), left(now.max_health))
    };
    if attack <= 0 && health <= 0 {
        return;
    }
    // Its own ability's gain, not the hitting card's (R8517000).
    #[cfg(feature = "testkit")]
    let judge = taker.clone();
    let frame = crate::causes::open_card(sink, Some(taker_id.to_string()), None);
    #[cfg(feature = "testkit")]
    let run_from = crate::testkit::seams::open_span(sink);
    if let Some(live) = find_instance_mut(sink.state, taker_id) {
        live.buffs.attack = live.buffs.attack.saturating_add(attack);
        live.buffs.health = live.buffs.health.saturating_add(health);
    }
    sink.events.push(GameEvent::Buffed {
        instance_id: taker_id.to_string(),
        attack,
        health,
    });
    #[cfg(feature = "testkit")]
    crate::testkit::seams::close_source_span(sink, run_from, Some(&judge));
    crate::causes::close(sink, frame);
}

/// R7772001, R9131017: another friendly Unit stands in one of its lanes.
pub fn shares_lane_with_ally(state: &GameState, ward: &CardInstance) -> bool {
    crate::zones::active_units_of(state, ward.controller)
        .into_iter()
        .any(|unit| unit.id != ward.id && crate::giga::lanes_meet(unit, ward))
}

/// R7772001: Immune under another card's held lane ward.
pub fn lane_ward_immune(state: &GameState, unit: &CardInstance) -> bool {
    acting_texts_with(state, unit.controller, crate::texts::Feature::lane_ward)
        .iter()
        .any(|ward| {
            ward.id != unit.id
                && crate::scripts::flags_of(state, ward).lane_ward == Some(true)
                && shares_lane_with_ally(state, ward)
        })
}

/// R7772002, §4.4 step 2: `nearArmor` against an attacker's own strike from a near lane.
pub fn near_attack_armor(
    state: &GameState,
    target: &CardInstance,
    source: Option<&CardInstance>,
    attacking: bool,
) -> i32 {
    let Some(source) = source.filter(|_| attacking) else {
        return 0;
    };
    let Some(armor) = crate::scripts::flags_of(state, target).near_attack_armor else {
        return 0;
    };
    let theirs = crate::giga::lanes_of(source);
    let near = crate::giga::lanes_of(target)
        .iter()
        .any(|lane| theirs.iter().any(|from| (from - lane).abs() <= NEAR_ATTACK_LANES));
    if !near {
        return 0;
    }
    crate::params::declared_or(state, target, NEAR_ARMOR_PARAM, armor).max(0)
}

/// R1750000: an attacker's own strike.
pub fn is_attacking(flags: Option<&DamageFlags>) -> bool {
    flags.is_some_and(|flags| flags.attacking == Some(true))
}

/// R7772003, R1060: the reachable acting Unit in the next lane of its side and row.
pub fn unit_on_right(
    state: &GameState,
    struck: &CardInstance,
    source: Option<&CardInstance>,
) -> Option<CardInstance> {
    let Zone::Field { player, row, .. } = struck.zone else {
        return None;
    };
    let last = crate::giga::lanes_of(struck).into_iter().max()?;
    let slot = crate::zones::ZoneSlot {
        player,
        row,
        lane: last + 1,
    };
    let neighbour = crate::giga::occupant_at(state, slot)?;
    (neighbour.id != struck.id
        && crate::zones::is_adjacent_card(state, struck, neighbour)
        && crate::zones::acts_on_field(state, neighbour)
        && !crate::slumber::is_slumbering(neighbour)
        && !crate::restrictions::spell_cannot_reach(state, source, neighbour))
    .then(|| neighbour.clone())
}

/// R7772001: acting cards of `def_id`; no `unit_view`.
pub fn standing_named(state: &GameState, player: PlayerId, def_id: &str) -> i32 {
    acting_texts_of(state, player)
        .iter()
        .filter(|card| crate::catalog::is_card(&card.def_id, def_id))
        .count() as i32
}

/// VG #132: no enemy Unit across (R3550001); no `unit_view`.
pub fn no_enemy_unit_across(state: &GameState, card: &CardInstance) -> bool {
    let Some(live) = find_instance(state, &card.id) else {
        return false;
    };
    !crate::zones::active_units_of(state, opponent_of(live.controller))
        .into_iter()
        .any(|enemy| crate::combat::stands_across(state, live, enemy))
}
