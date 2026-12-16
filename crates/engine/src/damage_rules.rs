//! Vainglorious engine I (#7772, E30): damage rules read at §4.4's steps (R7772000 to R7772003), each a static
//! flag a card writes and a read here that `damage.rs` (and its projection, R4032000) calls.
//!
//! - The half-Health hold (R7772000, VG #194): step 3, `half_hold_cap`, spent by `spend_half_hold`.
//! - The lane ward (R7772001, VG #185): an immunity `firewall::units_immune_now` reads (R4591004's).
//! - Armor against near attackers (R7772002, VG #162): step 2, `near_attack_armor`.
//! - The excess rolled right (R7772003, VG #208): step 9's `TrampleOnto::Right`, onto `unit_on_right`.
//! - Reads for scripts: `standing_named` (VG #185's hero guard), `no_enemy_unit_across` (VG #132's Armor).

use serde_json::Value;

use crate::config::{HALF_HOLD_DIVISOR, NEAR_ATTACK_LANES};
use crate::damage::{DamageFlags, acting_texts_of};
use crate::script::EngineSink;
use crate::state::{CardInstance, GameState, find_instance, find_instance_mut};
use crate::wire::{KeywordKind, PlayerId, Zone, opponent_of};

/// R7772000: the note on a Unit its hold has cut a hit on; R78's reset takes it with the rest of `memory`.
const HALF_HELD_KEY: &str = "@halfHeld";

/// R7772000: `holdsAtHalf`'s declared number (R386), the Credits each hold gains.
const HALF_HOLD_CREDITS_PARAM: &str = "credits";

/// R7772002: `nearAttackArmor`'s declared number (R386).
const NEAR_ARMOR_PARAM: &str = "nearArmor";

/// R7772000: each card acting for `player` with a half-Health hold, and the Credits it gains for each.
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

/// R7772000: whether a hold has cut a hit on this Unit since it entered the field.
pub fn half_held(unit: &CardInstance) -> bool {
    unit.memory.contains_key(HALF_HELD_KEY)
}

/// R7772000, §4.4 step 3: the most one hit may deal `unit` while a hold acts for its controller and it has not
/// been held: its Health less half its max Health, rounded down. `None` for a Unit already below half, an
/// Indestructible one (step 4 takes the hit), or with no hold.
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

/// R7772000: a hold cut a hit on `unit_id`: note it, and each hold acting for its controller gains its Credits.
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

/// R7772001: whether `ward`, a lane ward, holds now: a Unit of its controller's other than it stands in one of
/// its lanes, either row (R1081000's backrow Unit included, R3546001's GIGA in both its lanes).
fn ward_holds(state: &GameState, ward: &CardInstance) -> bool {
    crate::zones::active_units_of(state, ward.controller)
        .into_iter()
        .any(|unit| unit.id != ward.id && crate::giga::lanes_meet(unit, ward))
}

/// R7772001 (VG #185): whether `unit` is Immune to damage under a lane ward acting for its controller: one
/// that is not `unit` itself and holds (`ward_holds`).
pub fn lane_ward_immune(state: &GameState, unit: &CardInstance) -> bool {
    acting_texts_of(state, unit.controller).iter().any(|ward| {
        ward.id != unit.id
            && crate::scripts::flags_of(state, ward).lane_ward == Some(true)
            && ward_holds(state, ward)
    })
}

/// R7772002 (VG #162), §4.4 step 2: the Armor `target` has besides its keywords against this hit: its declared
/// `nearArmor` when the hit is a Unit's own attack (its Cleave's included, `DamageFlags.attacking`) from a lane
/// within `NEAR_ATTACK_LANES` of one of its own. 0 for a strike back, a Spell or a card's text.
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

/// R7772002: whether `flags` mark an attacker's own strike (R1750000).
pub fn is_attacking(flags: Option<&DamageFlags>) -> bool {
    flags.is_some_and(|flags| flags.attacking == Some(true))
}

/// R7772003 (VG #208), R1060: the acting Unit to the right of `struck`: in the next lane past its last on its
/// own side and row, unless Dormant (R1839000) or out of the source's reach (R81).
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

/// R7772001 (VG #185): how many cards of `def_id` act for `player` (face-up and standing: R1487000, R1839000),
/// for a hero guard's "while you have N or more". No `unit_view`, so a guard or `conditional_keywords` may call
/// it.
pub fn standing_named(state: &GameState, player: PlayerId, def_id: &str) -> i32 {
    acting_texts_of(state, player)
        .iter()
        .filter(|card| card.def_id == def_id)
        .count() as i32
}

/// VG #132: whether no enemy Unit stands across `card`'s lane (R3550001's `stands_across`, a GIGA in either of
/// its lanes), for `conditional_keywords`; no `unit_view` (R3560006's rule for such reads).
pub fn no_enemy_unit_across(state: &GameState, card: &CardInstance) -> bool {
    let Some(live) = find_instance(state, &card.id) else {
        return false;
    };
    !crate::zones::active_units_of(state, opponent_of(live.controller))
        .into_iter()
        .any(|enemy| crate::combat::stands_across(state, live, enemy))
}
