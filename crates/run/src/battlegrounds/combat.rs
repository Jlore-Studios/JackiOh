//! One automatic combat between two warbands, on the real engine with every card's own script and no player
//! input. The engine's `skirmish` runs each step; this module decides who attacks whom:
//!
//! - The side with more fighting Units attacks first, a tie broken by the seed, and the sides alternate. That
//!   side's start of combat (its start-of-turn text, once) also runs first.
//! - A side's attackers go by lane, left to right, and loop. A Unit summoned mid-combat takes its lane's place.
//!   One that cannot attack is passed over; a Frozen one thaws instead. Windfury attacks again at once.
//! - The target is drawn among the enemy Units it may attack: §4.2's own rules, so among Taunts if any stands.
//! - It ends when a side has no fighting Unit left, when neither side can attack, or at `BG_ATTACK_CAP`.
//!
//! A `CombatInput` holds everything a combat reads, so any host with the same build and catalog gets the same
//! fight from it: `run_combat` for the result, `replay_combat` for the board after every step as well.

use std::collections::BTreeMap;

use jackioh_engine::position::{DefRef, FieldEntry, FieldSetup, GamePosition, SideSetup};
use jackioh_engine::replay::hash_state;
use jackioh_engine::rng::Rng;
use jackioh_engine::skirmish::{
    attack, build_skirmish, fighters_of, refresh_attacks, start_side, thaw, unit_targets,
};
use jackioh_engine::state::{GameState, find_instance};
use jackioh_engine::view_for::view_for;
use jackioh_engine::wire::{
    AttackHealth, Counters, Keyword, PLAYER_IDS, PerPlayer, PlayerId, ReplayStep, Row, Winner, Zone,
    opponent_of,
};
use jackioh_engine::zones::{ZoneSlot, card_at, slot_of};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::config::{BG_ATTACK_CAP, BG_HERO_HEALTH};

/// One Unit as it goes into a combat, its growth from earlier rounds included.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WarbandUnit {
    /// The catalog id.
    pub card: String,
    /// 1-based, from the left.
    pub lane: i32,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub radiant: bool,
    /// Attack and Health it gained, over its printed ones.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub buffs: Option<AttackHealth>,
    /// Its base Attack and Health in place of the printed ones (a token summoned X/X).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub stats: Option<AttackHealth>,
    /// Keywords it gained.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<Keyword>>", optional))]
    pub keywords: Vec<Keyword>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub counters: Option<Counters>,
    /// What its script remembers from earlier rounds (`CardInstance.memory`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[cfg_attr(feature = "ts", ts(optional, type = "Record<string, unknown>"))]
    pub memory: BTreeMap<String, Value>,
}

/// One Trap, Field Trap or Field Spell behind the Units.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WarbandCard {
    pub card: String,
    pub lane: i32,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub radiant: bool,
}

/// One side of a combat. A combat reads it and never writes it, so a board is whole again afterwards.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Warband {
    pub units: Vec<WarbandUnit>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<WarbandCard>>", optional))]
    pub backrow: Vec<WarbandCard>,
    /// The hero's health as the board shows it, `BG_HERO_HEALTH` when absent; card text moves it in the combat
    /// (never below 1) and the result ignores it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub health: Option<i32>,
}

/// Everything a combat is a function of, with the build and its catalog.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CombatInput {
    pub seed: String,
    pub p1: Warband,
    pub p2: Warband,
}

impl CombatInput {
    pub fn side(&self, player: PlayerId) -> &Warband {
        match player {
            PlayerId::P1 => &self.p1,
            PlayerId::P2 => &self.p2,
        }
    }
}

/// Why a combat ended. Every end but `Wiped` is a tie.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub enum CombatEnd {
    /// A side has no Unit left; both, a tie.
    Wiped,
    /// Units stand on both sides and none can attack.
    Standoff,
    /// `BG_ATTACK_CAP` attacks and thaws were made.
    AttackCap,
    /// A card asked more than the engine answers in one step (`OFF_TURN_ANSWER_CAP`).
    Stuck,
}

/// A Unit still on the field at the end.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct Survivor {
    pub card: String,
    pub lane: i32,
    pub radiant: bool,
    pub attack: i32,
    pub health: i32,
    pub max_health: i32,
    /// Its index in its own side's `Warband.units`; absent for a Unit the combat summoned or stole.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub from: Option<usize>,
}

/// How a combat went.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct CombatResult {
    pub winner: Winner,
    pub end: CombatEnd,
    /// The side that attacked first.
    pub first: PlayerId,
    /// The attacks declared, a Windfury's second counted.
    pub attacks: usize,
    pub survivors: PerPlayer<Vec<Survivor>>,
    /// `hash_state` of the final board: equal hashes mean the same fight, so a client that recomputed it can
    /// check its own against the server's.
    pub hash: String,
}

