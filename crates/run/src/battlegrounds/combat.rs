//! One automatic combat between two warbands on the real engine (`skirmish`), every card with its own script
//! (R9249020). This module decides who attacks whom (R9249021, R9249022, R9944001) and when it is over (R9249023); the
//! target is drawn among the enemy Units §4.2 lets the attacker name.

use std::collections::{BTreeMap, BTreeSet};

use jackioh_engine::catalog::registered_catalog;
use jackioh_engine::layers::unit_has;
use jackioh_engine::position::{DefRef, FieldEntry, FieldSetup, GamePosition, SideSetup};
use jackioh_engine::replay::hash_state;
use jackioh_engine::rng::Rng;
use jackioh_engine::skirmish::{
    SkirmishNumbers, attack, build_skirmish, burn_side, cast, fighters_of, launch_waiting, refresh_attacks,
    start_side, take_back, thaw, unit_targets,
};
use jackioh_engine::state::{GameState, StarshipPieceRecord, find_instance, find_instance_mut};
use jackioh_engine::view_for::{view_for, viewed_of_newest};
use jackioh_engine::wire::{
    AttackHealth, CardType, Counters, GameEvent, Keyword, KeywordKind, PLAYER_IDS, PerPlayer, PlayerId,
    ReplayStep, Row, Tag, Winner, Zone, opponent_of,
};
use jackioh_engine::zones::{ZoneSlot, card_at, pile_at, slot_of};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::content::BgTribe;
use crate::config::{BG_ATTACK_CAP, BG_HERO_HEALTH, BG_OTHER_STEP_CAP, BG_QUIET_ATTACKS};

mod perks;
mod shown;
use perks::Perks;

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
    /// It stands in the backrow, which takes Flexible or Flying (R9948000).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub backrow: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub radiant: bool,
    /// Summoned by a card (R943).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub created: bool,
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
    /// Tags its card does not print (R9251001).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<Tag>>", optional))]
    pub tags: Vec<Tag>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub counters: Option<Counters>,
    /// What its script remembers from earlier rounds (`CardInstance.memory`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[cfg_attr(feature = "ts", ts(optional, type = "Record<string, unknown>"))]
    pub memory: BTreeMap<String, Value>,
    /// It lies on the Unit listed before it, on the same lane.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub stack: bool,
    /// Without its card's text (R9255002).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub vanilla: bool,
    /// Its tribes that are no tag of the engine's and not its card's (R9255003).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<BgTribe>>", optional))]
    pub kin: Vec<BgTribe>,
}

/// R9255000: what a hero power or an augment does in a combat, each once.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum WarbandPerk {
    /// Its side attacks first; with one on both sides, neither does by it.
    AttackFirst,
    /// Damage to each enemy Unit, after its side's start of combat.
    StartDamage { n: i32 },
    /// A catalog card with no Attack and so much Health, in the place of the first of its Units to die.
    FallSummon { card: String, health: i32 },
    /// Its leftmost and its rightmost Unit have First Strike on their first attack.
    FirstStrikes,
    /// Its first Unit to attack attacks once more right away.
    AttackAgain,
    /// Its first Trap to reveal is set again.
    ResetTrap,
    /// With its last Unit gone, and no Starship to launch, the first of its Units that died is back as it was.
    SummonAgain,
    /// Its first Death to trigger triggers so many times more, right after that step.
    DeathAgain { times: usize },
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
    /// What its script knows from the shop: a Field Trap, its side's tavern tier (R9947000).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[cfg_attr(feature = "ts", ts(optional, type = "Record<string, unknown>"))]
    pub memory: BTreeMap<String, Value>,
}

/// One Spell a side casts as the combat starts.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WarbandCast {
    /// The catalog id.
    pub card: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub radiant: bool,
}

/// One side of a combat, which never writes it.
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
    /// The Starship Pieces its Starship holds from the start (R9253000), oldest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<StarshipPieceRecord>>", optional))]
    pub starship: Vec<StarshipPieceRecord>,
    /// What its Starship has over its pieces (R9965002).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub starship_gained: Option<AttackHealth>,
    /// The hero's health on the board, `BG_HERO_HEALTH` when absent; the result ignores it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub health: Option<i32>,
    /// The Spells it casts as the combat starts, in order (R9254000).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<WarbandCast>>", optional))]
    pub opening: Vec<WarbandCast>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<WarbandPerk>>", optional))]
    pub perks: Vec<WarbandPerk>,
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
    /// Each entry's Attack and Health by its card, however a card of it comes to stand there (R9251000).
    #[serde(default, skip_serializing_if = "SkirmishNumbers::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<SkirmishNumbers>", optional))]
    pub numbers: SkirmishNumbers,
}

