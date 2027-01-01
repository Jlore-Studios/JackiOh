//! The moves the search considers, in its order: `legal_actions` (never one the reducer refuses) less R84's
//! skips (R188: no concede, draw offer or answer), the mulligan (`decide`'s) and the held-back plays
//! (R4783040, R5691020, R5691021).

use indexmap::{IndexMap, IndexSet};
use jackioh_engine::Feature;
use jackioh_engine::afflictions::{Affliction, Riders};
use jackioh_engine::config::RANDOM_ATTACK_TARGET;
use jackioh_engine::damage::strike_raise;
use jackioh_engine::damage_rules::friendly_damage_taker;
use jackioh_engine::effects::PLAGUE_PLACEMENT_HOOK;
use jackioh_engine::items::next_ramp_bonus;
use jackioh_engine::scripts::flags_of;
use jackioh_engine::{
    ActionBody, ActionType, AttackTarget, AuraTable, CardInstance, CardType, ConditionZone, CostOptions,
    FengShuiOutcome, GameState, Keyword, KeywordKind, PlayerId, Position, Row, Selection, SetAs, TurnLog,
    UnitView, ZoneChoice, ZoneName, ZoneSlot, acting_units_of, acting_with_flag, adjacent, attack_mod_for,
    attack_restriction, beneath_at, canonical, card_at, card_keywords, card_type_of_face, carried_at,
    cleave_struck_in, condition_active, converts_to, damage_pool_of, effective_cost, effective_life,
    find_def, find_instance, find_instance_mut, half_of_lane, has_keyword, identity_of, is_locked,
    lane_multiplier_for, legal_actions, midlane_lanes_of, occupant_at, pays_credits_like_a_resource,
    permanents_beside, position_after_switch, riders_of, row_size, slot_of, strike_back_multiplier_for,
    subsystems, unit_damage_cap, unit_view, units_on_field_of,
};
use serde_json::Value;

use crate::config::{
    AI_EVAL, AI_FREE_ACTIVATES_PER_TURN, AI_HELD_UNSUPPORTED, AI_HELD_WHILE_DOOMED, AI_LAST_RESORT,
    AI_LAST_RESORT_DIRE_LIFE, AI_LAST_RESORT_REFILLED, AI_PLAYED_ACROSS, AI_PLAYS_PER_TURN,
    AI_SAME_CARD_PLAYS_PER_TURN, AI_SEARCH,
};
use crate::crits::{StrikeRead, crit_strike, strike_pierces_in};
use crate::evaluate::{
    Prices, afflicted_before_swing, animating_attackers, can_swing, crumbles_before_swing, dead_in_hand,
    deft_in_defense, exiles_what_it_damages, face_threat, feng_shui_acts, feng_shui_verdict, kept_sick_bars,
    lane_hook_read, plague_bomb_on_field,
};
use crate::jlards::{JLARDS_ROOT_BUYS, JLARDS_STEP_BUYS, ranked_buys};
use crate::lethal::ready_gap;
use crate::reply::{face_value, fight, trade_value};

/// Canonical JSON of an action body (keys sorted, SURFACE §5.2), for equality across determinizations.
pub fn action_key(action: &ActionBody) -> String {
    canonical(&serde_json::to_value(action).unwrap_or(Value::Null))
}

/// The play with its lane blanked, grouping plays that differ only in where they land.
fn zone_group_key(play: &ActionBody) -> ActionBody {
    match play {
        ActionBody::Play { zone: Some(zone), .. } => {
            let mut blanked = play.clone();
            if let ActionBody::Play {
                zone: blanked_zone, ..
            } = &mut blanked
            {
                // R5238002: a play onto the other side is its own group.
                *blanked_zone = Some(ZoneChoice {
                    row: zone.row,
                    lane: -1,
                    player: zone.player,
                    // R10742011: as is each way in.
                    place: zone.place,
                });
            }
            blanked
        }
        _ => play.clone(),
    }
}

/// The zone a play names; none for an Equip play, which fuses where it lands (R1086).
fn play_zone(action: &ActionBody) -> Option<&ZoneChoice> {
    match action {
        ActionBody::Play {
            zone: Some(zone),
            equip,
            ..
        } if *equip != Some(true) => Some(zone),
        _ => None,
    }
}

/// One zone of a placement: `|` past the edge, else the id a lane read meets (`occupant_at`, R3546001,
/// R4799001; `-` if none), a carrier's Unit (R446), the count beneath (R13, R447), `L` if Locked; all
/// seat-readable (R185).
fn zone_part(state: &GameState, slot: ZoneSlot) -> String {
    if slot.lane < 1 || slot.lane > row_size(slot.row) {
        return "|".to_string();
    }
    format!(
        "{}{}:{}{}",
        occupant_at(state, slot).map_or("-", |card| card.id.as_str()),
        carried_at(state, slot).map_or(String::new(), |unit| format!("+{}", unit.id)),
        beneath_at(state, slot).len(),
        if is_locked(state, slot) { "L" } else { "" },
    )
}

/// What a lane means to a play: its half of a slashed board (R3554003, R4799001), the seat's zones
/// beside it (or the edge) and the lane's four zones (§3.1). Same key, same placement.
fn placement_key(state: &GameState, seat: PlayerId, zone: &ZoneChoice) -> String {
    // R5238002: a zone on the other side is read from that side.
    let seat = zone.player.unwrap_or(seat);
    let other_row = if zone.row == Row::Units {
        Row::Backrow
    } else {
        Row::Units
    };
    let enemy = seat.opponent();
    let zones = [
        (seat, zone.row, zone.lane - 1),
        (seat, zone.row, zone.lane + 1),
        (seat, zone.row, zone.lane),
        (seat, other_row, zone.lane),
        (enemy, Row::Units, zone.lane),
        (enemy, Row::Backrow, zone.lane),
    ]
    .into_iter()
    .map(|(player, row, lane)| zone_part(state, ZoneSlot { player, row, lane }))
    .collect::<Vec<_>>()
    .join("/");
    format!("{:?}/{zones}", half_of_lane(state, zone.lane))
}

/// R10126001: each action's `lane_hook_read`, 0 for all but a hand card's play into the seat's backrow; `None`
/// when `prices` names no lane.
fn lane_reads(
    state: &GameState,
    seat: PlayerId,
    actions: &[ActionBody],
    prices: &Prices,
) -> Option<Vec<f64>> {
    prices
        .turn_hooks
        .iter()
        .any(|entry| entry.lane.is_some())
        .then(|| {
            actions
                .iter()
                .map(|action| {
                    let (ActionBody::Play { instance_id, .. }, Some(zone)) = (action, play_zone(action))
                    else {
                        return 0.0;
                    };
                    if zone.row != Row::Backrow || zone.player.is_some_and(|player| player != seat) {
                        return 0.0;
                    }
                    state.players[seat]
                        .hand
                        .iter()
                        .find(|card| card.id == *instance_id)
                        .map_or(0.0, |card| lane_hook_read(prices, card, zone.lane))
                })
                .collect()
        })
}

/// R10126001: `actions` with each play's lanes sorted among their own places by `reads`, best first and ties as
/// they came; and the reads so sorted.
fn best_lanes_first(actions: &[ActionBody], reads: &[f64]) -> (Vec<ActionBody>, Vec<f64>) {
    let mut groups: IndexMap<ActionBody, Vec<usize>> = IndexMap::new();
    for (index, action) in actions.iter().enumerate() {
        if play_zone(action).is_some() {
            groups.entry(zone_group_key(action)).or_default().push(index);
        }
    }
    let mut order: Vec<usize> = (0..actions.len()).collect();
    for places in groups.values() {
        let mut ranked = places.clone();
        ranked.sort_by(|a, b| reads[*b].total_cmp(&reads[*a]));
        for (place, index) in places.iter().zip(ranked) {
            order[*place] = index;
        }
    }
    order.iter().map(|at| (actions[*at].clone(), reads[*at])).unzip()
}

/// Per otherwise-identical play, one lane per placement (`placement_key`), the midlane's first (a Cry may
/// read it: R685, C #22 Mid Runner, TG #5 Midlane Menace; R2203001) else the first, up to `cap` (`None`:
/// all, the root's). R10126001: a card whose turn hook `prices` by lane is tried in its best lane first, and
/// two lanes it reads differently are two placements.
fn collapse_zones(
    state: &GameState,
    seat: PlayerId,
    actions: &[ActionBody],
    cap: Option<usize>,
    prices: &Prices,
) -> Vec<ActionBody> {
    let ranked = lane_reads(state, seat, actions, prices).map(|reads| best_lanes_first(actions, &reads));
    let (actions, reads): (&[ActionBody], &[f64]) = match &ranked {
        Some((actions, reads)) => (actions, reads),
        None => (actions, &[]),
    };
    let read_of = |index: usize| reads.get(index).map_or(0, |read| read.to_bits());
    let midlane = midlane_lanes_of(state, seat);
    let mut chosen: IndexMap<(ActionBody, String, u64), usize> = IndexMap::new();
    for (index, action) in actions.iter().enumerate() {
        let Some(zone) = play_zone(action) else {
            continue;
        };
        let key = (
            zone_group_key(action),
            placement_key(state, seat, zone),
            read_of(index),
        );
        let in_midlane =
            |index: usize| play_zone(&actions[index]).is_some_and(|zone| midlane.contains(&zone.lane));
        match chosen.get(&key) {
            Some(&kept) if in_midlane(kept) || !in_midlane(index) => {}
            _ => {
                chosen.insert(key, index);
            }
        }
    }
    let mut kept: IndexMap<ActionBody, usize> = IndexMap::new();
    actions
        .iter()
        .enumerate()
        .filter(|(index, action)| {
            let Some(zone) = play_zone(action) else {
                return true;
            };
            let group = zone_group_key(action);
            let key = (group.clone(), placement_key(state, seat, zone), read_of(*index));
            if chosen.get(&key) != Some(index) {
                return false;
            }
            let placements = kept.entry(group).or_default();
            if cap.is_some_and(|cap| *placements >= cap) {
                return false;
            }
            *placements += 1;
            true
        })
        .map(|(_, action)| action.clone())
        .collect()
}

/// A combat's two strikes before either lands (R94), as `resolve_combat` reads them: attack plus the
/// combat-only bonus (R1120) and the ramp's rise (R8286000) times the lane multiplier (R1283); the
/// defender's times its lane strike alone (R4156000). R9320000: each is raised by Spell Damage for a card
/// Affected by it (R5865945, `strike_raise`).
pub(crate) struct Exchange {
    /// The attacker's strike, before §4.4.
    pub hit: i32,
    /// Poisonous by the attacker's own keyword or the bonus's (R1120).
    pub poisonous: bool,
    /// The defender's strike back, before §4.4.
    pub strike_back: i32,
    /// The Cleave splash: attack plus bonus and ramp, unmultiplied, raised on its own (R7619006), as in the engine's `strike`.
    pub splash: i32,
    /// The splash before its raise, which a sweep's hit takes only after its weight.
    pub swept: i32,
    /// R9321000: the rider and crit `hit`, `splash` and `swept` already count.
    pub strike: StrikeRead,
}

/// `critted` prices the outcome where the attacker's chance crit lands (R5865609).
pub(crate) fn exchange(
    state: &GameState,
    attacker: &CardInstance,
    a: &UnitView,
    defender: &CardInstance,
    t: &UnitView,
    critted: bool,
) -> Exchange {
    let bonus = attack_mod_for(state, attacker, defender);
    // R8286000: off its turn, `exertion` still holds last turn's attacks.
    let ramp = if state.active == attacker.controller {
        next_ramp_bonus(state, attacker)
    } else {
        0
    };
    let attack = a.attack + bonus.attack + ramp;
    // R5865500: each strike a sure crit doubles; a chance crit counts only when `critted`. R5865608: a pending
    // rider adds its damage, then doubles the hit when it crits.
    let strike = StrikeRead::of(state, attacker, &a.keywords, critted);
    let hit = attack * lane_multiplier_for(state, attacker, defender);
    let hit = strike.main(hit + strike_raise(state, attacker, hit));
    let strike_back = t.attack * strike_back_multiplier_for(state, defender, attacker);
    let strike_back = strike_back + strike_raise(state, defender, strike_back);
    let splash = attack + strike_raise(state, attacker, attack);
    // R5237010: a hit from a tag its target is immune to deals nothing (FvH #100.2 Human Golem, Immune to
    // Felinors), as the engine's `damage` and the combat forecast read it.
    let reaches = |from: &CardInstance, to: &CardInstance| {
        !jackioh_engine::restrictions::tag_cannot_reach(state, Some(from), to)
    };
    let (hit, strike_back) = (
        if reaches(attacker, defender) { hit } else { 0 },
        if reaches(defender, attacker) {
            strike_back
        } else {
            0
        },
    );
    Exchange {
        hit,
        poisonous: bonus.poisonous || has_keyword(&a.keywords, KeywordKind::Poisonous),
        strike_back: crit_strike(state, defender, strike_back),
        splash: strike.other(splash),
        swept: strike.other(attack),
        strike,
    }
}

/// One side of a §4.4 blow, read through the layers. `converts`, `pool` and `riders` are read only with
/// `AI_EVAL.pool_and_conversion_read` (`riders` with `damage_rider_read` too), else none or 0.
pub(crate) struct Side {
    pub(crate) view: UnitView,
    pub(crate) shield: bool,
    pub(crate) indestructible: bool,
    pub(crate) first_strike: bool,
    pub(crate) poisonous: bool,
    /// R5236010: any damage lowering its Health destroys it, as Poisonous would.
    pub(crate) fragile: bool,
    /// R346: its hits skip §4.4 step 2, the Armor.
    pub(crate) pierce: bool,
    /// R2179005: its own guard's cap on each hit it takes, after Armor (§4.4 step 3).
    pub(crate) cap: Option<i32>,
    /// R1124, R4065001: its hits exile the Unit they damage (by `AI_EVAL`'s flag).
    pub(crate) exiles: bool,
    /// R4064001: the counter its hits become instead of damage (§4.4 step 3a).
    pub(crate) converts: Option<Affliction>,
    /// R4064000: what its side's damage pools have left for a hit on it (§4.4 step 3b).
    pub(crate) pool: i32,
    /// R9663010: another card of its side takes its damage (§4.4 step 4).
    pub(crate) covered: bool,
    /// R5229000: the Burn and Toxic its hits add to a target they leave standing (§4.4 step 7).
    pub(crate) riders: Riders,
}

pub(crate) fn side_of(state: &GameState, unit: &CardInstance) -> Side {
    side_of_view(state, unit, unit_view(state, unit))
}

/// `side_of` with the unit's own view already read.
pub(crate) fn side_of_view(state: &GameState, unit: &CardInstance, view: UnitView) -> Side {
    let read = AI_EVAL.pool_and_conversion_read;
    Side {
        shield: has_keyword(&view.keywords, KeywordKind::DivineShield),
        indestructible: has_keyword(&view.keywords, KeywordKind::Indestructible),
        first_strike: has_keyword(&view.keywords, KeywordKind::FirstStrike),
        poisonous: has_keyword(&view.keywords, KeywordKind::Poisonous),
        fragile: has_keyword(&view.keywords, KeywordKind::Fragile),
        // R5865500: a sure crit has Pierce.
        pierce: strike_pierces_in(state, unit, &view.keywords),
        cap: unit_damage_cap(state, unit),
        exiles: exiles_what_it_damages(state, unit, &AI_EVAL),
        converts: if read { converts_to(state, unit) } else { None },
        pool: if read {
            damage_pool_of(state, unit.controller, false)
        } else {
            0
        },
        covered: friendly_damage_taker(state, unit).is_some(),
        riders: if read && AI_EVAL.damage_rider_read {
            riders_of(state, unit)
        } else {
            Riders::default()
        },
        view,
    }
}

/// What one blow does (`blow`'s answer).
#[derive(Default)]
pub(crate) struct Blow {
    pub(crate) dealt: i32,
    pub(crate) kills: bool,
    pub(crate) pops_shield: bool,
    /// R4064000: what the target side's damage pools took of it.
    pub(crate) soaked: i32,
    /// R4064001: the counter it adds instead of damage, of `from.converts`'s kind.
    pub(crate) converted: i32,
    /// R5229000: the Burn `from.riders` adds (§4.4 step 7).
    pub(crate) rider_burn: i32,
    /// R5229000: the Toxic.
    pub(crate) rider_toxic: i32,
}

/// §4.4 steps 1 to 4 and 7 for a blow of `amount` from `from` on `to`: a shield or Indestructible takes it
/// whole, then Armor unless `from` pierces (R346), `to.cap` (R2179005), conversion (step 3a, R4064001) and
/// `to.pool` (step 3b, R4064000). What is left kills when Poisonous, exiling (R1124, R4065001) or on a
/// Fragile `to` (R5236010), else adds `from.riders` (step 7, R5229000), as the engine's `ride_damage` does.
pub(crate) fn blow(from: &Side, amount: i32, poisonous: bool, to: &Side) -> Blow {
    if amount <= 0 {
        return Blow::default();
    }
    if to.shield {
        return Blow {
            pops_shield: true,
            ..Blow::default()
        };
    }
    if to.indestructible {
        return Blow::default();
    }
    let dealt = if from.pierce {
        amount
    } else {
        (amount - to.view.armor).max(0)
    };
    let dealt = to.cap.map_or(dealt, |cap| dealt.min(cap));
    // R4064001, §4.4 step 3a: no damage and no pool spent; the rest is its counter.
    if from.converts.is_some() {
        return Blow {
            converted: dealt,
            ..Blow::default()
        };
    }
    let soaked = dealt.min(to.pool).max(0);
    if to.covered {
        return Blow {
            soaked,
            ..Blow::default()
        };
    }
    let dealt = dealt - soaked;
    let kills = dealt >= to.view.health || ((poisonous || from.exiles || to.fragile) && dealt > 0);
    let (rider_burn, rider_toxic) = if kills { (0, 0) } else { from.riders.after(dealt) };
    Blow {
        dealt,
        kills,
        soaked,
        rider_burn,
        rider_toxic,
        ..Blow::default()
    }
}

/// `cleaved_neighbours_with` at `AI_EVAL`'s read (§4.4 step 10, R63), for the reply and the threat model.
pub(crate) fn cleaved_neighbours(
    state: &GameState,
    attacker: &CardInstance,
    target: &CardInstance,
) -> Vec<CardInstance> {
    cleaved_neighbours_with(state, attacker, target, AI_EVAL.giga_cleave_read)
}

/// The units beside `target` on its side that the attacker's Cleave strikes too: with `giga_read`
/// (R4257000) the engine's walk less the target (a GIGA in both its lanes, met once, R3546001; beside a
/// backrow Unit only standing Units, R1081000), else the zones beside the target's in its lane.
fn cleaved_neighbours_with(
    state: &GameState,
    attacker: &CardInstance,
    target: &CardInstance,
    giga_read: bool,
) -> Vec<CardInstance> {
    let keywords = unit_view(state, attacker).keywords;
    cleaved_neighbours_in(state, &keywords, target, giga_read)
}

/// `cleaved_neighbours_with` over the attacker's layered `keywords`, already read.
pub(crate) fn cleaved_neighbours_in(
    state: &GameState,
    keywords: &[Keyword],
    target: &CardInstance,
    giga_read: bool,
) -> Vec<CardInstance> {
    if !has_keyword(keywords, KeywordKind::Cleave) {
        return Vec::new();
    }
    if giga_read {
        return cleave_struck_in(state, keywords, target)
            .into_iter()
            .filter(|unit| unit.id != target.id)
            .collect();
    }
    let Some(at) = slot_of(state, target) else {
        return Vec::new();
    };
    adjacent(at)
        .into_iter()
        .filter_map(|slot| card_at(state, slot).cloned())
        .collect()
}

/// Tier 1: an attack on a unit it kills and survives, as the reply's `fight` reads it (§4.4 by `blow`:
/// R783000, R346, R2179005, R4064001, R4064000, R1124, R4065001).
fn kills_and_survives(state: &GameState, attacker: &CardInstance, target: &CardInstance) -> bool {
    let fought = fight(state, attacker, target);
    fought.kills && !fought.dies
}

fn attack_tier(state: &GameState, seat: PlayerId, attacker_id: &str, target_id: &str) -> i32 {
    if target_id == format!("hero-{}", seat.opponent().as_str()) {
        return 0;
    }
    let attacker = find_instance(state, attacker_id);
    let target = find_instance(state, target_id);
    if let (Some(attacker), Some(target)) = (attacker, target)
        && kills_and_survives(state, attacker, target)
    {
        return 1;
    }
    4
}

/// An attack's `trade_value` when it kills its target (or with Cleave a neighbour) at an even trade or
/// better, else `None`; each attacker's best ranks with hero attacks and winning trades.
fn even_trade(state: &GameState, attacker_id: &str, target_id: &str, prices: &Prices) -> Option<f64> {
    let trade = trade_value(state, find_instance(state, attacker_id)?, target_id, prices);
    ((trade.kills || trade.splash_kills) && trade.value >= 0.0).then_some(trade.value)
}

