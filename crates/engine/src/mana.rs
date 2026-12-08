//! Mana refresh, temporary mana and the cost calculation (SPEC §2.3, §6.3 Cost, R65, R396, R455).

use crate::catalog::def_of;
use crate::config::{GLITCH_DEF_ID, MANA_CEILING, TURN_ONE_MANA_TURN};
use crate::cost_rules::{climb_price_rules, cost_floor_of, price_rules_for};
use crate::graveyard_play::playable_from_graveyard;
use crate::script::{CostArgs, EngineSink};
use crate::state::{
    CardInstance, GameState, ModifierExpiry, ModifierKind, PlayerModifier, PlayerState, handicap_of,
};
use crate::triggers::{TriggerZone, holders_answering};
use crate::wire::{CardCost, CardType, GameEvent, GameEventType, ManaSpentFor, PLAYER_IDS, PlayerId, Zone};

/// §2.3, R181: min(turns started + seat mana bonus, mana cap) plus persistent modifiers, floor 0 (§2.3's
/// rule, unhandicapped); `nextTurnMod` is the refresh's rider, never max. R1854003: moved crystals count in
/// the cap; R4331001: stolen ones above it. R6063000: a mana curve's value in place of the capped count;
/// R6063004: turn one's crystals on top. R5148000: at most `MANA_CEILING`.
pub fn max_mana_for(side: &PlayerState) -> i32 {
    let base = crystal_mana(side, mana_crystal_count(side));
    held_mana(base + stolen_mana_crystals_of(side) + side.mana.perm_mod + turn_one_mana_of(side))
}

/// §2.3, R181, R5237003: the seat's `Handicap.mana_cap` plus effects' lasting raises (FvH #18). R6063001: a
/// curve seat's cap is in crystals: its curve's length plus those raises.
pub fn mana_cap_of(side: &PlayerState) -> i32 {
    let handicap = handicap_of(side);
    let cap = handicap
        .mana_curve
        .map_or(handicap.mana_cap, |curve| curve_len(&curve));
    cap + side.mana_cap_bonus.unwrap_or(0)
}

/// R6063000, R6063001: the max mana `crystals` crystals give `side`, before anything on top (stolen crystals,
/// persistent modifiers, turn one's): min(crystals, cap) (§2.3, R181) or, with a mana curve, its nth entry at
/// n crystals, none at 0, and past its last one more a crystal up to the cap's raises (R5237003).
pub fn crystal_mana(side: &PlayerState, crystals: i32) -> i32 {
    let capped = crystals.min(mana_cap_of(side));
    let Some(curve) = handicap_of(side).mana_curve else {
        return capped;
    };
    let turns = curve.turns();
    let Some(&last) = turns.last() else {
        return capped;
    };
    if capped <= 0 {
        return 0;
    }
    let past = capped - curve_len(&curve);
    if past > 0 {
        return last + past;
    }
    usize::try_from(capped - 1)
        .ok()
        .and_then(|at| turns.get(at))
        .copied()
        .unwrap_or(last)
}

/// R181, R6063000: the max mana `side`'s crystals give it at its turn `turns` with none moved: what a
/// refresh then gives before anything on top (the AI's mulligan reads it, R2977000).
pub fn turn_mana_at(side: &PlayerState, turns: i32) -> i32 {
    crystal_mana(side, turns.saturating_add(crystal_bonus_of(side)))
}

/// R6063000: a curve's entries as a crystal count.
fn curve_len(curve: &crate::config::ManaCurve) -> i32 {
    i32::try_from(curve.turns().len()).unwrap_or(i32::MAX)
}

/// R181, R6063000: the crystals a seat's handicap adds each turn: its `manaBonus`, none with a mana curve,
/// which replaces it.
fn crystal_bonus_of(side: &PlayerState) -> i32 {
    let handicap = handicap_of(side);
    if handicap.mana_curve.is_some() {
        0
    } else {
        handicap.mana_bonus
    }
}

/// R6063004: the handicap's `turnOneMana` while `side`'s turns started is TURN_ONE_MANA_TURN, else 0: on top
/// of the maximum, no crystal a steal takes.
pub fn turn_one_mana_of(side: &PlayerState) -> i32 {
    if side.turns_started == TURN_ONE_MANA_TURN {
        handicap_of(side).turn_one_mana.unwrap_or(0).max(0)
    } else {
        0
    }
}

