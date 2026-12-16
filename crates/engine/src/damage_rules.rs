//! Vainglorious engine I's damage rules (#7772, E30; R7772000 to R7772003), static flags `damage.rs` and its
//! projection (R4032000) read at §4.4's steps: VG #194's half-Health hold, #185's lane ward (R4591004's
//! immunity), #162's near Armor, #208's excess rolled right, and #132's Armor read.

use serde_json::Value;

use crate::config::{HALF_HOLD_DIVISOR, NEAR_ATTACK_LANES};
use crate::damage::{DamageFlags, acting_texts_of};
use crate::script::EngineSink;
use crate::state::{CardInstance, GameState, find_instance, find_instance_mut};
use crate::wire::{KeywordKind, PlayerId, Zone, opponent_of};

/// R7772000: marks a Unit a hold has cut a hit on; R78's reset clears it.
const HALF_HELD_KEY: &str = "@halfHeld";

/// R7772000: `holdsAtHalf`'s declared Credits (R386).
const HALF_HOLD_CREDITS_PARAM: &str = "credits";

/// R7772002: `nearAttackArmor`'s declared number (R386).
const NEAR_ARMOR_PARAM: &str = "nearArmor";

/// R7772000: `player`'s acting half-Health holds and their Credits.
fn half_holders(state: &GameState, player: PlayerId) -> Vec<(CardInstance, i32)> {
    acting_texts_of(state, player)
        .into_iter()
        .filter_map(|card| {
            let credits = crate::scripts::flags_of(state, &card).holds_at_half?;
            let credits = crate::params::declared_or(state, &card, HALF_HOLD_CREDITS_PARAM, credits);
            Some((card, credits))
        })
        .collect()
}

/// R7772000: whether a hold has cut a hit on this Unit.
pub fn half_held(unit: &CardInstance) -> bool {
    unit.memory.contains_key(HALF_HELD_KEY)
}

/// R7772000, §4.4 step 3: the most one hit may deal an unheld `unit` under a hold: Health less half max Health.
/// `None` below half, Indestructible (step 4's), or with no hold.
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

/// R7772000: note the cut hit on `unit_id`; each hold gains its Credits.
pub(crate) fn spend_half_hold(sink: &mut EngineSink<'_>, unit_id: &str) {
    let Some(card) = find_instance_mut(sink.state, unit_id) else {
        return;
    };
    card.memory.insert(HALF_HELD_KEY.to_string(), Value::Bool(true));
    let controller = card.controller;
    for (_, credits) in half_holders(sink.state, controller) {
        if credits > 0 {
            crate::resources::add_market_credits(sink, controller, credits);
        }
    }
}

/// R7772001: whether another ally Unit stands in `ward`'s lanes, either row (R1081000, R3546001's GIGA).
fn ward_holds(state: &GameState, ward: &CardInstance) -> bool {
    crate::zones::active_units_of(state, ward.controller)
        .into_iter()
        .any(|unit| unit.id != ward.id && crate::giga::lanes_meet(unit, ward))
}

/// R7772001 (VG #185): whether another ally lane ward that holds makes `unit` Immune to damage.
pub fn lane_ward_immune(state: &GameState, unit: &CardInstance) -> bool {
    acting_texts_of(state, unit.controller).iter().any(|ward| {
        ward.id != unit.id
            && crate::scripts::flags_of(state, ward).lane_ward == Some(true)
            && ward_holds(state, ward)
    })
}

/// R7772002 (VG #162), §4.4 step 2: `target`'s `nearArmor` against an attack (Cleave included) from within
/// `NEAR_ATTACK_LANES` of its lanes; else 0.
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

/// R7772002: whether `flags` mark an attack (R1750000).
pub fn is_attacking(flags: Option<&DamageFlags>) -> bool {
    flags.is_some_and(|flags| flags.attacking == Some(true))
}

/// R7772003 (VG #208), R1060: the acting Unit right of `struck`, unless Dormant (R1839000) or out of reach (R81).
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

/// R7772001 (VG #185): how many cards of `def_id` act for `player` (R1487000, R1839000); no `unit_view`.
pub fn standing_named(state: &GameState, player: PlayerId, def_id: &str) -> i32 {
    acting_texts_of(state, player)
        .iter()
        .filter(|card| card.def_id == def_id)
        .count() as i32
}

/// VG #132: whether no enemy Unit stands across `card` (R3550001); no `unit_view` (R3560006).
pub fn no_enemy_unit_across(state: &GameState, card: &CardInstance) -> bool {
    let Some(live) = find_instance(state, &card.id) else {
        return false;
    };
    !crate::zones::active_units_of(state, opponent_of(live.controller))
        .into_iter()
        .any(|enemy| crate::combat::stands_across(state, live, enemy))
}
