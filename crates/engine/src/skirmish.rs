//! Battlegrounds' automatic combat between two boards (R9249020), stepped by `jackioh_run::battlegrounds::combat`.
//! It is all one turn, `SKIRMISH_TURN`, whose end never runs.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::catalog::{PoolHold, find_def};
use crate::combat::{AttackTarget, attack_target_of, attack_targets, declare_attack};
use crate::config::{
    SKIRMISH_BACKROW_UNITS, SKIRMISH_HISTORY, SKIRMISH_LACKS, SKIRMISH_PIECES_LEAST, SKIRMISH_TURN,
};
use crate::effects::lasting::Lasting;
use crate::effects::summon::{SummonCopyArgs, summon_copy_of};
use crate::effects::targets::TargetSpec;
use crate::loop_cap;
use crate::position::{BuildExtras, GamePosition, build_with, check_bounds};
use crate::resolve::{CastOptions, HookOptions, apply_effects, cast_card, make_context};
use crate::rng::Rng;
use crate::script::{Effect, EngineSink};
use crate::state::{
    AppliedAction, CardInstance, EngineError, Exertion, GameState, StarshipPieceRecord, find_instance,
    find_instance_mut, new_instance,
};
use crate::triggers::{SettleOptions, settle};
use crate::wire::{
    ActionType, AttackHealth, CardType, GameEvent, Keyword, KeywordKind, PLAYER_IDS, PerPlayer, PlayerId,
    Row, Zone, ZoneName,
};
use crate::zones::{active_units_of, is_carried, slot_of, standing_units_of};

/// R9251000: what a card's faces print in a skirmish.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FaceNumbers {
    pub base: AttackHealth,
    pub radiant: AttackHealth,
}

/// `FaceNumbers` by card id.
pub type SkirmishNumbers = BTreeMap<String, FaceNumbers>;

/// R9253000: a side's Starship while it waits off the board.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase", default)]
pub struct WaitingStarship {
    /// Oldest first.
    pub pieces: Vec<StarshipPieceRecord>,
    /// A card asked for a copy to launch at the next step (R9264003).
    pub asked: bool,
    /// It waited before the skirmish began, so it needs no more pieces (R9264002).
    pub ready: bool,
    pub launched: bool,
    /// What it has over its pieces, those of a copy too (R9965002).
    #[serde(skip_serializing_if = "is_nothing")]
    #[cfg_attr(feature = "ts", ts(as = "Option<AttackHealth>", optional))]
    pub gained: AttackHealth,
}