/// §2.3, R5148000: mana as held, clamped to 0..=`MANA_CEILING` (the excess lost, as in Hearthstone).
pub fn held_mana(mana: i32) -> i32 {
    mana.clamp(0, MANA_CEILING)
}

/// R1854003: crystals before the cap: turns started plus the seat's bonus (R181, none with a mana curve,
/// R6063001), moved by steals.
pub fn mana_crystal_count(side: &PlayerState) -> i32 {
    side.turns_started + crystal_bonus_of(side) + side.mana_crystals.unwrap_or(0)
}

/// R4331001: the crystals a player stole, which stand on top of the cap.
pub fn stolen_mana_crystals_of(side: &PlayerState) -> i32 {
    side.stolen_mana_crystals.unwrap_or(0)
}

/// A steal's gain: past the cap (R4331001), or inside it (R1854003, the v0.6.9c steal kept for replays,
/// R767000).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CrystalGain {
    PastTheCap,
    ToTheCap,
}

/// R1854003: `thief` steals all of `victim`'s crystals: the victim keeps only persistent modifiers, current
/// mana falling by as much (floor 0); their own return one a turn (§2.3), stolen ones are gone (R4331001).
/// The thief gains as `gain` says. Returns the victim's lost max and the thief's gain.
pub fn move_mana_crystals(
    state: &mut GameState,
    thief: PlayerId,
    victim: PlayerId,
    gain: CrystalGain,
) -> (i32, i32) {
    let side = &mut state.players[victim];
    let count = mana_crystal_count(side);
    let before = side.mana.max;
    if count > 0 {
        side.mana_crystals = Some(side.mana_crystals.unwrap_or(0) - count).filter(|moved| *moved != 0);
    }
    side.stolen_mana_crystals = None;
    side.mana.max = max_mana_for(side);
    let lost = (before - side.mana.max).max(0);
    side.mana.current = (side.mana.current - lost).max(0);

    let side = &mut state.players[thief];
    let gained = match gain {
        CrystalGain::PastTheCap => lost,
        CrystalGain::ToTheCap => lost.min((mana_cap_of(side) - mana_crystal_count(side)).max(0)),
    };
    if gained > 0 {
        let held = side.mana.max;
        match gain {
            CrystalGain::PastTheCap => {
                side.stolen_mana_crystals = Some(stolen_mana_crystals_of(side) + gained);
            }
            CrystalGain::ToTheCap => {
                side.mana_crystals =
                    Some(side.mana_crystals.unwrap_or(0) + gained).filter(|moved| *moved != 0);
            }
        }
        side.mana.max = max_mana_for(side);
        side.mana.current = held_mana(side.mana.current + side.mana.max - held);
    }
    (lost, gained)
}

/// R4590002 (IA #135): `thief` steals `count` crystals off the capped max, the victim's own first (up to
/// `held`), so those come back one a turn (§2.3); the thief holds them past the cap (R4331001).
pub fn move_some_mana_crystals(
    state: &mut GameState,
    thief: PlayerId,
    victim: PlayerId,
    count: i32,
) -> (i32, i32) {
    move_some_mana_crystals_filled(state, thief, victim, count, true)
}

/// R5382002 (FvH #152): as `move_some_mana_crystals`, the gain arriving empty unless `filled` (§2.3).
pub fn move_some_mana_crystals_filled(
    state: &mut GameState,
    thief: PlayerId,
    victim: PlayerId,
    count: i32,
    filled: bool,
) -> (i32, i32) {
    let cap = mana_cap_of(&state.players[victim]);
    let side = &mut state.players[victim];
    let held = mana_crystal_count(side).min(cap).max(0);
    let own = count.clamp(0, held);
    let offset = side.mana_crystals.unwrap_or(0);
    side.mana_crystals = Some(offset - (mana_crystal_count(side) - held) - own).filter(|moved| *moved != 0);
    let from_stolen = (count - own).clamp(0, stolen_mana_crystals_of(side));
    if from_stolen > 0 {
        side.stolen_mana_crystals =
            Some(stolen_mana_crystals_of(side) - from_stolen).filter(|left| *left != 0);
    }
    let before = side.mana.max;
    side.mana.max = max_mana_for(side);
    let lost = (before - side.mana.max).max(0);
    side.mana.current = (side.mana.current - lost).max(0);

    let side = &mut state.players[thief];
    let gained = lost;
    if gained > 0 {
        let held = side.mana.max;
        side.stolen_mana_crystals = Some(stolen_mana_crystals_of(side) + gained);
        side.mana.max = max_mana_for(side);
        if filled {
            side.mana.current = held_mana(side.mana.current + side.mana.max - held);
        }
    }
    (lost, gained)
}

