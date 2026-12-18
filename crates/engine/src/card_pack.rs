//! Vainglorious #98 ICE's card pack, opened in game (E22, #7769; R7769020 to R7769023; docs/vainglorious-set.md
//! VG3): §14.3's slots and §14.4's pity on the match's rng (§10.7), a card per slot landed for the opener (R452).
//! Its numbers are `config.rs`'s, held equal to `jackioh-shared`'s by its test.

use serde::{Deserialize, Serialize};

use crate::catalog::{find_def, made_by_a_rule, registered_catalog};
use crate::config::{
    CARD_PACK_FLOOR_RARITY, CARD_PACK_FLOORED_SLOT, CARD_PACK_PITY_PACKS, CARD_PACK_SLOTS,
    CARD_PACK_TIER_TOTAL, CARD_PACK_TIER_WEIGHTS,
};
use crate::rng::Rng;
use crate::script::{Effect, EffectContext};
use crate::state::{GameState, new_instance};
use crate::wire::{CardType, PlayerId, PrintedRarity, Rarity, SetName, Zone};

/// R7769020: one slot's tiered roll (R1339000) on `draw`, at least `floor`.
pub fn pack_slot_rarity(draw: i32, floor: Option<PrintedRarity>) -> PrintedRarity {
    let mut edge = 0;
    let mut landed = PrintedRarity::Common;
    for (rarity, weight) in CARD_PACK_TIER_WEIGHTS {
        edge += weight;
        if draw < edge {
            landed = *rarity;
            break;
        }
    }
    floor.map_or(landed, |floor| landed.max(floor))
}

/// R7769021: §14.4's pity from counters of `counter`: each due rarity no slot rolled forced in (R1339001).
pub fn pack_pity(counter: i32, mut slots: Vec<PrintedRarity>) -> Vec<PrintedRarity> {
    let mut forced = vec![false; slots.len()];
    for (rarity, threshold) in CARD_PACK_PITY_PACKS {
        if counter + 1 >= *threshold
            && !slots.contains(rarity)
            && let Some(at) = forced_slot(&slots, &forced, *rarity)
        {
            slots[at] = *rarity;
            forced[at] = true;
        }
    }
    slots
}

/// R1339001: the slot a force of `rarity` takes, from the floored slot on, never one forced before.
fn forced_slot(slots: &[PrintedRarity], forced: &[bool], rarity: PrintedRarity) -> Option<usize> {
    let order: Vec<usize> = std::iter::once(CARD_PACK_FLOORED_SLOT)
        .chain((0..slots.len()).filter(|at| *at != CARD_PACK_FLOORED_SLOT))
        .filter(|at| *at < slots.len() && !forced[*at])
        .collect();
    let shared = |at: usize| slots.iter().filter(|other| **other == slots[at]).count() > 1;
    let spare = |at: usize| slots[at] < PrintedRarity::Epic || shared(at);
    order
        .iter()
        .copied()
        .find(|at| slots[*at] < rarity && spare(*at))
        .or_else(|| order.iter().copied().find(|at| shared(*at)))
}

/// R7769020, R7769021: a pack's slot rarities, then pity from `pity_start`.
pub fn roll_pack_rarities(rng: &mut Rng, pity_start: i32) -> Vec<PrintedRarity> {
    let slots: Vec<PrintedRarity> = (0..CARD_PACK_SLOTS)
        .map(|at| {
            let floor = (at == CARD_PACK_FLOORED_SLOT).then_some(CARD_PACK_FLOOR_RARITY);
            pack_slot_rarity(rng.int(CARD_PACK_TIER_TOTAL), floor)
        })
        .collect();
    pack_pity(pity_start, slots)
}

/// The catalog rarity a printed one names.
fn as_rarity(rarity: PrintedRarity) -> Option<Rarity> {
    rarity.as_str().parse::<Rarity>().ok()
}

/// R7769022: `set`'s non-token cards of `rarity`, in catalog order, less R1857001's and R2201001's.
pub fn pack_pool(state: &GameState, set: SetName, rarity: PrintedRarity) -> Vec<String> {
    let Some(wanted) = as_rarity(rarity) else {
        return Vec::new();
    };
    registered_catalog()
        .values()
        .filter(|def| {
            def.set == set
                && !def.is_token()
                && !made_by_a_rule(def)
                && def.rarity == wanted
                && !crate::catalog::held_out(def)
        })
        .map(|def| def.id.clone())
        .filter(|id| find_def(Some(state), id).is_some())
        .collect()
}

