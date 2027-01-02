//! The bridge between a lobby and one automatic combat (`combat`): the warbands it is handed, and the facts the
//! shop reads of it afterwards.

use jackioh_engine::catalog::registered_catalog;
use jackioh_engine::config::DORMANT_STARSHIP_DEF_ID;
use jackioh_engine::query::is_unit_death;
use jackioh_engine::skirmish::SkirmishNumbers;
use jackioh_engine::state::{GameState, StarshipPieceRecord};
use jackioh_engine::wire::{AttackHealth, GameEvent, Keyword, PLAYER_IDS, PerPlayer, PlayerId, Winner};
use serde_json::json;

use super::combat::{
    CombatEnd, CombatInput, CombatResult, Survivor, Warband, WarbandCard, WarbandPerk, WarbandUnit, ids_of,
    watch_combat,
};
use super::content::{BgBackrow, BgBackrowKind, BgContent, BgPassive, BgTrigger};
use super::glue::{BgGain, Lasts, is_nothing};
use super::rules::{Place, Stream, Table, backrow_radiant, is_flexible, places, tribes_of};
use super::shop::{gained_of, passives};
use super::{BgCard, BgDamageParts, BgFielded, BgFight, BgPair};
use crate::config::{
    BG_COMBAT_SEEDS, BG_DAMAGE_CAP_LATE, BG_DAMAGE_CAPS, BG_DAMAGE_UNCAPPED_ALIVE, BG_TOKEN_TIER,
};

/// What a combat came to, and who died in it.
struct Resolved {
    result: CombatResult,
    fell: [Vec<i32>; 2],
    attacked: [Vec<i32>; 2],
    deaths: [i32; 2],
    gains: [Vec<BgGain>; 2],
}

/// The one place a lobby's combat is played.
fn resolve(input: &CombatInput) -> Result<Resolved, String> {
    let mut lanes: Option<[Vec<(i32, String)>; 2]> = None;
    let mut fell: [Vec<i32>; 2] = Default::default();
    let mut attacked: [Vec<i32>; 2] = Default::default();
    let mut deaths = [0; 2];
    let mut lent: Vec<String> = Vec::new();
    let mut lasting = Lasts::default();
    let mut watch = |state: &GameState| {
        // The first look is the board before the combat: which Unit stood where.
        let Some(lanes) = &mut lanes else {
            let boards = PLAYER_IDS.map(|player| standing(state, player, input.side(player)));
            lent = boards.iter().filter_map(|(_, lent)| lent.clone()).collect();
            let boards = boards.map(|(units, _)| units);
            lasting.begin(&boards);
            lanes = Some(boards);
            return;
        };
        lasting.watch(state);
        let Some(step) = state.applied.last() else {
            return;
        };
        for event in &step.events {
            let (instance_id, noted) = match event {
                GameEvent::Transformed {
                    instance_id,
                    new_instance_id,
                    ..
                } => {
                    let units = lanes.iter_mut().flatten().map(|(_, id)| id);
                    for id in units.chain(&mut lent).filter(|id| *id == instance_id) {
                        id.clone_from(new_instance_id);
                    }
                    continue;
                }
                GameEvent::AttackDeclared { attacker_id, .. } => (attacker_id, &mut attacked),
                GameEvent::Destroyed {
                    instance_id,
                    controller,
                    ..
                } if is_unit_death(state, event) && !lent.contains(instance_id) => {
                    deaths[usize::from(*controller == PlayerId::P2)] += 1;
                    (instance_id, &mut fell)
                }
                _ => continue,
            };
            for (side, units) in lanes.iter().enumerate() {
                for (lane, id) in units {
                    if id == instance_id && !noted[side].contains(lane) {
                        noted[side].push(*lane);
                    }
                }
            }
        }
    };
    let result = watch_combat(input, &mut watch)?;
    Ok(Resolved {
        result,
        fell,
        attacked,
        deaths,
        gains: lasting.done(),
    })
}

