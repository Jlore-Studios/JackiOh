//! Shuffle into a library at a uniformly random position, stopping at the library cap (§6.3, R80).

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::draw::{ShuffleInOutcome, shuffle_into_library};
use crate::enchantments::united_enchantments;
use crate::own_library::hide_from_owner;
use crate::script::Effect;
use crate::state::{CardInstance, GameState, find_instance, find_instance_mut, new_instance};
use crate::tuning::copy_tuning;
use crate::wire::{AttackHealth, Enchantment, Zone};

use super::stamp::{StampedNumbers, numbers_of, print_on_copy};
use super::targets::{PlayerSpec, player_of};

/// R57 (B3.4 rule 4, R443): `tuning`, enchantments, `chinese` (ME-CN, R1300) and printed numbers (R8973000)
/// carry; Brittle does not.
fn carry_from(state: &GameState, copy: &mut CardInstance, source: Option<&CardInstance>) {
    let Some(source) = source else {
        return;
    };
    if source.def_id != copy.def_id {
        return;
    }
    copy.chinese = source.chinese;
    // MD-B15, R923: granted tags too.
    copy.granted_tags = source.granted_tags.clone();
    if let Some(tuning) = copy_tuning(source.tuning.as_ref()) {
        copy.tuning = Some(tuning);
    }
    if let Some(enchantments) = united_enchantments(std::slice::from_ref(source)) {
        copy.enchantments = Some(enchantments);
    }
    print_on_copy(state, copy, numbers_of(source));
}

fn source_of<'a>(state: &'a GameState, id: Option<&str>) -> Option<&'a CardInstance> {
    find_instance(state, id?)
}

/// `shuffleInto`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ShuffleIntoArgs {
    pub def_id: String,
    pub count: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copy_of: Option<String>,
    /// R1246: on each new card's `memory` (§10.1; Meditative #96, `memory.journey`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory: Option<IndexMap<String, Value>>,
    /// ME-DECK-BOTTOM (Meditative #49): this end instead of a random place.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<crate::ownership::LibraryEnd>,
    /// R1106 (MD-D10, Meditative #54): unseen, unknown to its owner until it leaves (R312's
    /// `hide_from_owner`, not R311).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unseen: Option<bool>,
    /// R4577002 (Infinite Assault #2): added after R57's riders, which carry no buffs, so a copy of a copy is
    /// no bigger.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub buff: Option<AttackHealth>,
    /// R4577002 (Infinite Assault #19's Radiant): added to `cost_mod`, as `addToHand`'s `costMod`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_mod: Option<i32>,
    /// R5238004: after R57's riders, riding from the library (`CastOnDraw`, R58) as
    /// `shuffleRandomFromCatalog`'s do.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enchantments: Option<Vec<Enchantment>>,
    /// R8566002: Buffs once in the library.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub buffs: Option<i32>,
    /// R8817000: a dead token's summoned X/X and Armor X, after R57's riders.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stats_override: Option<AttackHealth>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub armor_override: Option<i32>,
    /// R8973000: without `copyOf`, the numbers printed on the card these copy (`copied_numbers`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copied_stamp: Option<StampedNumbers>,
    /// R10232007 (S+ #24): with `copyOf`, R57's whole copy, its Buffs, enchantments and cost changes kept, as
    /// `addToHand`'s `exact`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exact: Option<bool>,
}

/// Shuffle fresh copies into a library; a refused one is judged by `copy_of` (R316), maybe a Trap just set
/// face-down (#33).
pub fn shuffle_into(args: ShuffleIntoArgs) -> Effect {
    Effect::new("shuffleInto", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        for _ in 0..args.count.max(0) {
            let mut card = new_instance(&mut *ctx.state, &args.def_id, player, Zone::Library { player });
            if args.radiant == Some(true) {
                card.radiant = true;
            }
            let source = source_of(ctx.state, args.copy_of.as_deref()).cloned();
            carry_from(ctx.state, &mut card, source.as_ref());
            if let Some(source) = source.as_ref().filter(|_| args.exact == Some(true)) {
                super::add_to_hand::exact_riders(&mut card, source, false);
                if let Some(enchantments) = crate::enchantments::united_enchantments([source]) {
                    card.enchantments = Some(enchantments);
                }
            }
            print_on_copy(ctx.state, &mut card, args.copied_stamp.clone());
            card.stats_override = args.stats_override.or(card.stats_override);
            card.armor_override = args.armor_override.or(card.armor_override);
            // R5238004: after `carry_from` writes enchantments whole.
            for enchantment in args.enchantments.iter().flatten() {
                crate::enchantments::add_enchantment(&mut card, enchantment);
            }
            if let Some(buff) = args.buff {
                card.buffs.attack += buff.attack;
                card.buffs.health += buff.health;
            }
            if let Some(cost_mod) = args.cost_mod {
                card.cost_mod += cost_mod;
            }
            if let Some(memory) = &args.memory {
                card.memory.extend(memory.clone());
            }
            crate::generators::record_generator(ctx, &card);
            let outcome = match args.position {
                None => shuffle_into_library(ctx, &mut card, false, args.copy_of.as_deref()),
                Some(end) => {
                    crate::draw::put_into_library(ctx, &mut card, false, args.copy_of.as_deref(), end)
                }
            };
            crate::generators::credit_creator(ctx, &card.id);
            if outcome == ShuffleInOutcome::Library {
                for _ in 0..args.buffs.unwrap_or(0) {
                    let Some(live) = crate::state::find_instance(ctx.state, &card.id).cloned() else {
                        break;
                    };
                    crate::effects::tune::tune_once(
                        ctx,
                        &live,
                        crate::effects::tune::TuneDirection::Upgrade,
                        true,
                    );
                }
            }
            // R1106: clear an unseen card's record once in the library.
            if args.unseen == Some(true)
                && outcome == ShuffleInOutcome::Library
                && let Some(live) = find_instance_mut(ctx.state, &card.id)
            {
                hide_from_owner(live);
            }
        }
    })
}