/// R169: the badge id of the refresh's rider (`mana.nextTurnMod`, §6.3 Mana), listed while not 0.
pub const NEXT_REFRESH_MODIFIER_ID: &str = "nextTurnMana";

/// Start of turn: refresh to max plus the one-shot rider (§6.3 Mana), then clear it; the rider moves the
/// refresh, not max (#24 may exceed 4). Never below 0 (§2.3).
pub fn refresh_mana(side: &mut PlayerState) {
    refresh_mana_with(side, true);
}

/// Under MD-B2's aura (`natural: false`) current mana is the rider only; a lost refresh still gives 0.
pub fn refresh_mana_with(side: &mut PlayerState, natural: bool) {
    refresh_mana_with_bonus(side, natural, 0);
}

/// R4440052: plus a standing `bonus` (`mana_per_turn_of`); a lost refresh gives none of it.
pub fn refresh_mana_with_bonus(side: &mut PlayerState, natural: bool, bonus: i32) {
    let max = max_mana_for(side);
    side.mana.max = max;
    side.mana.current = refreshed_mana_with_bonus(side, max, natural, bonus);
    side.mana.next_turn_mod = 0;
    // R1224: ME-TURN's next instalment comes off the refresh, after any rider; a lost refresh forgives it.
    crate::credit::take_instalment(side);
}

/// R844 (Meditative #18, #19): the badge id of "lose all mana next N turns", listed while a loss is ahead
/// (R169).
pub const LOST_REFRESH_MODIFIER_ID: &str = "lostRefresh";

/// R844: whether this player's refresh is lost: `lost_refresh_through` covers their `turns_started`.
pub fn refresh_is_lost(side: &PlayerState) -> bool {
    side.lost_refresh_through
        .is_some_and(|through| side.turns_started <= through)
}

/// R844, R941: a lost refresh gives 0, spending the rider; without natural generation (MD-B2) the rider; else
/// max plus rider, floor 0. MB23's instalment (#89) comes off after.
pub fn refreshed_mana(side: &PlayerState, max: i32, natural: bool) -> i32 {
    refreshed_mana_with_bonus(side, max, natural, 0)
}

/// R4440052: plus `bonus`, counted as the rider is, within 0..=`MANA_CEILING` (R5148000).
pub fn refreshed_mana_with_bonus(side: &PlayerState, max: i32, natural: bool, bonus: i32) -> i32 {
    let rider = side.mana.next_turn_mod.saturating_add(bonus);
    if refresh_is_lost(side) {
        0
    } else if natural {
        held_mana(max.saturating_add(rider))
    } else {
        held_mana(rider)
    }
}

/// R4440052: the declared number of a "+N mana per turn" flag (C #28).
pub const MANA_PER_TURN_PARAM: &str = "mana";

/// R4440052: what `player`'s refresh adds to max: their side's face-up `mana_per_turn` flags, carried Units
/// included (R446, R1824000), each its `mana` as tuned (R386), floor 0.
pub fn mana_per_turn_of(state: &GameState, player: PlayerId) -> i32 {
    crate::zones::acting_on(state, player, crate::zones::StandingAt::ItsLane)
        .into_iter()
        .filter(|card| !crate::preview::is_face_down(state, card))
        .filter_map(|card| {
            crate::scripts::flags_of(state, card)
                .mana_per_turn
                .map(|flag| crate::params::declared_or(state, card, MANA_PER_TURN_PARAM, flag).max(0))
        })
        .sum()
}

/// R844: how many lost refreshes this player has left past this one, never below 0.
pub fn lost_refreshes_left(side: &PlayerState) -> i32 {
    side.lost_refresh_through
        .map(|through| (through - side.turns_started).max(0))
        .unwrap_or(0)
}

/// R844: clear a spent loss once none is left; true when it went, so the turn can report the badge going.
pub fn spend_lost_refresh(side: &mut PlayerState) -> bool {
    if side.lost_refresh_through.is_some() && lost_refreshes_left(side) == 0 {
        side.lost_refresh_through = None;
        return true;
    }
    false
}

