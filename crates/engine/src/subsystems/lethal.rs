//! A declared attack's projected damage to the defending hero, for My Pawn's trap window (SPEC §4.2 step 4,
//! BUILD M3-T7, R44: after Armor and the cap, Trample excess included, ≥ health), read through §4.4's
//! readers, never the state; `damage::project_hit` (R4032000) spends a pool once across one attack's hits.

use crate::combat::AttackTarget;
use crate::damage::{DamageTarget, ProjectedPools, project_hit};
use crate::layers::unit_view;
use crate::state::{CardInstance, GameState};
use crate::wire::{KeywordKind, PlayerId, has_keyword, opponent_of};

/// The hero a hit reaches: itself, or through Trample its controller's (§4.4 step 9).
pub fn defending_hero(target: &AttackTarget) -> PlayerId {
    match target {
        DamageTarget::Hero { player } => *player,
        DamageTarget::Unit { instance } => instance.controller,
    }
}

/// §4.4 on a hero: Armor (step 2, backrow grants too, #84, R124) unless `pierce` (R346), the cap (step 3),
/// the zero rule (R63). Sourceless and pool-blind, for the AI's Burn or Toxic ticks (R3822000); attacks use
/// `damage::project_hit` (R4032000).
pub fn projected_hero_damage(state: &GameState, player: PlayerId, amount: i32, pierce: bool) -> i32 {
    // B5 E6: the pipeline's own steps 2 and 3, divisors included.
    crate::damage::hero_hit_amount(state, player, amount, pierce)
}

/// R5228000: the next of several hits, through the Armor earlier ones `worn` (R5183000); the AI's Taunt walk.
pub fn projected_hero_damage_worn(
    state: &GameState,
    player: PlayerId,
    amount: i32,
    pierce: bool,
    worn: &mut i32,
) -> i32 {
    crate::damage::hero_hit_wearing(state, player, amount, pierce, worn)
}

/// §4.4 steps 5 and 9: what a hit deals `unit` and Tramples to its hero, past steps 1 to 4
/// (`damage::project_hit`, R4032000). R176: Cleave's (step 10) count, per R63 and R44.
fn hit_and_excess(
    state: &GameState,
    source: &CardInstance,
    unit: &CardInstance,
    amount: i32,
    pools: &mut ProjectedPools,
) -> (i32, i32) {
    let target = DamageTarget::Unit {
        instance: unit.clone(),
    };
    // R7772002: an attacker's hit and Cleave, as combat deals them.
    let after = crate::damage::project_strike_uncovered(state, source, &target, amount, pools);
    // R9663010: a friendly taker prevents the Unit's part alone.
    let landing = |dealt: i32| crate::damage::covered(state, &target, dealt);
    if after <= 0 || !has_keyword(&unit_view(state, source).keywords, KeywordKind::Trample) {
        return (landing(after), 0);
    }
    let health = unit_view(state, unit).health.max(0);
    if after <= health {
        return (landing(after), 0);
    }
    // Step 5: the excess goes on (step 9, R63).
    (landing(health), after - health)
}

/// One struck unit: its hit and Trample excess (§4.4 step 9).
pub(crate) struct StruckUnit {
    pub unit: CardInstance,
    pub dealt: i32,
    pub onto_hero: i32,
}

/// R4290000: the units struck, in `combat::strike`'s order: the blow at the lane's multiplier, then Cleave's
/// bare (§4.4 step 10), spending pools so (R4032000).
pub(crate) fn struck_units(
    state: &GameState,
    attacker: &CardInstance,
    defender: &CardInstance,
    attack: i32,
    pools: &mut ProjectedPools,
) -> Vec<StruckUnit> {
    // R5865217: a first-attack rider raises the main hit alone, as in `combat::strike`.
    let rider = attacker.attack_rider.as_ref().and_then(|rider| rider.damage);
    let hit = attack * crate::combat::lane_multiplier_for(state, attacker, defender) + rider.unwrap_or(0);
    let on_hero = DamageTarget::Hero {
        player: defender.controller,
    };
    crate::query::cleave_struck(state, attacker, defender)
        .into_iter()
        .map(|unit| {
            let amount = if unit.id == defender.id { hit } else { attack };
            let (dealt, excess) = hit_and_excess(state, attacker, &unit, amount, pools);
            let onto_hero = project_hit(state, Some(attacker), &on_hero, excess, pools);
            StruckUnit {
                unit,
                dealt,
                onto_hero,
            }
        })
        .collect()
}

