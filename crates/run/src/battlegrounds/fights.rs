//! The bridge between a lobby and one automatic combat (`combat`): the warbands it is handed, and the facts the
//! shop reads of it afterwards.

use jackioh_engine::catalog::registered_catalog;
use jackioh_engine::query::is_unit_death;
use jackioh_engine::skirmish::SkirmishNumbers;
use jackioh_engine::state::GameState;
use jackioh_engine::wire::{AttackHealth, GameEvent, PLAYER_IDS, PerPlayer, PlayerId, Row, Winner};
use jackioh_engine::zones::{ZoneSlot, card_at};
use serde_json::json;

use super::combat::{CombatEnd, CombatInput, CombatResult, Warband, WarbandCard, WarbandUnit, watch_combat};
use super::content::{BgContent, BgTribe, BgTrigger};
use super::rules::{Stream, Table, backrow_radiant, tribes_of};
use super::shop::gained_of;
use super::{BgDamageParts, BgFielded, BgFight, BgPair};
use crate::config::{
    BG_COMBAT_SEEDS, BG_DAMAGE_CAP_LATE, BG_DAMAGE_CAPS, BG_DAMAGE_UNCAPPED_ALIVE, BG_TOKEN_TIER,
};

/// What a combat came to, and who died in it.
struct Resolved {
    result: CombatResult,
    fell: [Vec<i32>; 2],
    attacked: [Vec<i32>; 2],
    deaths: [i32; 2],
}

/// The one place a lobby's combat is played.
fn resolve(input: &CombatInput) -> Result<Resolved, String> {
    let mut lanes: Option<[Vec<(i32, String)>; 2]> = None;
    let mut fell: [Vec<i32>; 2] = Default::default();
    let mut attacked: [Vec<i32>; 2] = Default::default();
    let mut deaths = [0; 2];
    let mut watch = |state: &GameState| {
        // The first look is the board before the combat: which Unit stood where.
        let Some(lanes) = &mut lanes else {
            lanes = Some(PLAYER_IDS.map(|player| standing(state, player, input.side(player))));
            return;
        };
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
                    for (_, id) in lanes.iter_mut().flatten().filter(|(_, id)| id == instance_id) {
                        id.clone_from(new_instance_id);
                    }
                    continue;
                }
                GameEvent::AttackDeclared { attacker_id, .. } => (attacker_id, &mut attacked),
                GameEvent::Destroyed {
                    instance_id,
                    controller,
                    ..
                } if is_unit_death(state, event) => {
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
    }
}

fn standing(state: &GameState, player: PlayerId, warband: &Warband) -> Vec<(i32, String)> {
    warband
        .units
        .iter()
        .filter_map(|unit| {
            let zone = ZoneSlot {
                player,
                row: Row::Units,
                lane: unit.lane,
            };
            card_at(state, zone).map(|card| (unit.lane, card.id.clone()))
        })
        .collect()
}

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
        let units = own.board.iter().enumerate().filter_map(|(at, card)| {
            let card = card.as_ref().filter(|card| card.dormant == 0)?;
            let unit = self.content.units.get(&card.id)?;
            let (more, longer) = gained_of(self.content, &own, card);
            Some(WarbandUnit {
                card: unit.def.clone(),
                lane: lane_at(at),
                radiant: card.radiant,
                created: card.created,
                buffs: (more != 0 || longer != 0).then_some(AttackHealth {
                    attack: more,
                    health: longer,
                }),
                keywords: unit
                    .extra_keywords
                    .iter()
                    .chain(&card.keywords)
                    .cloned()
                    .collect(),
                tags: tribes_of(self.content, &own, card)
                    .into_iter()
                    .filter_map(BgTribe::tag)
                    .filter(|tag| {
                        let printed = registered_catalog().get(&unit.def);
                        printed.is_none_or(|card| !card.tags.contains(tag))
                    })
                    .collect(),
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
        });
        let backrow = own.backrow.iter().enumerate().filter_map(|(at, card)| {
            let card = card.as_ref()?;
            Some(WarbandCard {
                card: self.content.backrow.get(&card.id)?.def.clone(),
                lane: lane_at(at),
                radiant: backrow_radiant(self.content, &own, card),
            })
        });
        BgFielded {
            warband: Warband {
                units: units.collect(),
                backrow: backrow.collect(),
                health: Some(own.health),
                opening: own.opening,
                ..Warband::default()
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
            let (resolved, refused) = match resolve(&input) {
                Ok(resolved) => (resolved, None),
                Err(error) => (unplayed(), Some(error)),
            };
            let Resolved {
                result,
                fell,
                attacked,
                deaths,
            } = resolved;
            let (tier, loser) = if result.winner == Winner::P2 {
                (theirs.tier, Some(a))
            } else {
                (ours.tier, (!ghost).then_some(b))
            };
            let mut parts = parts_of(self.content, &result, tier, self.state.round, alive);
            let damage = parts.as_ref().map_or(0, BgDamageParts::damage);
            if let Some(parts) = &mut parts {
                parts.left = loser.map(|seat| self.seat(seat).after(damage));
            }
            fights.push(BgFight {
                pair: BgPair { a, b, ghost },
                input,
                result,
                damage,
                parts,
                fell,
                attacked,
                deaths,
                refused,
            });
        }
        fights
    }
}

/// R9253004: what Core #22 Carnivorous Cube's script remembers its meal under.
const EATEN: &str = "eaten";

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

/// BG10: the winner's tavern tier and its surviving Units' tiers, capped by the round. `None` for a tie.
fn parts_of(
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
    let survivors: Vec<i32> = survivors
        .iter()
        .map(|unit| {
            content
                .unit_of_def(&unit.card)
                .map_or(BG_TOKEN_TIER, |unit| unit.tier)
        })
        .collect();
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
    fn damage(&self) -> i32 {
        self.cap
            .unwrap_or_else(|| self.tier + self.survivors.iter().sum::<i32>())
    }
}