/// A combat to watch from one seat: the board before it, after each side's start of combat, then after every
/// attack or thaw, as `ReplayPlayer` steps through a game's.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct CombatReplay {
    pub steps: Vec<ReplayStep>,
    pub result: CombatResult,
}

/// `input` fought out. An error is a warband the board will not take: a card id no catalog holds, two cards in
/// a lane, a card in the wrong row.
pub fn run_combat(input: &CombatInput) -> Result<CombatResult, String> {
    watch_combat(input, &mut |_| {})
}

/// `run_combat` with the board `seat` sees after each step.
pub fn replay_combat(input: &CombatInput, seat: PlayerId) -> Result<CombatReplay, String> {
    let mut steps: Vec<ReplayStep> = Vec::new();
    let result = watch_combat(input, &mut |state| {
        steps.push(ReplayStep {
            step: steps.len(),
            turn: state.turn,
            view: view_for(state, seat),
        });
    })?;
    Ok(CombatReplay { steps, result })
}

fn setup_of(warband: &Warband) -> SideSetup {
    let named = |card: &str| DefRef {
        def: None,
        def_id: Some(card.to_string()),
    };
    let units = warband.units.iter().map(|unit| {
        FieldSetup::Entry(FieldEntry {
            card: named(&unit.card),
            row: Some(Row::Units),
            lane: Some(unit.lane),
            radiant: Some(unit.radiant),
            buffs: unit.buffs,
            stats_override: unit.stats,
            granted_keywords: unit.keywords.clone(),
            counters: unit.counters,
            memory: (!unit.memory.is_empty()).then(|| Box::new(unit.memory.clone().into_iter().collect())),
            ..FieldEntry::default()
        })
    });
    let backrow = warband.backrow.iter().map(|card| {
        FieldSetup::Entry(FieldEntry {
            card: named(&card.card),
            row: Some(Row::Backrow),
            lane: Some(card.lane),
            radiant: Some(card.radiant),
            ..FieldEntry::default()
        })
    });
    SideSetup {
        field: Some(units.collect()),
        backrow: Some(backrow.collect()),
        health: Some(warband.health.unwrap_or(BG_HERO_HEALTH)),
        ..SideSetup::default()
    }
}

/// Each warband Unit's instance id, by its index.
fn ids_of(state: &GameState, player: PlayerId, warband: &Warband) -> Vec<Option<String>> {
    warband
        .units
        .iter()
        .map(|unit| {
            let zone = ZoneSlot {
                player,
                row: Row::Units,
                lane: unit.lane,
            };
            card_at(state, zone).map(|card| card.id.clone())
        })
        .collect()
}

/// A Unit's place in its side's order: its lane, the unit row before the backrow.
type Place = (i32, bool);

/// The combat's own draws: they share the match rng with the cards', so the state's cursor covers both.
fn drawn<T>(state: &mut GameState, draw: impl FnOnce(&mut Rng) -> T) -> T {
    let mut rng = Rng::new(&state.seed, state.rng_cursor);
    let out = draw(&mut rng);
    state.rng_cursor = rng.cursor();
    out
}

fn first_side(state: &mut GameState) -> PlayerId {
    let [ours, theirs] = PLAYER_IDS.map(|player| fighters_of(state, player).len());
    match ours.cmp(&theirs) {
        std::cmp::Ordering::Greater => PlayerId::P1,
        std::cmp::Ordering::Less => PlayerId::P2,
        std::cmp::Ordering::Equal => {
            PLAYER_IDS[drawn(state, |rng| rng.int(PLAYER_IDS.len() as i32)) as usize]
        }
    }
}

/// `player`'s fighting Units in the order their turns come after `last` attacked: by place, wrapping.
fn order_after(state: &GameState, player: PlayerId, last: Option<Place>) -> Vec<(Place, String)> {
    let mut order: Vec<(Place, String)> = fighters_of(state, player)
        .into_iter()
        .filter_map(|unit| match unit.zone {
            Zone::Field { row, lane, .. } => Some(((lane, row != Row::Units), unit.id.clone())),
            _ => None,
        })
        .collect();
    if let Some(last) = last {
        let next = order.iter().take_while(|(place, _)| *place <= last).count();
        order.rotate_left(next);
    }
    order
}

/// How far a combat has gone.
struct Fight<'a> {
    state: GameState,
    watch: &'a mut dyn FnMut(&mut GameState),
    attacks: usize,
    thaws: usize,
}

