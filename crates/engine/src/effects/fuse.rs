//! Fuse as a verb (SPEC §6.3 Fuse, R77, R102; §8.4 #85, §8.5 #99): R77 itself is `subsystems::fuse`'s alone.
//! This wrapper exists as scripts may not mutate state (CLAUDE.md rule 5) and Discovers hand over ids, not
//! instances.
//!
//! A never-a-card ingredient (§8.5 #99) is an instance in no pile, `{ z: "gone" }` (R11, R86): no event,
//! unreachable, in no view, as #99 requires.

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

use crate::catalog::{
    CatalogQueryArgs, complexity_of, excluding_def_id, pick_unique, pool_format, query_whole, simplest_level,
    split_by_format,
};
use crate::config::FUSE_MIN_INGREDIENTS;
use crate::effects::choose::{DiscoverFromCatalogArgs, DiscoverOrder, chosen_options, discover_from_catalog};
use crate::effects::targets::{PlayerSpec, TargetSpec, instance_of, player_of, self_on_its_stay};

use crate::script::{Effect, EffectContext, Hook, hook};
use crate::state::{CardInstance, GameState, find_instance, new_instance};
use crate::subsystems::fuse::{FuseArgs, HandPrice, fuse};
use crate::wire::{CardDef, CardType, PlayerId, Zone, ZoneName, opponent_of};
use crate::zones::{StandingAt, acting_on, cease_to_exist, is_buried};

/// R77 and R86: a definition-only ingredient in `{ z: "gone" }`: no event, untargetable.
fn phantom_ingredient(ctx: &mut EffectContext<'_>, def_id: &str, owner: Option<PlayerSpec>) -> CardInstance {
    let player = match owner {
        None => ctx.controller,
        Some(spec) => player_of(ctx, spec),
    };
    new_instance(&mut *ctx.sink.state, def_id, player, Zone::Gone { player })
}

/// `fuseCards`' `pick`.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum FuseCardsPick {
    Random,
    All,
}

/// `fuseCards`' argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct FuseCardsArgs {
    /// Ingredients that are definitions only: #99's Discover picks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub def_ids: Option<Vec<String>>,
    /// Ingredients that already exist as cards: #85's played permanent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instance_ids: Option<Vec<String>>,
    /// R77's kept instance: the field ingredient the result becomes (never #99's).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_instance_id: Option<String>,
    /// Several kept instances, one fusion each in order (#85 radiant).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_instance_ids: Option<Vec<String>>,
    /// #85 base's random target is one `ctx.rng.pick` INSIDE apply, or the draw escapes the reducer (§9.3,
    /// §10.7). Default "all".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pick: Option<FuseCardsPick>,
    /// R77's Craft a Card path: whose hand gets the `costOverride` 0 result.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to_hand: Option<PlayerSpec>,
    /// R352: the hand card's price, `"free"` (#99, default) or R77's `"fused"` cost (#98).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hand_price: Option<HandPrice>,
    /// R352: the hand card is made Radiant (#98 radiant).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant: Option<bool>,
    /// R470: a kept card in a hand or library, staying put (Classic+ #31, Classic #78 Radiant).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub into_instance_id: Option<String>,
    /// R469: every ingredient but the kept card goes in Radiant (Classic+ #74 Radiant, #43 Radiant).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant_ingredients: Option<bool>,
    /// R470: the kept card keeps its cost ("its cost doesn't change").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keep_cost: Option<bool>,
    /// ME-FUSE-RANDOM (Meditative #47, MD-C20): fuse one uniform pick of this scope instead: an enemy field
    /// permanent (never Immutable) or an opponent's library card, which goes in as a phantom and ceases to
    /// exist unseen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub random_ingredient: Option<crate::effects::card_scope::CardScope>,
    /// R5382001 (Stinkyscape #114): only this many resolved ingredients go in, drawn inside `apply`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ingredient_count: Option<i32>,
    /// R7782005 (VG #97.2 build-a-companion): the hand card has Temporary N, as `addToHand`'s
    /// `temporaryCount` (R5238000); below 1, none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temporary_count: Option<i32>,
}

