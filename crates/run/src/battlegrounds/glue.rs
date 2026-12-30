//! What holds a tribe together (#9965): Units eaten out of the shop, stats for whole tribes and for the Starship, and
//! what of a fight lasts.

use std::collections::BTreeMap;

use jackioh_engine::effects::lasting::{Lasting, LastingTo};
use jackioh_engine::state::GameState;
use jackioh_engine::wire::{AttackHealth, GameEvent, PlayerId};
use serde::{Deserialize, Serialize};

use super::content::{BG_TRIBES, BgContent, BgEffect, BgRule, BgTribe, BgTrigger};
use super::rules::{Place, Stream, Table, card_of, standing, tribes_of};
use super::shop::stats_of;
use super::{BgCard, BgSeat, BgStanding};

/// Whose a gain of a fight is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum BgGainTo {
    /// The Unit that went in there, numbered as `BgAction::Play`'s places.
    Unit {
        place: i32,
    },
    /// Every Unit of the tribe its side has on the board, those that fell and those that slept too.
    Tribe {
        tribe: BgTribe,
    },
    Starship,
}

/// R9965000: what a side keeps of a fight.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct BgGain {
    pub to: BgGainTo,
    pub gained: AttackHealth,
}

pub(super) fn none_gained(gains: &[Vec<BgGain>; 2]) -> bool {
    gains.iter().all(Vec::is_empty)
}

pub(super) fn is_nothing(gained: &AttackHealth) -> bool {
    *gained == AttackHealth::default()
}

/// Reads a fight's `Skirmish::lasting` as it goes, for the Units its two boards sent in.
#[derive(Default)]
pub(super) struct Lasts {
    /// Every id a Unit went by, a Transform's new one too, and the side and place it came from.
    places: BTreeMap<String, (usize, i32)>,
    lasting: Vec<Lasting>,
}

impl Lasts {
    pub(super) fn begin(&mut self, boards: &[Vec<(i32, String)>; 2]) {
        for (side, units) in boards.iter().enumerate() {
            let units = units.iter().map(|(place, id)| (id.clone(), (side, *place)));
            self.places.extend(units);
        }
    }

    pub(super) fn watch(&mut self, state: &GameState) {
        for event in state.applied.last().into_iter().flat_map(|step| &step.events) {
            if let GameEvent::Transformed {
                instance_id,
                new_instance_id,
                ..
            } = event
                && let Some(place) = self.places.get(instance_id).copied()
            {
                self.places.insert(new_instance_id.clone(), place);
            }
        }
        if let Some(skirmish) = &state.skirmish
            && self.lasting != skirmish.lasting
        {
            self.lasting.clone_from(&skirmish.lasting);
        }
    }

    pub(super) fn done(self) -> [Vec<BgGain>; 2] {
        let mut gains: [Vec<BgGain>; 2] = Default::default();
        for kept in &self.lasting {
            let led_by = usize::from(kept.player == PlayerId::P2);
            let to = match &kept.to {
                // Its own side's, whoever led it. R9965001: one the fight itself made has nobody to come home to.
                LastingTo::Unit { instance_id } => self
                    .places
                    .get(instance_id)
                    .map(|&(side, place)| (side, BgGainTo::Unit { place })),
                LastingTo::Kin { name } => {
                    let tribe = BG_TRIBES.into_iter().find(|tribe| format!("{tribe:?}") == *name);
                    tribe.map(|tribe| (led_by, BgGainTo::Tribe { tribe }))
                }
                LastingTo::Starship => Some((led_by, BgGainTo::Starship)),
            };
            if let Some((side, to)) = to {
                let gained = kept.gained;
                gains[side].push(BgGain { to, gained });
            }
        }
        gains
    }
}

/// For a card that grows the Starship, what that has by now, for its face.
pub(super) fn ship_of(content: &BgContent, own: &BgSeat, card: &BgCard) -> Vec<(String, i32)> {
    let grows = |effects: &[BgEffect]| {
        effects
            .iter()
            .any(|effect| matches!(effect, BgEffect::GrowStarship { .. }))
    };
    let ruled = |rules: &[BgRule]| rules.iter().any(|rule| grows(&rule.effects));
    let unit = content.units.get(&card.id).filter(|_| !card.vanilla);
    let says = unit.is_some_and(|unit| ruled(&unit.rules) || grows(&unit.leaves))
        || content
            .backrow
            .get(&card.id)
            .is_some_and(|entry| !card.hidden && ruled(&entry.rules));
    if !says || is_nothing(&own.starship) {
        return Vec::new();
    }
    vec![
        ("starshipAttack".to_string(), own.starship.attack),
        ("starshipHealth".to_string(), own.starship.health),
    ]
}

impl BgStanding {
    pub(super) fn is_for(&self, tribes: &[BgTribe]) -> bool {
        tribes.contains(&self.tribe) || self.also.iter().any(|tribe| tribes.contains(tribe))
    }
}

impl Table<'_> {
    pub(super) fn grow_starship(&mut self, seat: usize, attack: i32, health: i32) {
        let ship = &mut self.seat_mut(seat).starship;
        ship.attack += attack;
        ship.health += health;
    }

    /// `BgEffect::StandingAs` for the tribes of `uid`.
    pub(super) fn stand_as(&mut self, seat: usize, uid: u32, attack: i32, health: i32) {
        let own = self.seat(seat);
        let tribes = card_of(own, uid).map_or(Vec::new(), |card| tribes_of(self.content, own, card));
        if let [tribe, also @ ..] = tribes.as_slice() {
            let standing = BgStanding {
                tribe: *tribe,
                also: also.to_vec(),
                attack,
                health,
            };
            self.seat_mut(seat).standing.push(standing);
        }
    }

    /// `BgEffect::EatInShop`. What the player keeps for the next shop is left alone.
    pub(super) fn eat_in_shop(&mut self, seat: usize, eater: u32, n: i32) {
        for _ in 0..n {
            let own = self.seat(seat);
            let shown = own.shop.units.iter().filter(|card| card.kept.is_none());
            let shown: Vec<u32> = shown.map(|card| card.uid).collect();
            if card_of(own, eater).is_none() {
                return;
            }
            let Some(uid) = self.rng(Stream::Seat(seat)).pick(&shown).copied() else {
                return;
            };
            let units = &mut self.seat_mut(seat).shop.units;
            let Some(at) = units.iter().position(|card| card.uid == uid) else {
                return;
            };
            let meal = units.remove(at);
            let (attack, health) = stats_of(self.content, self.seat(seat), &meal);
            self.give_back(&meal);
            self.change(seat, eater, attack, health, &[]);
            self.fire(seat, BgTrigger::Ate, Some(eater));
        }
    }

    /// R9965000: `seat`'s cards have what the fight gave them for good.
    pub(super) fn pay_out(&mut self, seat: usize, gains: &[BgGain]) {
        for BgGain { to, gained } in gains {
            let own = self.seat(seat);
            let uids: Vec<u32> = match to {
                BgGainTo::Starship => {
                    self.grow_starship(seat, gained.attack, gained.health);
                    continue;
                }
                BgGainTo::Unit { place } => {
                    let card = Place::numbered(*place).and_then(|place| place.on(own));
                    card.into_iter().map(|card| card.uid).collect()
                }
                BgGainTo::Tribe { tribe } => standing(self.content, own)
                    .filter(|card| tribes_of(self.content, own, card).contains(tribe))
                    .map(|card| card.uid)
                    .collect(),
            };
            for uid in uids {
                self.change(seat, uid, gained.attack, gained.health, &[]);
            }
        }
    }
}
