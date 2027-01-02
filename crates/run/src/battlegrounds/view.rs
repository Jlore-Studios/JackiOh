//! What one seat sees of a lobby (BG5, BG10), and the numbers the screens show.

use std::collections::BTreeMap;

use jackioh_engine::PlayerId;
use jackioh_engine::config::{PERCENT, SKIRMISH_PIECES_LEAST};
use jackioh_engine::effects::buff::skirmish_pool_keywords;
use jackioh_engine::wire::{AttackHealth, Keyword, KeywordKind};
use serde::{Deserialize, Serialize};

use super::combat::{CombatInput, CombatResult, WarbandUnit};
use super::content::{BG_TRIBES, BgContent, BgEffect, BgTrigger};
use super::fights::grown_of;
use super::glue::{is_nothing, ship_of};
use super::offers::augments_left;
use super::rules::{Source, backrow_radiant, is_flexible, targets_of, tribes_of};
use super::shop::{
    completes_set, hosts_of, power_refusal, price_of, refresh_price, sale_of, sells, slots_at, stats_of,
    tier_up_price,
};
use super::{
    BgCard, BgDamageParts, BgFielded, BgFindTo, BgFoe, BgMeal, BgPace, BgPair, BgPhase, BgResult, BgSeat,
    BgStanding, BgState, BgTribe,
};
use crate::config::{
    BG_AUGMENT_OPTIONS, BG_AUGMENT_ROUNDS, BG_AUGMENT_SECONDS, BG_BACKROW_SLOTS, BG_BACKROW_UNITS,
    BG_BOT_NOISE, BG_COMBAT_SECONDS_MAX, BG_DAMAGE_CAP_LATE, BG_DAMAGE_CAPS, BG_DAMAGE_UNCAPPED_ALIVE,
    BG_FIND_OPTIONS, BG_FUSE_COPIES, BG_GOLD_MAX, BG_GOLD_START, BG_HAND_MAX, BG_HERO_HEALTH,
    BG_HERO_OPTIONS, BG_HERO_SECONDS, BG_LANES, BG_POOL_COPIES, BG_RADIANT_FACTOR, BG_REFRESH_PRICE,
    BG_RIVAL_RESULTS, BG_ROUNDS_MAX, BG_SEATS_MAX, BG_SEATS_MIN, BG_SELL_PRICE, BG_SHOP_FAST_PERCENT,
    BG_SHOP_SECONDS, BG_SHOP_SECONDS_MAX, BG_SHOP_SECONDS_STEP, BG_SHOP_SLOW_PERCENT, BG_SHOP_UNITS,
    BG_TIER_COST, BG_TIER_MAX, BG_TOP_PLACES, BG_UNIT_PRICE,
};

/// A card as its own player sees it. Its name, art and text are its entry's, by `id`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct BgCardView {
    pub uid: u32,
    /// Absent for a Trap its player armed unseen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub id: Option<String>,
    pub radiant: bool,
    pub created: bool,
    /// A Unit's Attack and Health with all it gained, before what a combat adds.
    pub attack: i32,
    pub health: i32,
    /// The keywords it gained; its face's are its entry's.
    pub keywords: Vec<Keyword>,
    pub dormant: i32,
    /// What it costs in the shop, or what selling it pays.
    pub gold: i32,
    /// Its player may sell it, for `gold`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub sells: bool,
    /// The Units it may be aimed at as it is played, of the board or of the shop, absent when it is not aimed, and for
    /// a Unit in the shop.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub targets: Option<Vec<u32>>,
    /// For a card with Equip: the Units it may join, each by a play onto its lane (R9252000).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub hosts: Option<Vec<u32>>,
    /// A Unit's tribes, those it wears among them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<BgTribe>>", optional))]
    pub tribes: Vec<BgTribe>,
    /// The entry ids of the cards it was Equipped with.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<String>>", optional))]
    pub worn: Vec<String>,
    /// What its declared numbers have grown by in the shop, by name (R9252001).
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    #[cfg_attr(
        feature = "ts",
        ts(as = "Option<std::collections::BTreeMap<String, i32>>", optional)
    )]
    pub grown: std::collections::BTreeMap<String, i32>,
    /// A shop's Unit that would fuse with the copies its player holds, once bought (R9260000).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub completes: bool,
    /// The Unit it ate and brings back (R9253004).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub eaten: Option<BgMeal>,
    /// The entry id of the tavern spell it brings when it dies (R9254006).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub will: Option<String>,
    /// A shop's Unit that is in the next shop too (R9254004).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub kept: bool,
    /// Without its entry's text, keywords among it (R9255002).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub vanilla: bool,
    /// A Unit the backrow takes (R9948000).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub flexible: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct BgShopView {
    pub units: Vec<BgCardView>,
    #[serde(default)]
    pub spell: Option<BgCardView>,
    #[serde(default)]
    pub backrow: Option<BgCardView>,
    pub frozen: bool,
    /// No shop this round.
    pub closed: bool,
    pub refresh_price: i32,
    /// Absent at the top tier.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub tier_up_price: Option<i32>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct BgFindView {
    pub options: Vec<BgCardView>,
    /// Where the pick goes, the hand when absent (R9255004).
    #[serde(default, skip_serializing_if = "BgFindTo::is_hand")]
    #[cfg_attr(feature = "ts", ts(as = "Option<BgFindTo>", optional))]
    pub to: BgFindTo,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct BgOfferView {
    pub options: Vec<String>,
    /// Which were swapped already.
    pub swapped: Vec<bool>,
    /// Which can be: not swapped yet, and an augment is left to take its place.
    pub swappable: Vec<bool>,
}