/// R7782005: a fused hand card gains Temporary `n`, replacing any Temporary (R5238000).
fn make_temporary(ctx: &mut EffectContext<'_>, made: Option<CardInstance>, n: Option<i32>) {
    let (Some(made), Some(n)) = (made, n) else {
        return;
    };
    if n < 1 {
        return;
    }
    if let Some(card) = crate::state::find_instance_mut(ctx.sink.state, &made.id)
        && card.zone.z() == ZoneName::Hand
    {
        card.granted_keywords
            .retain(|keyword| !matches!(keyword, crate::wire::Keyword::Temporary { .. }));
        card.granted_keywords
            .push(crate::wire::Keyword::Temporary { n: Some(n) });
        card.temporary = Some(n);
    }
}

/// §6.3 Fuse per R77, wrapped. Cards (`instanceIds`, #85) go in before definitions (`defIds`, #99), each
/// group in the caller's order, which orders the fused name, text and scripts.
///
/// Ingredients are resolved ONCE and reused across targets (R77, §8.4 #85 radiant): after the first fusion
/// the played card is in no pile. R86's dropping of gone ids is for pools only.
///
/// It fizzles silently (§6.3): an unresolved `instanceIds` entry drops out; under `FUSE_MIN_INGREDIENTS`, a
/// target off the field or Immutable (R23), or no target nor hand, nothing changes. Dormant cards are passed
/// by, as by a Transform (§6.1 Dormant, R1839000, R4454003).
pub fn fuse_cards(args: FuseCardsArgs) -> Effect {
    Effect::new("fuseCards", move |ctx| {
        // ME-FUSE-RANDOM: its ingredient is drawn inside `apply` by the match rng.
        if let Some(scope) = &args.random_ingredient {
            fuse_random_ingredient(ctx, &args, scope);
            return;
        }
        // Resolved ONCE: every fusion below reuses these, consumed or not.
        let mut ingredients: Vec<CardInstance> = Vec::new();
        for instance_id in args.instance_ids.iter().flatten() {
            if let Some(found) = find_instance(ctx.sink.state, instance_id)
                && !crate::slumber::is_slumbering(found)
            {
                ingredients.push(found.clone());
            }
        }
        for def_id in args.def_ids.iter().flatten() {
            let phantom = phantom_ingredient(ctx, def_id, args.to_hand);
            ingredients.push(phantom);
        }
        // R5382001: a count draws which go in, by the match rng inside `apply` (§10.7).
        if let Some(count) = args.ingredient_count {
            let keep = usize::try_from(count).unwrap_or(0);
            if ingredients.len() > keep {
                let mut picked: Vec<usize> =
                    ctx.sink.rng.shuffle(&(0..ingredients.len()).collect::<Vec<_>>());
                picked.truncate(keep);
                picked.sort_unstable();
                ingredients = picked.into_iter().map(|at| ingredients[at].clone()).collect();
            }
        }

        let target_ids: Vec<String> = match (&args.target_instance_ids, &args.target_instance_id) {
            (Some(ids), _) => ids.clone(),
            (None, Some(id)) => vec![id.clone()],
            (None, None) => Vec::new(),
        };
        let mut targets: Vec<CardInstance> = Vec::new();
        for instance_id in &target_ids {
            if let Some(found) = find_instance(ctx.sink.state, instance_id)
                && !crate::slumber::is_slumbering(found)
            {
                targets.push(found.clone());
            }
        }

        let to_hand: Option<PlayerId> = args.to_hand.map(|spec| player_of(ctx, spec));
        let (hand_price, radiant) = if to_hand.is_some() {
            (
                args.hand_price,
                if args.radiant == Some(true) {
                    Some(true)
                } else {
                    None
                },
            )
        } else {
            (None, None)
        };
        // R469, R470: Radiant ingredients, and whether the kept card keeps its cost.
        let radiant_ingredients: Option<Vec<String>> = if args.radiant_ingredients == Some(true) {
            Some(ingredients.iter().map(|card| card.id.clone()).collect())
        } else {
            None
        };
        let keep_cost = if args.keep_cost == Some(true) {
            Some(true)
        } else {
            None
        };

        // R470: a kept card in a hand or library stays put.
        if let Some(into_id) = &args.into_instance_id {
            let Some(into) = find_instance(ctx.sink.state, into_id).cloned() else {
                return;
            };
            fuse(
                ctx,
                FuseArgs {
                    ingredients,
                    into: Some(into),
                    radiant_ingredients,
                    keep_cost,
                    ..FuseArgs::default()
                },
            );
            return;
        }

        // #99's path: no kept instance, one fusion into a hand.
        if target_ids.is_empty() {
            let made = fuse(
                ctx,
                FuseArgs {
                    ingredients,
                    to_hand,
                    hand_price,
                    radiant,
                    radiant_ingredients,
                    keep_cost,
                    ..FuseArgs::default()
                },
            );
            make_temporary(ctx, made, args.temporary_count);
            return;
        }

        // Nothing to fuse onto: the trap did nothing (R61), drawing no rng.
        if targets.is_empty() {
            return;
        }

        let chosen: Vec<CardInstance> = if args.pick == Some(FuseCardsPick::Random) {
            ctx.sink.rng.pick(&targets).cloned().into_iter().collect()
        } else {
            targets
        };

        // R77: each target its own fusion, in order, with its own transient definition.
        for target in chosen {
            fuse(
                ctx,
                FuseArgs {
                    ingredients: ingredients.clone(),
                    target: Some(target),
                    to_hand,
                    hand_price,
                    radiant,
                    radiant_ingredients: radiant_ingredients.clone(),
                    keep_cost,
                    ..FuseArgs::default()
                },
            );
        }
    })
}