/// R4792000: `drawn_attack`'s answer for an attack whose target the engine draws.
pub(crate) struct Drawn {
    /// The mean of a hit on each target drawn from.
    pub(crate) value: f64,
    /// Its only target is the enemy hero: tier 0, and `ready_gap` counts it.
    pub(crate) hero_only: bool,
    /// Some draw hits the hero or kills its target (or with Cleave a neighbour).
    pub(crate) lands: bool,
}

impl Drawn {
    /// `even_trade` for a drawn attack: its mean, if some draw lands and it is an even trade or better.
    fn even(&self) -> Option<f64> {
        (self.lands && self.value >= 0.0).then_some(self.value)
    }
}

/// R4792000: whether every target `attacker` may draw is the enemy hero (`attack_targets`, R1200).
pub(crate) fn draws_only_hero(state: &GameState, attacker: &CardInstance) -> bool {
    matches!(
        jackioh_engine::attack_targets(state, attacker).as_slice(),
        [AttackTarget::Hero { .. }]
    )
}

/// R4792000: `attacker`'s attack while a Mayor acts and the engine draws its target (R1200): the mean of
/// `face_value` and `trade_value` over the legal ones, `face_is_lethal` only for a lone hero, Lucky
/// (R1201) unread. `None` for a named target, `AI_REPLY.drawn_attacks` off or nothing to draw.
pub(crate) fn drawn_attack(
    state: &GameState,
    attacker: &CardInstance,
    target_id: &str,
    face_is_lethal: bool,
    prices: &Prices,
) -> Option<Drawn> {
    if target_id != RANDOM_ATTACK_TARGET || !crate::config::AI_REPLY.drawn_attacks {
        return None;
    }
    let targets = jackioh_engine::attack_targets(state, attacker);
    if targets.is_empty() {
        return None;
    }
    let hero_only = matches!(targets.as_slice(), [AttackTarget::Hero { .. }]);
    let mut total = 0.0;
    let mut lands = false;
    for target in &targets {
        match target {
            AttackTarget::Hero { player } => {
                total += face_value(state, attacker, *player, face_is_lethal && hero_only);
                lands = true;
            }
            AttackTarget::Unit { instance } => {
                let trade = trade_value(state, attacker, &instance.id, prices);
                total += trade.value;
                lands |= trade.kills || trade.splash_kills;
            }
        }
    }
    Some(Drawn {
        value: total / targets.len() as f64,
        hero_only,
        lands,
    })
}

/// An attack's rank among the move order's first attacks, by the opponent model's values (as
/// `ranked_attacks`): `face_value`, `trade_value` or a drawn attack's mean (R4792000).
pub(crate) fn front_value(
    state: &GameState,
    seat: PlayerId,
    action: &ActionBody,
    face_is_lethal: bool,
    prices: &Prices,
) -> f64 {
    let ActionBody::Attack {
        attacker_id,
        target_id,
    } = action
    else {
        return f64::NEG_INFINITY;
    };
    let Some(attacker) = find_instance(state, attacker_id) else {
        return f64::NEG_INFINITY;
    };
    let enemy = seat.opponent();
    if let Some(drawn) = drawn_attack(state, attacker, target_id, face_is_lethal, prices) {
        drawn.value
    } else if *target_id == format!("hero-{}", enemy.as_str()) {
        face_value(state, attacker, enemy, face_is_lethal)
    } else {
        trade_value(state, attacker, target_id, prices).value
    }
}

/// The instance a tier 2 action names: a play's, a Heroic Power's (R43) or an Activate's (B3.2, R384).
fn source_id(action: &ActionBody) -> Option<&str> {
    match action {
        ActionBody::Play { instance_id, .. }
        | ActionBody::ActivatePower { instance_id, .. }
        | ActionBody::Activate { instance_id, .. } => Some(instance_id),
        _ => None,
    }
}

/// A tier 2 source's cost now, for its ordering (an ability's: its mana price).
fn source_cost(state: &GameState, action: &ActionBody) -> i32 {
    let Some(instance_id) = source_id(action) else {
        return 0;
    };
    let Some(card) = find_instance(state, instance_id) else {
        return 0;
    };
    match action {
        ActionBody::Play { .. } => effective_cost(state, card, CostOptions::default()),
        // R752: a Heroic Power's power is one of its Activate abilities; the alias names the rolled one.
        ActionBody::ActivatePower { .. } => subsystems::power_ability_of(state, card)
            .and_then(|decl| decl.cost)
            .and_then(|cost| cost.mana)
            .unwrap_or(0),
        ActionBody::Activate { ability, .. } => subsystems::abilities_of(state, card)
            .into_iter()
            .find(|decl| ability.as_deref() == Some(decl.id.as_str()))
            .and_then(|decl| decl.cost)
            .and_then(|cost| cost.mana)
            .unwrap_or(0),
        _ => 0,
    }
}

/// R3951100: how an acting Feng Shui would judge a source's play, tier 2's first key while one acts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Auspice {
    Rewarded,
    /// R4783041: an unjudged play that bridges to a reward (`bridges`).
    Bridge,
    Plain,
    Punished,
}

/// R3951100: `action`'s `Auspice` while a Feng Shui acts (`judging`): a play's by its card's verdict now
/// or `Bridge` (R4783041), an Activate or power plain (no Feng Shui judges them); all plain with none acting.
fn auspice(state: &GameState, seat: PlayerId, action: &ActionBody, judging: bool) -> Auspice {
    let ActionBody::Play { instance_id, .. } = action else {
        return Auspice::Plain;
    };
    if !judging {
        return Auspice::Plain;
    }
    let Some(card) = find_instance(state, instance_id) else {
        return Auspice::Plain;
    };
    match feng_shui_verdict(state, seat, card) {
        Some((FengShuiOutcome::Positive, _)) => Auspice::Rewarded,
        Some((FengShuiOutcome::Negative, _)) => Auspice::Punished,
        None if bridges(state, seat, card) => Auspice::Bridge,
        None => Auspice::Plain,
    }
}

/// R4783041: while `seat`'s own Feng Shui acts (on either face, R984), whether playing `card` leaves an
/// element generating another judged hand card's (R981): an Auspicious Rock (水) before a 木 card, a 金
/// card before the Rock; not a card a play leaves no record of (R982) or with no definition. It keeps the
/// chain's first step past a `branching` cut.
fn bridges(state: &GameState, seat: PlayerId, card: &CardInstance) -> bool {
    if !acting_with_flag(state, seat, Feature::feng_shui, |flags| flags.feng_shui)
        || jackioh_engine::find_def(Some(state), &card.def_id).is_none()
        || !subsystems::feng_shui::judged(state, card)
    {
        return false;
    }
    let left = subsystems::feng_shui::element_of_card(state, card);
    state.players[seat].hand.iter().any(|next| {
        next.id != card.id
            && find_def(Some(state), &next.def_id).is_some()
            && subsystems::feng_shui::judged(state, next)
            && subsystems::feng_shui::reaction(
                Some(left),
                subsystems::feng_shui::element_of_card(state, next),
            ) == Some(FengShuiOutcome::Positive)
    })
}

/// A source instance: variants (legal order, dealt by `enemy_first`), cost and `Auspice`.
struct Source {
    cost: i32,
    auspice: Auspice,
    variants: Vec<ActionBody>,
}

/// Where a source variant's first target aims.
#[derive(Clone, Copy, PartialEq, Eq)]
enum FirstAim {
    EnemyHero,
    EnemyCard,
    /// Anything else: none, the seat's own, a zone, a mode.
    Other,
}

fn first_aim(state: &GameState, seat: PlayerId, action: &ActionBody) -> FirstAim {
    let targets = match action {
        ActionBody::Play { targets, .. }
        | ActionBody::ActivatePower { targets, .. }
        | ActionBody::Activate { targets, .. } => targets.as_deref(),
        _ => None,
    };
    let enemy = seat.opponent();
    match targets.and_then(|targets| targets.first()) {
        Some(Selection::Hero { player }) if *player == enemy => FirstAim::EnemyHero,
        Some(Selection::Instance { instance_id })
            if find_instance(state, instance_id).is_some_and(|card| card.controller == enemy) =>
        {
            FirstAim::EnemyCard
        }
        _ => FirstAim::Other,
    }
}

/// A source's variants aimed at the enemy (its hero's first) dealt alternately with the rest, enemy first:
/// e0, o0, e1, o1, …, each group in legal_actions order. R6714002: with `AI_EVAL.cleave_board_read`, a Spell
/// with Cleave's card picks and its other picks each widest first (`cleave_spread`), stably.
fn enemy_first(state: &GameState, seat: PlayerId, variants: Vec<ActionBody>) -> Vec<ActionBody> {
    let mut at_hero: Vec<ActionBody> = Vec::new();
    let mut at_cards: Vec<ActionBody> = Vec::new();
    let mut rest: Vec<ActionBody> = Vec::new();
    let cleaves =
        AI_EVAL.cleave_board_read && variants.first().is_some_and(|first| cleave_spell(state, first));
    for variant in variants {
        match first_aim(state, seat, &variant) {
            FirstAim::EnemyHero => at_hero.push(variant),
            FirstAim::EnemyCard => at_cards.push(variant),
            FirstAim::Other => rest.push(variant),
        }
    }
    if cleaves {
        for group in [&mut at_cards, &mut rest] {
            group.sort_by_key(|variant| std::cmp::Reverse(cleave_spread(state, variant)));
        }
    }
    at_hero.extend(at_cards);
    dealt_in_rounds([at_hero.as_slice(), rest.as_slice()].into_iter())
}

/// R6714002: whether `action` plays a card whose running face is a Spell with Cleave (R2198003).
fn cleave_spell(state: &GameState, action: &ActionBody) -> bool {
    let ActionBody::Play { instance_id, .. } = action else {
        return false;
    };
    find_instance(state, instance_id).is_some_and(|card| {
        card_type_of_face(state, &card.def_id, card.radiant) == CardType::Spell
            && has_keyword(&card_keywords(state, card), KeywordKind::Cleave)
    })
}

/// R6714002: the permanents `action`'s first pick and those beside it hold; 0 off the field (R1563001).
fn cleave_spread(state: &GameState, action: &ActionBody) -> usize {
    let ActionBody::Play {
        targets: Some(targets),
        ..
    } = action
    else {
        return 0;
    };
    let Some(Selection::Instance { instance_id }) = targets.first() else {
        return 0;
    };
    match find_instance(state, instance_id) {
        Some(pick) if pick.zone.z() == ZoneName::Field => 1 + permanents_beside(state, pick).len(),
        _ => 0,
    }
}

/// Every group's first action, then every group's second, …, the groups in the order given.
fn dealt_in_rounds<'a>(groups: impl Iterator<Item = &'a [ActionBody]> + Clone) -> Vec<ActionBody> {
    let rounds = groups.clone().map(<[ActionBody]>::len).max().unwrap_or(0);
    (0..rounds)
        .flat_map(|round| groups.clone().filter_map(move |group| group.get(round).cloned()))
        .collect()
}

/// A variant's way of being played (biggest/smallest X, Embiggen, Equip, face-down, Tribute set): each
/// way's first candidate comes before any way's second.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
struct WayKey {
    x: Option<i32>,
    embiggen: Option<bool>,
    equip: bool,
    face_down: bool,
    tributes: Option<Vec<String>>,
    ability: Option<String>,
}

fn way_key(action: &ActionBody) -> WayKey {
    let sorted = |tributes: &Option<Vec<String>>| {
        tributes.as_ref().map(|tributes| {
            let mut sorted = tributes.clone();
            sorted.sort();
            sorted
        })
    };
    match action {
        ActionBody::Play {
            x,
            embiggen,
            equip,
            face_down,
            tributes,
            ..
        } => WayKey {
            x: *x,
            embiggen: *embiggen,
            equip: *equip == Some(true),
            face_down: face_down.is_some(),
            tributes: sorted(tributes),
            ability: None,
        },
        ActionBody::Activate {
            ability, tributes, ..
        } => WayKey {
            tributes: sorted(tributes),
            ability: ability.clone(),
            ..WayKey::default()
        },
        _ => WayKey::default(),
    }
}

/// R7203033: a Tribute X play's X, else 0.
fn tribute_x_of(state: &GameState, action: &ActionBody, x: Option<i32>) -> i32 {
    match action {
        ActionBody::Play { instance_id, .. } => find_instance(state, instance_id)
            .filter(|card| jackioh_engine::play_choices::chooses_tribute_x(state, card))
            .and(x)
            .unwrap_or(0),
        _ => 0,
    }
}

/// A way's effective price.
fn way_price(state: &GameState, action: &ActionBody) -> i32 {
    match action {
        ActionBody::Play {
            instance_id,
            x,
            embiggen,
            face_down,
            ..
        } => {
            let Some(card) = find_instance(state, instance_id) else {
                return 0;
            };
            let probe = CardInstance {
                x: x.or(card.x),
                embiggened: embiggen.or(card.embiggened),
                set_as: face_down
                    .map(|reveal| SetAs {
                        reveal,
                        set_turn: state.turn,
                        echo: None,
                        revealing: None,
                    })
                    .or(card.set_as),
                ..card.clone()
            };
            effective_cost(state, &probe, CostOptions { as_play: Some(true) })
        }
        _ => source_cost(state, action),
    }
}

/// A Tribute set's units' total cost and their costs sorted.
fn tribute_set_cost(state: &GameState, tributes: Option<&[String]>) -> (i32, Vec<i32>) {
    let Some(ids) = tributes else {
        return (0, Vec::new());
    };
    let mut costs: Vec<i32> = ids
        .iter()
        .map(|id| {
            find_instance(state, id)
                .map(|card| effective_cost(state, card, CostOptions::default()))
                .unwrap_or(0)
        })
        .collect();
    costs.sort();
    (costs.iter().sum(), costs)
}

struct Way {
    variants: Vec<ActionBody>,
    price: i32,
    tribute_x: i32,
    tribute_cost: (i32, Vec<i32>),
}

/// Tier 2: round-robin across source instances (a field card with an Activate ability is one, B3.2), each
/// round by `Auspice` (R3951100), then cost, highest first. A source's variants interleave its ways, each
/// way's aimed at the enemy first (`enemy_first`).
fn round_robin(state: &GameState, seat: PlayerId, actions: &[ActionBody]) -> Vec<ActionBody> {
    let judging = feng_shui_acts(state);
    let mut sources: Vec<Source> = Vec::new();
    let mut by_id: IndexMap<String, usize> = IndexMap::new();
    for action in actions {
        let Some(id) = source_id(action) else {
            continue;
        };
        let at = match by_id.get(id) {
            Some(at) => *at,
            None => {
                sources.push(Source {
                    cost: source_cost(state, action),
                    auspice: auspice(state, seat, action, judging),
                    variants: Vec::new(),
                });
                by_id.insert(id.to_string(), sources.len() - 1);
                sources.len() - 1
            }
        };
        if let Some(source) = sources.get_mut(at) {
            source.variants.push(action.clone());
        }
    }
    for source in &mut sources {
        let mut way_groups: IndexMap<WayKey, Vec<ActionBody>> = IndexMap::new();
        for action in std::mem::take(&mut source.variants) {
            way_groups.entry(way_key(&action)).or_default().push(action);
        }

        let mut ways: Vec<Way> = way_groups
            .into_iter()
            .map(|(key, variants)| {
                let variants = enemy_first(state, seat, variants);
                let price = way_price(state, &variants[0]);
                let tribute_x = tribute_x_of(state, &variants[0], key.x);
                let tribute_cost = tribute_set_cost(state, key.tributes.as_deref());
                Way {
                    variants,
                    price,
                    tribute_x,
                    tribute_cost,
                }
            })
            .collect();

        let max_price = ways.iter().map(|w| w.price).max().unwrap_or(0);
        let min_price = ways.iter().map(|w| w.price).min().unwrap_or(0);

        ways.sort_by(|a, b| {
            let rank_of = |price: i32| -> u8 {
                if price == max_price {
                    0
                } else if price == min_price {
                    1
                } else {
                    2
                }
            };
            let rank_a = rank_of(a.price);
            let rank_b = rank_of(b.price);
            rank_a
                .cmp(&rank_b)
                .then_with(|| {
                    if rank_a == 2 {
                        b.price.cmp(&a.price)
                    } else {
                        std::cmp::Ordering::Equal
                    }
                })
                // R7203033: largest first.
                .then_with(|| b.tribute_x.cmp(&a.tribute_x))
                .then_with(|| a.tribute_cost.cmp(&b.tribute_cost))
        });
        source.variants = dealt_in_rounds(ways.iter().map(|way| way.variants.as_slice()));
    }
    // Equal sources keep their first actions' order.
    sources.sort_by(|a, b| a.auspice.cmp(&b.auspice).then(b.cost.cmp(&a.cost)));
    dealt_in_rounds(sources.iter().map(|source| source.variants.as_slice()))
}

/// R90, R1282: a card's Tribute sets capped at AI_SEARCH.tribute_sets, fewest of the seat's own cards first.
fn cap_tribute_sets(state: &GameState, seat: PlayerId, actions: Vec<ActionBody>) -> Vec<ActionBody> {
    let mut sets_by_instance: IndexMap<String, Vec<Vec<String>>> = IndexMap::new();
    for action in &actions {
        if let ActionBody::Play {
            instance_id,
            tributes: Some(tributes),
            ..
        } = action
        {
            let mut sorted = tributes.clone();
            sorted.sort();
            let sets = sets_by_instance.entry(instance_id.clone()).or_default();
            if !sets.contains(&sorted) {
                sets.push(sorted);
            }
        }
    }

    let mut allowed_sets_by_instance: IndexMap<String, indexmap::IndexSet<Vec<String>>> = IndexMap::new();
    let limit = AI_SEARCH.tribute_sets as usize;

    for (instance_id, sets) in sets_by_instance {
        if sets.len() <= limit {
            continue;
        }
        let mut scored = sets;
        scored.sort_by_cached_key(|set| {
            set.iter()
                .filter(|id| find_instance(state, id).is_some_and(|c| c.controller == seat))
                .count()
        });
        allowed_sets_by_instance.insert(instance_id, scored.into_iter().take(limit).collect());
    }

    if allowed_sets_by_instance.is_empty() {
        return actions;
    }

    actions
        .into_iter()
        .filter(|action| {
            if let ActionBody::Play {
                instance_id,
                tributes: Some(tributes),
                ..
            } = action
                && let Some(allowed) = allowed_sets_by_instance.get(instance_id)
            {
                let mut sorted = tributes.clone();
                sorted.sort();
                return allowed.contains(&sorted);
            }
            true
        })
        .collect()
}

/// The candidates, unordered for a membership check (`candidate_actions` orders them): legal_actions less
/// AI_SKIPPED_ACTIONS (R84), `mulligan` and `hold_back`'s plays (R5691020, R4783040, R5691021), the owed
/// sales alone while any (R5347012), `play` zone variants collapsed (R2203001).
pub fn candidate_set(state: &GameState, seat: PlayerId) -> Vec<ActionBody> {
    candidate_pool(state, seat, legal_actions(state, seat))
}

/// `candidate_set` on a legal_actions in hand.
pub fn candidate_pool(state: &GameState, seat: PlayerId, legal: Vec<ActionBody>) -> Vec<ActionBody> {
    pool(
        state,
        seat,
        legal,
        Some(zone_cap()),
        Sales::OwedFirst,
        Prices::NONE,
    )
}

/// `candidate_set` at the search's root, every placement of a play kept.
pub fn root_candidate_set(state: &GameState, seat: PlayerId) -> Vec<ActionBody> {
    priced_root_candidate_set(state, seat, Prices::NONE)
}

/// R10126001: `candidate_set` as `candidate_actions` lists it under `prices`, whose lanes the cap keeps.
pub(crate) fn priced_candidate_set(state: &GameState, seat: PlayerId, prices: &Prices) -> Vec<ActionBody> {
    let legal = legal_actions(state, seat);
    pool(state, seat, legal, Some(zone_cap()), Sales::OwedFirst, prices)
}

/// R10126001: `root_candidate_set` as `root_candidate_actions` lists it under `prices`.
pub(crate) fn priced_root_candidate_set(
    state: &GameState,
    seat: PlayerId,
    prices: &Prices,
) -> Vec<ActionBody> {
    let legal = legal_actions(state, seat);
    pool(state, seat, legal, None, Sales::OwedFirst, prices)
}

/// `collapse_zones`'s cap off the root.
fn zone_cap() -> usize {
    AI_SEARCH.zone_variants.max(1) as usize
}

/// `Unsold` skips `sell_owed_first`, for the lethal solver (R7234000).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sales {
    OwedFirst,
    Unsold,
}

/// A play of a card played `AI_SAME_CARD_PLAYS_PER_TURN` times this turn (`turnLog.playedIds`), or
/// R5224001: any play once `AI_PLAYS_PER_TURN` cards were (`turnLog.cardsPlayed`).
fn played_out(log: &TurnLog, action: &ActionBody) -> bool {
    let ActionBody::Play { instance_id, .. } = action else {
        return false;
    };
    usize::try_from(log.cards_played).is_ok_and(|played| played >= AI_PLAYS_PER_TURN)
        || log.played_ids.iter().filter(|id| *id == instance_id).count() >= AI_SAME_CARD_PLAYS_PER_TURN
}