/// The viewer's own seat, whole.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct BgOwnView {
    pub hero_offer: Vec<String>,
    pub gold: i32,
    pub shop: BgShopView,
    pub hand: Vec<BgCardView>,
    pub board: Vec<Option<BgCardView>>,
    pub backrow: Vec<Option<BgCardView>>,
    /// The backrow slots open, from the left.
    pub slots: i32,
    /// The picks still to make, the first now.
    pub finds: Vec<BgFindView>,
    #[serde(default)]
    pub offer: Option<BgOfferView>,
    pub augments: Vec<String>,
    /// What the number of each augment held or offered is now, by its id, for those that grow (R9949000).
    #[serde(default)]
    pub augment_numbers: BTreeMap<String, i32>,
    pub standing: Vec<BgStanding>,
    /// What its Starship has for good over its pieces (R9965002).
    #[serde(default, skip_serializing_if = "is_nothing")]
    #[cfg_attr(feature = "ts", ts(as = "Option<AttackHealth>", optional))]
    pub starship: AttackHealth,
    /// Why the hero power cannot be used now, a sentence; absent when it can.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub power_refusal: Option<String>,
    /// The Units the hero power may be aimed at, absent when it is not aimed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub power_targets: Option<Vec<u32>>,
    pub power_uses: i32,
    /// The first round the hero power may be used again; 0 when it was never used.
    pub power_round: i32,
    pub letters: String,
    /// Its accepted actions this shop, of `BG_ACTIONS_MAX`.
    pub actions: i32,
    pub ready: bool,
    /// The tavern spells its warband opens the next combat with, by entry id, in order (R9254000).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<String>>", optional))]
    pub opening: Vec<String>,
}

/// A card of a final warband. Its name, art and text are its entry's, by `id`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct BgFinishCard {
    pub id: String,
    pub radiant: bool,
    /// A Unit's as it went into its last combat; 0 for a backrow card.
    pub attack: i32,
    pub health: i32,
    /// The keywords it gained; its face's are its entry's.
    pub keywords: Vec<Keyword>,
    /// As `BgCardView::vanilla`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub vanilla: bool,
    /// A Unit that stood in the backrow (R9948000).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub backrow: bool,
}

/// What a seat ended the game with (R9261002): the warband it last fought with and its augments, by id.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct BgFinish {
    /// In both rows, by lane, the one in front first.
    pub units: Vec<BgFinishCard>,
    pub backrow: Vec<BgFinishCard>,
    pub augments: Vec<String>,
}