// The Fuse variants (docs/classic-sets.md B5 E23; R77, R102, R468–R470).

/// B4.1, R387: a pool never offers its generating card or a fused card's ingredients (`catalog.selfDefIds`).
/// R6369000: every set's, so `pick_unique` prefers the format and tops up past it.
fn pool_for(ctx: &EffectContext<'_>, asked: Option<&CatalogQueryArgs>) -> Vec<&'static CardDef> {
    let own = ctx
        .self_
        .as_ref()
        .map(|card| card.def_id.clone())
        .or_else(|| ctx.def_id.clone());
    let asked = asked.cloned().unwrap_or_default();
    query_whole(&excluding_def_id(Some(&*ctx.sink.state), &asked, own.as_deref()))
}

/// R5560000: with `simplest`, `pool` kept to `simplest_level`'s cards, in order. R6369000: in a format game,
/// the format's fits at their own simplest level, then the rest at theirs, so the format's simplest come
/// first and the top-up's are the rest's simplest.
fn narrowed(pool: Vec<&'static CardDef>, simplest: Option<bool>) -> Vec<&'static CardDef> {
    if simplest != Some(true) {
        return pool;
    }
    if pool_format().is_some() {
        let (fits, rest) = split_by_format(&pool);
        let mut kept = simplest_of(fits);
        kept.extend(simplest_of(rest));
        return kept;
    }
    simplest_of(pool)
}

/// R5560000: `pool` kept to `simplest_level`'s cards, in order.
fn simplest_of(pool: Vec<&'static CardDef>) -> Vec<&'static CardDef> {
    let Some(level) = simplest_level(&pool) else {
        return Vec::new();
    };
    pool.into_iter()
        .filter(|def| complexity_of(&def.id) == Some(level))
        .collect()
}

/// ME-FUSE-RANDOM (Meditative #47, MD-C20): one uniform pick of `scope` into `targetInstanceId`, never the
/// kept card or an Immutable one (R23); none if the kept card is Immutable.
fn fuse_random_ingredient(
    ctx: &mut EffectContext<'_>,
    args: &FuseCardsArgs,
    scope: &crate::effects::card_scope::CardScope,
) {
    let Some(kept_id) = args.target_instance_id.clone() else {
        return;
    };
    let Some(kept) = find_instance(ctx.sink.state, &kept_id).cloned() else {
        return;
    };
    if !keepable(ctx.sink.state, &kept) {
        return;
    }
    // A card that left meanwhile is no ingredient.
    let pool: Vec<CardInstance> = crate::effects::card_scope::cards_in_card_scope(ctx, scope, None)
        .into_iter()
        .map(|entry| entry.card)
        .filter(|card| card.id != kept.id)
        .filter(|card| find_instance(ctx.sink.state, &card.id).is_some())
        .filter(|card| {
            find_instance(ctx.sink.state, &card.id)
                .is_none_or(|live| !crate::layers::is_immutable(ctx.sink.state, live))
        })
        .collect();
    if pool.is_empty() {
        return;
    }
    let Some(picked) = ctx.sink.rng.pick(&pool).cloned() else {
        return;
    };
    // A library pick's phantom keeps radiant flag, tuning and enchantments.
    let ingredient = match picked.zone {
        Zone::Library { player } => {
            let mut phantom = new_instance(
                &mut *ctx.sink.state,
                &picked.def_id,
                player,
                Zone::Gone { player },
            );
            phantom.radiant = picked.radiant;
            phantom.tuning = picked.tuning.clone();
            phantom.enchantments = picked.enchantments.clone();
            if let Some(live) = find_instance(ctx.sink.state, &picked.id).cloned() {
                let mut gone = live;
                crate::zones::cease_to_exist(&mut *ctx.sink.state, &mut gone);
            }
            phantom
        }
        _ => {
            let Some(live) = find_instance(ctx.sink.state, &picked.id).cloned() else {
                return;
            };
            live
        }
    };
    fuse(
        ctx,
        FuseArgs {
            ingredients: vec![ingredient],
            target: Some(kept),
            ..FuseArgs::default()
        },
    );
}

/// R23, R470: a Fuse may keep a card acting on the field (R77) or in a hand or library, not Immutable.
fn keepable(state: &GameState, card: &CardInstance) -> bool {
    let zone = card.zone.z();
    let refused = if zone == ZoneName::Field {
        is_buried(state, card)
    } else {
        zone != ZoneName::Hand && zone != ZoneName::Library
    };
    if refused {
        return false;
    }
    !crate::layers::is_immutable(state, card)
}

/// `FuseInto`'s pile: a hand or a library.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum FuseIntoPile {
    Hand,
    Library,
}

/// Where a random ingredient goes: one named card, or each card of a hand or library.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(untagged)]
pub enum FuseInto {
    Target {
        target: TargetSpec,
    },
    Pile {
        pile: FuseIntoPile,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        player: Option<PlayerSpec>,
    },
}

/// The kept cards `into` names, read once, in pile order (library top down).
fn kept_cards(ctx: &EffectContext<'_>, into: &FuseInto) -> Vec<CardInstance> {
    match into {
        FuseInto::Target { target } => instance_of(ctx, target).into_iter().collect(),
        FuseInto::Pile { pile, player } => {
            let side = &ctx.sink.state.players[player_of(ctx, player.unwrap_or(PlayerSpec::SelfSide))];
            match pile {
                FuseIntoPile::Hand => side.hand.clone(),
                FuseIntoPile::Library => side.library.clone(),
            }
        }
    }
}

/// `fuseRandomInto`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct FuseRandomIntoArgs {
    pub into: FuseInto,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub query: Option<CatalogQueryArgs>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keep_cost: Option<bool>,
    /// R3558003: fuse this many picks at once, as one fusion (two Fruits in a Smoothie). Default 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<i32>,
    /// R3558003: the pool skips existing fusions (`fused_ingredients`), and with `asText` gained texts
    /// (R4440006).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unfused_only: Option<bool>,
    /// R4440006: the picks' fusion is minted (`subsystems::fuse::mint_text_def`) and the kept card runs its
    /// text (R1850000, `subsystems::unit_text`), staying itself: no fusion, its play no play of the picks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub as_text: Option<bool>,
    /// R5560000: draw the pool's simplest cards (`narrowed`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub simplest: Option<bool>,
    /// R6216002: with `asText`, the key of the Overload the kept card pays running the gained text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overload_key: Option<String>,
}

/// E23 (Classic+ #31, #73): fuse one random pool card (§5.1; not the running card or its ingredients, B4.1)
/// into each kept card per R77, each its own fusion and draw (R102), keeping zone, type and by default cost
/// (R470); Radiant picks go in Radiant (R469); no draw if nothing (R129). A hidden card's `fused` is hidden
/// (§10.8).
pub fn fuse_random_into(args: FuseRandomIntoArgs) -> Effect {
    Effect::new("fuseRandomInto", move |ctx| {
        let kept = kept_cards(ctx, &args.into);
        if kept.is_empty() {
            return;
        }
        let pool = narrowed(pool_for(ctx, args.query.as_ref()), args.simplest);
        if pool.is_empty() {
            return;
        }
        // R3558003: `count` picks as one fusion, each drawn in turn (R102).
        let count = args.count.unwrap_or(1).max(1) as usize;
        for card in kept {
            // Skip a card an earlier fusion took; one the Fuse refuses (R23, R470) draws nothing (R129).
            let Some(card) = find_instance(ctx.sink.state, &card.id).cloned() else {
                continue;
            };
            if !keepable(ctx.sink.state, &card) {
                continue;
            }
            // R3558003: with `unfusedOnly`, an existing fusion is skipped (no Smoothie filled twice).
            if args.unfused_only == Some(true)
                && (crate::subsystems::fuse::fused_ingredients(ctx.sink.state, &card.def_id).is_some()
                    || (args.as_text == Some(true)
                        && crate::subsystems::unit_text::unit_text_of(&card).is_some()))
            {
                continue;
            }
            let mut ingredients: Vec<CardInstance> = Vec::with_capacity(count);
            for _ in 0..count {
                // R3563000: drawn through the run's tally, unique while `UNIQUE_RANDOM_DRAWS` holds.
                let Some(picked) = pick_unique(ctx.sink.rng, &pool, &mut ctx.draw_tally) else {
                    return;
                };
                let picked_id = picked.id.clone();
                ingredients.push(new_instance(
                    &mut *ctx.sink.state,
                    &picked_id,
                    card.owner,
                    Zone::Gone { player: card.owner },
                ));
            }
            if args.as_text == Some(true) {
                gain_fused_text(
                    ctx,
                    &card,
                    &ingredients,
                    args.radiant == Some(true),
                    args.overload_key.as_deref(),
                );
                continue;
            }
            let on_field = card.zone.z() == ZoneName::Field;
            let radiant_ingredients = if args.radiant == Some(true) {
                Some(ingredients.iter().map(|card| card.id.clone()).collect())
            } else {
                None
            };
            let (target, into) = if on_field {
                (Some(card), None)
            } else {
                (None, Some(card))
            };
            fuse(
                ctx,
                FuseArgs {
                    ingredients,
                    target,
                    into,
                    radiant_ingredients,
                    keep_cost: if args.keep_cost == Some(false) {
                        None
                    } else {
                        Some(true)
                    },
                    ..FuseArgs::default()
                },
            );
        }
    })
}

/// R4440006: `card` runs the fused text (Radiant with `radiant`, R469) by R1850000's record, ended by R215's
/// reset on landing from a play or R78's on leaving the field. No event; its owner's view shows it
/// (`CardView.copies`).
fn gain_fused_text(
    ctx: &mut EffectContext<'_>,
    card: &CardInstance,
    ingredients: &[CardInstance],
    radiant: bool,
    overload_key: Option<&str>,
) {
    let forced = vec![radiant; ingredients.len()];
    let Some(def_id) = crate::subsystems::fuse::mint_text_def(ctx.sink.state, ingredients, &forced) else {
        return;
    };
    let Some(live) = crate::state::find_instance_mut(ctx.sink.state, &card.id) else {
        return;
    };
    let mut record = serde_json::json!({ "defId": def_id, "radiant": false });
    if let Some(key) = overload_key {
        record[crate::subsystems::unit_text::OVERLOAD_KEY] = serde_json::json!(key);
    }
    live.memory
        .insert(crate::subsystems::unit_text::UNIT_TEXT_KEY.to_string(), record);
}

// The weapon kit: Equip from a pick (#1841, R1841002; SPEC §6.1 Equip).

/// `equipPicks`' `pick`.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum EquipPick {
    /// A Discover of `options` pool cards ("choose between 2" is 2).
    #[default]
    Discover,
    /// One random pool card, no prompt.
    Random,
}