/// R5865936.
fn free_activates_spent(state: &GameState, action: &ActionBody) -> bool {
    let ActionBody::Activate {
        instance_id, ability, ..
    } = action
    else {
        return false;
    };
    let Some(card) = find_instance(state, instance_id) else {
        return false;
    };
    subsystems::abilities_of(state, card)
        .into_iter()
        .find(|decl| ability.as_deref().is_none_or(|id| id == decl.id))
        .is_some_and(|decl| {
            decl.uses == jackioh_engine::ActivationUses::Unlimited
                && decl.cost.is_none()
                && usize::try_from(subsystems::ability_uses_this_turn(state, card, &decl.id))
                    .is_ok_and(|used| used >= AI_FREE_ACTIVATES_PER_TURN)
        })
}

/// `candidate_pool` with `collapse_zones` keeping at most `zone_cap` lanes of a play (`None`: all).
fn pool(
    state: &GameState,
    seat: PlayerId,
    legal: Vec<ActionBody>,
    zone_cap: Option<usize>,
    sales: Sales,
    prices: &Prices,
) -> Vec<ActionBody> {
    let skipped = subsystems::AI_SKIPPED_ACTIONS;
    let log = &state.players[seat].turn_log;
    let piloted = subsystems::autopilot::plays_turn_of(state, seat);
    let legal: Vec<ActionBody> = legal
        .into_iter()
        .filter(|action| {
            let kind = action.action_type();
            !skipped.contains(&kind)
                // R1183003: a line of its turn holds only what the autopilot takes.
                && (!piloted || subsystems::autopilot::takes(kind))
                && kind != ActionType::Mulligan
                && !played_out(log, action)
                && !free_activates_spent(state, action)
        })
        .collect();
    let legal = hold_back(state, seat, legal);
    let legal = match sales {
        Sales::OwedFirst => sell_owed_first(state, seat, legal),
        Sales::Unsold => legal,
    };
    let capped = cap_tribute_sets(state, seat, legal);
    collapse_zones(state, seat, &capped, zone_cap, prices)
}

/// R5347012: whether `action` plays a sale the AI owes: a Created hand card (R943) that pays Credits as a
/// Resource does (S #89 Spice, R4410000), such as S #173 Abandoned Spice Tower's Spices.
fn owed_sale(state: &GameState, seat: PlayerId, action: &ActionBody) -> bool {
    let ActionBody::Play { instance_id, .. } = action else {
        return false;
    };
    state.players[seat].hand.iter().any(|card| {
        card.id == *instance_id && card.created == Some(true) && pays_credits_like_a_resource(card)
    })
}

/// R5347012: owed sales alone while `legal` holds any, so the seat sells all it can pay for first;
/// Created marks are public (R943), so every world agrees (R185).
fn sell_owed_first(state: &GameState, seat: PlayerId, legal: Vec<ActionBody>) -> Vec<ActionBody> {
    if !legal.iter().any(|action| owed_sale(state, seat, action)) {
        return legal;
    }
    legal
        .into_iter()
        .filter(|action| owed_sale(state, seat, action))
        .collect()
}

/// R5691020, R4783040, R5691021: `legal` less the held-back plays, in this order, so no hold's
/// "other play" is one an earlier hold dropped. `sent_back_at_mulligan` reads the same lists (R8583000).
fn hold_back(state: &GameState, seat: PlayerId, legal: Vec<ActionBody>) -> Vec<ActionBody> {
    let all = legal.clone();
    let legal = hold_doomed(state, seat, legal);
    let legal = hold_last_resorts(state, seat, legal);
    let legal = hold_unsupported(state, seat, legal);
    let legal = play_across(state, seat, legal);
    keep_castable(state, seat, &all, legal)
}

/// R10742019: `legal` less a play of `AI_PLAYED_ACROSS` on the seat's own side, of a face that may go across.
fn play_across(state: &GameState, seat: PlayerId, legal: Vec<ActionBody>) -> Vec<ActionBody> {
    if !holds_any(state, seat, &AI_PLAYED_ACROSS) {
        return legal;
    }
    legal
        .into_iter()
        .filter(|action| {
            let at_home = play_zone(action).is_none_or(|zone| zone.player.is_none_or(|side| side == seat));
            // As a Scout Trap (R10232002) it is no Treant.
            let set = matches!(
                action,
                ActionBody::Play {
                    face_down: Some(_),
                    ..
                }
            );
            !at_home
                || set
                || held_play(state, action, &AI_PLAYED_ACROSS)
                    .is_none_or(|card| flags_of(state, card).plays_on_either_side != Some(true))
        })
        .collect()
}

/// R8583000: whether the mulligan sends back `card`, one of the cards it would keep (`kept`), as a hold of
/// `hold_back` would drop its first turn's play.
pub(crate) fn sent_back_at_mulligan(
    state: &GameState,
    seat: PlayerId,
    card: &CardInstance,
    kept: &[&CardInstance],
) -> bool {
    let named = identity_of(&card.def_id);
    AI_LAST_RESORT.contains(&named)
        || (AI_HELD_WHILE_DOOMED.contains(&named)
            && condition_active(state, card, seat, ConditionZone::Field))
        || (AI_HELD_UNSUPPORTED.contains(&named)
            && !supports_among(state, kept.iter().copied())
            && !kept.iter().any(|other| frees(state, other))
            && !frees_on_field(state, seat))
}

/// R7403000: `held` less the Trade of a card neither dead (`dead_in_hand`) nor with a play `all` lists and
/// a hold dropped: the AI keeps it for its play.
fn keep_castable(
    state: &GameState,
    seat: PlayerId,
    all: &[ActionBody],
    held: Vec<ActionBody>,
) -> Vec<ActionBody> {
    let plays = |list: &[ActionBody], id: &str| {
        list.iter()
            .any(|action| matches!(action, ActionBody::Play { instance_id, .. } if instance_id == id))
    };
    let tradable = |id: &str| {
        let dead = state.players[seat]
            .hand
            .iter()
            .any(|card| card.id == id && dead_in_hand(state, seat, card));
        dead || (plays(all, id) && !plays(&held, id))
    };
    held.iter()
        .filter(|action| match action {
            ActionBody::Trade { instance_id } => tradable(instance_id),
            _ => true,
        })
        .cloned()
        .collect()
}

/// R4783040, R5691020, R5691021: the card `action` plays from hand or graveyard, if one of `held`.
fn held_play<'a>(state: &'a GameState, action: &ActionBody, held: &[&str]) -> Option<&'a CardInstance> {
    let ActionBody::Play { instance_id, .. } = action else {
        return None;
    };
    find_instance(state, instance_id).filter(|card| held.contains(&identity_of(&card.def_id)))
}

/// R4783040, R5691020, R5691021: whether `seat`'s hand or graveyard holds a card of `held` (else no walk).
fn holds_any(state: &GameState, seat: PlayerId, held: &[&str]) -> bool {
    let side = &state.players[seat];
    side.hand
        .iter()
        .chain(&side.graveyard)
        .any(|card| held.contains(&identity_of(&card.def_id)))
}

/// R4783040: `held_play` of the cards kept for a last resort (`AI_LAST_RESORT`).
fn last_resort_played<'a>(state: &'a GameState, action: &ActionBody) -> Option<&'a CardInstance> {
    held_play(state, action, AI_LAST_RESORT)
}

/// R5691020: `legal` less the plays of `AI_HELD_WHILE_DOOMED` cards whose field glow (R195), read as if on
/// `seat`'s field now, says they would Tribute themselves at its next start of turn (Classic+ #18 Gullible
/// Treatler: while the seat, or on its Radiant face either player, controls a Field Spell or Trap). A
/// face-down card is a Trap or Field Trap in every world (R33, R783009), so all agree (R185). Trades stay.
fn hold_doomed(state: &GameState, seat: PlayerId, legal: Vec<ActionBody>) -> Vec<ActionBody> {
    if !holds_any(state, seat, AI_HELD_WHILE_DOOMED) {
        return legal;
    }
    legal
        .into_iter()
        .filter(|action| {
            !held_play(state, action, AI_HELD_WHILE_DOOMED)
                .is_some_and(|card| condition_active(state, card, seat, ConditionZone::Field))
        })
        .collect()
}

/// R5691021: `legal` less the plays of `AI_HELD_UNSUPPORTED` cards (Felinors vs Humans #37 Old Grum)
/// unless a hand card gives a Unit Taunt or stats, a hand or field card frees it (`frees_held`, R5888008)
/// or `legal` plays no other card, which holds at every step, so the card takes the mana left last. It
/// reads only the seat's own cards and legal actions (R185).
fn hold_unsupported(state: &GameState, seat: PlayerId, legal: Vec<ActionBody>) -> Vec<ActionBody> {
    if !holds_any(state, seat, AI_HELD_UNSUPPORTED) {
        return legal;
    }
    let held = |action: &ActionBody| held_play(state, action, AI_HELD_UNSUPPORTED).is_some();
    let other_play = legal
        .iter()
        .any(|action| matches!(action, ActionBody::Play { .. }) && !held(action));
    if !other_play || supports_in_hand(state, seat) || frees_held(state, seat) {
        return legal;
    }
    legal.into_iter().filter(|action| !held(action)).collect()
}

/// R5888008: the texts that free a held Unit: they vanilla one or make one attack. R7758000: VG #106 Lyra's
/// Bright Bulwark Vanillas the Units around her, a held friendly Unit among them.
const FREEING_PHRASES: &[&str] = &[
    "vanilla a unit",
    "the 8 zones around this are vanilla",
    "vanilla a permanent",
    "your unit, it attacks",
    "each of your units attacks",
    "all units attack ",
];

/// R5888008: whether a card of `seat`'s own hand or field frees a held Unit (R185).
fn frees_held(state: &GameState, seat: PlayerId) -> bool {
    state.players[seat].hand.iter().any(|card| frees(state, card)) || frees_on_field(state, seat)
}

fn frees_on_field(state: &GameState, seat: PlayerId) -> bool {
    units_on_field_of(state, seat)
        .into_iter()
        .chain(state.players[seat].backrow.iter().flatten())
        .any(|card| frees(state, card))
}

/// R5888008: whether `card` frees a held Unit (`FREEING_PHRASES`).
fn frees(state: &GameState, card: &CardInstance) -> bool {
    let text = running_text(state, card);
    FREEING_PHRASES.iter().any(|phrase| text.contains(phrase))
}

/// R5691021: lowercase phrases naming a Unit a card gives something to that may be any of its controller's,
/// tagless Old Grum included (Classic+ #57 Book of Stats, Training Grounds #12 Fortify, Stinkyscape #15,
/// Core #14's aura), not a tag's ("one of your other Humans") or its own ("Gain +1/+1"). #6380: the ones
/// Classic+ #50, Meditative #52, Training Grounds #21 and #22, Stinkyscape+ #23 and #74 (R5691021) and Infinite
/// Assault #77 word otherwise, and Meditative #35 RCTA (CN), which gives any non-CN permanent stats.
const SUPPORT_PHRASES: &[&str] = &[
    "give a unit ",
    "give a friendly unit ",
    "give a random friendly unit ",
    "random friendly units ",
    "give a non-cn permanent ",
    "give all units ",
    "give each that's a unit ",
    "give this and that unit ",
    "give your units ",
    "give your other units ",
    "give adjacent units ",
    "give the units adjacent",
    "your units have ",
    "your other units have ",
    "your units gain ",
    "your units and hero gain ",
    "your hero and units have ",
    "aura: units have ",
    "adjacent units have ",
    "units can't be in defense position and have ",
    "the first unit you play each turn gets ",
];

/// #6380: the pronouns that give Taunt or stats to what an earlier part of the card named, not to a card
/// the text makes ("Summon a Drone Interceptor. Give it Taunt", Classic+ #2's "Give them Taunt").
const SUPPORT_PRONOUN_PHRASES: &[&str] = &["give it ", "give them "];

/// #6380: words in the text before a pronoun that show it stands for a card the text makes, draws or adds,
/// or for a Taunt Unit ("When one of your Taunt Units is attacked, give it +1 Attack"): none of the
/// controller's Units Old Grum could be.
const SUPPORT_PRONOUN_BARRED: &[&str] = &["summon", "fill", "draw", "add", "taunt", "enemy"];

/// #6380: the verbs that end the text a gift is read in: the next giving.
const SUPPORT_GIVING_VERBS: &[&str] = &[" give ", " gain ", " gains ", " gets ", " have "];

/// R5691021: whether a card of `seat`'s own hand (what may still be played around the held card) other
/// than a held one gives a Unit Taunt or stats.
fn supports_in_hand(state: &GameState, seat: PlayerId) -> bool {
    supports_among(state, &state.players[seat].hand)
}

fn supports_among<'a>(state: &GameState, cards: impl IntoIterator<Item = &'a CardInstance>) -> bool {
    cards.into_iter().any(|card| {
        !AI_HELD_UNSUPPORTED.contains(&identity_of(&card.def_id)) && gives_taunt_or_stats(state, card)
    })
}

/// R5691021: whether a sentence of `card`'s text names a Unit by `SUPPORT_PHRASES` and then gives it Taunt
/// or a "+" (before the sentence's next giving, as "Your Units gain Rush, and your Spells gain Echo +1"
/// gives Units no stat), or gives it by a pronoun that stands for Units the sentence or the one before it
/// names: no engine query or catalog flag says what a card gives.
fn gives_taunt_or_stats(state: &GameState, card: &CardInstance) -> bool {
    let text = running_text(state, card);
    let sentences: Vec<&str> = text
        .split(['.', '\n'])
        .map(str::trim)
        .filter(|sentence| !sentence.is_empty())
        .collect();
    sentences.iter().enumerate().any(|(at, sentence)| {
        let named = SUPPORT_PHRASES.iter().any(|phrase| {
            sentence
                .find(phrase)
                .is_some_and(|at| gives_after(&sentence[at + phrase.len()..]))
        });
        named
            || SUPPORT_PRONOUN_PHRASES.iter().any(|phrase| {
                sentence.find(phrase).is_some_and(|here| {
                    let names_units = |words: &str| {
                        words.contains("unit")
                            && !SUPPORT_PRONOUN_BARRED.iter().any(|barred| words.contains(barred))
                    };
                    gives_after(&sentence[here + phrase.len()..])
                        && (names_units(&sentence[..here]) || (at > 0 && names_units(sentences[at - 1])))
                })
            })
    })
}

/// #6380: whether `given`, the rest of a sentence after who gets it, gives Taunt or a "+" before the next
/// giving.
fn gives_after(given: &str) -> bool {
    let end = SUPPORT_GIVING_VERBS
        .iter()
        .filter_map(|verb| given.find(verb))
        .min()
        .unwrap_or(given.len());
    let given = &given[..end];
    given.contains("taunt") || given.contains('+')
}

/// R4783040, R5691021: `card`'s running face's text, lowercased; empty for a card with no definition.
fn running_text(state: &GameState, card: &CardInstance) -> String {
    find_def(Some(state), &card.def_id).map_or_else(String::new, |def| {
        let face = if card.radiant { &def.radiant } else { &def.base };
        face.text.to_lowercase()
    })
}

/// R4783040: `legal` less `AI_LAST_RESORT` plays until `last_resort_due`, but for an
/// `AI_LAST_RESORT_REFILLED` one while another hand card would refill its deck; Trades stay. It reads only
/// what the seat can see (R185).
fn hold_last_resorts(state: &GameState, seat: PlayerId, legal: Vec<ActionBody>) -> Vec<ActionBody> {
    if !holds_any(state, seat, AI_LAST_RESORT) {
        return legal;
    }
    if !legal
        .iter()
        .any(|action| last_resort_played(state, action).is_some())
        || last_resort_due(state, seat, &legal)
    {
        return legal;
    }
    legal
        .into_iter()
        .filter(|action| match last_resort_played(state, action) {
            None => true,
            Some(card) => {
                AI_LAST_RESORT_REFILLED.contains(&identity_of(&card.def_id))
                    && refills_own_deck(state, seat, &card.id)
            }
        })
        .collect()
}

/// R4783040: whether `seat` may play a last-resort card now: its life is at most `AI_LAST_RESORT_DIRE_LIFE`
/// or within the enemy board's next-turn `face_threat`, or it has played no card this turn and `legal`
/// plays only last-resort cards (a turn that played others has had its plays).
fn last_resort_due(state: &GameState, seat: PlayerId, legal: &[ActionBody]) -> bool {
    let life = effective_life(state, seat);
    if life <= AI_LAST_RESORT_DIRE_LIFE || face_threat(state, seat.opponent()) >= life {
        return true;
    }
    state.players[seat].turn_log.played_ids.is_empty()
        && !legal.iter().any(|action| {
            matches!(action, ActionBody::Play { .. }) && last_resort_played(state, action).is_none()
        })
}

/// R4783040: the phrases of a card's text that put cards into its owner's own deck (Classic #30 Recycle,
/// Stinkyscape+ #24 Forced Propagation, M #54 Money Machine), not an opponent's.
const REFILL_PHRASES: &[&str] = &["into your deck", "into both decks"];

/// R4783040: whether a card of `seat`'s hand other than `except` would refill a deck A Glimpse into the
/// Endless Sea emptied; field cards don't count, as the Glimpse exiles every permanent.
fn refills_own_deck(state: &GameState, seat: PlayerId, except: &str) -> bool {
    state.players[seat]
        .hand
        .iter()
        .any(|card| card.id != except && shuffles_into_own_deck(state, card))
}

/// R4783040: whether `card`'s running face's text shuffles cards into its owner's deck (`REFILL_PHRASES`).
fn shuffles_into_own_deck(state: &GameState, card: &CardInstance) -> bool {
    let text = running_text(state, card);
    text.contains("shuffle") && REFILL_PHRASES.iter().any(|phrase| text.contains(phrase))
}

/// `candidate_set` (R84) in move order, at most AI_SEARCH.zone_variants lanes per play; endTurn last.
pub fn candidate_actions(state: &GameState, seat: PlayerId, prices: &Prices) -> Vec<ActionBody> {
    candidate_actions_in(state, seat, legal_actions(state, seat), prices)
}

/// `candidate_actions` on a legal_actions in hand (reply.rs wants both lists).
pub fn candidate_actions_in(
    state: &GameState,
    seat: PlayerId,
    legal: Vec<ActionBody>,
    prices: &Prices,
) -> Vec<ActionBody> {
    let pool = pool(state, seat, legal, Some(zone_cap()), Sales::OwedFirst, prices);
    in_move_order(state, seat, pool, JLARDS_STEP_BUYS, prices)
}

/// R7234000: `candidate_actions` less `sell_owed_first`, for the lethal solver.
pub(crate) fn lethal_candidate_actions(
    state: &GameState,
    seat: PlayerId,
    prices: &Prices,
) -> Vec<ActionBody> {
    let pool = pool(
        state,
        seat,
        legal_actions(state, seat),
        Some(zone_cap()),
        Sales::Unsold,
        prices,
    );
    in_move_order(state, seat, pool, JLARDS_STEP_BUYS, prices)
}

/// `candidate_actions` at the search's root: `root_candidate_set` in move order.
pub fn root_candidate_actions(state: &GameState, seat: PlayerId, prices: &Prices) -> Vec<ActionBody> {
    in_move_order(
        state,
        seat,
        priced_root_candidate_set(state, seat, prices),
        JLARDS_ROOT_BUYS,
        prices,
    )
}