/// MD-B2, R941: false while a face-up `no_natural_mana` card acts on a field (carriers too, R446, R1824000).
pub fn natural_mana_on(state: &GameState) -> bool {
    for player in PLAYER_IDS {
        for card in crate::zones::acting_on(state, player, crate::zones::StandingAt::ItsLane) {
            if !crate::preview::is_face_down(state, card)
                && crate::scripts::flags_of(state, card).no_natural_mana == Some(true)
            {
                return false;
            }
        }
    }
    true
}

/// §6.3 Refresh, R364: give back up to `amount` spent mana, never past max (#78), unlike `gain_mana`.
pub fn refresh_some_mana(side: &mut PlayerState, amount: i32) {
    if amount <= 0 || side.mana.current >= side.mana.max {
        return;
    }
    // Saturating: "refresh all your mana" (Classic+ #27) passes `i32::MAX`.
    side.mana.current = side.mana.max.min(side.mana.current.saturating_add(amount));
}

/// Temporary mana may take current above max (§2.3), never above `MANA_CEILING` (R5148000).
pub fn gain_mana(side: &mut PlayerState, amount: i32) {
    side.mana.current = held_mana(side.mana.current.saturating_add(amount));
}

pub fn spend_mana(side: &mut PlayerState, amount: i32) {
    side.mana.current = (side.mana.current - amount).max(0);
}

pub fn mana_event(player: PlayerId, side: &PlayerState) -> GameEvent {
    GameEvent::ManaChanged {
        player,
        current: side.mana.current,
        max: side.mana.max,
    }
}

/// MD-D26: whether a non-trap field or backrow card answers `manaSpent` (public, so asking leaks nothing).
pub fn mana_spent_heard(state: &GameState) -> bool {
    holders_answering(state, GameEventType::ManaSpent)
        .iter()
        .any(|holder| !holder.is_trap && matches!(holder.zone, TriggerZone::Field | TriggerZone::Backrow))
}

/// MD-D26: report mana spent only while answered, so a game with no listener hashes unchanged (D14).
pub fn push_mana_spent(sink: &mut EngineSink<'_>, player: PlayerId, amount: i32, for_: ManaSpentFor) {
    if amount <= 0 || !mana_spent_heard(sink.state) {
        return;
    }
    sink.events.push(GameEvent::ManaSpent { player, amount, for_ });
}

/// The printed cost: X the chosen X, an embiggen card the chosen price (R65); R1848003: a set X (`fixed_x`)
/// anywhere; R4350000: no Embiggen premium (M+ #23), the normal price for both.
pub fn printed_cost(state: &GameState, instance: &CardInstance) -> i32 {
    let script = crate::scripts::script_of(state, instance);
    if let Some(cost) = script.cost.as_ref() {
        return cost(CostArgs { state, instance }).max(0);
    }
    // R3560001: the graveyard price reads in the graveyard (S+ #120).
    if let Some(price) = crate::scripts::flags_of(state, instance).graveyard_price
        && matches!(instance.zone, Zone::Graveyard { .. })
    {
        return price.max(0);
    }

    let cost: CardCost = def_of(Some(state), &instance.def_id).cost;
    match cost {
        CardCost::X => instance.x.or(instance.fixed_x).unwrap_or(0).max(0),
        CardCost::Fixed(n) => n,
        CardCost::Embiggen { base, embiggen } => {
            // R4350000: no Embiggen premium prices the Embiggened version at the normal price.
            if instance.embiggened == Some(true) && instance.no_embiggen_premium != Some(true) {
                embiggen
            } else {
                base
            }
        }
    }
}

pub fn is_x_cost(state: &GameState, instance: &CardInstance) -> bool {
    def_of(Some(state), &instance.def_id).cost == CardCost::X
}

/// R5148000: the X a card counts (`tuning::x_of`), capped at `MANA_CEILING` only when the X is a price.
pub fn counted_x(state: &GameState, instance: &CardInstance) -> i32 {
    let x = crate::tuning::x_of(instance);
    if is_x_cost(state, instance) {
        x.min(MANA_CEILING)
    } else {
        x
    }
}