/// What everyone sees of a seat: never its hand, its shop, its board, its Traps or the pool while the game goes on.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct BgRivalView {
    pub seat: usize,
    pub name: String,
    /// R9258002: a custom lobby's bot, which says it is one; absent for everyone else, a bot elsewhere included.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub bot: bool,
    /// Absent while heroes are picked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub hero: Option<String>,
    pub health: i32,
    pub armor: i32,
    pub tier: i32,
    #[serde(default)]
    pub place: Option<i32>,
    pub streak: i32,
    /// The tribe it fielded most of in its last combat.
    #[serde(default)]
    pub tribe: Option<BgTribe>,
    /// The viewer's own are all here, another seat's only its last `BG_RIVAL_RESULTS`.
    pub results: Vec<BgResult>,
    /// Every seat's once the game is over, and nobody's before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub finish: Option<BgFinish>,
}

/// The fight a seat is in: both warbands, which the client plays again (R9249009).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct BgFightView {
    pub round: i32,
    /// The combat's side the seat is.
    pub side: PlayerId,
    pub foe: BgFoe,
    pub input: CombatInput,
    pub result: CombatResult,
    /// What the loser takes.
    pub damage: i32,
    /// What `damage` is made of; absent for a tie.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub parts: Option<BgDamageParts>,
    /// The engine could not play it (`BgFight::refused`): a tie, with nothing to play again.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub unplayed: bool,
}

impl BgFightView {
    /// None for a seat that fights nobody, one only copied as a ghost among them.
    pub fn of(state: &BgState, seat: usize) -> Option<BgFightView> {
        if state.phase != BgPhase::Combat {
            return None;
        }
        state.fights.iter().find_map(|fight| {
            Some(BgFightView {
                round: state.round,
                side: if fight.pair.a == seat {
                    PlayerId::P1
                } else {
                    PlayerId::P2
                },
                foe: foe_in(&fight.pair, seat)?,
                input: fight.input.clone(),
                result: fight.result.clone(),
                damage: fight.damage,
                parts: fight.parts.clone(),
                unplayed: fight.refused.is_some(),
            })
        })
    }
}