/// `actions` in move order: hero attacks, winning and even trades (each attacker's best) ranked together,
/// best first; then dead cards' Trades (R4154400), plays round-robin, answers
/// (R4154402), held cards' Trades (R7403000), Disenchants (R7760022), Marketplace deals (R1853004), other
/// attacks, position switches, endTurn.
fn in_move_order(
    state: &GameState,
    seat: PlayerId,
    actions: Vec<ActionBody>,
    most_buys: usize,
    prices: &Prices,
) -> Vec<ActionBody> {
    let mut hero_attacks: Vec<ActionBody> = Vec::new();
    let mut good_trades: Vec<ActionBody> = Vec::new();
    let mut plays: Vec<ActionBody> = Vec::new();
    let mut answers: Vec<ActionBody> = Vec::new();
    // R7403000: a held card's Trade.
    let mut hand_trades: Vec<ActionBody> = Vec::new();
    // R4154400: dead Tradable cards' Trades, before the plays.
    let mut dead_trades: Vec<ActionBody> = Vec::new();
    // R7760022: Disenchants, after the Trades: a card given up for its effect, which the search prices.
    let mut disenchants: Vec<ActionBody> = Vec::new();
    // R1853004: Marketplace buys and sales (Credits, no mana); the opponent's are hidden (`observe::redact`).
    let mut market_deals: Vec<ActionBody> = Vec::new();
    // R10374000: Jlore Jlards' purchases, the best of them alone: the first goes before the plays.
    let mut purchases: Vec<ActionBody> = Vec::new();
    let mut late_attacks: Vec<(ActionBody, Option<f64>)> = Vec::new();
    let mut switches: Vec<ActionBody> = Vec::new();
    let mut ends: Vec<ActionBody> = Vec::new();

    for action in actions {
        match &action {
            ActionBody::Attack {
                attacker_id,
                target_id,
            } => {
                // R4792000: a hero-only drawn attack is a hero attack, any other an even trade at its mean.
                if let Some(drawn) = find_instance(state, attacker_id)
                    .and_then(|attacker| drawn_attack(state, attacker, target_id, false, prices))
                {
                    if drawn.hero_only {
                        hero_attacks.push(action);
                    } else {
                        late_attacks.push((action, drawn.even()));
                    }
                    continue;
                }
                let tier = attack_tier(state, seat, attacker_id, target_id);
                if tier == 0 {
                    hero_attacks.push(action);
                } else if tier == 1 {
                    good_trades.push(action);
                } else {
                    let even = even_trade(state, attacker_id, target_id, prices);
                    late_attacks.push((action, even));
                }
            }
            ActionBody::Play { .. } | ActionBody::ActivatePower { .. } | ActionBody::Activate { .. } => {
                plays.push(action)
            }
            ActionBody::Answer { .. } => answers.push(action),
            // R4154400: ahead of the plays, so a line can play what it draws.
            ActionBody::Trade { instance_id } if trades_dead_card(state, seat, instance_id) => {
                dead_trades.push(action)
            }
            ActionBody::Trade { .. } => hand_trades.push(action),
            ActionBody::Disenchant { .. } => disenchants.push(action),
            ActionBody::MarketBuy { .. } | ActionBody::MarketSell { .. } => market_deals.push(action),
            ActionBody::Buy { .. } => purchases.push(action),
            ActionBody::EndTurn => ends.push(action),
            _ => switches.push(action),
        }
    }

    let mut best: IndexMap<String, (usize, f64)> = IndexMap::new();
    for (at, (action, even)) in late_attacks.iter().enumerate() {
        if let (ActionBody::Attack { attacker_id, .. }, Some(value)) = (action, *even)
            && best.get(attacker_id).is_none_or(|(_, kept)| value > *kept)
        {
            best.insert(attacker_id.clone(), (at, value));
        }
    }
    let picked: IndexSet<usize> = best.values().map(|(at, _)| *at).collect();
    let (even_trades, other_attacks): (Vec<_>, Vec<_>) = late_attacks
        .into_iter()
        .enumerate()
        .partition(|(at, _)| picked.contains(at));

    // While the ready attacks reach the face together (`ready_gap`), hero attacks go first: lethal.
    let face_is_lethal = !hero_attacks.is_empty() && ready_gap(state, seat) <= 0.0;
    let mut front: Vec<(ActionBody, f64)> = hero_attacks
        .into_iter()
        .chain(good_trades)
        .map(|action| {
            let value = front_value(state, seat, &action, face_is_lethal, prices);
            (action, value)
        })
        .collect();
    front.extend(
        even_trades
            .into_iter()
            .map(|(_, (action, even))| (action, even.unwrap_or(f64::NEG_INFINITY))),
    );
    front.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));

    let mut out: Vec<ActionBody> = Vec::new();
    out.extend(front.into_iter().map(|(action, _)| action));
    out.extend(dead_trades);
    let mut purchases = ranked_buys(state, seat, purchases, most_buys, prices).into_iter();
    out.extend(purchases.next());
    out.extend(round_robin(state, seat, &plays));
    out.extend(purchases);
    out.extend(plague_aims_first(state, seat, answers));
    out.extend(hand_trades);
    out.extend(disenchants);
    out.extend(market_deals);
    out.extend(other_attacks.into_iter().map(|(_, (action, _))| action));
    out.extend(switches);
    out.extend(ends);
    out
}

/// R4154400: whether a Trade puts back a dead Tradable card of `seat`'s while the evaluation reads one.
fn trades_dead_card(state: &GameState, seat: PlayerId, instance_id: &str) -> bool {
    AI_EVAL.dead_tradable_discount != 0.0
        && state.players[seat]
            .hand
            .iter()
            .find(|card| card.id == instance_id)
            .is_some_and(|card| dead_in_hand(state, seat, card))
}

/// R4154402: whether `answerer`'s open prompt places Plague Counters while a Living Bomb is on the field,
/// making each a destroy waiting (`plague_doomed`).
pub(crate) fn plague_placement_open(state: &GameState, answerer: PlayerId) -> bool {
    state
        .pending
        .as_ref()
        .is_some_and(|pending| pending.player_id == answerer && pending.resume.hook == PLAGUE_PLACEMENT_HOOK)
        && plague_bomb_on_field(state)
}

/// R4154402: `answers` aimed at the enemy's permanents first while `plague_placement_open`, so a
/// `branching` cut keeps them; else as they came. A face-down permanent's controller is public (R177).
pub(crate) fn plague_aims_first(
    state: &GameState,
    answerer: PlayerId,
    answers: Vec<ActionBody>,
) -> Vec<ActionBody> {
    if !plague_placement_open(state, answerer) {
        return answers;
    }
    let (enemy, own): (Vec<ActionBody>, Vec<ActionBody>) = answers.into_iter().partition(|answer| {
        let ActionBody::Answer { selection, .. } = answer else {
            return false;
        };
        selection.iter().any(|picked| {
            matches!(picked, Selection::Instance { instance_id }
                if find_instance(state, instance_id).is_some_and(|card| card.controller != answerer))
        })
    });
    enemy.into_iter().chain(own).collect()
}

/// Whether `action` switches a unit to Defense that an enemy able to attack it next turn (R2021000;
/// `animating_attackers` included) would kill and survive.
pub fn stands_down(state: &GameState, action: &ActionBody) -> bool {
    let ActionBody::SwitchPosition { instance_id } = action else {
        return false;
    };
    let Some(unit) = find_instance(state, instance_id) else {
        return false;
    };
    if unit_view(state, unit).position != Position::Atk {
        return false;
    }
    let target = AttackTarget::Unit {
        instance: unit.clone(),
    };
    let enemy = unit.controller.opponent();
    let animating = animating_attackers(&AuraTable::lazy(state), enemy, &AI_EVAL);
    acting_units_of(state, enemy)
        .into_iter()
        .chain(&animating)
        .any(|enemy| could_attack_next_turn(state, enemy, &target) && kills_and_survives(state, enemy, unit))
}

/// `wall_switches_priced` with no price: the 1v1 reading.
pub fn wall_switches(state: &GameState, seat: PlayerId, candidates: &[ActionBody]) -> Vec<ActionBody> {
    wall_switches_priced(state, seat, candidates, Prices::NONE)
}

/// R2976000: the `candidates` switching a unit to Defense that lower the opponent's next-turn
/// `face_threat` on `seat` (Defense's Taunt binds attackers, §4.1, §4.2 step 3), least left first; none
/// unless it reaches `seat`'s life less a Duos pool loss (R4188000). Tried on state copies, no node spent.
pub fn wall_switches_priced(
    state: &GameState,
    seat: PlayerId,
    candidates: &[ActionBody],
    prices: &Prices,
) -> Vec<ActionBody> {
    let opponent = seat.opponent();
    let threat = face_threat(state, opponent);
    if threat < effective_life(state, seat) - prices.pool_loss_of(seat) {
        return Vec::new();
    }
    let mut walls: Vec<(ActionBody, i32)> = Vec::new();
    for action in candidates {
        let ActionBody::SwitchPosition { instance_id } = action else {
            continue;
        };
        let Some(unit) = find_instance(state, instance_id) else {
            continue;
        };
        if unit_view(state, unit).position != Position::Atk {
            continue;
        }
        let mut walled = state.clone();
        if let Some(live) = find_instance_mut(&mut walled, instance_id) {
            live.position = Some(position_after_switch(unit));
        }
        let left = face_threat(&walled, opponent);
        if left < threat {
            walls.push((action.clone(), left));
        }
    }
    walls.sort_by_key(|(_, left)| *left);
    walls.into_iter().map(|(action, _)| action).collect()
}

/// R2021000: whether `enemy` could attack `target` on its controller's next turn: in Attack Position, or
/// Defense with Deft (R49); not Frozen through that turn (R1174000); not first destroyed by its Brittle tick
/// (R3793000) or its Burn and Toxic's first (R4065000), each by `AI_EVAL`'s flag; not barred from `target`
/// (Dormant, R1839000; a Flying target, R783002); and not kept sick by its own text (`kept_sick_bars`,
/// R5745000, by `AI_EVAL`'s flag): with Rush alone it could attack only a Unit.
fn could_attack_next_turn(state: &GameState, enemy: &CardInstance, target: &AttackTarget) -> bool {
    let view = unit_view(state, enemy);
    (view.position == Position::Atk || deft_in_defense(&view))
        && can_swing(state, enemy, &view, &AI_EVAL)
        && !kept_sick_bars(
            state,
            enemy,
            &view,
            &AI_EVAL,
            matches!(target, AttackTarget::Hero { .. }),
        )
        && !(AI_EVAL.brittle_crumbles_before_swing && crumbles_before_swing(state, enemy, &view, false))
        && !(AI_EVAL.affliction_kills_before_swing
            && afflicted_before_swing(
                &AuraTable::lazy(state),
                enemy,
                &view,
                false,
                matches!(target, AttackTarget::Hero { .. }),
                &AI_EVAL,
            ))
        && attack_restriction(state, enemy, target).is_ok()
}

#[cfg(test)]
mod tests {
    use jackioh_engine::config::DECK_SIZE;
    use jackioh_engine::testkit::{Keyword, Scenario, Value, Zone, json, new_instance, scenario};
    use jackioh_engine::zones::{PlaceOnFieldOptions, front_of, place_on_field};
    use jackioh_engine::{PerPlayer, Rng};
    use jackioh_engine::{active_units_of, attack_deaths, attack_target_of, combat_forecast};

    use super::*;
    use crate::config::AI_REPLY;
    use crate::crits::pending_rider;
    use crate::deck::{AiDeckOptions, build_ai_deck};
    use crate::evaluate::{kill_worth, unit_worth};
    use crate::match_::{MatchConfig, MatchHooks, MatchSetup, SeatController, play_match};
    use crate::reply::{fight, splashes};

    /// Classic #73 Nurse Cleaver (Rush, Cleave, Lifesteal), a 3/4; `facing` sets it to 3/6.
    const CLEAVER: &str = "classic-073";
    /// #67 Zoomerbin Oomen, a 1/2.
    const OOMEN: &str = "core-067";
    /// #53 Reno, a 4/6.
    const RENO: &str = "core-053";

    /// p1's Nurse Cleaver facing p2's `field`.
    fn facing(field: Value) -> Scenario {
        jackioh_cards::register_all();
        scenario(json!({
            "p1": { "field": [{ "def": CLEAVER, "statsOverride": { "attack": 3, "health": 6 } }] },
            "p2": { "field": field },
        }))
    }

    #[test]
    fn a_cleave_attack_whose_only_kills_are_its_splash_is_an_even_trade() {
        // Reno and the Cleaver survive, but the splash of 3 kills both Oomens beside Reno.
        let s = facing(json!([
            { "def": OOMEN, "lane": 1 },
            { "def": RENO, "lane": 2 },
            { "def": OOMEN, "lane": 3 },
        ]));
        let (cleaver, reno) = (s.card(CLEAVER), s.card(RENO));
        let trade = trade_value(s.state(), cleaver, &reno.id, Prices::NONE);
        assert!(!trade.kills && trade.splash_kills);
        assert_eq!(
            even_trade(s.state(), &cleaver.id, &reno.id, Prices::NONE),
            Some(trade.value)
        );
    }

    /// M #86 Mayor Medinamogger, a (2) 5/4 whose aura draws every target, an attack's too (R1200).
    const MAYOR: &str = "meditative-086";
    /// p1's ready Mayor, Mr. Vanilla in hand, facing p2 at `health` with `field`.
    fn mayor_facing(health: i32, field: Value) -> Scenario {
        jackioh_cards::register_all();
        scenario(json!({
            "p1": { "field": [MAYOR], "hand": [VANILLA] },
            "p2": { "health": health, "field": field },
        }))
    }

    /// The Mayor's attack, the target the engine's to draw.
    fn drawn_attack_of(s: &Scenario) -> ActionBody {
        ActionBody::Attack {
            attacker_id: s.card(MAYOR).id.clone(),
            target_id: RANDOM_ATTACK_TARGET.to_string(),
        }
    }

    /// R4792000: with the enemy's side empty, it comes first.
    #[test]
    fn r4792000_a_drawn_attack_on_the_hero_alone_is_a_hero_attack() {
        let s = mayor_facing(20, json!([]));
        let candidates = candidate_actions(s.state(), PlayerId::P1, Prices::NONE);
        assert_eq!(candidates.first(), Some(&drawn_attack_of(&s)), "{candidates:?}");
        let value = front_value(s.state(), PlayerId::P1, &drawn_attack_of(&s), false, Prices::NONE);
        let face = face_value(s.state(), s.card(MAYOR), PlayerId::P2, false);
        assert!((value - face).abs() < 1e-9, "{value} vs {face}");
    }

    /// R4792000: beside the hero, a 1/2 the Mayor kills and survives: the mean is an even trade or better.
    #[test]
    fn r4792000_a_drawn_attack_is_worth_the_mean_of_its_targets() {
        let s = mayor_facing(20, json!([OOMEN]));
        let (state, mayor) = (s.state(), s.card(MAYOR));
        let attack = drawn_attack_of(&s);
        let hit = trade_value(state, mayor, &s.card(OOMEN).id, Prices::NONE);
        assert!(hit.kills);
        let mean = (hit.value + face_value(state, mayor, PlayerId::P2, false)) / 2.0;
        let value = front_value(state, PlayerId::P1, &attack, false, Prices::NONE);
        assert!((value - mean).abs() < 1e-9, "{value} vs {mean}");
        let candidates = candidate_actions(state, PlayerId::P1, Prices::NONE);
        assert_eq!(candidates.first(), Some(&attack), "{candidates:?}");
    }

    #[test]
    fn r4792000_ready_gap_counts_a_drawn_attack_only_on_a_lone_hero() {
        assert_eq!(ready_gap(mayor_facing(5, json!([])).state(), PlayerId::P1), 0.0);
        assert_eq!(
            ready_gap(mayor_facing(5, json!([OOMEN])).state(), PlayerId::P1),
            5.0
        );
    }

    /// The Jlockeed Large Language Model token, a 2/5 GIGA Taunt.
    const LLM: &str = "stinkyscapeplus-t-ai-04";
    /// S #77 Yuma, a 1/3 Flying, so it stands in a backrow zone (R1081000).
    const YUMA: &str = "stinkyscape-077";
    /// S #68 Stratos, a 3/1 Flying (S #79 Orca was one until #6510 took its Flying).
    const STRATOS: &str = "stinkyscape-068";
    /// #18 Bread and Butter, a Field Trap.
    const TRAP: &str = "core-018";

    fn ids(units: &[CardInstance]) -> Vec<&str> {
        units.iter().map(|unit| unit.id.as_str()).collect()
    }

    fn p2_unit(s: &Scenario, lane: i32) -> CardInstance {
        s.unit(PlayerId::P2, lane)
            .unwrap_or_else(|| panic!("no p2 unit in lane {lane}"))
    }

    #[test]
    fn r4257000_cleaved_neighbours_meet_a_giga_target_beside_both_its_lanes() {
        // The GIGA covers lanes 2 and 3, so the units beside it stand in lanes 1 and 4.
        let s = facing(json!([
            { "def": OOMEN, "lane": 1 },
            { "def": LLM, "lane": 2 },
            { "def": OOMEN, "lane": 4 },
        ]));
        let cleaver = s.card(CLEAVER);
        let (left, giga, right) = (p2_unit(&s, 1), p2_unit(&s, 2), p2_unit(&s, 4));
        assert_eq!(
            ids(&cleaved_neighbours(s.state(), cleaver, &giga)),
            vec![left.id.as_str(), right.id.as_str()],
            "beside both its lanes, as the engine deals it (R3546001)"
        );
        assert_eq!(
            ids(&cleaved_neighbours_with(s.state(), cleaver, &giga, false)),
            vec![left.id.as_str()],
            "the one-lane read, kept with the flag off"
        );
    }

    #[test]
    fn r4257000_cleaved_neighbours_meet_a_giga_beside_the_target_once() {
        // The GIGA covers lanes 1 and 2: the target in lane 3 is beside its second lane.
        let s = facing(json!([{ "def": LLM, "lane": 1 }, { "def": VANILLA, "lane": 3 }]));
        let cleaver = s.card(CLEAVER);
        let (giga, target) = (p2_unit(&s, 1), p2_unit(&s, 3));
        assert_eq!(
            ids(&cleaved_neighbours(s.state(), cleaver, &target)),
            vec![giga.id.as_str()],
            "the GIGA beside the target, met once (R3546001)"
        );
        assert!(
            cleaved_neighbours_with(s.state(), cleaver, &target, false).is_empty(),
            "the one-lane read finds nothing in the GIGA's covered lane"
        );
    }

    #[test]
    fn r4257000_cleaved_neighbours_beside_a_standing_unit_read_only_standing_units() {
        jackioh_cards::register_all();
        let s = scenario(json!({
            "p1": { "field": [{ "def": CLEAVER, "statsOverride": { "attack": 3, "health": 6 } }] },
            "p2": { "backrow": [
                { "def": STRATOS, "row": "backrow", "lane": 1 },
                { "def": YUMA, "row": "backrow", "lane": 2 },
                { "def": TRAP, "lane": 3 },
            ] },
        }));
        let cleaver = s.card(CLEAVER);
        let backrow = |lane| {
            s.backrow(PlayerId::P2, lane)
                .unwrap_or_else(|| panic!("nothing in p2's backrow lane {lane}"))
        };
        let (stratos, yuma, trap) = (backrow(1), backrow(2), backrow(3));
        assert_eq!(
            ids(&cleaved_neighbours(s.state(), cleaver, &yuma)),
            vec![stratos.id.as_str()],
            "beside a Unit standing in the backrow, only a Unit standing there (R1081000)"
        );
        assert_eq!(
            ids(&cleaved_neighbours_with(s.state(), cleaver, &yuma, false)),
            vec![stratos.id.as_str(), trap.id.as_str()],
            "the one-lane read, kept with the flag off"
        );
    }

    #[test]
    fn r4257000_a_cleave_splash_that_kills_a_giga_beside_the_target_counts_splash_kills() {
        // The 3 leaves Reno at 3, but the splash of 3 kills the 2/3 GIGA whose second lane is beside it.
        let s = facing(json!([
            { "def": LLM, "lane": 1, "statsOverride": { "attack": 2, "health": 3 } },
            { "def": RENO, "lane": 3 },
        ]));
        let (cleaver, reno) = (s.card(CLEAVER), s.card(RENO));
        let trade = trade_value(s.state(), cleaver, &reno.id, Prices::NONE);
        assert!(!trade.kills && trade.splash_kills, "{}", trade.value);
    }

    /// #8 Mr. Vanilla, a 4/4.
    const VANILLA: &str = "core-008";
    /// #30 Archivist, a 4/5.
    const ARCHIVIST: &str = "core-030";
    /// M #97.5 Bunker, a 5/10 with Armor 3, Can't attack and First Strike, 3× on the Unit across its lane.
    const BUNKER: &str = "meditative-097-5";
    /// M #52 Economic Anxiety: +3 attack to a Unit attacking a Unit that shares no tag with it.
    const ANXIETY: &str = "meditative-052";
    /// #43 Big Felinor, a 3/10 Felinor.
    const BIG_FELINOR: &str = "core-043";

    /// C+ #11 Anime Armor, a 3/3 whose own guard caps each hit on it at 1.
    const ANIME_ARMOR: &str = "classicplus-011";

    /// p1's `attacker` facing p2's `target`, each given its keywords.
    fn duel(
        attacker: &str,
        attacker_keywords: &[Keyword],
        target: &str,
        target_keywords: &[Keyword],
    ) -> (GameState, String, String) {
        jackioh_cards::register_all();
        let mut state = scenario(json!({ "p1": { "field": [attacker] }, "p2": { "field": [target] } }))
            .state()
            .clone();
        let attacker_id = active_units_of(&state, PlayerId::P1)[0].id.clone();
        let target_id = active_units_of(&state, PlayerId::P2)[0].id.clone();
        for (id, keywords) in [(&attacker_id, attacker_keywords), (&target_id, target_keywords)] {
            let unit = find_instance_mut(&mut state, id).expect("on the field");
            unit.granted_keywords.extend(keywords.iter().cloned());
        }
        (state, attacker_id, target_id)
    }

    fn kills_and_survives_with(
        attacker: &str,
        attacker_keywords: &[Keyword],
        target: &str,
        target_keywords: &[Keyword],
    ) -> bool {
        let (state, attacker_id, target_id) = duel(attacker, attacker_keywords, target, target_keywords);
        let attacker = find_instance(&state, &attacker_id).expect("the attacker");
        let target = find_instance(&state, &target_id).expect("the target");
        kills_and_survives(&state, attacker, target)
    }

    /// §4.4 steps 1 and 4: the Archivist into a 4/4.
    #[test]
    fn a_target_with_divine_shield_or_indestructible_is_no_kill() {
        assert!(kills_and_survives_with(ARCHIVIST, &[], VANILLA, &[]));
        for keyword in [Keyword::DivineShield, Keyword::Indestructible] {
            assert!(
                !kills_and_survives_with(ARCHIVIST, &[], VANILLA, std::slice::from_ref(&keyword)),
                "{keyword:?}"
            );
        }
    }