/// A fight the engine would not start: a tie in which nobody died, so the round goes on.
fn unplayed() -> Resolved {
    Resolved {
        result: CombatResult {
            winner: Winner::Draw,
            end: CombatEnd::Stuck,
            first: PlayerId::P1,
            attacks: 0,
            others: 0,
            survivors: PerPlayer::new(Vec::new(), Vec::new()),
            hash: String::new(),
        },
        fell: Default::default(),
        attacked: Default::default(),
        deaths: [0; 2],
        gains: Default::default(),
    }
}

/// By place, the Units that are on a seat's board, and the one its hand lent beneath them (`BgPassive::Bunk`), whose
/// death is not the board's.
fn standing(state: &GameState, player: PlayerId, warband: &Warband) -> (Vec<(i32, String)>, Option<String>) {
    let units = &warband.units;
    let (mut board, mut lent) = (Vec::new(), None);
    for (at, id) in ids_of(state, player, warband).into_iter().enumerate() {
        if units.get(at + 1).is_some_and(|above| above.stack) {
            lent = id;
        } else if let Some(id) = id {
            let (behind, lane) = (units[at].backrow, units[at].lane as usize);
            let place = Place { behind, at: lane - 1 };
            board.push((place.number(), id));
        }
    }
    (board, lent)
}

const FIRST_LANE: Place = Place { behind: false, at: 0 };

/// Lanes are 1-based outside this crate's rows.
fn lane_at(at: usize) -> i32 {
    at as i32 + 1
}