/// `equipPicks`' argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct EquipPicksArgs {
    /// The pool (§5.1 via `catalog.query`, never the running card, B4.1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub query: Option<CatalogQueryArgs>,
    /// Default `discover`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pick: Option<EquipPick>,
    /// A Discover's offer, `DISCOVER_OPTIONS` by default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub options: Option<i32>,
    /// How many picks, each its own fusion. Default 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub times: Option<i32>,
    /// R4285003: times a Discover's pick is fused in, each its own fusion (S #83). Default 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copies: Option<i32>,
    /// Every pick goes in on its Radiant face (R469).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant: Option<bool>,
    /// A Discover's prompt text, `EQUIP_PICK_PROMPT` by default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt: Option<String>,
    /// R5239005 (FvH #112): a Discover's `DiscoverFromCatalogArgs.order`. Default `random`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<DiscoverOrder>,
}

/// R1841002: the engine's step an Equip pick's Discover resumes at (`work::script_step_for`).
pub const EQUIP_PICK_STEP: &str = "@equipPick";
/// Resume-data key of the `EquipPicksArgs` the answer continues with.
const EQUIP_PICKS_KEY: &str = "equipPicks";
/// The Discover's default prompt.
const EQUIP_PICK_PROMPT: &str = "Discover a card to Equip";