    /// §4.3: two 4/4s trade unless the attacker alone strikes first; both with First Strike still trade.
    #[test]
    fn only_a_first_strike_the_target_lacks_survives_an_even_fight() {
        assert!(!kills_and_survives_with(VANILLA, &[], VANILLA, &[]));
        assert!(kills_and_survives_with(
            VANILLA,
            &[Keyword::FirstStrike],
            VANILLA,
            &[]
        ));
        assert!(!kills_and_survives_with(
            VANILLA,
            &[Keyword::FirstStrike],
            VANILLA,
            &[Keyword::FirstStrike]
        ));
    }

    /// §4.4 steps 1 and 4: two 4/4s.
    #[test]
    fn an_attacker_with_divine_shield_or_indestructible_survives_an_even_fight() {
        for keyword in [Keyword::DivineShield, Keyword::Indestructible] {
            assert!(
                kills_and_survives_with(VANILLA, std::slice::from_ref(&keyword), VANILLA, &[]),
                "{keyword:?}"
            );
        }
    }

    /// §4.4 step 7: the Bunker's Armor 3 can take it whole.
    #[test]
    fn a_poisonous_blow_kills_only_when_it_deals_damage() {
        jackioh_cards::register_all();
        let s = scenario(json!({ "p1": { "field": [VANILLA] }, "p2": { "field": [BUNKER] } }));
        let from = side_of(s.state(), s.card(VANILLA));
        let to = side_of(s.state(), s.card(BUNKER));
        assert_eq!(to.view.armor, 3);
        let absorbed = blow(&from, 3, true, &to);
        assert_eq!((absorbed.dealt, absorbed.kills), (0, false));
        let dealt = blow(&from, 4, true, &to);
        assert_eq!((dealt.dealt, dealt.kills), (1, true));
    }

    /// R1283: times the lane multiplier, as in a forced attack (the Bunker's Can't attack skipped, §4.2); the
    /// strike back times 1.
    #[test]
    fn the_strike_across_a_bunkers_lane_is_multiplied() {
        jackioh_cards::register_all();
        let s = scenario(json!({
            "p1": { "field": [{ "def": BUNKER, "lane": 1 }] },
            "p2": { "field": [{ "def": VANILLA, "lane": 1 }] },
        }));
        let (bunker, vanilla) = (s.card(BUNKER), s.card(VANILLA));
        let state = s.state();
        let combat = exchange(
            state,
            bunker,
            &unit_view(state, bunker),
            vanilla,
            &unit_view(state, vanilla),
            false,
        );
        assert_eq!(lane_multiplier_for(state, bunker, vanilla), 3);
        assert_eq!((combat.hit, combat.strike_back, combat.splash), (15, 4, 5));
    }

    /// S+ #107 Fuse, a 2/5 Ranged Unit with Armor 3 and Pierce whose own attacks weigh 5× in its lane.
    const FUSE: &str = "stinkyscapeplus-107";

    /// R4156000: 2 back, not 10: its 5× weighs only its own attacks (R3554008).
    #[test]
    fn r4156000_an_attacked_fuse_strikes_back_with_its_plain_attack() {
        jackioh_cards::register_all();
        let s = scenario(json!({
            "p1": { "field": [{ "def": VANILLA, "lane": 1 }] },
            "p2": { "field": [{ "def": FUSE, "lane": 1 }] },
        }));
        let (vanilla, fuse) = (s.card(VANILLA), s.card(FUSE));
        let state = s.state();
        let combat = exchange(
            state,
            vanilla,
            &unit_view(state, vanilla),
            fuse,
            &unit_view(state, fuse),
            false,
        );
        assert_eq!(
            lane_multiplier_for(state, fuse, vanilla),
            5,
            "its own attack still sweeps"
        );
        assert_eq!((combat.hit, combat.strike_back), (4, 2));
    }

    /// R8286000: VG #69 Yates's Flail as an older game's, each attack 15% of his 6 Attack more than the last.
    #[test]
    fn r8286000_the_trade_read_counts_an_attack_ramps_rise() {
        jackioh_cards::register_all();
        let mut s = scenario(json!({
            "p1": { "hand": ["vainglorious-069"], "mana": 10, "library": [VANILLA, VANILLA] },
            "p2": { "field": [{ "def": "stand-in (1) 0/99", "lane": 1 }], "library": [VANILLA, VANILLA] },
        }));
        s.play(
            "vainglorious-069",
            json!({ "modes": ["devastationFlail"], "zone": 1 }),
        );
        let flail = s.unit_at(PlayerId::P1, 1).id;
        let ramp = s.card_mut(flail.as_str()).attack_ramp.as_mut();
        ramp.expect("the Flail's attacks").percent = 15;
        s.end_turn();
        s.end_turn();
        let hit = |s: &Scenario| {
            let (yates, bag) = (s.unit_at(PlayerId::P1, 1), s.unit_at(PlayerId::P2, 1));
            fight(s.state(), &yates, &bag).out.dealt
        };
        for expected in [7, 8, 9] {
            let (yates, bag) = (s.unit_at(PlayerId::P1, 1), s.unit_at(PlayerId::P2, 1));
            let forecast = combat_forecast(s.state(), PlayerId::P1)
                .attacks
                .into_iter()
                .find(|entry| entry.attacker_id == yates.id && entry.target_id == bag.id)
                .expect("the attack is forecast");
            assert_eq!((hit(&s), forecast.dealt), (expected, expected));
            s.attack(yates.id.as_str(), bag.id.as_str());
        }
        s.end_turn();
        assert_eq!(hit(&s), 7, "off his turn");
        s.end_turn();
        assert_eq!(hit(&s), 7, "his next turn's first attack");
    }

    /// R8286000, R7771002: two 3/6s under VG #209; an Indestructible loser fights on.
    #[test]
    fn r8286000_the_trade_read_destroys_the_lower_rank_before_the_combat() {
        jackioh_cards::register_all();
        const BODY: &str = "stand-in (1) 3/6";
        for (mine, theirs, armed, expected) in [
            (2, 9, false, (0, 0, false, false)),
            (9, 2, false, (0, 0, true, true)),
            (9, 2, true, (0, 3, false, true)),
        ] {
            let mut s = scenario(json!({
                "p1": { "field": [BODY], "backrow": [{ "def": "vainglorious-209", "faceUp": true }] },
                "p2": { "field": [BODY] },
            }));
            let (a, d) = (s.unit_at(PlayerId::P1, 1).id, s.unit_at(PlayerId::P2, 1).id);
            s.card_mut(&a).rank = Some(mine);
            s.card_mut(&d).rank = Some(theirs);
            if armed {
                s.card_mut(&d).granted_keywords.push(Keyword::Indestructible);
            }
            let state = s.state();
            let read = fight(state, s.card(&a), s.card(&d));
            assert_eq!(
                (read.out.dealt, read.back.dealt, read.kills, !read.dies),
                expected
            );
            let forecast = combat_forecast(state, PlayerId::P1)
                .attacks
                .into_iter()
                .find(|entry| entry.attacker_id == a && entry.target_id == d)
                .expect("the attack is forecast");
            assert_eq!(
                (forecast.dealt, forecast.taken, forecast.kills, forecast.survives),
                expected
            );
        }
    }

    /// R1120, §4.4 step 10: Economic Anxiety's +3 on a Felinor attacking a Human, which shares no tag.
    #[test]
    fn the_combat_only_bonus_rides_the_strike_and_the_splash() {
        jackioh_cards::register_all();
        let s = scenario(json!({
            "p1": { "field": [BIG_FELINOR], "backrow": [ANXIETY] },
            "p2": { "field": [VANILLA] },
        }));
        let (felinor, vanilla) = (s.card(BIG_FELINOR), s.card(VANILLA));
        let state = s.state();
        let combat = exchange(
            state,
            felinor,
            &unit_view(state, felinor),
            vanilla,
            &unit_view(state, vanilla),
            false,
        );
        assert_eq!(attack_mod_for(state, felinor, vanilla).attack, 3);
        assert_eq!((combat.hit, combat.strike_back, combat.splash), (6, 4, 6));
    }

    #[test]
    fn a_cleave_attack_that_kills_nothing_is_no_even_trade() {
        // No neighbour to splash: a chip worth more than 0, and no kill.
        let s = facing(json!([{ "def": RENO, "lane": 2 }]));
        let (cleaver, reno) = (s.card(CLEAVER), s.card(RENO));
        let trade = trade_value(s.state(), cleaver, &reno.id, Prices::NONE);
        assert!(!trade.kills && !trade.splash_kills && trade.value > 0.0);
        assert_eq!(even_trade(s.state(), &cleaver.id, &reno.id, Prices::NONE), None);
    }

    /// R2179005, §4.4 step 3: a cap of 1 after Armor, a Pierce hit's too; a Poisonous 1 still destroys it
    /// (step 7).
    #[test]
    fn r2179005_a_hit_on_anime_armor_deals_it_one() {
        jackioh_cards::register_all();
        let s = scenario(json!({ "p1": { "field": [VANILLA] }, "p2": { "field": [ANIME_ARMOR] } }));
        let mut from = side_of(s.state(), s.card(VANILLA));
        let to = side_of(s.state(), s.card(ANIME_ARMOR));
        assert_eq!((from.cap, to.cap), (None, Some(1)));
        let plain = blow(&from, 4, false, &to);
        assert_eq!((plain.dealt, plain.kills), (1, false));
        let poisonous = blow(&from, 4, true, &to);
        assert_eq!((poisonous.dealt, poisonous.kills), (1, true));
        from.pierce = true;
        assert_eq!(blow(&from, 4, false, &to).dealt, 1);
    }

    /// R2179005: Anime Armor takes 1 of the 4: no tier 1 attack, no even trade.
    #[test]
    fn r2179005_a_four_four_into_anime_armor_is_no_free_kill() {
        let (state, vanilla, anime) = duel(VANILLA, &[], ANIME_ARMOR, &[]);
        let attacker = find_instance(&state, &vanilla).expect("the attacker");
        let trade = trade_value(&state, attacker, &anime, Prices::NONE);
        assert!(!trade.kills);
        assert!(
            (trade.value - AI_REPLY.chip_per_damage).abs() < 1e-9,
            "{}",
            trade.value
        );
        assert_eq!(attack_tier(&state, PlayerId::P1, &vanilla, &anime), 4);
        assert_eq!(even_trade(&state, &vanilla, &anime, Prices::NONE), None);
    }

    /// R2179005: the 4/4's strike back deals it 1; a Poisonous Anime Armor kills the 4/4 and walks away.
    #[test]
    fn r2179005_anime_armor_survives_the_strike_back_of_a_four_four() {
        let (state, anime_id, vanilla_id) = duel(ANIME_ARMOR, &[], VANILLA, &[]);
        let anime = find_instance(&state, &anime_id).expect("the attacker");
        let vanilla = find_instance(&state, &vanilla_id).expect("the target");
        let read = fight(&state, anime, vanilla);
        assert_eq!(
            blow(&read.t, read.combat.strike_back, read.t.poisonous, &read.a).dealt,
            1
        );
        assert!(!read.dies && !read.kills);
        assert!(kills_and_survives_with(
            ANIME_ARMOR,
            &[Keyword::Poisonous],
            VANILLA,
            &[]
        ));
    }

    /// R10343021: a 4/4 behind `front` kills the 2/2 it attacks. Whether its front falls or not, the 4/4 lives, and
    /// a front that falls is still the trade's loss.
    #[test]
    fn r10343021_a_rear_whose_front_falls_to_the_strike_back_survives_its_attack() {
        let trade = |front: &str| {
            let (mut state, rear, target) = duel("stand-in (1) 4/4", &[], "stand-in (1) 2/2", &[]);
            let player = PlayerId::P1;
            let mut card = new_instance(&mut state, front, player, Zone::Hand { player });
            let slot = slot_of(&state, find_instance(&state, &rear).expect("the 4/4")).expect("its zone");
            let options = PlaceOnFieldOptions { stack: Some(true) };
            assert!(place_on_field(&mut state, &mut card, slot, options));

            let attacker = find_instance(&state, &rear).expect("the 4/4");
            let front = front_of(&state, attacker).expect("it stands behind the front");
            let entry = combat_forecast(&state, player)
                .attacks
                .into_iter()
                .find(|entry| entry.attacker_id == rear && entry.target_id == target)
                .expect("the attack is forecast");
            assert!(entry.kills && entry.survives, "{entry:?}");
            reads_as_forecast(&state, attacker, &entry, front.def_id.as_str());
            assert_eq!(attack_tier(&state, player, &rear, &target), 1);
            let value = trade_value(&state, attacker, &target, Prices::NONE).value;
            (value, kill_worth(&state, front, &AI_EVAL, Prices::NONE))
        };
        let (lost, front) = trade("stand-in (1) 1/1 Stack, Two-Man-L");
        let (kept, _) = trade("stand-in (1) 1/9 Stack, Two-Man-L");
        assert!(front > 0.0);
        assert!(
            (kept - lost - front).abs() < 1e-9,
            "{kept} less {lost} is not {front}"
        );
    }

    /// The bodies `r2179005_the_trade_reads_agree_with_the_combat_forecast` pits: name, card, keywords given.
    fn bodies() -> Vec<(&'static str, &'static str, Vec<Keyword>)> {
        vec![
            ("Mr. Vanilla", VANILLA, vec![]),
            ("Anime Armor", ANIME_ARMOR, vec![]),
            ("Armor 2", VANILLA, vec![Keyword::Armor { n: 2 }]),
            ("Divine Shield", VANILLA, vec![Keyword::DivineShield]),
            ("Indestructible", VANILLA, vec![Keyword::Indestructible]),
            ("Poisonous", VANILLA, vec![Keyword::Poisonous]),
            ("Pierce", VANILLA, vec![Keyword::Pierce]),
            ("First Strike", VANILLA, vec![Keyword::FirstStrike]),
            ("Poisonous Anime Armor", ANIME_ARMOR, vec![Keyword::Poisonous]),
            (
                "First Strike Anime Armor",
                ANIME_ARMOR,
                vec![Keyword::FirstStrike],
            ),
            ("Pierce Anime Armor", ANIME_ARMOR, vec![Keyword::Pierce]),
            ("Armored Anime Armor", ANIME_ARMOR, vec![Keyword::Armor { n: 1 }]),
            (
                "Poisonous First Strike",
                VANILLA,
                vec![Keyword::Poisonous, Keyword::FirstStrike],
            ),
        ]
    }

    /// `attacker`'s static kill and death (`trade_value`, `fight`) and tier 1 read (`kills_and_survives`) are
    /// the forecast `entry`'s.
    fn reads_as_forecast(
        state: &GameState,
        attacker: &CardInstance,
        entry: &jackioh_engine::AttackForecast,
        label: &str,
    ) {
        let target = find_instance(state, &entry.target_id).expect("the target");
        assert_eq!(
            trade_value(state, attacker, &entry.target_id, Prices::NONE).kills,
            entry.kills,
            "{label}: trade_value's kill, {entry:?}"
        );
        assert_eq!(
            fight(state, attacker, target).dies,
            !entry.survives,
            "{label}: fight's death, {entry:?}"
        );
        assert_eq!(
            kills_and_survives(state, attacker, target),
            entry.kills && entry.survives,
            "{label}: kills_and_survives, {entry:?}"
        );
    }

    /// R2179005, R3100000: `reads_as_forecast` on every legal attack between `bodies` (Anime Armor's cap
    /// among Armor, Divine Shield, Indestructible, Poisonous, Pierce and First Strike).
    #[test]
    fn r2179005_the_trade_reads_agree_with_the_combat_forecast() {
        let bodies = bodies();
        let mut checked = 0;
        for (a, attacker_card, attacker_keywords) in &bodies {
            for (t, target_card, target_keywords) in &bodies {
                let (state, attacker_id, target_id) =
                    duel(attacker_card, attacker_keywords, target_card, target_keywords);
                let attacker = find_instance(&state, &attacker_id).expect("the attacker");
                for entry in combat_forecast(&state, PlayerId::P1).attacks {
                    if entry.target_id.starts_with("hero-") {
                        continue;
                    }
                    assert_eq!(entry.target_id, target_id, "{a} into {t}");
                    reads_as_forecast(&state, attacker, &entry, &format!("{a} into {t}"));
                    checked += 1;
                }
            }
        }
        assert_eq!(checked, bodies.len() * bodies.len());
    }

    /// VG #42 Storm Crown.
    const STORM_CROWN: &str = "vainglorious-042";

    /// p1's 1/3 under a Storm Crown, p2's 9/`health`; `spent`: the rider was given this turn.
    fn crowned(spent: bool, health: i32) -> (GameState, String, String) {
        jackioh_cards::register_all();
        let mut state = scenario(json!({
            "p1": {
                "field": [{ "def": OOMEN, "statsOverride": { "attack": 1, "health": 3 } }],
                "backrow": [{ "def": STORM_CROWN, "faceUp": true, "lane": 1 }],
            },
            "p2": { "field": [{ "def": OOMEN, "statsOverride": { "attack": 9, "health": health } }] },
        }))
        .state()
        .clone();
        assert_eq!(state.active, PlayerId::P1, "PREMISE: p1 acts");
        if spent {
            let turn = state.turn;
            let crown = state.players[PlayerId::P1]
                .backrow
                .iter()
                .flatten()
                .find(|card| card.def_id == STORM_CROWN)
                .map(|card| card.id.clone())
                .expect("the Storm Crown");
            find_instance_mut(&mut state, &crown)
                .expect("the Storm Crown")
                .memory
                .insert(
                    jackioh_engine::items::FIRST_ATTACK_RIDDEN_KEY.to_string(),
                    json!(turn),
                );
        }
        let attacker_id = active_units_of(&state, PlayerId::P1)[0].id.clone();
        let target_id = active_units_of(&state, PlayerId::P2)[0].id.clone();
        (state, attacker_id, target_id)
    }

    /// R5865217: an unspent rider's First Strike spares the 1/3 the strike back, as the forecast reads it.
    #[test]
    fn r5865217_an_unspent_storm_crown_rider_s_first_strike_spares_the_attacker_the_strike_back() {
        for spent in [false, true] {
            let (state, attacker_id, target_id) = crowned(spent, 1);
            let attacker = find_instance(&state, &attacker_id).expect("the attacker");
            let target = find_instance(&state, &target_id).expect("the target");
            let read = fight(&state, attacker, target);
            assert!(read.kills, "spent {spent}: the 1/3 kills the 9/1");
            assert_eq!(read.dies, spent, "spent {spent}: the strike back");
            assert_eq!(read.back.dealt, if spent { 9 } else { 0 }, "spent {spent}");
            let entry = combat_forecast(&state, PlayerId::P1)
                .attacks
                .into_iter()
                .find(|entry| entry.target_id == target_id)
                .expect("the attack is forecast");
            assert_eq!(
                (entry.kills, entry.survives),
                (true, !spent),
                "spent {spent}: {entry:?}"
            );
            assert_eq!(read.back.dealt, entry.taken, "spent {spent}: {entry:?}");
        }
    }

    /// R5865217: the forecast adds an unspent rider's 5 to the 1/3's blow on a 9/10 it leaves standing.
    #[test]
    fn r5865217_the_forecast_adds_an_unspent_storm_crown_rider_s_damage() {
        for spent in [false, true] {
            let (state, _, target_id) = crowned(spent, 10);
            let entry = combat_forecast(&state, PlayerId::P1)
                .attacks
                .into_iter()
                .find(|entry| entry.target_id == target_id)
                .expect("the attack is forecast");
            assert_eq!(entry.dealt, if spent { 1 } else { 6 }, "spent {spent}: {entry:?}");
            assert!(!entry.kills, "spent {spent}: {entry:?}");
        }
    }

    /// Meditative #72 The Banisher, a 2/1 (Radiant 4/2 with Cleave) whose damage exiles the Unit it hits.
    const BANISHER: &str = "meditative-072";
    /// Classic+ #6 Wrong-House Attacker, Radiant a 2/2 with Rush, Lifesteal, Poisonous and Reborn.
    const WRONG_HOUSE: &str = "classicplus-006";

    /// A 5/5 Mr. Vanilla.
    fn five() -> Value {
        json!({ "def": VANILLA, "statsOverride": { "attack": 5, "health": 5 } })
    }

    /// R4065001: the 5/5 its 2 back exiles is no tier 1 kill and costs the whole 5/5, Reborn body included; a
    /// plain 2/1 is the free kill.
    #[test]
    fn r4065001_a_five_five_into_the_banisher_is_no_free_kill() {
        jackioh_cards::register_all();
        let mut s = scenario(json!({ "p1": { "field": [five()] }, "p2": { "field": [BANISHER] } }));
        s.card_mut(VANILLA).granted_keywords.push(Keyword::Reborn);
        let (five_five, banisher) = (s.card(VANILLA).clone(), s.card(BANISHER).clone());
        let state = s.state();
        assert!(!kills_and_survives(state, &five_five, &banisher));
        assert_eq!(attack_tier(state, PlayerId::P1, &five_five.id, &banisher.id), 4);
        assert!(fight(state, &five_five, &banisher).dies);
        let trade = trade_value(state, &five_five, &banisher.id, Prices::NONE);
        assert!(trade.kills);
        let gain = kill_worth(state, &banisher, &AI_EVAL, Prices::NONE);
        let expected = gain - unit_worth(state, &five_five, &AI_EVAL, Prices::NONE);
        assert!(
            (trade.value - expected).abs() < 1e-9,
            "{} vs {expected}",
            trade.value
        );
        assert!(trade.value < gain - kill_worth(state, &five_five, &AI_EVAL, Prices::NONE));
        assert_eq!(even_trade(state, &five_five.id, &banisher.id, Prices::NONE), None);
        s.attack(&five_five, &banisher)
            .expect_in_zone(&five_five, "exile")
            .expect_in_zone(&banisher, "graveyard");

        let s = scenario(json!({
            "p1": { "field": [five()] },
            "p2": { "field": [{ "def": OOMEN, "statsOverride": { "attack": 2, "health": 1 } }] },
        }));
        assert!(kills_and_survives(s.state(), s.card(VANILLA), s.card(OOMEN)));
    }