impl WarbandUnit {
    fn row(&self) -> Row {
        if self.backrow { Row::Backrow } else { Row::Units }
    }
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
    /// Units stand on both sides and none can attack, or `BG_QUIET_ATTACKS` in a row changed nothing.
    Standoff,
    /// `BG_ATTACK_CAP` attacks and thaws were made, or `BG_OTHER_STEP_CAP` steps that are no attack.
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
    /// The other steps after both starts of combat, and the opening Spells: its thaws, launches and Burns.
    #[serde(default)]
    pub others: usize,
    pub survivors: PerPlayer<Vec<Survivor>>,
    /// `hash_state` of the final board, for a client to check its own fight by.
    pub hash: String,
}

/// One perk acting in a combat: which side's, which perk, and the replay step it fired on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PerkFiring {
    pub step: usize,
    pub side: PlayerId,
    pub perk: WarbandPerk,
}

/// A combat from one seat: the board before it, after each opening Spell and each side's start of combat, then after
/// every attack, thaw, launch and Burn.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct CombatReplay {
    pub steps: Vec<ReplayStep>,
    /// By step, how many of its view's events, the newest, are its own: the ones before them are the last step's,
    /// and two steps' may read the same (R9261000).
    pub fresh: Vec<usize>,
    pub result: CombatResult,
    /// Every perk that fired, in the order it did. Each perk type has one granter, so this names the augment
    /// or hero power that acted.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<PerkFiring>>", optional))]
    pub perk_firings: Vec<PerkFiring>,
}

/// `input` fought out. An error is a warband the board will not take.
pub fn run_combat(input: &CombatInput) -> Result<CombatResult, String> {
    watch_combat(input, &mut |_| {})
}

/// `run_combat` with the board `seat` sees after each step.
pub fn replay_combat(input: &CombatInput, seat: PlayerId) -> Result<CombatReplay, String> {
    let mut steps: Vec<ReplayStep> = Vec::new();
    let mut fresh: Vec<usize> = Vec::new();
    let mut ships = shown::ShipNames::new();
    let mut watch = |state: &mut GameState| {
        let own = state.applied.last().map_or(0, |step| step.events.len());
        fresh.push(viewed_of_newest(state, seat, own));
        let mut view = view_for(state, seat);
        shown::in_mode(&mut view, &mut ships);
        steps.push(ReplayStep {
            step: steps.len(),
            turn: state.turn,
            view,
        });
    };
    let (result, perk_firings) = fight_out(input, &mut watch)?;
    Ok(CombatReplay {
        steps,
        fresh,
        result,
        perk_firings,
    })
}

fn remembered<M: FromIterator<(String, Value)>>(memory: &BTreeMap<String, Value>) -> Option<Box<M>> {
    (!memory.is_empty()).then(|| Box::new(memory.clone().into_iter().collect()))
}

fn setup_of(warband: &Warband) -> SideSetup {
    let named = |card: &str| DefRef {
        def: None,
        def_id: Some(card.to_string()),
    };
    let units = |row: Row| {
        warband
            .units
            .iter()
            .filter(move |unit| unit.row() == row)
            .map(|unit| {
                FieldSetup::Entry(FieldEntry {
                    card: named(&unit.card),
                    row: Some(unit.row()),
                    lane: Some(unit.lane),
                    radiant: Some(unit.radiant),
                    created: Some(unit.created),
                    buffs: unit.buffs,
                    stats_override: unit.stats,
                    granted_keywords: unit.keywords.clone(),
                    granted_tags: unit.tags.clone(),
                    counters: unit.counters,
                    stack: unit.stack.then_some(true),
                    memory: remembered(&unit.memory),
                    ..FieldEntry::default()
                })
            })
    };
    let backrow = warband.backrow.iter().map(|card| {
        FieldSetup::Entry(FieldEntry {
            card: named(&card.card),
            row: Some(Row::Backrow),
            lane: Some(card.lane),
            radiant: Some(card.radiant),
            memory: remembered(&card.memory),
            ..FieldEntry::default()
        })
    });
    SideSetup {
        field: Some(units(Row::Units).collect()),
        backrow: Some(backrow.chain(units(Row::Backrow)).collect()),
        health: Some(warband.health.unwrap_or(BG_HERO_HEALTH)),
        ..SideSetup::default()
    }
}

