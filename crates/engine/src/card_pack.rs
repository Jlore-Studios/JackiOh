//! Vainglorious #98 ICE's card pack, opened in game (E22, #7769; R7769020 to R7769023; docs/vainglorious-set.md
//! VG3): §14.3's slots and their rarities, the floored slot, and §14.4's pity from counters of 0 (bumped by
//! the Radiant face), each rolled from the match's rng (§10.7), then a card of the slot's rarity of the pack's
//! set for each slot, landed for the opener: a Unit, Field Spell or Trap summoned (a Trap face-down), a Spell
//! cast at random (R452), and what finds no zone added to the hand.
//!
//! The engine cannot reach `jackioh-shared`'s economy (CLAUDE.md rule 4), so the pack's numbers are the
//! engine's own constants (`config.rs`), held equal to the shared ones by `jackioh-shared`'s test.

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

/// R7769020: one slot's tiered roll (R1339000) on `draw` (below `CARD_PACK_TIER_TOTAL`): the first rarity of
/// `CARD_PACK_TIER_WEIGHTS`, rarest first, whose running weight passes the draw, else Common; below `floor`
/// becomes `floor`.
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

/// R7769021: §14.4's pity on one pack whose counters all start at `counter`: a rarity whose counter would
/// reach its threshold, and which no slot rolled, is forced into one slot, Mythic first (R1339001's order and
/// slot choice).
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

/// R1339001: the slot a force of `rarity` takes, from the floored slot on, never one forced before: the first
/// below `rarity` whose loss takes no Epic or better from the pack, else the first whose rarity another slot
/// also holds.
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

/// R7769020, R7769021: a pack's slot rarities: `CARD_PACK_SLOTS` draws in slot order, the floored slot at
/// least `CARD_PACK_FLOOR_RARITY`, then pity from counters of `pity_start`. No draw but the slots'.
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

/// R7769022: the non-token cards of `set` of `rarity`, in catalog order, never rule-made (R1857001) nor held
/// out of a held game (R2201001).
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

/// R1301001, R7769022: the rarities a slot that rolled `rolled` tries, in order: it, the ones below it down to
/// `fallback`, then the ones above it nearest first, then the ones below `fallback`.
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

/// R7769022: one slot's card: uniform among the first rarity `rarities_to_try` finds in the pool; `None` for
/// a set with no card at all.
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

/// R7769020 to R7769022: a pack of `set` for one opening: its slots' rarities, then a card each, in slot order.
pub fn roll_pack(state: &GameState, rng: &mut Rng, set: SetName, pity_start: i32) -> Vec<String> {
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
            pick_pack_card(state, rng, set, *rolled, fallback)
        })
        .collect()
}

/// `openCardPack`'s argument: the pack's set and the pity counters' start (Radiant ICE bumps them by 5); its
/// controller opens it.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct OpenCardPackArgs {
    pub set: SetName,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pity_bump: Option<i32>,
}

/// R7769023: one card of the pack landed for `player`: a Spell cast at random (R452), anything else summoned
/// with no Cry (R1) where R64 puts it, a Trap or Field Trap face-down (R227), and a card finding no zone added
/// to the hand (burned by a full one, R4).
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

/// R7769020 to R7769023 (VG #98 ICE): "Open a card pack from <set>. Summon its contents.": the pack rolled as
/// it applies, then each card landed in slot order.
pub fn open_card_pack(args: OpenCardPackArgs) -> Effect {
    Effect::new("openCardPack", move |ctx| {
        let player = ctx.controller;
        let cards = roll_pack(
            &*ctx.sink.state,
            &mut *ctx.sink.rng,
            args.set,
            args.pity_bump.unwrap_or(0).max(0),
        );
        for def_id in cards {
            // §2.5, R216: a card the pack cast may end the game; nothing lands after.
            if ctx.sink.state.result.is_some() {
                return;
            }
            land_pack_card(ctx, player, &def_id);
        }
    })
}