/// The damage a declared, legal attack would deal the defending hero (R44; §4.2 steps 1 to 3).
pub fn projected_damage(state: &GameState, attacker: &CardInstance, target: &AttackTarget) -> i32 {
    projected_damage_with(state, attacker, target, &mut ProjectedPools::default())
}

/// Past what `pools` soaked (R4032000), for the forecast's lethal sum.
pub(crate) fn projected_damage_with(
    state: &GameState,
    attacker: &CardInstance,
    target: &AttackTarget,
    pools: &mut ProjectedPools,
) -> i32 {
    // MD-D4, R1120: a combat-only bonus at a Unit target, read as the combat does.
    let ramp = crate::items::next_ramp_bonus(state, attacker);
    let attack = match target {
        DamageTarget::Hero { .. } => unit_view(state, attacker).attack + ramp,
        DamageTarget::Unit { instance } => {
            unit_view(state, attacker).attack
                + ramp
                + crate::combat::attack_mod_for(state, attacker, instance).attack
        }
    };
    let attack = attack + crate::damage::strike_raise(state, attacker, attack);
    let hero = defending_hero(target);
    let on_hero = DamageTarget::Hero { player: hero };
    let defender = match target {
        // R3554008, R4221003: the blow, then the sweep's hits, each with its excess.
        DamageTarget::Hero { .. } => {
            let blow = project_hit(state, Some(attacker), target, attack, pools);
            let swept = swept_units(state, attacker, None, attack, &[], &on_hero, pools);
            return blow + swept.iter().map(|unit| unit.onto_hero).sum::<i32>();
        }
        DamageTarget::Unit { instance } => instance,
    };
    // R176, §4.3 step 1: felled by First Strike, nothing dealt, Cleave included. R783000: Ranged takes no
    // strike back from non-Ranged.
    if crate::combat::takes_strike_back(state, attacker, defender)
        && falls_to_first_strike(
            state,
            attacker,
            defender,
            crate::combat::strike_back_multiplier_for(state, defender, attacker),
        )
    {
        return 0;
    }
    // One instance per hit (§4.4), in `combat::strike`'s order, the sweep's last (R3554008, R4221003), pools
    // soaking the first (R4032000).
    let struck = struck_units(state, attacker, defender, attack, pools);
    let swept = swept_units(state, attacker, Some(defender), attack, &struck, &on_hero, pools);
    struck.iter().chain(&swept).map(|unit| unit.onto_hero).sum()
}

/// R3554008, R4221003: the sweep's hits (`combat::sweep`) after `before`: each weighed enemy Unit but
/// `struck` takes `attack` times its weight, Trample excess to the hero (§4.4 step 9, R176). R4290001: read
/// as earlier hits left it.
pub(crate) fn swept_units(
    state: &GameState,
    attacker: &CardInstance,
    struck: Option<&CardInstance>,
    attack: i32,
    before: &[StruckUnit],
    on_hero: &DamageTarget,
    pools: &mut ProjectedPools,
) -> Vec<StruckUnit> {
    if crate::scripts::flags_of(state, attacker).sweep_lane.is_none() {
        return Vec::new();
    }
    let mut swept = Vec::new();
    for unit in crate::zones::active_units_of(state, opponent_of(attacker.controller)) {
        if struck.is_some_and(|struck| struck.id == unit.id) {
            continue;
        }
        let Some(weight) = crate::combat::sweep_weight(state, attacker, unit) else {
            continue;
        };
        let mut now = unit.clone();
        if let Some(earlier) = before.iter().find(|earlier| earlier.unit.id == unit.id) {
            // Step 1 spends a Divine Shield; step 5 keeps damage.
            if attack > 0 && has_keyword(&unit_view(state, unit).keywords, KeywordKind::DivineShield) {
                now.divine_shield_spent = Some(true);
            }
            now.damage += earlier.dealt;
        }
        let (dealt, excess) = hit_and_excess(state, attacker, &now, attack * weight, pools);
        let onto_hero = project_hit(state, Some(attacker), on_hero, excess, pools);
        swept.push(StruckUnit {
            unit: unit.clone(),
            dealt,
            onto_hero,
        });
    }
    swept
}