/// Each warband Unit's instance id, by its index.
pub(super) fn ids_of(state: &GameState, player: PlayerId, warband: &Warband) -> Vec<Option<String>> {
    let units = &warband.units;
    units
        .iter()
        .enumerate()
        .map(|(at, unit)| {
            let (row, lane) = (unit.row(), unit.lane);
            let zone = ZoneSlot { player, row, lane };
            if unit.backrow {
                return card_at(state, zone).map(|card| card.id.clone());
            }
            // A pile reads from its top, the list from its bottom.
            let on_it = |other: &&WarbandUnit| !other.backrow && other.lane == lane;
            let depth = units[at + 1..].iter().filter(on_it).count();
            pile_at(state, zone)?.get(depth).map(|card| card.id.clone())
        })
        .collect()
}

/// What a warband says of its Units that a `GamePosition` has no word for.
fn mark(state: &mut GameState, warband: &Warband, ids: &[Option<String>]) {
    for (unit, id) in warband.units.iter().zip(ids) {
        let Some(id) = id else {
            continue;
        };
        if unit.vanilla
            && let Some(card) = find_instance_mut(state, id)
        {
            card.vanilla = true;
        }
        if !unit.kin.is_empty()
            && let Some(skirmish) = state.skirmish.as_mut()
        {
            let names = unit.kin.iter().map(|tribe| format!("{tribe:?}"));
            skirmish.kin.insert(id.clone(), names.collect());
        }
    }
}

/// A Unit's place in its side's order: its lane, the unit row before the backrow.
type Place = (i32, bool);

/// The combat's own draws, on the match rng.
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

/// A Unit's id, the damage on it and what it has gained.
type Seen = (String, i32, AttackHealth);

struct Fight<'a> {
    state: GameState,
    first: PlayerId,
    /// The Spells each side opens with, p1's first.
    opening: [&'a [WarbandCast]; 2],
    watch: &'a mut dyn FnMut(&mut GameState),
    /// The replay step just watched: the first look is step 0, each `shown` one more.
    steps: usize,
    perk_firings: Vec<PerkFiring>,
    attacks: usize,
    thaws: usize,
    /// The attacks since one last changed anything, and the Units as they were then (R9264005).
    quiet: usize,
    seen: Vec<Seen>,
    /// Every step that is no attack, a thaw among them.
    others: usize,
    /// Those of them that are a side's start of combat.
    starts: usize,
    /// The Units whose Charge has come (R9944001).
    charged: BTreeSet<String>,
    perks: PerPlayer<Perks>,
}