impl Fight<'_> {
    /// Why the combat is over, or `None` while it goes on.
    fn end(&self) -> Option<CombatEnd> {
        if PLAYER_IDS
            .into_iter()
            .any(|player| fighters_of(&self.state, player).is_empty())
        {
            Some(CombatEnd::Wiped)
        } else if self.state.pending.is_some() {
            Some(CombatEnd::Stuck)
        } else if self.attacks + self.thaws >= BG_ATTACK_CAP {
            Some(CombatEnd::AttackCap)
        } else {
            None
        }
    }

    /// `player`'s turn to attack: its next Unit that can, every attack that Unit has. Returns the place that
    /// attacked, `None` when no Unit could, and whether anything happened.
    fn take_turn(&mut self, player: PlayerId, last: Option<Place>) -> (Option<Place>, bool) {
        let mut thawed = false;
        for (place, id) in order_after(&self.state, player, last) {
            if self.end().is_some() {
                break;
            }
            if thaw(&mut self.state, &id) {
                thawed = true;
                self.thaws += 1;
                (self.watch)(&mut self.state);
                continue;
            }
            refresh_attacks(&mut self.state, &id);
            let mut attacked = false;
            while self.end().is_none()
                && find_instance(&self.state, &id).is_some_and(|unit| unit.controller == player)
            {
                let targets = unit_targets(&self.state, &id);
                let Some(target) = drawn(&mut self.state, |rng| rng.pick(&targets).cloned()) else {
                    break;
                };
                if attack(&mut self.state, &id, &target).is_err() {
                    break;
                }
                attacked = true;
                self.attacks += 1;
                (self.watch)(&mut self.state);
            }
            if attacked {
                return (Some(place), true);
            }
        }
        (None, thawed)
    }

    /// Attack by attack until the combat ends.
    fn run(&mut self, first: PlayerId) -> CombatEnd {
        for player in [first, opponent_of(first)] {
            if start_side(&mut self.state, player).is_ok() {
                (self.watch)(&mut self.state);
            }
        }
        let mut last: PerPlayer<Option<Place>> = PerPlayer::default();
        let mut player = first;
        let mut idle_sides = 0;
        loop {
            if let Some(end) = self.end() {
                return end;
            }
            let (place, acted) = self.take_turn(player, last[player]);
            if place.is_some() {
                last[player] = place;
            }
            idle_sides = if acted { 0 } else { idle_sides + 1 };
            if idle_sides == PLAYER_IDS.len() {
                return CombatEnd::Standoff;
            }
            player = opponent_of(player);
        }
    }
}

/// `run_combat`, handing `watch` the state before the combat and after each of its steps, whose newest
/// `applied` entry holds that step's events.
pub fn watch_combat(input: &CombatInput, watch: &mut dyn FnMut(&GameState)) -> Result<CombatResult, String> {
    fight_out(input, &mut |state| watch(state))
}

/// `watch_combat` whose watcher may change the board, as only a test does.
pub(super) fn fight_out(
    input: &CombatInput,
    watch: &mut dyn FnMut(&mut GameState),
) -> Result<CombatResult, String> {
    let mut state = build_skirmish(&GamePosition {
        seed: input.seed.clone(),
        rng_cursor: None,
        turn: jackioh_engine::config::SKIRMISH_TURN,
        active: PlayerId::P1,
        p1: setup_of(&input.p1),
        p2: setup_of(&input.p2),
    })?;
    let ids = PLAYER_IDS.map(|player| ids_of(&state, player, input.side(player)));
    watch(&mut state);
    let first = first_side(&mut state);
    let mut fight = Fight {
        state,
        watch,
        attacks: 0,
        thaws: 0,
    };
    let end = fight.run(first);
    let (state, attacks) = (fight.state, fight.attacks);

    let survivors = PLAYER_IDS.map(|player| survivors_of(&state, player, &ids));
    let winner = match (end, survivors[0].is_empty(), survivors[1].is_empty()) {
        (CombatEnd::Wiped, false, true) => Winner::P1,
        (CombatEnd::Wiped, true, false) => Winner::P2,
        _ => Winner::Draw,
    };
    let [ours, theirs] = survivors;
    Ok(CombatResult {
        winner,
        end,
        first,
        attacks,
        survivors: PerPlayer::new(ours, theirs),
        hash: hash_state(&state),
    })
}

fn survivors_of(state: &GameState, player: PlayerId, ids: &[Vec<Option<String>>; 2]) -> Vec<Survivor> {
    let own = &ids[usize::from(player == PlayerId::P2)];
    fighters_of(state, player)
        .into_iter()
        .map(|unit| {
            let view = jackioh_engine::layers::unit_view(state, unit);
            Survivor {
                card: unit.def_id.clone(),
                lane: slot_of(state, unit).map_or(0, |slot| slot.lane),
                radiant: unit.radiant,
                attack: view.attack,
                health: view.health,
                max_health: view.max_health,
                from: own.iter().position(|id| id.as_deref() == Some(unit.id.as_str())),
            }
        })
        .collect()
}