/// §4.3 step 1 and R93, projected: whether a First Strike defender fells an attacker without it before its
/// hit, through §4.4's `damage::project_hit` with the attacker's cap (R2179005) and pool (R4032000);
/// Poisonous (step 7) or exiling damage needs any (R1124, R4823000). `multiplier`:
/// `combat::strike_back_multiplier_for` (R4156000), or `combat::lane_multiplier_for` with sides swapped
/// (`strike_back_heal`).
pub(crate) fn falls_to_first_strike(
    state: &GameState,
    attacker: &CardInstance,
    defender: &CardInstance,
    multiplier: i32,
) -> bool {
    // R10343021: its front takes the blow.
    if crate::zones::is_rear(state, attacker) {
        return false;
    }
    let mine = unit_view(state, attacker);
    let theirs = unit_view(state, defender);
    if !has_keyword(&theirs.keywords, KeywordKind::FirstStrike)
        || has_keyword(&mine.keywords, KeywordKind::FirstStrike)
    {
        return false;
    }
    let theirs_attack = theirs.attack * multiplier;
    if theirs_attack <= 0 {
        return false;
    }
    let on_attacker = DamageTarget::Unit {
        instance: attacker.clone(),
    };
    // Step 3: the attacker's own cap (R2179005).
    let dealt = project_hit(
        state,
        Some(defender),
        &on_attacker,
        theirs_attack,
        &mut ProjectedPools::default(),
    );
    if dealt <= 0 {
        return false;
    }
    // Step 7: Poisonous or exiling damage fells it first (R1124, R4823000); R5236010: so does any Health loss
    // when Fragile.
    if has_keyword(&theirs.keywords, KeywordKind::Poisonous)
        || has_keyword(&mine.keywords, KeywordKind::Fragile)
        || crate::query::exiles_on_damage(state, defender)
    {
        return true;
    }
    dealt >= mine.health
}

/// §4.3, §4.4 step 8: the defender's Lifesteal strike back heal to the Trample hero; none for a hero target,
/// a defender removed first (§4.3 step 1, R4823000), Ranged (R783000) or a stopped hit (R4032000). It never
/// tramples (R1750000 over R176).
fn strike_back_heal(state: &GameState, attacker: &CardInstance, target: &AttackTarget) -> i32 {
    let defender = match target {
        DamageTarget::Unit { instance } => instance,
        DamageTarget::Hero { .. } => return 0,
    };
    // R783000: no strike back, nothing to heal.
    if !crate::combat::takes_strike_back(state, attacker, defender) {
        return 0;
    }
    let theirs = unit_view(state, defender);
    if !has_keyword(&theirs.keywords, KeywordKind::Lifesteal) || theirs.attack <= 0 {
        return 0;
    }
    if falls_to_first_strike(
        state,
        defender,
        attacker,
        crate::combat::lane_multiplier_for(state, attacker, defender),
    ) {
        return 0;
    }
    let on_attacker = DamageTarget::Unit {
        instance: attacker.clone(),
    };
    // R4156000: lane strike multiplies the strike back.
    let strike_back = theirs.attack * crate::combat::strike_back_multiplier_for(state, defender, attacker);
    project_hit(
        state,
        Some(defender),
        &on_attacker,
        strike_back,
        &mut ProjectedPools::default(),
    )
}

/// R44: against §4.5 step 2's health, net of the Lifesteal strike back (R176). #936 B17: a Duos hero needs HP
/// and team pool gone. R1168003: a First Strike heal lands first, filling a spent pool only to its cap (B14).
pub fn is_lethal(state: &GameState, attacker: &CardInstance, target: &AttackTarget) -> bool {
    let hero = defending_hero(target);
    let mut heal = strike_back_heal(state, attacker, target);
    if heals_first(state, attacker, target) {
        heal = crate::duos_life::hero_heal_room(state, hero, heal);
    }
    let net = projected_damage(state, attacker, target) - heal;
    // R2201000: a hero that cannot lose.
    crate::state::can_lose(state, hero) && net >= crate::duos_life::effective_life(state, hero)
}

/// §4.3 step 1: First Strike against none heals first.
fn heals_first(state: &GameState, attacker: &CardInstance, target: &AttackTarget) -> bool {
    let DamageTarget::Unit { instance: defender } = target else {
        return false;
    };
    has_keyword(&unit_view(state, defender).keywords, KeywordKind::FirstStrike)
        && !has_keyword(&unit_view(state, attacker).keywords, KeywordKind::FirstStrike)
}