impl Fight<'_> {
    /// A perk spent now fires on the step just watched.
    pub(super) fn fired(&mut self, side: PlayerId, perk: WarbandPerk) {
        self.perk_firings.push(PerkFiring {
            step: self.steps,
            side,
            perk,
        });
    }

    /// Why the combat is over, or `None` while it goes on.
    fn end(&self) -> Option<CombatEnd> {
        if PLAYER_IDS
            .into_iter()
            .any(|player| fighters_of(&self.state, player).is_empty())
        {
            Some(CombatEnd::Wiped)
        } else if self.state.pending.is_some() {
            Some(CombatEnd::Stuck)
        } else if self.capped() {
            Some(CombatEnd::AttackCap)
        } else if self.quiet >= BG_QUIET_ATTACKS {
            Some(CombatEnd::Standoff)
        } else {
            None
        }
    }

    /// R9254008: whether the combat has gone on for as long as any may.
    fn capped(&self) -> bool {
        self.attacks + self.thaws >= BG_ATTACK_CAP || self.others >= BG_OTHER_STEP_CAP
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
                self.stepped();
                self.launch_due();
                continue;
            }
            refresh_attacks(&mut self.state, &id);
            let mut attacked = false;
            while self.strike(player, &id) {
                attacked = true;
            }
            if attacked {
                self.strike_again(player, &id);
                return (Some(place), true);
            }
        }
        (None, thawed)
    }

    /// One attack of `id`, if `player` has it and it can.
    fn strike(&mut self, player: PlayerId, id: &str) -> bool {
        if self.end().is_some() || find_instance(&self.state, id).is_none_or(|unit| unit.controller != player)
        {
            return false;
        }
        let targets = unit_targets(&self.state, id);
        let Some(target) = drawn(&mut self.state, |rng| rng.pick(&targets).cloned()) else {
            return false;
        };
        let lent = self.lend(player, id);
        let struck = attack(&mut self.state, id, &target).is_ok();
        if struck {
            self.attacks += 1;
            self.shown();
            self.look_for_change();
        }
        if lent {
            take_back(&mut self.state, id, KeywordKind::FirstStrike);
        }
        if struck {
            self.launch_due();
        }
        struck
    }

    /// R9264005: counts the attack just made as quiet when it left every Unit as it was.
    fn look_for_change(&mut self) {
        let now: Vec<Seen> = PLAYER_IDS
            .into_iter()
            .flat_map(|player| fighters_of(&self.state, player))
            .map(|unit| (unit.id.clone(), unit.damage, unit.buffs))
            .collect();
        self.quiet = if now == self.seen { self.quiet + 1 } else { 0 };
        self.seen = now;
    }

    /// Launches each Starship that is due (R9253000), then has each side with nobody left try its perk for that
    /// (R9255001). Whether anything came of it.
    fn launch_due(&mut self) -> bool {
        let mut launched = false;
        for side in [self.first, opponent_of(self.first)] {
            if launch_waiting(&mut self.state, side) {
                launched = true;
                self.stepped();
            }
            launched |= self.stand_again(side);
        }
        launched
    }

    /// R9944001, R9944002: the next Unit with Charge whose Charge has not come attacks once, outside its side's turns.
    /// Whether there was one: a Unit that cannot attack now has lost it.
    fn charge(&mut self) -> bool {
        let next = [self.first, opponent_of(self.first)]
            .into_iter()
            .find_map(|side| {
                fighters_of(&self.state, side)
                    .into_iter()
                    .find(|unit| {
                        !self.charged.contains(&unit.id) && unit_has(&self.state, unit, KeywordKind::Charge)
                    })
                    .map(|unit| (side, unit.id.clone()))
            });
        let Some((side, id)) = next else {
            return false;
        };
        self.charged.insert(id.clone());
        refresh_attacks(&mut self.state, &id);
        if self.strike(side, &id) {
            self.strike_again(side, &id);
        }
        true
    }

    fn run(&mut self) -> CombatEnd {
        let first = self.first;
        for player in [first, opponent_of(first)] {
            for spell in self.opening[usize::from(player == PlayerId::P2)] {
                if !self.capped() && cast(&mut self.state, player, &spell.card, spell.radiant).is_ok() {
                    self.stepped();
                }
            }
            if start_side(&mut self.state, player).is_ok() {
                self.stepped();
                self.starts += 1;
            }
            self.open(player);
        }
        let mut last: PerPlayer<Option<Place>> = PerPlayer::default();
        let mut player = first;
        let mut idle_sides = 0;
        // The side whose turn to attack has just passed, its Burn still to come (R9253001).
        let mut burning: Option<PlayerId> = None;
        loop {
            if self.launch_due() {
                idle_sides = 0;
            }
            if let Some(end) = self.end() {
                return end;
            }
            if self.charge() {
                idle_sides = 0;
                continue;
            }
            if burning
                .take()
                .is_some_and(|side| burn_side(&mut self.state, side))
            {
                idle_sides = 0;
                self.stepped();
                continue;
            }
            if idle_sides == PLAYER_IDS.len() {
                return CombatEnd::Standoff;
            }
            let (place, acted) = self.take_turn(player, last[player]);
            if place.is_some() {
                last[player] = place;
            }
            idle_sides = if acted { 0 } else { idle_sides + 1 };
            burning = Some(player);
            player = opponent_of(player);
        }
    }
}

/// `run_combat`, handing `watch` the state before the combat and after each of its steps, whose newest
/// `applied` entry holds that step's events.
pub fn watch_combat(input: &CombatInput, watch: &mut dyn FnMut(&GameState)) -> Result<CombatResult, String> {
    fight_out(input, &mut |state| watch(state)).map(|(result, _)| result)
}