    /// R4065001, §4.4 steps 1 to 4 and 7: it exiles with any damage, none through Divine Shield,
    /// Indestructible or Armor, 1 through a cap of 1; a Reborn 4/4 is priced whole, the engine leaving no
    /// body back.
    #[test]
    fn r4065001_the_banishers_blow_exiles_only_what_it_damages() {
        jackioh_cards::register_all();
        let mut s = scenario(json!({ "p1": { "field": [BANISHER] }, "p2": { "field": [VANILLA] } }));
        let from = side_of(s.state(), s.card(BANISHER));
        assert!(from.exiles && !side_of(s.state(), s.card(VANILLA)).exiles);
        let read = |change: fn(&mut Side)| {
            let mut to = side_of(s.state(), s.card(VANILLA));
            change(&mut to);
            let out = blow(&from, 2, false, &to);
            (out.dealt, out.kills, out.pops_shield)
        };
        assert_eq!(read(|_| {}), (2, true, false));
        assert_eq!(read(|to| to.shield = true), (0, false, true));
        assert_eq!(read(|to| to.indestructible = true), (0, false, false));
        assert_eq!(read(|to| to.view.armor = 2), (0, false, false));
        assert_eq!(read(|to| to.cap = Some(1)), (1, true, false));

        s.card_mut(VANILLA).granted_keywords.push(Keyword::Reborn);
        let (banisher, vanilla) = (s.card(BANISHER).clone(), s.card(VANILLA).clone());
        let state = s.state();
        let trade = trade_value(state, &banisher, &vanilla.id, Prices::NONE);
        let expected = unit_worth(state, &vanilla, &AI_EVAL, Prices::NONE)
            - kill_worth(state, &banisher, &AI_EVAL, Prices::NONE);
        assert!(trade.kills);
        assert!(
            (trade.value - expected).abs() < 1e-9,
            "{} vs {expected}",
            trade.value
        );
        s.attack(&banisher, &vanilla)
            .expect_in_zone(&vanilla, "exile")
            .expect_in_zone(&banisher, "graveyard");
        assert!(s.unit(PlayerId::P2, 1).is_none());
    }

    /// R4065001, R63: its attack on the 4/4 between Reno and the Archivist kills by splash; the engine exiles
    /// all three.
    #[test]
    fn r4065001_a_radiant_banishers_splash_exiles_the_neighbours() {
        jackioh_cards::register_all();
        let mut s = scenario(json!({
            "p1": { "field": [{ "def": BANISHER, "radiant": true }] },
            "p2": { "field": [
                { "def": RENO, "lane": 1 },
                { "def": VANILLA, "lane": 2 },
                { "def": ARCHIVIST, "lane": 3 },
            ] },
        }));
        let banisher = s.card(BANISHER).clone();
        let [reno, vanilla, archivist] = [RENO, VANILLA, ARCHIVIST].map(|def| s.card(def).clone());
        let trade = trade_value(s.state(), &banisher, &vanilla.id, Prices::NONE);
        assert!(trade.kills && trade.splash_kills);
        s.attack(&banisher, &vanilla)
            .expect_in_zone(&reno, "exile")
            .expect_in_zone(&vanilla, "exile")
            .expect_in_zone(&archivist, "exile");
    }

    /// R4065000, R7203005: a 4/4 on the side on turn its Burn 5 destroys attacks nothing next turn; with Burn
    /// 3 it does. A Radiant Wrong-House Attacker its Toxic 5 destroys is back with Rush (R83): a Unit, not the
    /// hero; under Burn 5, off turn, it attacks either first.
    #[test]
    fn r4065000_r7203005_a_unit_its_burn_destroys_first_could_attack_no_one_next_turn() {
        jackioh_cards::register_all();
        let mut s = scenario(json!({ "p1": { "field": [VANILLA] }, "p2": { "field": [OOMEN] } }));
        let at_oomen = AttackTarget::Unit {
            instance: s.card(OOMEN).clone(),
        };
        let could = |s: &Scenario| could_attack_next_turn(s.state(), s.card(VANILLA), &at_oomen);
        assert!(could(&s));
        s.card_mut(VANILLA).counters.burn = Some(5);
        assert!(!could(&s));
        s.card_mut(VANILLA).counters.burn = Some(3);
        assert!(could(&s));
        s.card_mut(VANILLA).counters.burn = Some(5);
        let vanilla = s.card(VANILLA).clone();
        s.end_turn().expect_in_zone(&vanilla, "graveyard");

        let mut s = scenario(json!({
            "p1": { "field": [OOMEN] },
            "p2": { "field": [{ "def": WRONG_HOUSE, "radiant": true, "counters": { "toxic": 5 } }] },
        }));
        let at_oomen = AttackTarget::Unit {
            instance: s.card(OOMEN).clone(),
        };
        let hero = AttackTarget::Hero { player: PlayerId::P1 };
        let could = |s: &Scenario, target: &AttackTarget| {
            could_attack_next_turn(s.state(), s.card(WRONG_HOUSE), target)
        };
        assert!(could(&s, &at_oomen));
        assert!(!could(&s, &hero));
        let attacker = s.card_mut(WRONG_HOUSE);
        attacker.counters.toxic = None;
        attacker.counters.burn = Some(5);
        assert!(could(&s, &at_oomen));
        assert!(could(&s, &hero));
    }

    /// FvH #37 Old Grum, a (2) 20/20 GIGA its own text keeps summoning sick until it is Reborn (R5237004).
    const GRUM: &str = "felinorsvshumans-037";

    /// R5745000: a never-Reborn Old Grum could attack no one on its next turn; Rush lets it at a Unit, Charge
    /// at the hero too, and once it has come back by Reborn it could attack either.
    #[test]
    fn r5745000_a_kept_sick_grum_could_attack_next_turn_only_with_rush_or_charge() {
        jackioh_cards::register_all();
        let board = || {
            scenario(json!({
                "p1": { "field": [{ "def": OOMEN, "lane": 4 }] },
                "p2": { "field": [{ "def": GRUM, "lane": 1 }] },
            }))
        };
        let mut s = board();
        let at_oomen = AttackTarget::Unit {
            instance: s.card(OOMEN).clone(),
        };
        let hero = AttackTarget::Hero { player: PlayerId::P1 };
        let could =
            |s: &Scenario, target: &AttackTarget| could_attack_next_turn(s.state(), s.card(GRUM), target);
        assert!(!could(&s, &at_oomen));
        assert!(!could(&s, &hero));
        s.card_mut(GRUM).granted_keywords.push(Keyword::Rush);
        assert!(could(&s, &at_oomen));
        assert!(!could(&s, &hero));
        s.card_mut(GRUM).granted_keywords.push(Keyword::Charge);
        assert!(could(&s, &at_oomen));
        assert!(could(&s, &hero));

        let mut s = board();
        s.card_mut(GRUM).reborn_spent = Some(true);
        assert!(could(&s, &at_oomen));
        assert!(could(&s, &hero));
    }

    /// S+ #42 Force Projector, a Field Spell: the first 5 damage its side would take each turn is nullified.
    const PROJECTOR: &str = "stinkyscapeplus-042";
    /// S+ #153 Noxious Rounds before #7203: "Damage dealt is Toxic." (`converting`).
    const NOXIOUS: &str = "stinkyscapeplus-153";
    /// A 3/3 with no text.
    const THREE_THREE: &str = "stand-in (1) 3/3";
    /// The life p1's hero starts `armed` boards at, below its starting life so a heal shows.
    const ARMED_LIFE: i32 = 20;

    /// R7203002: no card prints the conversion now; this registers Noxious Rounds' old one (R767000).
    fn converting() {
        let converts = jackioh_engine::Script {
            static_flags: Some(jackioh_engine::StaticFlags {
                damage_is_toxic: Some(true),
                ..jackioh_engine::StaticFlags::default()
            }),
            ..jackioh_engine::Script::default()
        };
        let mut scripts = jackioh_cards::scripts_of();
        scripts.insert(
            NOXIOUS.to_string(),
            jackioh_engine::CardScripts {
                base: converts.clone(),
                radiant: converts,
            },
        );
        jackioh_engine::testkit::register_scripts(scripts);
    }