impl Table<'_> {
    /// `seat`'s warband as it fights now. The `Combat` rules and the "next combat" effects run on a copy of the
    /// seat and the pool, so nothing of them lasts.
    pub(super) fn field(&mut self, seat: usize) -> BgFielded {
        let kept = self.seat(seat).clone();
        let pool = self.state.pool.clone();
        self.fire(seat, BgTrigger::Combat, None);
        let effects = self.seat(seat).next_combat.clone();
        self.run_kept(seat, &effects);
        let own = std::mem::replace(self.seat_mut(seat), kept);
        self.state.pool = pool;
        let held = passives(self.content, &own);
        let body = |card: &BgCard, place: Place| {
            let unit = self.content.units.get(&card.id)?;
            // One that lost its Flexible where it stands still fights from there (R9948000).
            let stays = (place.behind && !is_flexible(self.content, card)).then_some(Keyword::Flexible);
            let (more, longer) = gained_of(self.content, &own, card);
            let printed = registered_catalog().get(&unit.def);
            let tribes = tribes_of(self.content, &own, card);
            Some(WarbandUnit {
                card: unit.def.clone(),
                lane: lane_at(place.at),
                backrow: place.behind,
                radiant: card.radiant,
                created: card.created,
                buffs: (more != 0 || longer != 0).then_some(AttackHealth {
                    attack: more,
                    health: longer,
                }),
                keywords: unit
                    .extra_keywords
                    .iter()
                    .filter(|_| !card.vanilla)
                    .chain(&card.keywords)
                    .chain(stays.as_ref())
                    .cloned()
                    .collect(),
                tags: tribes
                    .iter()
                    .filter_map(|tribe| tribe.tag())
                    .filter(|tag| printed.is_none_or(|card| !card.tags.contains(tag)))
                    .collect(),
                kin: tribes
                    .iter()
                    .copied()
                    .filter(|tribe| tribe.tag().is_none() && !unit.tribes.contains(tribe))
                    .collect(),
                vanilla: card.vanilla,
                memory: card
                    .memory
                    .iter()
                    .map(|(key, n)| (key.clone(), (*n).into()))
                    .chain(card.eaten.iter().filter_map(|meal| {
                        let def = &self.content.units.get(&meal.id)?.def;
                        Some((
                            EATEN.to_string(),
                            json!({ "defId": def, "radiant": meal.radiant }),
                        ))
                    }))
                    .collect(),
                ..WarbandUnit::default()
            })
        };
        let awake = places().filter_map(|place| {
            let card = place.on(&own).filter(|card| card.dormant == 0)?;
            body(card, place)
        });
        let mut units: Vec<WarbandUnit> = awake.collect();
        if held.contains(&BgPassive::Bunk)
            && let Some(above) = units
                .first_mut()
                .filter(|unit| unit.lane == lane_at(0) && !unit.backrow)
        {
            let sleeps = |card: &&BgCard| {
                let unit = self.content.units.get(&card.id);
                !card.vanilla && unit.is_some_and(|unit| unit.dormant > 0)
            };
            let awake = own.hand.iter().filter(|card| !sleeps(card));
            let beneath = awake.filter_map(|card| body(card, FIRST_LANE)).next();
            above.stack = beneath.is_some();
            units.splice(0..0, beneath);
        }
        let round = self.state.round;
        let mut perks: Vec<WarbandPerk> = Vec::new();
        let mut starship: Vec<StarshipPieceRecord> = Vec::new();
        for passive in &held {
            match passive {
                BgPassive::Perk { perk } => perks.push(perk.clone()),
                BgPassive::StartDamage { n, from, later } => perks.push(WarbandPerk::StartDamage {
                    n: if round < *from { *n } else { *later },
                }),
                BgPassive::Starship { card } => {
                    starship.extend(self.content.units.get(card).map(|unit| StarshipPieceRecord {
                        def_id: unit.def.clone(),
                        radiant: None,
                        stats: Some(AttackHealth {
                            attack: own.tier,
                            health: own.tier,
                        }),
                    }));
                }
                _ => {}
            }
        }
        let backrow = own.backrow.iter().enumerate().filter_map(|(at, card)| {
            let card = card.as_ref()?;
            let entry = self.content.backrow.get(&card.id)?;
            let tier = grown_of(entry, own.tier).into_iter();
            Some(WarbandCard {
                card: entry.def.clone(),
                lane: lane_at(at),
                radiant: backrow_radiant(self.content, &own, card),
                memory: tier.map(|(key, tier)| (key, tier.into())).collect(),
            })
        });
        BgFielded {
            warband: Warband {
                units,
                backrow: backrow.collect(),
                health: Some(own.health),
                opening: own.opening,
                starship,
                starship_gained: Some(own.starship).filter(|gained| !is_nothing(gained)),
                perks,
            },
            tier: own.tier,
        }
    }

    /// The round's fights, from what each seat fielded: a seat that left during the shop fights as its ghost.
    /// One the engine refuses is a tie that says why.
    pub(super) fn fight(&mut self) -> Vec<BgFight> {
        let alive = self.state.seats.iter().filter(|seat| seat.alive()).count();
        let mut fights = Vec::new();
        for (index, pair) in self.state.pairs.clone().into_iter().enumerate() {
            let BgPair {
                mut a,
                mut b,
                mut ghost,
            } = pair;
            if !self.seat(a).alive() {
                if ghost || !self.seat(b).alive() {
                    continue;
                }
                std::mem::swap(&mut a, &mut b);
            }
            ghost |= !self.seat(b).alive();
            let [ours, theirs] = [a, b].map(|seat| self.seat(seat).fielded.clone().unwrap_or_default());
            let input = CombatInput {
                seed: format!("bg-{}", self.rng(Stream::Fight(index)).int(BG_COMBAT_SEEDS)),
                numbers: numbers_of(self.content, [&ours.warband, &theirs.warband]),
                p1: ours.warband,
                p2: theirs.warband,
            };
            fights.push(self.fought(BgPair { a, b, ghost }, [ours.tier, theirs.tier], input, alive));
        }
        fights
    }

    /// `pair`'s fight on `input`, between taverns of `tiers`, with what it costs the loser.
    pub(super) fn fought(&self, pair: BgPair, tiers: [i32; 2], input: CombatInput, alive: usize) -> BgFight {
        let (resolved, refused) = match resolve(&input) {
            Ok(resolved) => (resolved, None),
            Err(error) => (unplayed(), Some(error)),
        };
        let Resolved {
            result,
            fell,
            attacked,
            deaths,
            gains,
        } = resolved;
        let (tier, loser) = if result.winner == Winner::P2 {
            (tiers[1], Some(pair.a))
        } else {
            (tiers[0], (!pair.ghost).then_some(pair.b))
        };
        let mut parts = parts_of(self.content, &result, tier, self.state.round, alive);
        let damage = parts.as_ref().map_or(0, BgDamageParts::damage);
        if let Some(parts) = &mut parts {
            parts.left = loser.map(|seat| self.seat(seat).after(damage));
        }
        BgFight {
            pair,
            input,
            result,
            damage,
            parts,
            fell,
            attacked,
            deaths,
            gains,
            refused,
        }
    }
}