/// R48: a *next*-turn modifier (#77) is live only once its player is active on a later turn.
pub fn modifier_is_live(state: &GameState, modifier: &PlayerModifier) -> bool {
    // R757: Armor Up's Armor holds from gain until its expiry's cleanup; MD-C21: Tranquility's immunity too.
    if matches!(
        modifier.kind,
        ModifierKind::HeroArmor { .. }
            | ModifierKind::HeroImmune
            | ModifierKind::UnitsImmune
            | ModifierKind::UnitsAttack { .. }
            // R5237007: a stat lend holds from the moment it is made until its expiry, as the Attack one.
            | ModifierKind::UnitsStats { .. }
    ) {
        return true;
    }
    match modifier.expiry {
        // §2.2: "this turn" is that turn only, even made after its cleanup (`expireModifiers` then runs next
        // turn).
        ModifierExpiry::ThisTurn { turn } => turn >= state.turn,
        ModifierExpiry::NextTurnOf { player, from_turn } => state.turn > from_turn && state.active == player,
        _ => true,
    }
}

/// How a price is read. `asPlay` prices a card as a play now, a graveyard play (B5 E11, R454) as a hand one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CostOptions {
    pub as_play: Option<bool>,
}

/// What `price_of` works out: the price, and the `costRule` modifiers that changed it (spent by a play).
struct Price {
    cost: i32,
    used_rules: Vec<String>,
}

/// R65: costOverride or the printed cost, plus costMod and the player's discounts, then Professor Curvature
/// at 4 or more (R363), floor 0; an X-cost card costs X unless an override frees it. Discounts and Curvature
/// price a play (§6.3's Cost, R48): a card in its controller's hand (§10.5 step 1) or a permitted graveyard
/// (E11, R454); any other has its own cost (R24, R66).
///
/// R455 (E15), after R65's discounts: flat rules, threshold rules (as R363 reads Curvature), "costs (N)"
/// sets, the card's own floor (every zone, X too), 0. R4285000: last, Flashback's floor. R5109000: an
/// Embiggened version is the normal finished price plus its premium, then that floor.
pub fn effective_cost(state: &GameState, instance: &CardInstance, options: CostOptions) -> i32 {
    price_of(state, instance, options).cost
}

/// R454, R455: what a play of this card now costs, wherever the play takes it from.
pub fn play_cost(state: &GameState, instance: &CardInstance) -> i32 {
    effective_cost(state, instance, CostOptions { as_play: Some(true) })
}

/// R4285000: the play cost before Flashback's floor, which a Plague payment meets (its play spends no
/// Flashback).
pub fn play_cost_before_flashback_floor(state: &GameState, instance: &CardInstance) -> i32 {
    priced(state, instance, CostOptions { as_play: Some(true) }, false).cost
}

/// R455: the "until used" `costRule` modifiers that changed this play's price (Classic #2); none for a cast
/// (R70) or an X card (R65).
pub fn cost_rules_spent_by(state: &GameState, instance: &CardInstance) -> Vec<String> {
    let Price { used_rules, .. } = price_of(state, instance, CostOptions { as_play: Some(true) });
    let mods = &state.players[instance.controller].mods;
    used_rules
        .into_iter()
        .filter(|id| {
            mods.iter()
                .any(|modifier| &modifier.id == id && modifier.expiry == ModifierExpiry::Used)
        })
        .collect()
}

/// R1181002 (M+ #22): the least premium acting Gardens ask for a dearer price, each its `premium` as tuned
/// (R386).
pub fn garden_premium(state: &GameState) -> Option<i32> {
    let mut least: Option<i32> = None;
    for side in PLAYER_IDS {
        for card in crate::damage::acting_texts_of(state, side) {
            for text in crate::scripts::texts_of(state, &card) {
                let Some(flag) = text.flags.embiggen_garden else {
                    continue;
                };
                let premium = crate::params::declared_or(state, &card, "premium", flag).max(0);
                least = Some(least.map_or(premium, |held| held.min(premium)));
            }
        }
    }
    least
}

/// R1181002: whether a Garden reaches this embiggen card's face-up play from hand or graveyard (R454) now;
/// not a cast (R545) or a face-down set (R783005).
pub fn garden_reaches(state: &GameState, card: &CardInstance) -> bool {
    crate::play_choices::has_embiggen_price(state, card) && garden_premium_for(state, card).is_some()
}

/// R1181002, R1563004: the Garden premium for this card's face-up play (R454) now.
fn garden_premium_for(state: &GameState, card: &CardInstance) -> Option<i32> {
    if card.set_as.is_some() || !matches!(card.zone, Zone::Hand { .. } | Zone::Graveyard { .. }) {
        return None;
    }
    garden_premium(state)
}