/// Who `seat` meets in `pair`; none when it is not in it, or only copied there.
fn foe_in(pair: &BgPair, seat: usize) -> Option<BgFoe> {
    if pair.a == seat {
        Some(BgFoe {
            seat: pair.b,
            ghost: pair.ghost,
        })
    } else if pair.b == seat && !pair.ghost {
        Some(BgFoe {
            seat: pair.a,
            ghost: false,
        })
    } else {
        None
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct BgView {
    pub seat: usize,
    pub round: i32,
    pub phase: BgPhase,
    /// How long this phase's clock runs, for the host to start: 0 in a combat and at the end.
    pub seconds: i32,
    /// Every seat in seat order, the viewer's among them.
    pub seats: Vec<BgRivalView>,
    pub own: BgOwnView,
    /// Who the viewer fights this round.
    #[serde(default)]
    pub next: Option<BgFoe>,
}

/// The lobby as `seat` may see it: its own seat whole and of the others what the table shows. A seat no one has
/// sees its own side empty.
pub fn bg_view(state: &BgState, content: &BgContent, seat: usize) -> BgView {
    let seats = state
        .seats
        .iter()
        .enumerate()
        .map(|(index, own)| BgRivalView {
            seat: index,
            name: own.name.clone(),
            bot: own.says_bot,
            hero: own
                .hero
                .clone()
                .filter(|_| index == seat || state.phase != BgPhase::Hero),
            health: own.health,
            armor: if index == seat || state.phase != BgPhase::Hero {
                own.armor
            } else {
                0
            },
            tier: own.tier,
            place: own.place,
            streak: own.streak,
            tribe: own.tribe,
            results: {
                let from = if index == seat {
                    0
                } else {
                    own.results.len().saturating_sub(BG_RIVAL_RESULTS)
                };
                own.results[from..].to_vec()
            },
            finish: (state.phase == BgPhase::Over).then(|| finish_of(content, own)),
        })
        .collect();
    BgView {
        seat,
        round: state.round,
        phase: state.phase,
        seconds: match state.phase {
            BgPhase::Hero => BG_HERO_SECONDS,
            BgPhase::Shop => bg_shop_seconds(state.round, state.pace),
            BgPhase::Combat | BgPhase::Over => 0,
        },
        seats,
        own: state
            .seats
            .get(seat)
            .map(|own| own_view(state, content, own))
            .unwrap_or_default(),
        next: next_of(state, seat),
    }
}

/// Which way a spectator goes through the living seats.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub enum BgWatchTurn {
    Next,
    Previous,
}

/// The living seat `seat` watches once it is out (R9939000), none while it plays or once the game is over. `now` is
/// the one it watched.
pub fn bg_watched(
    state: &BgState,
    seat: usize,
    now: Option<usize>,
    turn: Option<BgWatchTurn>,
) -> Option<usize> {
    if state.seats.get(seat)?.alive() {
        return None;
    }
    bg_living(state, now.unwrap_or(seat), turn)
}

/// `from` while it lives, unless `turn` moves on from it; else the next living seat in seat order, round and round.
/// None once the game is over.
pub fn bg_living(state: &BgState, from: usize, turn: Option<BgWatchTurn>) -> Option<usize> {
    let living = |at: &usize| state.seats[*at].alive();
    let count = state.seats.len();
    if state.phase == BgPhase::Over || from >= count {
        return None;
    }
    if turn.is_none() && living(&from) {
        return Some(from);
    }
    (1..=count)
        .map(|step| match turn {
            Some(BgWatchTurn::Previous) => (from + count - step) % count,
            Some(BgWatchTurn::Next) | None => (from + step) % count,
        })
        .find(living)
}

fn next_of(state: &BgState, seat: usize) -> Option<BgFoe> {
    state.pairs.iter().find_map(|pair| {
        let foe = foe_in(pair, seat)?;
        // One that left this round is fought as its ghost.
        let out = state.seats.get(foe.seat).is_some_and(|foe| !foe.alive());
        Some(BgFoe {
            ghost: foe.ghost || out,
            ..foe
        })
    })
}

/// `own`'s last warband and its augments. The board itself is empty by now: a seat gives its cards back as it is placed.
pub(super) fn finish_of(content: &BgContent, own: &BgSeat) -> BgFinish {
    let BgFielded { warband, .. } = own.fielded.clone().unwrap_or_default();
    let unit = |unit: &WarbandUnit| {
        let entry = content.unit_of_def(&unit.card)?;
        // `Table::field` leaves the entry's numbers to the combat (R9251000); a lobby saved before that has them here.
        let (attack, health) = unit
            .stats
            .map_or_else(|| entry.stats(unit.radiant), |stats| (stats.attack, stats.health));
        let buffs = unit.buffs.unwrap_or_default();
        Some(BgFinishCard {
            id: entry.id.clone(),
            radiant: unit.radiant,
            attack: attack + buffs.attack,
            health: health + buffs.health,
            // `Table::field` puts the entry's own before those it gained.
            keywords: unit
                .keywords
                .iter()
                .skip(if unit.vanilla {
                    0
                } else {
                    entry.extra_keywords.len()
                })
                .cloned()
                .collect(),
            vanilla: unit.vanilla,
            backrow: unit.backrow,
        })
    };
    BgFinish {
        units: warband.units.iter().filter_map(unit).collect(),
        backrow: warband
            .backrow
            .iter()
            .filter_map(|card| {
                let entry = content.backrow.values().find(|entry| entry.def == card.card)?;
                Some(BgFinishCard {
                    id: entry.id.clone(),
                    radiant: card.radiant,
                    ..BgFinishCard::default()
                })
            })
            .collect(),
        augments: own.augments.iter().map(|held| held.id.clone()).collect(),
    }
}

fn own_view(state: &BgState, content: &BgContent, own: &BgSeat) -> BgOwnView {
    let held = |card: &BgCard| BgCardView {
        sells: sells(content, card),
        ..card_view(content, own, card, sale_of(content, own, card))
    };
    let sold = |card: &BgCard| card_view(content, own, card, price_of(content, own, card));
    let offered = |card: &BgCard| BgCardView {
        completes: completes_set(content, own, card),
        ..sold(card)
    };
    let spell_targets =
        |card: &BgCard| targets_of(content, own, &Source::Spell(card.id.clone()), BgTrigger::Cast);
    let in_hand = |card: &BgCard| BgCardView {
        targets: if content.spells.contains_key(&card.id) {
            spell_targets(card)
        } else {
            targets_of(content, own, &Source::Unit(card.uid), BgTrigger::Cry)
        },
        hosts: hosts_of(content, own, card),
        ..held(card)
    };
    let row = |row: &[Option<BgCard>]| row.iter().map(|card| card.as_ref().map(held)).collect();
    BgOwnView {
        hero_offer: own.hero_offer.clone(),
        gold: own.gold,
        shop: BgShopView {
            units: own.shop.units.iter().map(offered).collect(),
            spell: own.shop.spell.as_ref().map(|card| BgCardView {
                targets: spell_targets(card),
                ..sold(card)
            }),
            backrow: own.shop.backrow.as_ref().map(sold),
            frozen: own.shop.frozen,
            closed: state.phase == BgPhase::Shop && own.is_closed(state.round),
            refresh_price: refresh_price(content, own),
            tier_up_price: tier_up_price(content, own),
        },
        hand: own.hand.iter().map(in_hand).collect(),
        board: row(&own.board),
        backrow: row(&own.backrow),
        slots: slots_at(own.tier) as i32,
        finds: own
            .finds
            .iter()
            .map(|find| BgFindView {
                options: find.options.iter().map(held).collect(),
                to: find.to,
            })
            .collect(),
        offer: own.offer.as_ref().map(|offer| BgOfferView {
            options: offer.options.clone(),
            swapped: offer.swapped.clone(),
            swappable: (0..offer.options.len())
                .map(|index| {
                    offer.swapped.get(index) == Some(&false)
                        && !augments_left(state, content, own, offer, index).is_empty()
                })
                .collect(),
        }),
        augments: own.augments.iter().map(|held| held.id.clone()).collect(),
        augment_numbers: {
            let offered = own.offer.iter().flat_map(|offer| &offer.options);
            let held = own.augments.iter().map(|held| &held.id);
            held.chain(offered)
                .filter_map(|id| Some((id.clone(), content.augments.get(id)?.number(own)?)))
                .collect()
        },
        standing: own.standing.clone(),
        starship: own.starship,
        power_refusal: power_refusal(content, own, state.round),
        power_targets: targets_of(content, own, &Source::Power, BgTrigger::Power),
        power_uses: own.power_uses,
        power_round: own.power_round,
        letters: own.letters.clone(),
        actions: own.counts.actions,
        ready: own.ready,
        opening: own
            .next_combat
            .iter()
            .filter_map(|effect| opened(content, effect))
            .collect(),
    }
}

/// The entry of the tavern spell a warband opens its combat with, if `effect` is that.
fn opened(content: &BgContent, effect: &BgEffect) -> Option<String> {
    let BgEffect::Opening { card, .. } = effect else {
        return None;
    };
    let mut spells = content.spells.values();
    spells
        .find(|spell| spell.def == *card)
        .map(|spell| spell.id.clone())
}

fn card_view(content: &BgContent, own: &BgSeat, card: &BgCard, gold: i32) -> BgCardView {
    let (attack, health) = stats_of(content, own, card);
    let entry = content.backrow.get(&card.id).filter(|_| !card.hidden);
    let tier = entry.and_then(|entry| grown_of(entry, own.tier));
    BgCardView {
        uid: card.uid,
        id: (!card.hidden).then(|| card.id.clone()),
        radiant: backrow_radiant(content, own, card),
        created: card.created,
        attack,
        health,
        keywords: card.keywords.clone(),
        dormant: card.dormant,
        gold,
        sells: false,
        targets: None,
        hosts: None,
        tribes: tribes_of(content, own, card),
        worn: card.worn.iter().map(|worn| worn.id.clone()).collect(),
        grown: card
            .memory
            .clone()
            .into_iter()
            .chain(tier)
            .chain(ship_of(content, own, card))
            .collect(),
        completes: false,
        eaten: card.eaten.clone(),
        will: card.will.clone(),
        kept: card.kept.is_some(),
        vanilla: card.vanilla,
        flexible: content.units.contains_key(&card.id) && is_flexible(content, card),
    }
}

/// BG2: the seconds of a round's shop, at the lobby's pace, an augment round's own among them (R9258001).
pub fn bg_shop_seconds(round: i32, pace: BgPace) -> i32 {
    let shop = (BG_SHOP_SECONDS + BG_SHOP_SECONDS_STEP * (round - 1).max(0)).min(BG_SHOP_SECONDS_MAX);
    let augment = if BG_AUGMENT_ROUNDS.contains(&round) {
        BG_AUGMENT_SECONDS
    } else {
        0
    };
    let percent = match pace {
        BgPace::Slow => BG_SHOP_SLOW_PERCENT,
        BgPace::Normal => PERCENT,
        BgPace::Fast => BG_SHOP_FAST_PERCENT,
    };
    (shop + augment) * percent / PERCENT
}

/// The numbers the screens show (CLAUDE.md rule 9).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct BgConstants {
    pub seats_min: usize,
    pub seats_max: usize,
    pub lanes: usize,
    pub hero_seconds: i32,
    pub combat_seconds_max: i32,
    pub hero_health: i32,
    pub gold_max: i32,
    pub hand_max: usize,
    pub tier_max: i32,
    /// By tavern tier, from 1.
    pub shop_units: Vec<i32>,
    pub backrow_slots: Vec<usize>,
    /// The Units the backrow takes at a time.
    pub backrow_units: usize,
    pub pool_copies: Vec<i32>,
    /// To reach tiers 2 to the top.
    pub tier_cost: Vec<i32>,
    pub unit_price: i32,
    pub sell_price: i32,
    pub refresh_price: i32,
    /// What a Radiant copy multiplies its entry's stats by.
    pub radiant_factor: i32,
    pub augment_rounds: Vec<i32>,
    pub rounds_max: i32,
    /// How many strengths a bot may have, from 1.
    pub bot_strengths: usize,
    pub gold_start: i32,
    pub hero_options: usize,
    pub fuse_copies: usize,
    pub find_options: usize,
    pub augment_options: usize,
    /// The most damage a combat deals, by the last round it holds for.
    pub damage_caps: Vec<(i32, i32)>,
    /// The most damage after `damage_caps`' rounds.
    pub damage_cap_late: i32,
    pub damage_uncapped_alive: usize,
    pub starship_pieces: usize,
    /// The places a ranked game counts and pays as a win.
    pub top_places: i32,
    /// What a random combat keyword can be.
    pub combat_keywords: Vec<KeywordKind>,
    /// The five tribes, all in every game, and All: a Unit of every one (R9946000).
    pub tribes: Vec<BgTribe>,
}