/// R1841002 (SPEC §6.1 Equip): Equip into this Unit from a Discover or random pick, `times` times: a fresh
/// copy fused as an Equip play fuses (R77, R1086) at R77's cost, but no play (no Cry). Each its own fusion
/// (R102); none if the unit can't take one (`equip_pool`) or the pool is empty (R129).
pub fn equip_picks(args: EquipPicksArgs) -> Effect {
    Effect::new("equipPicks", move |ctx| {
        let times = args.times.unwrap_or(1);
        match args.pick.unwrap_or_default() {
            EquipPick::Random => {
                for _ in 0..times {
                    let Some(query) = equip_pool(ctx, &args) else {
                        return;
                    };
                    let random = fuse_random_into(FuseRandomIntoArgs {
                        into: FuseInto::Target {
                            target: TargetSpec::SelfCard,
                        },
                        query: Some(query),
                        radiant: args.radiant,
                        // R77: the fused cost, as an Equip play's is.
                        keep_cost: Some(false),
                        count: None,
                        unfused_only: None,
                        as_text: None,
                        simplest: None,
                        overload_key: None,
                    });
                    (random.apply)(ctx);
                }
            }
            EquipPick::Discover => {
                if times < 1 {
                    return;
                }
                let Some(query) = equip_pool(ctx, &args) else {
                    return;
                };
                let ask = discover_from_catalog(DiscoverFromCatalogArgs {
                    step: EQUIP_PICK_STEP.to_string(),
                    query: Some(query),
                    count: args.options,
                    prompt: Some(
                        args.prompt
                            .clone()
                            .unwrap_or_else(|| EQUIP_PICK_PROMPT.to_string()),
                    ),
                    data: Some(IndexMap::from([(
                        EQUIP_PICKS_KEY.to_string(),
                        serde_json::to_value(&args).unwrap_or_default(),
                    )])),
                    // R5239005: each offer in the card's order.
                    order: args.order,
                    ..DiscoverFromCatalogArgs::default()
                });
                (ask.apply)(ctx);
            }
        }
    })
}