    /// `duel` with a face-up Force Projector on each side `pools` names and p1's hero at `ARMED_LIFE`, and
    /// Noxious Rounds `converting`.
    fn armed(
        attacker: Value,
        attacker_keywords: &[Keyword],
        target: Value,
        target_keywords: &[Keyword],
        pools: (bool, bool),
    ) -> (Scenario, String, String) {
        jackioh_cards::register_all();
        converting();
        // Four cards, so no side is about to fatigue (R9738000).
        let library = [VANILLA; 4];
        let mut p1 = json!({ "health": ARMED_LIFE, "field": [attacker], "library": library });
        let mut p2 = json!({ "field": [target], "library": library });
        for (side, pool) in [(&mut p1, pools.0), (&mut p2, pools.1)] {
            if pool {
                side["backrow"] = json!([{ "def": PROJECTOR, "faceUp": true }]);
            }
        }
        let mut s = scenario(json!({ "seed": "ai-pools-and-conversion", "p1": p1, "p2": p2 }));
        for player in [PlayerId::P1, PlayerId::P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        let attacker_id = active_units_of(s.state(), PlayerId::P1)[0].id.clone();
        let target_id = active_units_of(s.state(), PlayerId::P2)[0].id.clone();
        for (id, keywords) in [(&attacker_id, attacker_keywords), (&target_id, target_keywords)] {
            s.card_mut(id.as_str())
                .granted_keywords
                .extend(keywords.iter().cloned());
        }
        (s, attacker_id, target_id)
    }

    /// A Rounds card overridden to a 6/2, as its Radiant face is.
    fn rounds_six_two(rounds: &str) -> Value {
        json!({ "def": rounds, "statsOverride": { "attack": 6, "health": 2 } })
    }

    /// R4064000, §4.4 step 3b: p2's Force Projector soaks a 4 whole, then 1 of a 3, which kills nothing.
    #[test]
    fn r4064000_one_pool_soaks_two_blows_once() {
        let (s, attacker, target) = armed(json!(VANILLA), &[], json!(THREE_THREE), &[], (false, true));
        let from = side_of(s.state(), s.card(attacker.as_str()));
        let mut to = side_of(s.state(), s.card(target.as_str()));
        assert_eq!((from.pool, to.pool), (0, 5));
        let first = blow(&from, 4, false, &to);
        assert_eq!((first.dealt, first.soaked, first.kills), (0, 4, false));
        to.pool -= first.soaked;
        let second = blow(&from, 3, false, &to);
        assert_eq!((second.dealt, second.soaked, second.kills), (2, 1, false));
    }

    /// R4064001, §4.4 step 3a: a 6/2 Noxious Rounds' hit on a 3/3 is Toxic 6, no damage: no kill, no
    /// Lifesteal heal, a counter worth something; a Divine Shield still takes it (step 1), as in the engine.
    /// (S+ #151 Volcanic Rounds no longer converts, R4783001.)
    #[test]
    fn r4064001_a_converted_blow_kills_nothing_and_heals_nothing() {
        let rounds = NOXIOUS;
        let (s, attacker, target) = armed(
            rounds_six_two(rounds),
            &[],
            json!(THREE_THREE),
            &[],
            (false, false),
        );
        let (state, a, t) = (s.state(), s.card(attacker.as_str()), s.card(target.as_str()));
        let read = blow(&side_of(state, a), 6, false, &side_of(state, t));
        assert_eq!(
            (read.dealt, read.kills, read.soaked, read.converted),
            (0, false, 0, 6),
            "{rounds}"
        );
        assert!(!kills_and_survives(state, a, t), "{rounds}");
        assert!(!trade_value(state, a, &target, Prices::NONE).kills, "{rounds}");

        let shielded = |keywords: &[Keyword]| {
            let (s, attacker, target) = armed(
                rounds_six_two(rounds),
                keywords,
                json!(THREE_THREE),
                &[],
                (false, false),
            );
            trade_value(s.state(), s.card(attacker.as_str()), &target, Prices::NONE)
        };
        let plain = shielded(&[Keyword::DivineShield]);
        let lifesteal = shielded(&[Keyword::DivineShield, Keyword::Lifesteal]);
        assert!(!plain.kills && plain.value > 0.0, "{rounds}: {}", plain.value);
        assert!((lifesteal.value - plain.value).abs() < 1e-9, "{rounds}");

        let (s, attacker, target) = armed(
            rounds_six_two(rounds),
            &[],
            json!(THREE_THREE),
            &[Keyword::DivineShield],
            (false, false),
        );
        let popped = blow(
            &side_of(s.state(), s.card(attacker.as_str())),
            6,
            false,
            &side_of(s.state(), s.card(target.as_str())),
        );
        assert!(popped.pops_shield && popped.converted == 0, "{rounds}");

        let (mut s, attacker, target) = armed(
            rounds_six_two(rounds),
            &[Keyword::DivineShield, Keyword::Lifesteal],
            json!(THREE_THREE),
            &[],
            (false, false),
        );
        s.attack(attacker.as_str(), target.as_str());
        let struck = s.card(target.as_str());
        assert_eq!(unit_view(s.state(), struck).health, 3, "{rounds}");
        assert_eq!(jackioh_engine::toxic_on(struck), 6, "{rounds}");
        assert_eq!(
            s.state().players[PlayerId::P1].hero.health,
            ARMED_LIFE,
            "{rounds}"
        );
    }

    /// R4064001, R4064000: on a hero at 6, a 6/2 Noxious Rounds' hit is worth its counter's ticks, a 6/4
    /// Mr. Vanilla's the win; behind p2's Force Projector it deals 1, as in the engine.
    #[test]
    fn r4064001_r4064000_face_value_reads_the_counter_and_the_pool() {
        const LIFE: i32 = 6;
        let at_six = |attacker: Value, pool: bool| {
            let (mut s, attacker, _) = armed(attacker, &[], json!(THREE_THREE), &[], (false, pool));
            s.state_mut().players[PlayerId::P2].hero.health = LIFE;
            (s, attacker)
        };
        let (s, attacker) = at_six(rounds_six_two(NOXIOUS), false);
        let value = face_value(s.state(), s.card(attacker.as_str()), PlayerId::P2, false);
        assert!(value > 0.0 && value < AI_EVAL.win, "{value}");
        let vanilla = json!({ "def": VANILLA, "statsOverride": { "attack": 6, "health": 4 } });
        let (s, attacker) = at_six(vanilla.clone(), false);
        let value = face_value(s.state(), s.card(attacker.as_str()), PlayerId::P2, false);
        assert!((value - AI_EVAL.win).abs() < 1e-9, "{value}");

        let (mut s, attacker) = at_six(vanilla, true);
        let value = face_value(s.state(), s.card(attacker.as_str()), PlayerId::P2, false);
        assert!((value - AI_REPLY.face_per_damage).abs() < 1e-9, "{value}");
        s.attack(attacker.as_str(), "hero");
        assert_eq!(s.state().players[PlayerId::P2].hero.health, LIFE - 1);
    }

    /// R9321000, R4064001: a 6/2 Noxious Rounds that surely crits adds the counter a Pierce 12/2's hit would,
    /// past the hero's Armor, as the engine deals it.
    #[test]
    fn r9321000_a_converting_crit_adds_the_doubled_counter() {
        let at = |attack: i32, keyword: Keyword| {
            let rounds = json!({ "def": NOXIOUS, "statsOverride": { "attack": attack, "health": 2 } });
            let (mut s, attacker, _) = armed(rounds, &[keyword], json!(THREE_THREE), &[], (false, false));
            s.state_mut().players[PlayerId::P2].hero.armor = 2;
            let value = face_value(s.state(), s.card(attacker.as_str()), PlayerId::P2, false);
            s.attack(attacker.as_str(), "hero");
            (value, jackioh_engine::hero_toxic_of(s.state(), PlayerId::P2))
        };
        let (crit, toxic) = at(6, Keyword::Crit { n: 100 });
        let (pierce, as_pierce) = at(12, Keyword::Pierce);
        assert_eq!((toxic, as_pierce), (12, 12));
        assert_eq!(crit.to_bits(), pierce.to_bits(), "{crit} vs {pierce}");
        assert!(crit > at(6, Keyword::Pierce).0, "{crit}");
    }

    /// S+ #37 Scorch, a 3/5 Ranged Pierce attacking only the Unit across from it: "Damage Burns." (R9131007)
    const SCORCH: &str = "stinkyscapeplus-037";
    /// S+ #111 Mace, a 2/2 Ranged: "Damage Burns."
    const MACE: &str = "stinkyscapeplus-111";
    /// S+ #114 Reign, a 12/8 Ranged Windfury Cleave with Armor 5: "Damage Burns."
    const REIGN: &str = "stinkyscapeplus-114";
    /// S+ #151 Volcanic Rounds: "Damage Burns." (R4783001)
    const VOLCANIC: &str = "stinkyscapeplus-151";
    /// S+ #152 Venomous Rounds: "Damage applies Toxic." (R9131007)
    const VENOMOUS: &str = "stinkyscapeplus-152";
    /// An 8/8 with no text.
    const EIGHT_EIGHT: &str = "stand-in (1) 8/8";
    /// A 6/6 with no text.
    const SIX_SIX: &str = "stand-in (1) 6/6";

    /// R5229000: what `burn` more Burn and `toxic` more Toxic cost `unit` after a blow dealt it `dealt`.
    fn rider_cost(state: &GameState, unit: &CardInstance, dealt: i32, burn: i32, toxic: i32) -> f64 {
        let mut struck = unit.clone();
        struck.damage += dealt;
        let mut afflicted = struck.clone();
        if burn > 0 {
            afflicted.counters.burn = Some(jackioh_engine::burn_on(&struck) + burn);
        }
        if toxic > 0 {
            afflicted.counters.toxic = Some(jackioh_engine::toxic_on(&struck) + toxic);
        }
        unit_worth(state, &struck, &AI_EVAL, Prices::NONE)
            - unit_worth(state, &afflicted, &AI_EVAL, Prices::NONE)
    }

    /// R5229000, §4.4 step 7, as in the engine: Scorch's 3 on Mr. Vanilla Burns 3, a 6/2 Volcanic Rounds' 6
    /// on an 8/8 Burns 6, a 6/2 Venomous Rounds' applies Toxic 6, a body with no rider none.
    #[test]
    fn r5229000_blow_reads_the_riders_a_hit_leaves_on_a_survivor() {
        let cases = [
            ("Scorch", json!(SCORCH), json!(VANILLA), (3, false, 3, 0)),
            (
                "Volcanic Rounds",
                rounds_six_two(VOLCANIC),
                json!(EIGHT_EIGHT),
                (6, false, 6, 0),
            ),
            (
                "Venomous Rounds",
                rounds_six_two(VENOMOUS),
                json!(EIGHT_EIGHT),
                (6, false, 0, 6),
            ),
            (
                "Mr. Vanilla",
                json!(VANILLA),
                json!(EIGHT_EIGHT),
                (4, false, 0, 0),
            ),
        ];
        for (name, attacker, target, read) in cases {
            let (mut s, attacker, target) = armed(attacker, &[], target, &[], (false, false));
            let out = fight(s.state(), s.card(attacker.as_str()), s.card(target.as_str())).out;
            assert_eq!(
                (out.dealt, out.kills, out.rider_burn, out.rider_toxic),
                read,
                "{name}"
            );
            s.attack(attacker.as_str(), target.as_str());
            let struck = s.card(target.as_str());
            assert_eq!(struck.damage, read.0, "{name}");
            assert_eq!(
                (jackioh_engine::burn_on(struck), jackioh_engine::toxic_on(struck)),
                (read.2, read.3),
                "{name}: the engine adds what the read says"
            );
        }
    }

    /// R5229000, as in the engine: kills (a 6/2 Volcanic Rounds on a 6/6, a Poisonous Scorch on Mr. Vanilla),
    /// a shield, an Indestructible Unit, nothing to strike with, a Force Projector soaking whole.
    #[test]
    fn r5229000_blow_adds_no_rider_on_a_kill_a_shield_an_indestructible_or_a_hit_dealing_nothing() {
        let (mut s, attacker, target) =
            armed(rounds_six_two(VOLCANIC), &[], json!(SIX_SIX), &[], (false, false));
        let out = fight(s.state(), s.card(attacker.as_str()), s.card(target.as_str())).out;
        assert_eq!(
            (out.dealt, out.kills, out.rider_burn, out.rider_toxic),
            (6, true, 0, 0)
        );
        s.attack(attacker.as_str(), target.as_str());
        s.expect_in_zone(target.as_str(), "graveyard");

        let (mut s, attacker, target) = armed(
            json!(SCORCH),
            &[Keyword::Poisonous],
            json!(VANILLA),
            &[],
            (false, false),
        );
        let out = fight(s.state(), s.card(attacker.as_str()), s.card(target.as_str())).out;
        assert_eq!(
            (out.dealt, out.kills, out.rider_burn, out.rider_toxic),
            (3, true, 0, 0)
        );
        s.attack(attacker.as_str(), target.as_str());
        s.expect_in_zone(target.as_str(), "graveyard");

        for keyword in [Keyword::DivineShield, Keyword::Indestructible] {
            let (mut s, attacker, target) = armed(
                rounds_six_two(VOLCANIC),
                &[],
                json!(EIGHT_EIGHT),
                std::slice::from_ref(&keyword),
                (false, false),
            );
            let out = fight(s.state(), s.card(attacker.as_str()), s.card(target.as_str())).out;
            assert_eq!(
                (out.dealt, out.kills, out.rider_burn, out.rider_toxic),
                (0, false, 0, 0),
                "{keyword:?}"
            );
            s.attack(attacker.as_str(), target.as_str());
            assert_eq!(jackioh_engine::burn_on(s.card(target.as_str())), 0, "{keyword:?}");
        }

        let (mut s, attacker, target) = armed(json!(SCORCH), &[], json!(VANILLA), &[], (false, true));
        let (from, to) = (
            side_of(s.state(), s.card(attacker.as_str())),
            side_of(s.state(), s.card(target.as_str())),
        );
        assert!(from.riders.burn_dealt);
        let nothing = blow(&from, 0, false, &to);
        assert_eq!(
            (nothing.dealt, nothing.rider_burn, nothing.rider_toxic),
            (0, 0, 0)
        );
        let soaked = blow(&from, 4, false, &to);
        assert_eq!(
            (soaked.dealt, soaked.soaked, soaked.rider_burn, soaked.rider_toxic),
            (0, 4, 0, 0)
        );
        s.attack(attacker.as_str(), target.as_str());
        let struck = s.card(target.as_str());
        assert_eq!((struck.damage, jackioh_engine::burn_on(struck)), (0, 0));
    }

    /// R5229000: Scorch's chip on Mr. Vanilla adds its Burn 3, lethal at the end of its turn (R7203000); a
    /// 6/2 Volcanic Rounds' 6 on an 8/8 Burn 6, a 6/2 Venomous Rounds' Toxic 6, Volcanic Rounds' kill of a 6/6
    /// none. Mr. Vanilla's kill of a Mace costs its Burn 2.
    #[test]
    fn r5229000_trade_value_prices_a_rider_on_the_survivor_and_the_strike_back() {
        let chip = AI_REPLY.chip_per_damage;
        let close = |value: f64, expected: f64, name: &str| {
            assert!((value - expected).abs() < 1e-9, "{name}: {value} vs {expected}");
        };

        let (mut s, attacker, target) = armed(json!(SCORCH), &[], json!(VANILLA), &[], (false, false));
        let (state, a, t) = (s.state(), s.card(attacker.as_str()), s.card(target.as_str()));
        let burn = rider_cost(state, t, 3, 3, 0);
        assert!(burn > 0.0, "{burn}");
        close(
            trade_value(state, a, &target, Prices::NONE).value,
            chip * 3.0 + burn,
            "Scorch",
        );
        s.attack(attacker.as_str(), target.as_str());
        s.end_turn().end_turn();
        s.expect_in_zone(target.as_str(), "graveyard");

        for (name, rounds, burn, toxic) in [
            ("Volcanic Rounds", VOLCANIC, 6, 0),
            ("Venomous Rounds", VENOMOUS, 0, 6),
        ] {
            let (s, attacker, target) = armed(
                rounds_six_two(rounds),
                &[],
                json!(EIGHT_EIGHT),
                &[],
                (false, false),
            );
            let (state, a, t) = (s.state(), s.card(attacker.as_str()), s.card(target.as_str()));
            let riders = rider_cost(state, t, 6, burn, toxic);
            assert!(riders > 0.0, "{name}: {riders}");
            close(
                trade_value(state, a, &target, Prices::NONE).value,
                chip * 6.0 + riders - kill_worth(state, a, &AI_EVAL, Prices::NONE),
                name,
            );
        }

        let (s, attacker, target) = armed(rounds_six_two(VOLCANIC), &[], json!(SIX_SIX), &[], (false, false));
        let (state, a, t) = (s.state(), s.card(attacker.as_str()), s.card(target.as_str()));
        assert_eq!(fight(state, a, t).out.rider_burn, 0);
        close(
            trade_value(state, a, &target, Prices::NONE).value,
            kill_worth(state, t, &AI_EVAL, Prices::NONE) - kill_worth(state, a, &AI_EVAL, Prices::NONE),
            "Volcanic Rounds' kill",
        );

        let (s, attacker, target) = armed(json!(VANILLA), &[], json!(MACE), &[], (false, false));
        let (state, a, t) = (s.state(), s.card(attacker.as_str()), s.card(target.as_str()));
        let back = fight(state, a, t).back;
        assert_eq!((back.dealt, back.kills, back.rider_burn), (2, false, 2));
        let burn = rider_cost(state, a, 2, 2, 0);
        assert!(burn > 0.0, "{burn}");
        close(
            trade_value(state, a, &target, Prices::NONE).value,
            kill_worth(state, t, &AI_EVAL, Prices::NONE) - burn,
            "into Mace",
        );
    }

    /// R5229000: a Reign hit on a hero at 30 is a plain 10 plus its Burn 10's ticks (`hero_ticks_added`), as
    /// the engine adds it; on a hero at 10 the win alone.
    #[test]
    fn r5229000_face_value_adds_the_ticks_of_a_riders_burn() {
        let at = |attacker: Value, life: i32| {
            let (mut s, attacker, _) = armed(attacker, &[], json!(THREE_THREE), &[], (false, false));
            s.state_mut().players[PlayerId::P2].hero.health = life;
            (s, attacker)
        };
        let ten = json!({ "def": VANILLA, "statsOverride": { "attack": 10, "health": 4 } });
        let (s, reign) = at(json!(REIGN), 30);
        let (p, plain) = at(ten, 30);
        let ticks =
            crate::evaluate::hero_ticks_added(s.state(), PlayerId::P2, Affliction::Burn, 10, &AI_EVAL);
        let added = AI_REPLY.face_per_damage * AI_EVAL.hero_affliction * f64::from(ticks);
        assert!(added > 0.0, "{added}");
        let read = face_value(s.state(), s.card(reign.as_str()), PlayerId::P2, false);
        let ten_alone = face_value(p.state(), p.card(plain.as_str()), PlayerId::P2, false);
        assert!(
            (ten_alone - 10.0 * AI_REPLY.face_per_damage).abs() < 1e-9,
            "{ten_alone}"
        );
        assert!((read - ten_alone - added).abs() < 1e-9, "{read} vs {ten_alone}");

        let (s, reign) = at(json!(REIGN), 10);
        let read = face_value(s.state(), s.card(reign.as_str()), PlayerId::P2, false);
        assert!((read - AI_EVAL.win).abs() < 1e-9, "{read}");

        let (mut s, reign) = at(json!(REIGN), 30);
        s.attack(reign.as_str(), "hero");
        assert_eq!(s.state().players[PlayerId::P2].hero.health, 20);
        assert_eq!(jackioh_engine::hero_burn_of(s.state(), PlayerId::P2), 10);
    }

    /// R5229000: the greedy yardstick stays frozen.
    #[test]
    fn r5229000_the_rider_flag_is_on_in_ai_eval_and_off_in_greedy_eval() {
        const { assert!(AI_EVAL.damage_rider_read) };
        const { assert!(!crate::config::GREEDY_EVAL.damage_rider_read) };
    }

    /// R5310000: a 2/2 into the enemy hero's own Armor 3 deals nothing but wears 1, ranked at its worth.
    #[test]
    fn r5310000_the_move_order_ranks_a_hit_on_an_armored_hero_above_nothing() {
        let two_two = json!({ "def": VANILLA, "statsOverride": { "attack": 2, "health": 2 } });
        let (mut s, attacker_id, _) = armed(two_two, &[], json!(THREE_THREE), &[], (false, false));
        s.state_mut().players[PlayerId::P2].hero.armor = 3;
        let attack = ActionBody::Attack {
            attacker_id,
            target_id: format!("hero-{}", PlayerId::P2.as_str()),
        };
        let value = front_value(s.state(), PlayerId::P1, &attack, false, Prices::NONE);
        assert!(value > 0.0, "{value}");
        assert!(
            (value - AI_EVAL.hero_armor * AI_REPLY.face_per_damage).abs() < 1e-9,
            "{value}"
        );
    }

    /// As `bodies`, for `r4064000_r4064001_the_trade_reads_agree_with_the_combat_forecast`.
    fn pool_bodies() -> Vec<(&'static str, &'static str, Vec<Keyword>)> {
        vec![
            ("Mr. Vanilla", VANILLA, vec![]),
            ("Noxious Rounds", NOXIOUS, vec![]),
            ("Divine Shield", VANILLA, vec![Keyword::DivineShield]),
            ("Poisonous", VANILLA, vec![Keyword::Poisonous]),
            ("First Strike", VANILLA, vec![Keyword::FirstStrike]),
            ("Indestructible", VANILLA, vec![Keyword::Indestructible]),
            ("First Strike Noxious", NOXIOUS, vec![Keyword::FirstStrike]),
            ("Poisonous Noxious Rounds", NOXIOUS, vec![Keyword::Poisonous]),
        ]
    }

    /// R4064000, R4064001: `reads_as_forecast` on every legal attack between `pool_bodies`, with or without
    /// a Force Projector either side (R4032000).
    #[test]
    fn r4064000_r4064001_the_trade_reads_agree_with_the_combat_forecast() {
        let bodies = pool_bodies();
        let settings = [(false, false), (true, false), (false, true), (true, true)];
        let mut checked = 0;
        for pools in settings {
            for (a, attacker_card, attacker_keywords) in &bodies {
                for (t, target_card, target_keywords) in &bodies {
                    let (s, attacker_id, target_id) = armed(
                        json!(attacker_card),
                        attacker_keywords,
                        json!(target_card),
                        target_keywords,
                        pools,
                    );
                    let state = s.state();
                    let attacker = find_instance(state, &attacker_id).expect("the attacker");
                    for entry in combat_forecast(state, PlayerId::P1).attacks {
                        if entry.target_id.starts_with("hero-") {
                            continue;
                        }
                        assert_eq!(entry.target_id, target_id, "{a} into {t}, {pools:?}");
                        reads_as_forecast(state, attacker, &entry, &format!("{a} into {t}, {pools:?}"));
                        checked += 1;
                    }
                }
            }
        }
        assert_eq!(checked, settings.len() * bodies.len() * bodies.len());
    }

    /// R4171000: the agreement test's seeded random-policy games, at least and at most, and its floors:
    /// Unit-target attacks judged, distinct cards (`def_id`s) at either end of one, and attacks a First
    /// Strike defender stopped that would deal damage or pop a shield. Decks vary (a new pool card deals
    /// others, R380), so it plays on until the floors are met.
    const FORECAST_AGREEMENT_GAMES: usize = 16;
    const FORECAST_AGREEMENT_MAX_GAMES: usize = 256;
    const FORECAST_AGREEMENT_MIN_ATTACKS: usize = 1000;
    const FORECAST_AGREEMENT_MIN_CARDS: usize = 150;
    const FORECAST_AGREEMENT_MIN_STOPPED: usize = 5;

    /// What `forecast_agreement_game` has judged so far.
    #[derive(Default)]
    struct ForecastTally {
        judged: usize,
        stopped: usize,
        /// Neighbours a Cleave hit in the attacks judged.
        splashes: usize,
        met: IndexSet<String>,
    }

    /// R4171000, R3100000: on every state of game `game` of SPEC §10.7's random policy, decks from every set,
    /// each Unit-target forecast entry is the static trader's `fight` (dealt, up to the target's health for
    /// Trample, §4.4 step 5; taken; kill; survival; pop), `kills_and_survives` and `splashes` (R9320000).
    fn forecast_agreement_game(game: usize, tally: &mut ForecastTally) {
        let seed = format!("forecast-agreement:{game}");
        let deck = |seat: PlayerId| {
            build_ai_deck(
                &mut Rng::new(&format!("{seed}:deck:{}", seat.as_str()), 0),
                DECK_SIZE,
                &AiDeckOptions {
                    banned: Some(vec![]),
                    gated_sets: Some(vec![]),
                    ..AiDeckOptions::default()
                },
            )
        };
        let config = MatchConfig {
            seed: seed.clone(),
            decks: (deck(PlayerId::P1), deck(PlayerId::P2)),
            handicaps: None,
            controllers: PerPlayer {
                p1: SeatController::Random,
                p2: SeatController::Random,
            },
            max_actions: None,
            setup: MatchSetup::default(),
        };
        let mut states: Vec<GameState> = Vec::new();
        {
            let mut hooks = MatchHooks {
                after_action: Some(Box::new(
                    |_before: &GameState, after: &GameState, _seat: PlayerId, _action: &ActionBody| {
                        states.push(after.clone());
                    },
                )),
                ..MatchHooks::default()
            };
            play_match(&config, &mut hooks);
        }
        for (index, state) in states.iter().enumerate() {
            for seat in [PlayerId::P1, PlayerId::P2] {
                // R5238001: the forecast believes what `seat` is shown, a secret grant's disguise
                // (FvH #46's Fragile on both its Units) included, as the AI's `redact`ed copy does.
                let mut believed = state.clone();
                jackioh_engine::effects::secret_grant::believe_secret_grants(&mut believed, seat);
                let state = &believed;
                for entry in combat_forecast(state, seat).attacks {
                    if entry.target_id.starts_with("hero-") {
                        continue;
                    }
                    let attacker = find_instance(state, &entry.attacker_id).expect("the attacker");
                    let target = find_instance(state, &entry.target_id).expect("the target");
                    // R4379000: the forecast counts the state check's passes after combat (an
                    // aura's source dying first); the AI's trade reads don't.
                    let aimed = attack_target_of(state, &entry.target_id).expect("a listed target");
                    if attack_deaths(state, attacker, &aimed)
                        .passes
                        .iter()
                        .skip(1)
                        .flatten()
                        .any(|id| *id == attacker.id || *id == target.id)
                    {
                        continue;
                    }
                    // R5865607: the forecast rolls no crit; the trade read doubles a sure one (R5865500).
                    // R5865608: so is an unspent first-attack rider's crit, which only the attacker's side has.
                    if crate::crits::sure_crit(state, attacker)
                        || crate::crits::sure_crit(state, target)
                        || pending_rider(state, attacker).0
                    {
                        continue;
                    }
                    tally.met.insert(attacker.def_id.clone());
                    tally.met.insert(target.def_id.clone());
                    let read = fight(state, attacker, target);
                    let trample = has_keyword(&read.a.view.keywords, KeywordKind::Trample);
                    // §4.4 step 5: a Trample hit deals the unit no more than its health.
                    let on_unit = |dealt: i32, to: &Side| {
                        if trample {
                            dealt.min(to.view.health.max(0))
                        } else {
                            dealt
                        }
                    };
                    let dealt = on_unit(read.out.dealt, &read.t);
                    let ours = (
                        dealt,
                        read.back.dealt,
                        read.kills,
                        !read.dies,
                        read.out.pops_shield,
                        kills_and_survives(state, attacker, target),
                    );
                    let theirs = (
                        entry.dealt,
                        entry.taken,
                        entry.kills,
                        entry.survives,
                        entry.pops,
                        entry.kills && entry.survives,
                    );
                    assert_eq!(
                        ours,
                        theirs,
                        "{seed}, after action {index}: {} ({}, radiant {}) into {} ({}, radiant {}); \
                         (dealt, taken, kills, survives, pops, kills_and_survives), the AI's then the \
                         forecast's; {} attacks judged, {} cards met so far",
                        attacker.id,
                        attacker.def_id,
                        attacker.radiant,
                        target.id,
                        target.def_id,
                        target.radiant,
                        tally.judged,
                        tally.met.len(),
                    );
                    // R9320000: what the Cleave deals each neighbor, by its id, and the shields it pops.
                    let splashed = splashes(state, attacker, target, &read);
                    let ours: IndexMap<&str, (i32, bool)> = splashed
                        .iter()
                        .map(|hit| {
                            let dealt = on_unit(hit.blow.dealt, &hit.side);
                            (hit.unit.id.as_str(), (dealt, hit.blow.pops_shield))
                        })
                        .collect();
                    let theirs: IndexMap<&str, (i32, bool)> = entry
                        .splash
                        .iter()
                        .map(|hit| (hit.instance_id.as_str(), (hit.dealt, hit.pops)))
                        .collect();
                    assert_eq!(
                        ours, theirs,
                        "{seed}, after action {index}: the splash of {} ({}) into {} ({}); (dealt, pops) by \
                         neighbor, the AI's then the forecast's",
                        attacker.id, attacker.def_id, target.id, target.def_id,
                    );
                    tally.splashes += ours.len();
                    if !read.lands {
                        let unstopped = blow(&read.a, read.combat.hit, read.combat.poisonous, &read.t);
                        if unstopped.dealt > 0 || unstopped.pops_shield {
                            tally.stopped += 1;
                        }
                    }
                    tally.judged += 1;
                }
            }
        }
    }

    /// R4171000: `forecast_agreement_game` on `FORECAST_AGREEMENT_GAMES` or more games, until its floors are met.
    #[test]
    fn r4171000_the_trade_reads_agree_with_the_combat_forecast_on_seeded_games() {
        jackioh_cards::register_all();
        let mut tally = ForecastTally::default();
        for game in 0..FORECAST_AGREEMENT_MAX_GAMES {
            let floors_met = tally.judged >= FORECAST_AGREEMENT_MIN_ATTACKS
                && tally.met.len() >= FORECAST_AGREEMENT_MIN_CARDS
                && tally.stopped >= FORECAST_AGREEMENT_MIN_STOPPED;
            if game >= FORECAST_AGREEMENT_GAMES && floors_met {
                break;
            }
            forecast_agreement_game(game, &mut tally);
        }
        let counts = format!(
            "{} attacks judged, {} cards met, {} stopped blows",
            tally.judged,
            tally.met.len(),
            tally.stopped
        );
        assert!(tally.judged >= FORECAST_AGREEMENT_MIN_ATTACKS, "{counts}");
        assert!(tally.met.len() >= FORECAST_AGREEMENT_MIN_CARDS, "{counts}");
        assert!(tally.stopped >= FORECAST_AGREEMENT_MIN_STOPPED, "{counts}");
    }

    /// R9320000: the wide sweep's games a third, and its first, past the ones a pull request plays. In
    /// thirds, so the test runner plays them side by side.
    const FORECAST_SWEEP_GAMES: usize = 100;
    const FORECAST_SWEEP_FIRST: usize = 100;

    fn forecast_sweep(third: usize) {
        jackioh_cards::register_all();
        let first = FORECAST_SWEEP_FIRST + third * FORECAST_SWEEP_GAMES;
        let mut tally = ForecastTally::default();
        for game in first..first + FORECAST_SWEEP_GAMES {
            forecast_agreement_game(game, &mut tally);
        }
        assert!(tally.judged >= FORECAST_AGREEMENT_MIN_ATTACKS, "{}", tally.judged);
        assert!(tally.splashes > 0, "no Cleave in {FORECAST_SWEEP_GAMES} games");
        println!(
            "games {first} to {}: {} attacks judged, {} cards met, {} stopped blows, {} splashes",
            first + FORECAST_SWEEP_GAMES - 1,
            tally.judged,
            tally.met.len(),
            tally.stopped,
            tally.splashes
        );
    }

    #[test]
    #[ignore = "daily: 100 games; r4171000_the_trade_reads_agree_with_the_combat_forecast_on_seeded_games plays 16 per pull request"]
    fn r9320000_the_trade_reads_agree_with_the_combat_forecast_on_a_wide_sweep_one() {
        forecast_sweep(0);
    }

    #[test]
    #[ignore = "daily: 100 games; r4171000_the_trade_reads_agree_with_the_combat_forecast_on_seeded_games plays 16 per pull request"]
    fn r9320000_the_trade_reads_agree_with_the_combat_forecast_on_a_wide_sweep_two() {
        forecast_sweep(1);
    }

    #[test]
    #[ignore = "daily: 100 games; r4171000_the_trade_reads_agree_with_the_combat_forecast_on_seeded_games plays 16 per pull request"]
    fn r9320000_the_trade_reads_agree_with_the_combat_forecast_on_a_wide_sweep_three() {
        forecast_sweep(2);
    }

    /// VG #162 Joule, a 6/12 (Radiant 12/24) with near-attack Armor 5 (Radiant 10).
    const JOULE: &str = "vainglorious-162";
    /// VG #28 Tension Bow: its side's first attack each turn crits.
    const TENSION_BOW: &str = "vainglorious-028";
    /// S #136 Magic Module, a 4/3 with Spell Damage +2.
    const MAGIC_MODULE: &str = "stinkyscape-136";
    /// IA #168 Impenetrable: its caster's Units are Immune until their next turn (R4591004).
    const IMPENETRABLE: &str = "infiniteassault-168";
    /// FvH #100.2 Human Golem, a 4/4 Immune to Felinors (R5237010).
    const HUMAN_GOLEM: &str = "felinorsvshumans-100-2";
    /// R9320000: the faces of Joule, each with an attacker's Attack its near Armor holds and its Health does not.
    const JOULE_FACES: [(bool, i32, i32); 2] = [(false, 13, 8), (true, 25, 15)];

    /// `def` with these stats in `lane`.
    fn body(def: &str, attack: i32, health: i32, lane: i32) -> Value {
        json!({ "def": def, "lane": lane, "statsOverride": { "attack": attack, "health": health } })
    }

    fn joule_at(lane: i32, radiant: bool) -> Value {
        json!({ "def": JOULE, "lane": lane, "radiant": radiant })
    }

    fn sides(p1: Value, p2: Value) -> Scenario {
        jackioh_cards::register_all();
        scenario(json!({ "p1": { "field": p1 }, "p2": { "field": p2 } }))
    }

    /// The forecast of the attack of p1's Unit in `from` on p2's in `to`, held to the AI's `fight` and splash.
    fn agreed(s: &Scenario, from: i32, to: i32) -> jackioh_engine::AttackForecast {
        let state = s.state();
        let (a, t) = (s.unit_at(PlayerId::P1, from), s.unit_at(PlayerId::P2, to));
        let entry = combat_forecast(state, PlayerId::P1)
            .attacks
            .into_iter()
            .find(|entry| entry.attacker_id == a.id && entry.target_id == t.id)
            .expect("the attack is forecast");
        let read = fight(state, &a, &t);
        assert_eq!(
            (read.out.dealt, read.back.dealt, read.kills, !read.dies),
            (entry.dealt, entry.taken, entry.kills, entry.survives),
            "from lane {from} to {to}: {entry:?}"
        );
        let splashed: Vec<(String, i32, bool)> = splashes(state, &a, &t, &read)
            .into_iter()
            .map(|hit| (hit.unit.id, hit.blow.dealt, hit.blow.kills))
            .collect();
        let forecast: Vec<(String, i32, bool)> = entry
            .splash
            .iter()
            .map(|hit| (hit.instance_id.clone(), hit.dealt, hit.kills))
            .collect();
        assert_eq!(splashed, forecast, "from lane {from} to {to}: {entry:?}");
        entry
    }

    /// The tier of that attack in the move order (1: a kill it survives).
    fn tier(s: &Scenario, from: i32, to: i32) -> i32 {
        let (a, t) = (s.unit_at(PlayerId::P1, from), s.unit_at(PlayerId::P2, to));
        attack_tier(s.state(), PlayerId::P1, &a.id, &t.id)
    }

    /// Whether the static trade counts a kill by that attack's Cleave.
    fn splash_kills(s: &Scenario, from: i32, to: i32) -> bool {
        let (a, t) = (s.unit_at(PlayerId::P1, from), s.unit_at(PlayerId::P2, to));
        trade_value(s.state(), &a, &t.id, Prices::NONE).splash_kills
    }

    /// R9320000, R7772002: from Joule's lane or the one beside it the hit leaves him standing; two away it kills.
    #[test]
    fn r9320000_joules_near_armor_holds_against_an_attack_from_a_near_lane() {
        for (radiant, attack, near_dealt) in JOULE_FACES {
            for (from, near) in [(1, true), (2, true), (3, false)] {
                let s = sides(
                    json!([body(VANILLA, attack, 25, from)]),
                    json!([joule_at(1, radiant)]),
                );
                let entry = agreed(&s, from, 1);
                let dealt = if near { near_dealt } else { attack };
                assert_eq!(
                    (entry.dealt, entry.kills),
                    (dealt, !near),
                    "radiant {radiant}, from {from}"
                );
                assert_eq!(
                    tier(&s, from, 1),
                    if near { 4 } else { 1 },
                    "radiant {radiant}, from {from}"
                );
            }
        }
    }

    /// R9320000, R346: Pierce skips it.
    #[test]
    fn r9320000_a_pierce_attacker_skips_joules_near_armor() {
        for (radiant, attack, _) in JOULE_FACES {
            let mut s = sides(
                json!([body(VANILLA, attack, 25, 1)]),
                json!([joule_at(1, radiant)]),
            );
            let attacker = s.unit_at(PlayerId::P1, 1).id;
            s.card_mut(&attacker).granted_keywords.push(Keyword::Pierce);
            let entry = agreed(&s, 1, 1);
            assert_eq!((entry.dealt, entry.kills), (attack, true), "radiant {radiant}");
            assert_eq!(tier(&s, 1, 1), 1, "radiant {radiant}");
        }
    }

    /// R9320000, R7772002: attacking from the lane across, he takes the whole strike back.
    #[test]
    fn r9320000_joules_strike_back_meets_no_near_armor() {
        for (radiant, attack, _) in JOULE_FACES {
            let s = sides(
                json!([joule_at(1, radiant)]),
                json!([body(VANILLA, attack, 99, 1)]),
            );
            let entry = agreed(&s, 1, 1);
            assert_eq!(
                (entry.taken, entry.survives),
                (attack, false),
                "radiant {radiant}"
            );
        }
    }

    /// `sides`, with Mr. Vanilla's scripts replaced by "Affected by Spell Damage" (R5865219): no shipped Unit
    /// has it, but a fusion can.
    fn spell_struck(p1: Value, p2: Value) -> Scenario {
        jackioh_cards::register_all();
        let affected = jackioh_engine::Script {
            static_flags: Some(jackioh_engine::StaticFlags {
                affected_by_spell_damage: Some(true),
                ..jackioh_engine::StaticFlags::default()
            }),
            ..jackioh_engine::Script::default()
        };
        let mut scripts = jackioh_cards::scripts_of();
        scripts.insert(
            VANILLA.to_string(),
            jackioh_engine::CardScripts {
                base: affected.clone(),
                radiant: affected,
            },
        );
        jackioh_engine::testkit::register_scripts(scripts);
        scenario(json!({ "p1": { "field": p1 }, "p2": { "field": p2 } }))
    }

    /// R9320000, R5865945: raised by its own side's Spell Damage only, and never from an Attack of 0.
    #[test]
    fn r9320000_a_unit_affected_by_spell_damage_strikes_and_strikes_back_raised() {
        let module = json!({ "def": MAGIC_MODULE, "lane": 5 });
        for (attack, own, dealt) in [(4, true, 6), (4, false, 4), (0, true, 0)] {
            let struck = json!([body(VANILLA, attack, 20, 1), module]);
            let other = json!([body(OOMEN, 1, 20, 1), module]);
            let bare = |field: &Value| json!([field[0]]);
            let (mine, theirs) = if own {
                (struck.clone(), bare(&other))
            } else {
                (bare(&struck), other.clone())
            };
            if attack > 0 {
                let s = spell_struck(mine.clone(), theirs.clone());
                assert_eq!(agreed(&s, 1, 1).dealt, dealt, "attack {attack}, own {own}");
            }
            let s = spell_struck(theirs, mine);
            assert_eq!(agreed(&s, 1, 1).taken, dealt, "strike back {attack}, own {own}");
        }
    }

    /// p1's `attack`/40 Nurse Cleaver in `lane`.
    fn cleaver_at(attack: i32, lane: i32) -> Value {
        body(CLEAVER, attack, 40, lane)
    }

    /// R9320000, R7772002: the Cleave's hits are the attacker's own, so Joule's near Armor meets them.
    #[test]
    fn r9320000_a_cleave_beside_joule_meets_his_near_armor() {
        for (radiant, attack, near_dealt) in JOULE_FACES {
            for (from, near) in [(2, true), (4, false)] {
                let s = sides(
                    json!([cleaver_at(attack, from)]),
                    json!([joule_at(1, radiant), body(OOMEN, 1, 99, 2)]),
                );
                let entry = agreed(&s, from, 2);
                let dealt = if near { near_dealt } else { attack };
                assert_eq!(entry.splash[0].dealt, dealt, "radiant {radiant}, from {from}");
                assert_eq!(splash_kills(&s, from, 2), !near, "radiant {radiant}, from {from}");
            }
        }
    }

    /// R9320000, R7619006: a 4/20 with Cleave kills the 1/6 beside its target only by the raise.
    #[test]
    fn r9320000_a_cleave_of_a_unit_affected_by_spell_damage_splashes_raised() {
        for (own, dealt) in [(true, 6), (false, 4)] {
            let mut mine = vec![body(VANILLA, 4, 20, 1)];
            if own {
                mine.push(json!({ "def": MAGIC_MODULE, "lane": 5 }));
            }
            let mut s = spell_struck(json!(mine), json!([body(OOMEN, 1, 6, 1), body(OOMEN, 1, 99, 2)]));
            let attacker = s.unit_at(PlayerId::P1, 1).id;
            s.card_mut(&attacker).granted_keywords.push(Keyword::Cleave);
            assert_eq!(agreed(&s, 1, 2).splash[0].dealt, dealt, "own {own}");
            assert_eq!(splash_kills(&s, 1, 2), own, "own {own}");
        }
    }

    /// R9320000: a neighbor whose side is Immune (R4591004), then one immune to the attacker's tag (R5237010).
    #[test]
    fn r9320000_a_cleave_beside_an_immune_unit_deals_it_nothing() {
        jackioh_cards::register_all();
        for immune in [false, true] {
            let mut s = scenario(json!({
                "active": "p2",
                "p1": { "field": [cleaver_at(9, 1)], "library": [VANILLA, VANILLA] },
                "p2": {
                    "field": [body(OOMEN, 1, 6, 1), body(OOMEN, 1, 99, 2)],
                    "hand": [IMPENETRABLE], "mana": 10, "library": [VANILLA, VANILLA, VANILLA],
                },
            }));
            if immune {
                s.play(IMPENETRABLE, json!({}));
            }
            s.end_turn();
            assert_eq!(s.state().active, PlayerId::P1);
            assert_eq!(agreed(&s, 1, 2).splash[0].dealt, if immune { 0 } else { 9 });
            assert_eq!(splash_kills(&s, 1, 2), !immune, "Immune {immune}");
        }
        for (attacker, immune) in [(BIG_FELINOR, true), (VANILLA, false)] {
            let mut s = sides(
                json!([body(attacker, 9, 40, 1)]),
                json!([{ "def": HUMAN_GOLEM, "lane": 1 }, body(BIG_FELINOR, 1, 99, 2)]),
            );
            let id = s.unit_at(PlayerId::P1, 1).id;
            s.card_mut(&id).granted_keywords.push(Keyword::Cleave);
            let target = s.unit_at(PlayerId::P2, 2).id;
            s.card_mut(&target).granted_keywords.push(Keyword::Taunt);
            assert_eq!(
                agreed(&s, 1, 2).splash[0].dealt,
                if immune { 0 } else { 9 },
                "{attacker}"
            );
            assert_eq!(splash_kills(&s, 1, 2), !immune, "{attacker}");
        }
    }

    /// R9320000, R5865608: the AI reads an unspent rider's crit, which the forecast leaves out (R5865607), so
    /// the seeded comparison skips it; spent, the two agree.
    #[test]
    fn r9320000_a_pending_tension_bow_crit_is_still_read_as_a_crit() {
        jackioh_cards::register_all();
        let mut s = scenario(json!({
            "p1": {
                "field": [body(VANILLA, 4, 20, 1)],
                "backrow": [{ "def": TENSION_BOW, "faceUp": true, "lane": 1 }],
            },
            "p2": { "field": [body(OOMEN, 1, 20, 1)] },
        }));
        let (a, t) = (s.unit_at(PlayerId::P1, 1), s.unit_at(PlayerId::P2, 1));
        assert!(pending_rider(s.state(), &a).0);
        let entry = combat_forecast(s.state(), PlayerId::P1)
            .attacks
            .into_iter()
            .find(|entry| entry.target_id == t.id)
            .expect("the attack is forecast");
        assert_eq!((fight(s.state(), &a, &t).out.dealt, entry.dealt), (8, 4));
        let turn = json!(s.state().turn);
        s.card_mut(TENSION_BOW)
            .memory
            .insert(jackioh_engine::items::FIRST_ATTACK_RIDDEN_KEY.to_string(), turn);
        assert_eq!(agreed(&s, 1, 1).dealt, 4, "spent");
    }
}

/// #6380: the three text-phrase holds (`SUPPORT_PHRASES`, `FREEING_PHRASES`, `REFILL_PHRASES`) against an
/// independent reading of every shipped face's text, so a reworded card falls out of a hold in CI and not
/// in practice games. The reading looks at words (a verb, the words it governs, what an "it" stands for),
/// where the holds look for phrases, and shares no list with them.
#[cfg(test)]
mod text_hold_pins {
    use jackioh_engine::registered_catalog;
    use jackioh_engine::testkit::{json, scenario};