/// R1301001, R7769022: the rarities a slot tries: `rolled` down to `fallback`, then above, then below.
fn rarities_to_try(rolled: PrintedRarity, fallback: PrintedRarity) -> Vec<PrintedRarity> {
    let all = PrintedRarity::ALL;
    let mut order: Vec<PrintedRarity> = all
        .iter()
        .rev()
        .copied()
        .filter(|rarity| *rarity <= rolled && *rarity >= fallback)
        .collect();
    order.extend(all.iter().copied().filter(|rarity| *rarity > rolled));
    order.extend(all.iter().rev().copied().filter(|rarity| *rarity < fallback));
    order
}

/// R7769022: one slot's card, uniform in the first rarity found; `None` for an empty set.
pub fn pick_pack_card(
    state: &GameState,
    rng: &mut Rng,
    set: SetName,
    rolled: PrintedRarity,
    fallback: PrintedRarity,
) -> Option<String> {
    rarities_to_try(rolled, fallback).into_iter().find_map(|rarity| {
        let pool = pack_pool(state, set, rarity);
        rng.pick(&pool).cloned()
    })
}

/// R7769020 to R7769022: a pack of `set`, a card per slot.
pub fn roll_pack(state: &GameState, rng: &mut Rng, set: SetName, pity_start: i32) -> Vec<String> {
    roll_pack_slots(state, rng, set, pity_start)
        .into_iter()
        .map(|slot| slot.def_id)
        .collect()
}

/// R7769024: one slot of a pack opened in game: the card it drew and the rarity it rolled, which it keeps
/// whatever rarity the card is (R1301001).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct OpenedSlot {
    pub def_id: String,
    pub rarity: PrintedRarity,
}

/// R7769024: a pack its player opened in game, its slots in order, kept on their side
/// (`PlayerState.opened_packs`) for the server's grant after a ranked win (R7769025).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct OpenedPack {
    pub set: SetName,
    pub slots: Vec<OpenedSlot>,
}

/// R7769020 to R7769022, R7769024: `roll_pack` with each slot's rolled rarity, the same draws in the same order.
pub fn roll_pack_slots(state: &GameState, rng: &mut Rng, set: SetName, pity_start: i32) -> Vec<OpenedSlot> {
    let rarities = roll_pack_rarities(rng, pity_start);
    rarities
        .iter()
        .enumerate()
        .filter_map(|(at, rolled)| {
            let fallback = if at == CARD_PACK_FLOORED_SLOT {
                CARD_PACK_FLOOR_RARITY
            } else {
                PrintedRarity::Common
            };
            pick_pack_card(state, rng, set, *rolled, fallback).map(|def_id| OpenedSlot {
                def_id,
                rarity: *rolled,
            })
        })
        .collect()
}

/// `openCardPack`'s argument: the pack's set and the pity counters' start.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct OpenCardPackArgs {
    pub set: SetName,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pity_bump: Option<i32>,
}

/// R7769023: one pack card landed for `player`: a Spell cast (R452), else summoned with no Cry (R1, R64, R227),
/// else to hand (R4).
fn land_pack_card(ctx: &mut EffectContext<'_>, player: PlayerId, def_id: &str) {
    let Some(def) = find_def(Some(&*ctx.sink.state), def_id) else {
        return;
    };
    if def.type_ == CardType::Spell {
        crate::effects::cast::cast_generated_at_random(ctx, def_id);
        return;
    }
    let placement = crate::effects::summon::SummonPlacement::default();
    if crate::effects::summon::summon_fresh(ctx, def_id, player, &placement).is_some() {
        return;
    }
    let mut card = new_instance(&mut *ctx.sink.state, def_id, player, Zone::Hand { player });
    let _ = crate::draw::add_to_hand(&mut ctx.sink, &mut card);
}

/// R7769020 to R7769023 (VG #98 ICE): "Open a card pack from <set>. Summon its contents."
pub fn open_card_pack(args: OpenCardPackArgs) -> Effect {
    Effect::new("openCardPack", move |ctx| {
        let player = ctx.controller;
        let slots = roll_pack_slots(
            &*ctx.sink.state,
            &mut *ctx.sink.rng,
            args.set,
            args.pity_bump.unwrap_or(0).max(0),
        );
        // R7769024: the whole pack is its opener's record, landed or not.
        let cards: Vec<String> = slots.iter().map(|slot| slot.def_id.clone()).collect();
        if !slots.is_empty() {
            ctx.sink.state.players[player]
                .opened_packs
                .get_or_insert_with(Vec::new)
                .push(OpenedPack { set: args.set, slots });
        }
        for def_id in cards {
            // R7769023: a cast Spell that ended the game lands nothing after it.
            if ctx.sink.state.result.is_some() {
                return;
            }
            land_pack_card(ctx, player, &def_id);
        }
    })
}