pub fn bg_constants() -> BgConstants {
    BgConstants {
        seats_min: BG_SEATS_MIN,
        seats_max: BG_SEATS_MAX,
        lanes: BG_LANES,
        hero_seconds: BG_HERO_SECONDS,
        combat_seconds_max: BG_COMBAT_SECONDS_MAX,
        hero_health: BG_HERO_HEALTH,
        gold_max: BG_GOLD_MAX,
        hand_max: BG_HAND_MAX,
        tier_max: BG_TIER_MAX,
        shop_units: BG_SHOP_UNITS.to_vec(),
        backrow_slots: BG_BACKROW_SLOTS.to_vec(),
        backrow_units: BG_BACKROW_UNITS,
        pool_copies: BG_POOL_COPIES.to_vec(),
        tier_cost: BG_TIER_COST.to_vec(),
        unit_price: BG_UNIT_PRICE,
        sell_price: BG_SELL_PRICE,
        refresh_price: BG_REFRESH_PRICE,
        radiant_factor: BG_RADIANT_FACTOR,
        augment_rounds: BG_AUGMENT_ROUNDS.to_vec(),
        rounds_max: BG_ROUNDS_MAX,
        bot_strengths: BG_BOT_NOISE.len(),
        gold_start: BG_GOLD_START,
        hero_options: BG_HERO_OPTIONS,
        fuse_copies: BG_FUSE_COPIES,
        find_options: BG_FIND_OPTIONS,
        augment_options: BG_AUGMENT_OPTIONS,
        damage_caps: BG_DAMAGE_CAPS.to_vec(),
        damage_cap_late: BG_DAMAGE_CAP_LATE,
        damage_uncapped_alive: BG_DAMAGE_UNCAPPED_ALIVE,
        starship_pieces: SKIRMISH_PIECES_LEAST,
        top_places: BG_TOP_PLACES,
        combat_keywords: skirmish_pool_keywords().iter().map(Keyword::kind).collect(),
        tribes: BG_TRIBES.to_vec(),
    }
}