fn is_nothing(gained: &AttackHealth) -> bool {
    *gained == AttackHealth::default()
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct Skirmish {
    pub steps: u32,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<SkirmishNumbers>", optional))]
    pub numbers: SkirmishNumbers,
    #[serde(default, skip_serializing_if = "none_waits")]
    #[cfg_attr(feature = "ts", ts(as = "Option<PerPlayer<WaitingStarship>>", optional))]
    pub starships: PerPlayer<WaitingStarship>,
    /// R9255003: by instance id, what a Unit counts as beside what its card is. Only scripts read the names.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<BTreeMap<String, Vec<String>>>", optional))]
    pub kin: BTreeMap<String, Vec<String>>,
    /// R9965000.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<Lasting>>", optional))]
    pub lasting: Vec<Lasting>,
}

fn none_waits(starships: &PerPlayer<WaitingStarship>) -> bool {
    *starships == PerPlayer::default()
}

pub fn is_skirmish(state: &GameState) -> bool {
    state.skirmish.is_some()
}

/// R9948000: whether one more Unit may stand in `player`'s backrow: always, but in a skirmish.
pub(crate) fn backrow_has_room(state: &GameState, player: PlayerId) -> bool {
    !is_skirmish(state) || standing_units_of(state, player).len() < SKIRMISH_BACKROW_UNITS
}

/// Whether the skirmish counts `instance_id` as a `name` (`Skirmish::kin`).
pub fn is_kin(state: &GameState, instance_id: &str, name: &str) -> bool {
    state
        .skirmish
        .as_ref()
        .and_then(|skirmish| skirmish.kin.get(instance_id))
        .is_some_and(|names| names.iter().any(|known| known == name))
}

/// R9944000: whether no card of this game has `kind`, a skirmish's three.
pub fn lacks(state: &GameState, kind: KeywordKind) -> bool {
    is_skirmish(state) && SKIRMISH_LACKS.contains(&kind)
}

/// R9944000: `keywords` as a card of this game has them.
pub(crate) fn had_here(state: &GameState, mut keywords: Vec<Keyword>) -> Vec<Keyword> {
    if is_skirmish(state) {
        keywords.retain(|keyword| !SKIRMISH_LACKS.contains(&keyword.kind()));
    }
    keywords
}

/// R9251000: `def_id`'s Attack and Health on a face, where the skirmish names them.
pub(crate) fn numbers_of(state: &GameState, def_id: &str, radiant: bool) -> Option<AttackHealth> {
    let faces = state.skirmish.as_ref()?.numbers.get(def_id)?;
    Some(if radiant { faces.radiant } else { faces.base })
}

/// `position` as a skirmish not yet begun, its cards at `numbers`.
pub fn build_skirmish(position: &GamePosition, numbers: SkirmishNumbers) -> Result<GameState, String> {
    let mut position = position.clone();
    position.turn = SKIRMISH_TURN;
    position.p1.mana = Some(0);
    position.p2.mana = Some(0);
    check_bounds(&position)?;
    let extras = BuildExtras {
        skirmish: Some(Skirmish {
            numbers,
            ..Skirmish::default()
        }),
        ..BuildExtras::default()
    };
    let mut state = build_with(&position, &extras)?;
    for player in PLAYER_IDS {
        state.players[player].turns_started = SKIRMISH_TURN;
        state.players[player].auto_end_turn = Some(false);
    }
    Ok(state)
}

/// The Units of `player` that fight, by lane, the unit row before the backrow (R1081000): none Dormant
/// (R1839000) or carried (R446).
pub fn fighters_of(state: &GameState, player: PlayerId) -> Vec<&CardInstance> {
    let mut units: Vec<&CardInstance> = active_units_of(state, player)
        .into_iter()
        .filter(|unit| !is_carried(state, unit))
        .collect();
    units.sort_by_key(|unit| slot_of(state, unit).map(|slot| (slot.lane, slot.row != Row::Units)));
    units
}

/// §4.2 steps 1 to 3, without the hero.
pub fn unit_targets(state: &GameState, attacker_id: &str) -> Vec<String> {
    let Some(attacker) = find_instance(state, attacker_id) else {
        return Vec::new();
    };
    attack_targets(state, attacker)
        .into_iter()
        .filter_map(|target| match target {
            AttackTarget::Unit { instance } => Some(instance.id),
            AttackTarget::Hero { .. } => None,
        })
        .collect()
}

/// One step. `run` refuses before it writes, so a refused step changes nothing.
fn step(
    state: &mut GameState,
    player: PlayerId,
    kind: ActionType,
    run: impl FnOnce(&mut EngineSink<'_>) -> Result<(), EngineError>,
) -> Result<(), EngineError> {
    let Some(steps) = state.skirmish.as_ref().map(|skirmish| skirmish.steps) else {
        return Err(EngineError::new("not a skirmish"));
    };
    if state.pending.is_some() {
        return Err(EngineError::new("a prompt is open: answer it first"));
    }
    crate::scripts::sync_fused_scripts(state);
    state.active = player;
    let mut events: Vec<GameEvent> = Vec::new();
    let mut rng = Rng::new(&state.seed, state.rng_cursor);
    let causes = crate::catalog::holding(PoolHold::of(state), || -> Result<_, EngineError> {
        let mut sink = EngineSink::new(state, &mut events, &mut rng);
        loop_cap::begin_interaction(&mut sink, Some((player, kind)));
        run(&mut sink)?;
        settle(&mut sink, SettleOptions::default());
        crate::reduce::answer_off_turn(&mut sink);
        loop_cap::end_interaction(&sink);
        Ok(crate::causes::take(&mut sink))
    })?;
    state.rng_cursor = rng.cursor();
    // R676: a combat has no new match to deal.
    state.reset_owed = None;
    if let Some(skirmish) = state.skirmish.as_mut() {
        skirmish.steps = steps + 1;
    }
    state.applied.push(AppliedAction {
        nonce: format!("skirmish:{steps}"),
        events,
        causes,
    });
    let excess = state.applied.len().saturating_sub(SKIRMISH_HISTORY);
    state.applied.drain(0..excess);
    Ok(())
}

/// R62 without the refresh and the draw.
pub fn start_side(state: &mut GameState, player: PlayerId) -> Result<(), EngineError> {
    step(state, player, ActionType::EndTurn, |sink| {
        crate::turn::start_skirmish_side(sink, player);
        Ok(())
    })
}

/// R636.
pub fn refresh_attacks(state: &mut GameState, attacker_id: &str) {
    if let Some(unit) = find_instance_mut(state, attacker_id) {
        unit.exertion = Exertion {
            attacked: false,
            switched: false,
            attacks: None,
        };
    }
}

/// R9249021: a Frozen Unit spends its turn thawing. False when it is not Frozen, or for good (R1848000).
pub fn thaw(state: &mut GameState, unit_id: &str) -> bool {
    let Some(player) = find_instance(state, unit_id)
        .filter(|unit| unit.frozen.is_some() && !crate::freeze::frozen_forever(unit))
        .map(|unit| unit.controller)
    else {
        return false;
    };
    step(state, player, ActionType::Attack, |sink| {
        crate::freeze::unfreeze(sink, unit_id);
        Ok(())
    })
    .is_ok()
}

/// All of §4.2; `target_id` is one of `unit_targets`.
pub fn attack(state: &mut GameState, attacker_id: &str, target_id: &str) -> Result<(), EngineError> {
    let Some(attacker) = find_instance(state, attacker_id).cloned() else {
        return Err(EngineError::new(format!("no unit {attacker_id}")));
    };
    let Some(target) = attack_target_of(state, target_id) else {
        return Err(EngineError::new(format!("no target {target_id}")));
    };
    step(state, attacker.controller, ActionType::Attack, |sink| {
        declare_attack(sink, &attacker, &target)
    })
}

/// R9253000: whether `player`'s Starship launches now: no Unit left and pieces enough (R9264002), a card asked, or
/// one that needs no more pieces than it has; and there is a zone for it.
fn launch_is_due(state: &GameState, player: PlayerId) -> bool {
    let Some(waiting) = state
        .skirmish
        .as_ref()
        .map(|skirmish| &skirmish.starships[player])
    else {
        return false;
    };
    if waiting.launched || waiting.pieces.is_empty() {
        return false;
    }
    let fighters = fighters_of(state, player);
    let last_stand = fighters.is_empty() && (waiting.ready || waiting.pieces.len() >= SKIRMISH_PIECES_LEAST);
    let enough = |unit: &&CardInstance| {
        crate::scripts::flags_of(state, unit)
            .launches_starship_at
            .is_some_and(|n| {
                let n = crate::params::declared_or(state, unit, LAUNCH_PARAM, n);
                waiting.pieces.len() >= n.max(1) as usize
            })
    };
    (waiting.asked || last_stand || fighters.iter().any(enough))
        && (crate::starship::open_starship_zone(state, player).is_some()
            || (fighters.is_empty() && crate::starship::may_top_a_full_board(state, player)))
}

/// R9253000: whether `player` has a Starship to launch: a piece waits, and none has launched.
pub fn starship_waits(state: &GameState, player: PlayerId) -> bool {
    state.skirmish.as_ref().is_some_and(|skirmish| {
        let waiting = &skirmish.starships[player];
        !waiting.launched && !waiting.pieces.is_empty()
    })
}

/// The declared number of `StaticFlags.launches_starship_at`.
const LAUNCH_PARAM: &str = "threshold";

/// R9253000: launches `player`'s waiting Starship if it is due, once a skirmish. Whether it did.
pub fn launch_waiting(state: &mut GameState, player: PlayerId) -> bool {
    launch_is_due(state, player)
        && step(state, player, ActionType::Activate, |sink| {
            crate::starship::launch_waiting(sink, player);
            Ok(())
        })
        .is_ok()
}

/// R9254000: `player` casts a new Spell, free, every choice of it made by the seed (R452).
pub fn cast(state: &mut GameState, player: PlayerId, def_id: &str, radiant: bool) -> Result<(), EngineError> {
    if !find_def(Some(&*state), def_id).is_some_and(|def| def.type_ == CardType::Spell) {
        return Err(EngineError::new(format!("no Spell {def_id}")));
    }
    step(state, player, ActionType::Play, |sink| {
        let mut spell = new_instance(sink.state, def_id, player, Zone::Resolving { player });
        spell.radiant = radiant;
        let random = CastOptions {
            random: Some(true),
            ..CastOptions::default()
        };
        cast_card(sink, &spell, random);
        Ok(())
    })
}

/// R9253001: `player`'s burning Units take their Burn. Whether any burned.
pub fn burn_side(state: &mut GameState, player: PlayerId) -> bool {
    fighters_of(state, player)
        .iter()
        .any(|unit| crate::afflictions::burn_on(unit) > 0)
        && step(state, player, ActionType::EndTurn, |sink| {
            crate::afflictions::tick_burn_at_turn_end(sink, player);
            Ok(())
        })
        .is_ok()
}

/// R9255000: `effects` for `player`, with no card as their source.
pub fn act(state: &mut GameState, player: PlayerId, effects: &[Effect]) -> Result<(), EngineError> {
    step(state, player, ActionType::Activate, |sink| {
        apply_effects(effects, &mut make_context(sink, None, by(player)));
        Ok(())
    })
}

fn by(player: PlayerId) -> HookOptions {
    HookOptions {
        controller: Some(player),
        ..HookOptions::default()
    }
}

/// The Death of `card`, as it stood, so many times more.
pub fn death_again(state: &mut GameState, card: &CardInstance, times: usize) -> Result<(), EngineError> {
    step(state, card.controller, ActionType::Activate, |sink| {
        crate::state_check::run_death_hooks(sink, &vec![card.clone(); times]);
        Ok(())
    })
}

/// A copy of `card`, as it stood, for its controller, on the leftmost empty zone.
pub fn summon_again(state: &mut GameState, card: &CardInstance) -> Result<(), EngineError> {
    step(state, card.controller, ActionType::Activate, |sink| {
        let mut ctx = make_context(sink, None, by(card.controller));
        let args = SummonCopyArgs {
            of: TargetSpec::SelfCard,
            player: None,
            lane: None,
            stack: None,
            vanilla: None,
            granted_keywords: None,
        };
        summon_copy_of(&mut ctx, card, &args);
        Ok(())
    })
}

/// R9255000: a Field Trap that has revealed is face down again where it stands, as if it never had. `was` is the card
/// before it did, whose memory it has back.
pub fn set_down(state: &mut GameState, was: &CardInstance) -> Result<(), EngineError> {
    let id = &was.id;
    let Some(player) = find_instance(state, id)
        .filter(|card| crate::traps::is_field_trap(state, card) && card.zone.z() == ZoneName::Field)
        .map(|card| card.controller)
    else {
        return Err(EngineError::new(format!("no Field Trap {id}")));
    };
    step(state, player, ActionType::Activate, |sink| {
        if let Some(card) = find_instance_mut(sink.state, id) {
            card.face_up = Some(false);
            card.revealed = None;
            card.memory.clone_from(&was.memory);
        }
        Ok(())
    })
}

/// Takes back a keyword `act` granted.
pub fn take_back(state: &mut GameState, unit_id: &str, kind: KeywordKind) {
    if let Some(unit) = find_instance_mut(state, unit_id) {
        unit.granted_keywords.retain(|keyword| keyword.kind() != kind);
    }
}