/// R1841002: the next pick's pool; `None` if the unit is off its stay (R174), buried or Immutable (R23).
/// B4.1, R387: excludes the unit, its card and earlier picks.
fn equip_pool(ctx: &EffectContext<'_>, args: &EquipPicksArgs) -> Option<CatalogQueryArgs> {
    let host = self_on_its_stay(ctx)?;
    if host.zone.z() != ZoneName::Field || !keepable(ctx.sink.state, &host) {
        return None;
    }
    Some(excluding_def_id(
        Some(&*ctx.sink.state),
        &args.query.clone().unwrap_or_default(),
        Some(&host.def_id),
    ))
}

/// R1841002: an Equip pick's answer, fused `copies` times (R4285003), then the next Discover if any.
pub fn equip_pick_step() -> Hook {
    hook(|ctx| {
        let Some(pick) = chosen_options(ctx).into_iter().next() else {
            return Vec::new();
        };
        let Some(host) = self_on_its_stay(ctx) else {
            return Vec::new();
        };
        let Some(args) = ctx
            .data
            .get(EQUIP_PICKS_KEY)
            .and_then(|raw| serde_json::from_value::<EquipPicksArgs>(raw.clone()).ok())
        else {
            return Vec::new();
        };
        // R4285003: `copies` fusions of the one pick (R102).
        let mut out: Vec<Effect> = (0..args.copies.unwrap_or(1).max(1))
            .map(|_| {
                fuse_cards(FuseCardsArgs {
                    def_ids: Some(vec![pick.clone()]),
                    target_instance_id: Some(host.id.clone()),
                    radiant_ingredients: args.radiant.filter(|radiant| *radiant),
                    ..FuseCardsArgs::default()
                })
            })
            .collect();
        let left = args.times.unwrap_or(1) - 1;
        if left > 0 {
            out.push(equip_picks(EquipPicksArgs {
                times: Some(left),
                ..args
            }));
        }
        out
    })
}