/// R9253004: what Core #22 Carnivorous Cube's script remembers its meal under.
const EATEN: &str = "eaten";

/// R9947000: what a Field Trap's script remembers its side's tavern tier under.
const TAVERN_TIER: &str = "tavernTier";

/// What `entry` grows with, for its script and its face: a Field Trap, with its player's tavern `tier`.
pub(super) fn grown_of(entry: &BgBackrow, tier: i32) -> Option<(String, i32)> {
    (entry.kind == BgBackrowKind::FieldTrap).then(|| (TAVERN_TIER.to_string(), tier))
}

/// The cards a warband may put on the board: its Units, what they ate and its Starship's pieces.
pub(super) fn bodies_of(warband: &Warband) -> impl Iterator<Item = &str> {
    let meals = warband
        .units
        .iter()
        .filter_map(|unit| unit.memory.get(EATEN)?.get("defId")?.as_str());
    let units = warband.units.iter().map(|unit| unit.card.as_str());
    let pieces = warband.starship.iter().map(|piece| piece.def_id.as_str());
    units.chain(meals).chain(pieces)
}

/// R9251000: what the entries fielded print on each face.
pub(super) fn numbers_of(content: &BgContent, warbands: [&Warband; 2]) -> SkirmishNumbers {
    warbands
        .iter()
        .flat_map(|warband| bodies_of(warband))
        .filter_map(|card| Some((card.to_string(), content.unit_of_def(card)?.numbers())))
        .collect()
}

/// The tier each of a winner's survivors damages by: a Starship its owner's `tavern` (R9264001).
pub fn bg_survivor_tiers(content: &BgContent, survivors: &[Survivor], tavern: i32) -> Vec<i32> {
    survivors
        .iter()
        .map(|unit| match content.unit_of_def(&unit.card) {
            Some(entry) => entry.tier,
            None if unit.card.contains(DORMANT_STARSHIP_DEF_ID) => tavern,
            None => BG_TOKEN_TIER,
        })
        .collect()
}

/// BG10: the winner's tavern tier and its surviving Units' tiers, capped by the round. `None` for a tie.
pub(super) fn parts_of(
    content: &BgContent,
    result: &CombatResult,
    tier: i32,
    round: i32,
    alive: usize,
) -> Option<BgDamageParts> {
    let survivors = match result.winner {
        Winner::P1 => &result.survivors.p1,
        Winner::P2 => &result.survivors.p2,
        Winner::Draw => return None,
    };
    let survivors = bg_survivor_tiers(content, survivors, tier);
    let cap = BG_DAMAGE_CAPS
        .iter()
        .find(|(last, _)| round <= *last)
        .map_or(BG_DAMAGE_CAP_LATE, |(_, cap)| *cap);
    let sum = tier + survivors.iter().sum::<i32>();
    Some(BgDamageParts {
        tier,
        survivors,
        cap: (alive > BG_DAMAGE_UNCAPPED_ALIVE && sum > cap).then_some(cap),
        left: None,
    })
}

impl BgDamageParts {
    pub(super) fn damage(&self) -> i32 {
        self.cap
            .unwrap_or_else(|| self.tier + self.survivors.iter().sum::<i32>())
    }
}