/// R1563004: whether a Garden offers this one-price card (not Radiant, no X, R65) a Radiant price, chosen as
/// `embiggen: true` and stamped `embiggened` until §10.5 step 3.
pub fn garden_offers_radiant(state: &GameState, card: &CardInstance) -> bool {
    !card.radiant
        && !crate::play_choices::has_embiggen_price(state, card)
        && !is_x_cost(state, card)
        && garden_premium_for(state, card).is_some()
}

/// R1181002, R1563004, R5109000: a Garden's premium for a non-Radiant card's dearer play; `Some` stamps it
/// Radiant.
pub fn garden_dearer_premium(state: &GameState, card: &CardInstance) -> Option<i32> {
    if card.embiggened != Some(true) || card.radiant {
        return None;
    }
    let premium = garden_premium_for(state, card)?;
    (crate::play_choices::has_embiggen_price(state, card) || garden_offers_radiant(state, card))
        .then_some(premium)
}

/// R5109000: the dearer version's cost over the normal finished price: the Embiggen premium, a Garden's in
/// its place (R1181002, R1563004), 0 with none (R4350000). R1181003: none for a kept `embiggenCostOverride`
/// card, priced on R65's ladder as before.
pub fn dearer_premium(state: &GameState, card: &CardInstance) -> Option<i32> {
    if card.embiggened != Some(true) || card.embiggen_cost_override.is_some() {
        return None;
    }
    let premium = garden_dearer_premium(state, card)
        .or_else(|| def_of(Some(state), &card.def_id).cost.embiggen_premium())?;
    // R4350000: a card with no Embiggen premium (M+ #23) has none, under a Garden too.
    Some(if card.no_embiggen_premium == Some(true) {
        0
    } else {
        premium
    })
}

/// R65, R1181003: the starting override: `embiggenCostOverride` (M+ #23) then `costOverride` for the
/// Embiggened version, else `costOverride`. R5109000: only kept cards read the first.
pub fn override_of(card: &CardInstance) -> Option<i32> {
    if card.embiggened == Some(true) {
        card.embiggen_cost_override.or(card.cost_override)
    } else {
        card.cost_override
    }
}

fn price_of(state: &GameState, instance: &CardInstance, options: CostOptions) -> Price {
    priced(state, instance, options, true)
}

/// `price_of`, with Flashback's floor (R4285000) held or not.
fn priced(state: &GameState, instance: &CardInstance, options: CostOptions, flashback_floor: bool) -> Price {
    let floored = |cost: i32| {
        if flashback_floor {
            crate::graveyard_play::flashback_floor(state, instance, cost)
        } else {
            cost
        }
    };
    let side = &state.players[instance.controller];
    let override_ = override_of(instance);
    let floor = cost_floor_of(instance);
    // R675: Glitch costs (0) wherever it is and whatever would change that.
    if instance.def_id == GLITCH_DEF_ID {
        return Price {
            cost: 0,
            used_rules: Vec::new(),
        };
    }
    // R5109000: the dearer version is the normal finished price (R65, R455, floor 0) plus its premium.
    // R4285000: Flashback's floor reads the sum.
    if let Some(premium) = dearer_premium(state, instance) {
        let normal = CardInstance {
            embiggened: Some(false),
            ..instance.clone()
        };
        let Price { cost, used_rules } = priced(state, &normal, options, false);
        return Price {
            cost: floored(cost + premium),
            used_rules,
        };
    }

    // R65: X cards cost X, unmodified, unless an override frees one. R455: their own floor holds.
    if is_x_cost(state, instance) {
        let printed = if override_.is_some() {
            0
        } else {
            printed_cost(state, instance)
        };
        // R4285000: Flashback's floor holds for an X card too.
        return Price {
            cost: floored(0.max(printed).max(floor)),
            used_rules: Vec::new(),
        };
    }

    let mut cost = override_.unwrap_or_else(|| printed_cost(state, instance))
        + instance.cost_mod
        + crate::hand_order::hand_aura_cost_delta(state, instance);
    // R5237011, R5237012: "log 2 utility" (FvH #92) counts the card's own cost as its bit length, X never.
    if crate::numbers::log2_utility_reaches_cost(state, instance) {
        cost = crate::numbers::log2_utility(cost);
    }
    // R65: discounts price a play, from the hand or a permitted graveyard (E11, R454).
    let for_play = options.as_play == Some(true)
        || matches!(instance.zone, Zone::Hand { .. })
        || (matches!(instance.zone, Zone::Graveyard { .. }) && playable_from_graveyard(state, instance));
    if !for_play {
        return Price {
            cost: 0.max(cost).max(floor),
            used_rules: Vec::new(),
        };
    }
    let type_ = crate::alt_play::priced_type_of(state, instance);

    for modifier in &side.mods {
        let ModifierKind::CostDiscount {
            amount,
            only_type,
            min_current_cost,
            ..
        } = &modifier.kind
        else {
            continue;
        };
        if !modifier_is_live(state, modifier) {
            continue;
        }
        if let Some(only) = only_type
            && *only != type_
        {
            continue;
        }
        if min_current_cost.is_some() {
            continue; // Curvature is applied below.
        }
        cost -= amount;
    }

    // R65, R363: each live Curvature tests the same number, so play order changes nothing (R48). R455: flat
    // rules first; threshold rules read Curvature's number.
    let curvature = |before_curvature: i32| -> i32 {
        let mut off = 0;
        for modifier in &side.mods {
            let ModifierKind::CostDiscount {
                amount,
                min_current_cost: Some(min_current_cost),
                ..
            } = &modifier.kind
            else {
                continue;
            };
            if !modifier_is_live(state, modifier) {
                continue;
            }
            if before_curvature >= *min_current_cost {
                off += amount;
            }
        }
        off
    };
    let live = |modifier: &PlayerModifier| modifier_is_live(state, modifier);
    let rules = price_rules_for(state, instance.controller, instance, live);
    let climbed = climb_price_rules(cost, &rules, curvature);

    // R4285000: a play by Flashback from the graveyard costs at least (1), each embiggen price apart.
    Price {
        cost: floored(0.max(climbed.price).max(floor)),
        used_rules: climbed.used,
    }
}