/// `fuseGenerated`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct FuseGeneratedArgs {
    /// How many picks; `untilCost` ignores it (R3558004).
    #[serde(default)]
    pub count: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub query: Option<CatalogQueryArgs>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to_hand: Option<PlayerSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hand_price: Option<HandPrice>,
    /// MD-D14: one pick per pool, in order (Meditative #59); an empty one fuses nothing (R142).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pools: Option<Vec<CatalogQueryArgs>>,
    /// R1183001 (Meditative+ #2): picks differ by definition; an emptied pool fuses nothing (R142).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub distinct: Option<bool>,
    /// R1183001: the hand card's `costOverride`, replacing `handPrice`; a burned card keeps none (R77).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_override: Option<i32>,
    /// R3558004: fuse until printed costs reach this (`FUSE_MIN_INGREDIENTS` to `FUSED_CARDS_CAP` picks).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until_cost: Option<i32>,
    /// R5560000: draw each pool's simplest cards (`narrowed`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub simplest: Option<bool>,
}

/// E23 (Classic+ #43): `count` pool picks (repeats allowed, R60, unless `UNIQUE_RANDOM_DRAWS`, R3563000;
/// B4.1), fused per R77 untargeted: shared type, else the first's (R102), a Token if all are; a fresh hand
/// card at `handPrice` (default `"free"`, R352) a full hand burns (R4). Radiant picks go in Radiant (R469).
/// Under two picks draws nothing (R77, R129).
pub fn fuse_generated(args: FuseGeneratedArgs) -> Effect {
    Effect::new("fuseGenerated", move |ctx| {
        // R3558004: until the picks' `printed_cost` sum (scripted, R55) reaches it; an empty pool fuses
        // nothing (R142).
        let picked_ids: Vec<String> = if let Some(until_cost) = args.until_cost {
            let pool = narrowed(pool_for(ctx, args.query.as_ref()), args.simplest);
            if pool.is_empty() {
                return;
            }
            let player = player_of(ctx, args.to_hand.unwrap_or(PlayerSpec::SelfSide));
            let mut picked_ids: Vec<String> = Vec::new();
            let mut sum = 0;
            while picked_ids.len() < crate::config::FUSED_CARDS_CAP {
                // R3563000: drawn through the run's tally.
                let Some(picked) = pick_unique(ctx.sink.rng, &pool, &mut ctx.draw_tally) else {
                    return;
                };
                let phantom = new_instance(&mut *ctx.sink.state, &picked.id, player, Zone::Gone { player });
                sum += crate::mana::printed_cost(ctx.sink.state, &phantom);
                picked_ids.push(picked.id.clone());
                if picked_ids.len() >= FUSE_MIN_INGREDIENTS && sum >= until_cost {
                    break;
                }
            }
            picked_ids
        // MD-D14: one `pool_for` pick per named pool, in order; any empty pool fuses nothing (R142).
        } else if let Some(pools) = &args.pools {
            let mut picked_ids: Vec<String> = Vec::with_capacity(pools.len());
            for pool in pools {
                let mut pool = pool_for(ctx, Some(pool));
                // R1183001: a distinct pick skips definitions already picked.
                if args.distinct == Some(true) {
                    pool.retain(|def| !picked_ids.contains(&def.id));
                }
                // R5560000: after the distinct skip.
                let pool = narrowed(pool, args.simplest);
                // R3563000: drawn through the run's tally.
                let Some(picked) = pick_unique(ctx.sink.rng, &pool, &mut ctx.draw_tally) else {
                    return;
                };
                picked_ids.push(picked.id.clone());
            }
            picked_ids
        } else {
            let count = args.count;
            if count < FUSE_MIN_INGREDIENTS as i32 {
                return;
            }
            let pool = narrowed(pool_for(ctx, args.query.as_ref()), args.simplest);
            if pool.is_empty() {
                return;
            }
            let mut picked_ids: Vec<String> = Vec::with_capacity(count as usize);
            for _ in 0..count {
                // R3563000: drawn through the run's tally.
                let Some(picked) = pick_unique(ctx.sink.rng, &pool, &mut ctx.draw_tally) else {
                    return;
                };
                picked_ids.push(picked.id.clone());
            }
            picked_ids
        };
        let player = player_of(ctx, args.to_hand.unwrap_or(PlayerSpec::SelfSide));
        let mut ingredients: Vec<CardInstance> = Vec::new();
        for picked_id in &picked_ids {
            ingredients.push(new_instance(
                &mut *ctx.sink.state,
                picked_id,
                player,
                Zone::Gone { player },
            ));
        }
        let radiant_ingredients = if args.radiant == Some(true) {
            Some(ingredients.iter().map(|card| card.id.clone()).collect())
        } else {
            None
        };
        // R1183001: a set price replaces `handPrice`, laid on once in hand.
        let hand_price = if args.cost_override.is_some() {
            HandPrice::Fused
        } else {
            args.hand_price.unwrap_or(HandPrice::Free)
        };
        let made = fuse(
            ctx,
            FuseArgs {
                ingredients,
                to_hand: Some(player),
                hand_price: Some(hand_price),
                radiant_ingredients,
                ..FuseArgs::default()
            },
        );
        // R5696000: the fused card is the running card's make (R4672001), a granted ability's its granter's.
        if let Some(made) = made.as_ref() {
            crate::generators::record_maker(ctx, &made.id);
        }
        if let (Some(cost), Some(made)) = (args.cost_override, made)
            && let Some(card) = crate::state::find_instance_mut(ctx.sink.state, &made.id)
            && card.zone.z() == ZoneName::Hand
        {
            card.cost_override = Some(cost);
        }
    })
}