/// The board `input` starts on, or why the engine will not take it.
pub(super) fn board_of(input: &CombatInput) -> Result<GameState, String> {
    for spell in input.p1.opening.iter().chain(&input.p2.opening) {
        let known = registered_catalog().get(&spell.card);
        if known.is_none_or(|card| card.type_ != CardType::Spell) {
            return Err(format!("no Spell is {}", spell.card));
        }
    }
    let position = GamePosition {
        seed: input.seed.clone(),
        rng_cursor: None,
        turn: jackioh_engine::config::SKIRMISH_TURN,
        active: PlayerId::P1,
        p1: setup_of(&input.p1),
        p2: setup_of(&input.p2),
    };
    build_skirmish(&position, input.numbers.clone())
}

/// `watch_combat` whose watcher may change the board, as only a test does. The second return names each fired
/// perk's step and side, so the client can light the granting augment or hero power.
pub(super) fn fight_out(
    input: &CombatInput,
    watch: &mut dyn FnMut(&mut GameState),
) -> Result<(CombatResult, Vec<PerkFiring>), String> {
    let mut state = board_of(input)?;
    if let Some(skirmish) = state.skirmish.as_mut() {
        for player in PLAYER_IDS {
            // After those of a piece that died as the board was made.
            let held = &input.side(player).starship;
            let waiting = &mut skirmish.starships[player];
            waiting.ready = !held.is_empty();
            let gained = input.side(player).starship_gained.unwrap_or_default();
            waiting.gained.attack += gained.attack;
            waiting.gained.health += gained.health;
            waiting.pieces.splice(0..0, held.iter().cloned());
        }
    }
    let mut ids = PLAYER_IDS.map(|player| ids_of(&state, player, input.side(player)));
    for player in PLAYER_IDS {
        mark(
            &mut state,
            input.side(player),
            &ids[usize::from(player == PlayerId::P2)],
        );
    }
    watch(&mut state);
    let mut watch = |state: &mut GameState| {
        follow_transforms(state, &mut ids);
        watch(state);
    };
    let by_perk = perks::first_by_perk(input);
    let first = by_perk.unwrap_or_else(|| first_side(&mut state));
    let [ours, theirs] = PLAYER_IDS.map(|player| Perks::of(&state, player, input.side(player)));
    let mut fight = Fight {
        perks: PerPlayer::new(ours, theirs),
        state,
        first,
        opening: [&input.p1.opening, &input.p2.opening],
        watch: &mut watch,
        steps: 0,
        perk_firings: Vec::new(),
        attacks: 0,
        thaws: 0,
        quiet: 0,
        seen: Vec::new(),
        others: 0,
        starts: 0,
        charged: BTreeSet::new(),
    };
    if let Some(side) = by_perk {
        fight.fired(side, WarbandPerk::AttackFirst);
    }
    let end = fight.run();
    let (state, attacks, others, perk_firings) = (
        fight.state,
        fight.attacks,
        fight.others - fight.starts,
        fight.perk_firings,
    );

    let survivors = PLAYER_IDS.map(|player| survivors_of(&state, player, &ids));
    let winner = match (end, survivors[0].is_empty(), survivors[1].is_empty()) {
        (CombatEnd::Wiped, false, true) => Winner::P1,
        (CombatEnd::Wiped, true, false) => Winner::P2,
        _ => Winner::Draw,
    };
    let [ours, theirs] = survivors;
    let result = CombatResult {
        winner,
        end,
        first,
        attacks,
        others,
        survivors: PerPlayer::new(ours, theirs),
        hash: hash_state(&state),
    };
    Ok((result, perk_firings))
}

/// A Transform makes a new instance of the Unit it takes the place of.
fn follow_transforms(state: &GameState, ids: &mut [Vec<Option<String>>; 2]) {
    for event in state.applied.last().into_iter().flat_map(|step| &step.events) {
        if let GameEvent::Transformed {
            instance_id,
            new_instance_id,
            ..
        } = event
        {
            for id in ids.iter_mut().flatten().flatten().filter(|id| *id == instance_id) {
                id.clone_from(new_instance_id);
            }
        }
    }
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