/// R1180004 (M+ #6): the health price `(multiple, echo)` a play would use now: the holder's newest live
/// `HealthPrice`, for a Spell played face-up from hand only (R783005, R70).
pub fn health_price_rule(state: &GameState, instance: &CardInstance) -> Option<(i32, Option<i32>)> {
    let Zone::Hand { player } = instance.zone else {
        return None;
    };
    if instance.set_as.is_some() || crate::faces::card_type_of(state, instance) != CardType::Spell {
        return None;
    }
    state.players[player]
        .mods
        .iter()
        .rev()
        .find_map(|modifier| match modifier.kind {
            ModifierKind::HealthPrice { multiple, echo } if modifier_is_live(state, modifier) => {
                Some((multiple.max(0), echo))
            }
            _ => None,
        })
}

/// R1180004: whether a play of this card from its hand would pay its price in health now.
pub fn health_priced(state: &GameState, instance: &CardInstance) -> bool {
    health_price_rule(state, instance).is_some()
}

/// R1180004: the mana a play at `cost` takes now, none under a health price.
pub fn mana_due_now(state: &GameState, instance: &CardInstance, cost: i32) -> i32 {
    if health_priced(state, instance) { 0 } else { cost }
}

/// R3548004: whether a card giving `player` infinite mana acts on their field.
pub fn has_infinite_mana(state: &GameState, player: PlayerId) -> bool {
    crate::query::acting_with_flag(state, player, |flags| flags.infinite_mana)
}

/// R396 (Classic #10, #18, …): the cost rules and scripts compare. X: the field's X, else 0 (R65); embiggen
/// outside a play: base price (R65); else R65's cost, its own outside a hand (R66). Its floor holds (R455).
pub fn cost_now(state: &GameState, card: &CardInstance) -> i32 {
    let floor = cost_floor_of(card);
    if is_x_cost(state, card) {
        // R1848003: a set X is the card's price anywhere, the field's chosen X first.
        let x = if matches!(card.zone, Zone::Field { .. }) {
            card.x.or(card.fixed_x).unwrap_or(0)
        } else {
            card.fixed_x.unwrap_or(0)
        };
        // R5148000: an X counts at most `MANA_CEILING`.
        return x.clamp(0, MANA_CEILING).max(floor);
    }
    if card.embiggened == Some(true) && !matches!(card.zone, Zone::Resolving { .. }) {
        let unembiggened = CardInstance {
            embiggened: Some(false),
            ..card.clone()
        };
        return effective_cost(state, &unembiggened, CostOptions::default());
    }
    effective_cost(state, card, CostOptions::default())
}