/// `fuseBoardInto`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct FuseBoardIntoArgs {
    /// The fresh card every Unit fuses into: kept, so its name leads.
    pub def_id: String,
    /// Summoned Radiant (S+ Supernova's Radiant face).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant: Option<bool>,
}

/// R3569002 (S+ Supernova): "Fuse all Units in the board into an Alnilam": each reachable Unit, both sides,
/// leaves as an ingredient (R77, R86: no Death) of a fresh `defId` summoned for the caster; Dormant,
/// Immutable and Spell-immune ones stay (R1839000, R781001, E35). No Units: summoned alone; no room even
/// then (R5663001): nothing. `fuse` keeps the kept card whatever its immunities (R77). Slashed, the room is on the
/// Spell's half (R4318001).
pub fn fuse_board_into(args: FuseBoardIntoArgs) -> Effect {
    Effect::new("fuseBoardInto", move |ctx| {
        let caster = ctx.controller;
        let mut ingredients: Vec<CardInstance> = Vec::new();
        for player in [caster, opponent_of(caster)] {
            let units: Vec<CardInstance> = acting_on(ctx.state, player, StandingAt::ItsLane)
                .into_iter()
                .filter(|card| crate::faces::card_type_of(ctx.state, card) == CardType::Unit)
                .filter(|card| {
                    !crate::restrictions::unaffected_by(ctx, card)
                        && !crate::restrictions::immutable_in_play(ctx.state, card)
                })
                .cloned()
                .collect();
            ingredients.extend(units);
        }
        // R4318001, R5663001: room for the whole fresh card, judged with the ingredients gone, or nothing leaves.
        let half = super::summon::summoner_half(ctx);
        let mut cleared = ctx.state.clone();
        for card in &ingredients {
            cease_to_exist(&mut cleared, &mut card.clone());
        }
        if !super::summon::fresh_lands(&cleared, caster, &args.def_id, args.radiant == Some(true), half) {
            return;
        }
        for card in &ingredients {
            cease_to_exist(ctx.state, &mut card.clone());
        }
        let at = super::summon::SummonPlacement {
            radiant: args.radiant,
            ..Default::default()
        };
        let Some(kept) = super::summon::summon_fresh(ctx, &args.def_id, caster, &at) else {
            return;
        };
        if ingredients.is_empty() {
            return;
        }
        let mut fused = vec![kept.clone()];
        fused.extend(ingredients);
        // R4353003: the new card takes the board in though Indestructible.
        fuse(
            ctx,
            FuseArgs {
                ingredients: fused,
                target: Some(kept),
                fresh: Some(true),
                ..FuseArgs::default()
            },
        );
    })
}