    use super::*;

    /// Core #8 Mr. Vanilla, the card each face takes the place of in a hand.
    const FILLER: &str = "core-008";
    const SEAT: PlayerId = PlayerId::P1;

    fn bare(word: &str) -> &str {
        word.trim_matches(|c: char| ",;:\"()".contains(c))
    }

    fn closes_clause(word: &str) -> bool {
        word.ends_with([',', ';', ':'])
    }

    fn sentences(text: &str) -> Vec<Vec<&str>> {
        text.split(['.', '\n'])
            .map(|sentence| sentence.split_whitespace().collect::<Vec<_>>())
            .filter(|words| !words.is_empty())
            .collect()
    }

    fn mentions(words: &[&str], any_of: &[&str]) -> bool {
        words.iter().any(|word| any_of.contains(&bare(word)))
    }

    /// The words of the clause that ends just before `words[end]`.
    fn clause_before<'a>(words: &[&'a str], end: usize) -> Vec<&'a str> {
        let start = words[..end]
            .iter()
            .rposition(|word| closes_clause(word))
            .map_or(0, |at| at + 1);
        words[start..end].to_vec()
    }

    /// Whether the text hands Taunt or stats to a Unit Old Grum could be, or one in its owner's hand. Not an
    /// enemy's, a created, a Taunt, a Defense Position or a tag's one; an "it" or "them" stands for a Unit the same or
    /// the sentence before names, unless that one summons, fills, draws, adds or names Taunt or an enemy.
    fn reads_as_support(text: &str) -> bool {
        const VERBS: [&str; 6] = ["give", "gives", "have", "gain", "gains", "gets"];
        const BARRED: [&str; 4] = ["enemy", "created", "taunt", "plagiarized"];
        let in_defense = |recipient: &[&str]| {
            recipient
                .iter()
                .enumerate()
                .any(|(at, word)| *word == "defense" && !(at >= 2 && recipient[at - 2] == "be"))
        };
        const MADE: [&str; 6] = ["summon", "fill", "draw", "add", "taunt", "enemy"];
        let sentences = sentences(text);
        sentences.iter().enumerate().any(|(at, words)| {
            (0..words.len()).any(|verb_at| {
                let verb = bare(words[verb_at]);
                if !VERBS.contains(&verb) {
                    return false;
                }
                let after = &words[verb_at + 1..];
                let reach = after
                    .iter()
                    .position(|word| VERBS.contains(&bare(word)))
                    .unwrap_or(after.len());
                let Some(gift) = after[..reach]
                    .iter()
                    .position(|word| bare(word).starts_with('+') || bare(word) == "taunt")
                else {
                    return false;
                };
                let giving = verb.starts_with("give");
                let recipient: Vec<&str> = if giving {
                    after[..gift].iter().map(|word| bare(word)).collect()
                } else {
                    clause_before(words, verb_at)
                        .iter()
                        .map(|word| bare(word))
                        .collect()
                };
                if mentions(&recipient, &["unit", "units", "permanent", "permanents"]) {
                    return !mentions(&recipient, &BARRED) && !in_defense(&recipient);
                }
                if !giving || !matches!(recipient.as_slice(), ["it"] | ["them"]) {
                    return false;
                }
                let stands_for =
                    |words: &[&str]| mentions(words, &["unit", "units"]) && !mentions(words, &MADE);
                stands_for(&words[..verb_at]) || (at > 0 && stands_for(&sentences[at - 1]))
            })
        })
    }

    /// Whether the text vanillas a Unit, not an enemy or what attacks ("its target", Vainglorious #44), or
    /// makes one of its owner's Units attack, not freeze "what they attack" (Vainglorious #43).
    fn reads_as_freeing(text: &str) -> bool {
        sentences(text).iter().any(|words| {
            (0..words.len()).any(|at| match bare(words[at]) {
                "vanilla" => {
                    let noun = at > 0 && matches!(bare(words[at - 1]), "a" | "an" | "the");
                    let object = &words[at + 1..(at + 3).min(words.len())];
                    !noun
                        && !matches!(words.get(at + 1).map(|word| bare(word)), Some("copy" | "copies"))
                        && !mentions(object, &["enemy", "enemies", "its"])
                }
                "attack" | "attacks" => {
                    let stat = at > 0
                        && (words[at - 1].contains(['+', '−', '}'])
                            || matches!(bare(words[at - 1]), "the" | "of" | "more" | "less"));
                    // VG+ #4.1 River Loser: "Your other Units attack this" spends them on their own side.
                    if stat
                        || words
                            .get(at + 1)
                            .is_some_and(|next| matches!(bare(next), "position" | "this"))
                    {
                        return false;
                    }
                    let mut subject = clause_before(words, at);
                    if subject == ["it"] && at >= 2 {
                        subject = clause_before(words, at - 2);
                        subject.push(words[at - 2]);
                    }
                    let own = mentions(&subject, &["your"]) && mentions(&subject, &["unit", "units"]);
                    let all = mentions(&subject, &["all"]) && mentions(&subject, &["units"]);
                    (own || all)
                        && !mentions(
                            &subject,
                            &["enemy", "this", "after", "when", "whenever", "if", "can", "what"],
                        )
                }
                _ => false,
            })
        })
    }

    /// Whether the text shuffles cards into its owner's own deck.
    fn reads_as_refill(text: &str) -> bool {
        sentences(text).iter().any(|words| {
            (0..words.len()).any(|at| {
                bare(words[at]) == "shuffle" && {
                    let after = &words[at + 1..];
                    after
                        .iter()
                        .position(|word| bare(word) == "into")
                        .is_some_and(|into| {
                            let to: Vec<&str> =
                                after[into + 1..].iter().take(2).map(|word| bare(word)).collect();
                            matches!(to.as_slice(), ["your", "deck"] | ["both", "decks"])
                        })
                }
            })
        })
    }

    /// Each shipped face as the one card of p1's hand, with `check` run on the state and that card: the
    /// disagreements between a hold and the reading, `id face: hold, reading`, and how many faces the
    /// reading counted.
    fn disagreements(
        reading: fn(&str) -> bool,
        hold: fn(&GameState, &CardInstance) -> bool,
    ) -> (Vec<String>, usize) {
        jackioh_cards::register_all();
        let filler = scenario(json!({ "p1": { "hand": [FILLER] } }));
        let (mut wrong, mut counted) = (Vec::new(), 0);
        for def in registered_catalog().values() {
            for radiant in [false, true] {
                let mut state = filler.state().clone();
                let mut card = state.players[SEAT].hand[0].clone();
                card.def_id = def.id.clone();
                card.radiant = radiant;
                state.players[SEAT].hand = vec![card.clone()];
                let face = if radiant { &def.radiant } else { &def.base };
                let read = reading(&face.text.to_lowercase());
                counted += usize::from(read);
                let held = hold(&state, &card);
                if held != read {
                    let name = if radiant { "radiant" } else { "base" };
                    wrong.push(format!(
                        "{} {name}: hold {held}, reading {read}: {}",
                        def.id, face.text
                    ));
                }
            }
        }
        (wrong, counted)
    }

    #[test]
    fn r5691021_supports_in_hand_agrees_with_a_reading_of_every_face() {
        let (wrong, counted) = disagreements(reads_as_support, |state, _| supports_in_hand(state, SEAT));
        assert!(
            counted > 50,
            "the reading found only {counted} faces that support a Unit"
        );
        assert!(wrong.is_empty(), "{} faces:\n{}", wrong.len(), wrong.join("\n"));
    }

    #[test]
    fn r5888008_frees_held_agrees_with_a_reading_of_every_face() {
        let (wrong, counted) = disagreements(reads_as_freeing, |state, _| frees_held(state, SEAT));
        assert!(
            counted >= 8,
            "the reading found only {counted} faces that free a Unit"
        );
        assert!(wrong.is_empty(), "{} faces:\n{}", wrong.len(), wrong.join("\n"));
    }

    #[test]
    fn r4783040_shuffles_into_own_deck_agrees_with_a_reading_of_every_face() {
        let (wrong, counted) = disagreements(reads_as_refill, shuffles_into_own_deck);
        assert!(
            counted > 50,
            "the reading found only {counted} faces that refill a deck"
        );
        assert!(wrong.is_empty(), "{} faces:\n{}", wrong.len(), wrong.join("\n"));
    }
}
