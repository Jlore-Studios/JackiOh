//! Add to hand: create or move a card into a hand; a full hand burns it (§2.4, R4). §6.3's row is one verb
//! (no `moveToHand`), both routes ending in `crate::draw`'s `add_to_hand`, where §2.4's cap, R4's burn and
//! R11's token rule apply.

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::stamp::{StampedNumbers, copied_x};
use super::targets::{PlayerSpec, TargetSpec, instance_of, player_of};
use crate::catalog::{CatalogQueryArgs, excluding_def_id, pick_generated_unique, query_whole};
use crate::query::HandSide;
use crate::script::{Effect, EffectContext};
use crate::state::{CardInstance, find_instance, find_instance_mut, new_instance};
use crate::wire::{AttackHealth, CardType, Enchantment, Keyword, Tuning, Zone, ZoneName};

/// A card's hand riders. R65 prices from `costOverride`, so a stacking discount is a `costMod` (#7, #39), not
/// a `costOverride` (#54). R78 keeps them in every zone; R766 drops prices in a graveyard or exile.
#[derive(Clone, Debug, Default, PartialEq)]
struct HandRiders {
    player: Option<PlayerSpec>,
    /// R3558000: the hand end taken (absent: right).
    at: Option<HandSide>,
    radiant: Option<bool>,
    cost_override: Option<i32>,
    /// R1181003: the Embiggened price (Meditative+ #23 through v0.6.8d).
    embiggen_cost_override: Option<i32>,
    /// R4350000: no Embiggen premium (Meditative+ #23).
    no_embiggen_premium: Option<bool>,
    cost_mod: Option<i32>,
    /// R1704003: a `cost_mod` raise's cap; an X-cost card takes none.
    cost_mod_up_to: Option<i32>,
    /// R637: Temporary while in a hand.
    temporary: Option<bool>,
    /// R5238000: Temporary N while in a hand.
    temporary_count: Option<i32>,
    /// ME-CN, R1300: a Chinese card's copy is Chinese.
    chinese: Option<bool>,
    /// R8973000: a copy's numbers.
    copied_stamp: Option<StampedNumbers>,
    /// R57: a remade copy's layer-1 face, no `copyOf` (Classic #14; not Chinese, R1300).
    stats_override: Option<AttackHealth>,
    /// R175: the Bread Token's Armor X with its X/X face.
    armor_override: Option<i32>,
    /// R57: tuning a fresh copy keeps.
    tuning: Option<Tuning>,
    /// R1438: Lucky X given in the hand.
    lucky: Option<i32>,
    /// ME-SECRET, R862: the new card's starting memory.
    memory: Option<IndexMap<String, Value>>,
    /// R1848003: an X-cost card's X set at this.
    fixed_x: Option<i32>,
    /// R1878003: keywords given in the hand.
    keywords: Option<Vec<Keyword>>,
    /// R3565000: Tribute X in hand or deck (0: none).
    tribute: Option<i32>,
    /// R5382004: no Overload: its own pays nothing.
    no_overload: Option<bool>,
    /// R3570001: enters evolved (R3536002) if it prints an Evolve hook.
    enters_evolved: Option<bool>,
    /// R7780004.
    enchantments: Option<Vec<Enchantment>>,
    mighty: Option<bool>,
    /// R8513000, R767000: the Mighty mark without `forced`.
    mighty_unforced: Option<bool>,
}

/// `costMod` adds (R65), the rest replace. Radiant holds everywhere (R74); cost riders go on in the hand
/// only, or a burned card (§2.4, R4) would keep them (R78).
fn apply_radiant_rider(card: &mut CardInstance, riders: &HandRiders) {
    if riders.radiant == Some(true) {
        card.radiant = true;
    }
    // ME-SECRET, R862: from the start, so even a burned card keeps it.
    if let Some(memory) = &riders.memory {
        for (key, value) in memory {
            card.memory.insert(key.clone(), value.clone());
        }
    }
    // ME-CN, R1300: like its face, kept even if burned.
    if riders.chinese == Some(true) {
        card.chinese = Some(true);
    }
    // R8973000: before the card moves, so its `entersHand` finds its effect fixed (R5865304).
    if let Some(numbers) = &riders.copied_stamp {
        card.stamped = Some(numbers.clone());
    }
    if let Some(stats) = riders.stats_override {
        card.stats_override = Some(stats);
    }
    if let Some(armor) = riders.armor_override {
        card.armor_override = Some(armor);
    }
    if let Some(tuning) = &riders.tuning {
        card.tuning = Some(tuning.clone());
    }
    // R8513000: the mark forces a Mighty play asking no premium; before #8513 it only opened it (R767000).
    if riders.mighty == Some(true) || riders.mighty_unforced == Some(true) {
        let memory = card
            .heroic
            .get_or_insert_with(crate::heroic::HeroicMemory::default);
        memory.mighty = Some(true);
        memory.forced = (riders.mighty == Some(true)).then_some(true);
    }
}

fn apply_cost_riders(card: &mut CardInstance, riders: &HandRiders) {
    if let Some(cost_override) = riders.cost_override {
        card.cost_override = Some(cost_override);
    }
    if let Some(cost) = riders.embiggen_cost_override {
        card.embiggen_cost_override = Some(cost);
    }
    if riders.no_embiggen_premium == Some(true) {
        card.no_embiggen_premium = Some(true);
    }
    if let Some(cost_mod) = riders.cost_mod {
        card.cost_mod += cost_mod;
    }
    // R637: a hand keyword, so it goes on with the prices.
    if riders.temporary == Some(true)
        && !card
            .granted_keywords
            .iter()
            .any(|keyword| matches!(keyword, Keyword::Temporary { .. }))
    {
        card.granted_keywords.push(Keyword::TEMPORARY);
    }
    // R5238000: Temporary N replaces any Temporary, count N (R2179001): discarded at the Nth owner's end of
    // turn in hand. Below 1: none.
    if let Some(n) = riders.temporary_count
        && n > 0
    {
        card.granted_keywords
            .retain(|keyword| !matches!(keyword, Keyword::Temporary { .. }));
        card.granted_keywords.push(Keyword::Temporary { n: Some(n) });
        card.temporary = Some(n);
    }
    // R1438: given Lucky sums with the card's own (§6.1), seen by the owner only (B5 E38), no event.
    if let Some(n) = riders.lucky
        && n > 0
    {
        card.granted_keywords.push(Keyword::Lucky { n });
    }
    // R1878003: as Lucky; R78's reset keeps it onto the field (§10.4).
    for keyword in riders.keywords.iter().flatten() {
        card.granted_keywords.push(keyword.clone());
    }
    // R3565000: a set Tribute is a hand price, so a burned card takes none.
    if let Some(tribute) = riders.tribute {
        card.memory.insert(
            crate::play_choices::TRIBUTE_SET_KEY.to_string(),
            Value::from(tribute.max(0)),
        );
    }
    // R5382004: "no Overload" is a price too.
    if riders.no_overload == Some(true) {
        card.memory.insert(
            crate::play_choices::NO_OVERLOAD_KEY.to_string(),
            Value::Bool(true),
        );
    }
}

/// §2.4's pipeline with the riders (`apply_radiant_rider`): radiant on `card` before it moves, cost riders
/// after; a burned card (§2.4, R4, R1143, `query::room_in`) takes no price.
fn put_in_hand_with(ctx: &mut EffectContext<'_>, mut card: CardInstance, riders: &HandRiders) -> bool {
    apply_radiant_rider(&mut card, riders);
    if let Some(live) = find_instance_mut(&mut *ctx.state, &card.id) {
        apply_radiant_rider(live, riders);
    }
    let reaches_hand =
        crate::draw::add_to_hand_at(ctx, &mut card, riders.at) == crate::draw::AddToHandOutcome::Hand;
    if reaches_hand && let Some(live) = find_instance_mut(&mut *ctx.state, &card.id) {
        apply_cost_riders(live, riders);
        // R6554000: a given Lucky (R1438) or keyword (R1878003) cancels its opposite in the hand.
        crate::luck::settle(&mut *ctx.state, &card.id);
    }
    // R1848003: a hand price, for X-cost cards only.
    if reaches_hand
        && let Some(fixed) = riders.fixed_x
        && find_instance(&*ctx.state, &card.id).is_some_and(|live| crate::mana::is_x_cost(&*ctx.state, live))
        && let Some(live) = find_instance_mut(&mut *ctx.state, &card.id)
    {
        // R7372001: a set X is at most `X_CEILING`.
        live.fixed_x = Some(fixed.clamp(0, crate::config::X_CEILING));
    }
    // R1704003: the raise is cut back to the cap, and wholly off an X-cost card (R65).
    if reaches_hand
        && let (Some(cap), Some(raise)) = (riders.cost_mod_up_to, riders.cost_mod)
        && let Some(live) = find_instance(&*ctx.state, &card.id)
    {
        let back = raise_past_cap(crate::numbers::own_cost(&*ctx.state, live), raise, cap);
        if let Some(live) = find_instance_mut(&mut *ctx.state, &card.id) {
            live.cost_mod -= back;
        }
    }
    reaches_hand
}

/// R1704003, R5681002: what a cap cuts off a `raise`, given the card's own price with it (R65; `None` for X).
pub(crate) fn raise_past_cap(own_after: Option<i32>, raise: i32, cap: i32) -> i32 {
    match own_after {
        None => raise,
        Some(after) => (after - cap).clamp(0, raise.max(0)),
    }
}

/// The one creation path: a fresh `defId` card with riders through §2.4's pipeline; its id if it reached the
/// hand.
fn create_in_hand(ctx: &mut EffectContext<'_>, def_id: &str, riders: &HandRiders) -> Option<String> {
    let player = player_of(ctx, riders.player.unwrap_or(PlayerSpec::SelfSide));
    let mut card = new_instance(&mut *ctx.state, def_id, player, Zone::Hand { player });
    // R3570001: R3536002's mark, only with an Evolve hook.
    if riders.enters_evolved == Some(true) && crate::evolution::can_evolve(&*ctx.state, &card) {
        card.enters_evolved = Some(true);
    }
    for enchantment in riders.enchantments.iter().flatten() {
        crate::enchantments::add_enchantment(&mut card, enchantment);
    }
    crate::generators::record_generator(ctx, &card);
    let id = card.id.clone();
    let reaches_hand = put_in_hand_with(ctx, card, riders);
    crate::generators::credit_creator(ctx, &id);
    reaches_hand.then(|| id.clone())
}

/// R57, R1242: what a hand copy carries, as `library_copies`'s do.
fn copy_riders(copy: &mut CardInstance, source: &CardInstance) {
    copy.radiant = source.radiant;
    // ME-CN, R1300: a copy of a Chinese card is Chinese.
    copy.chinese = source.chinese;
    // MD-B15, R923: a copy keeps granted tags.
    copy.granted_tags = source.granted_tags.clone();
    copy.stats_override = source.stats_override;
    copy.armor_override = source.armor_override;
    copy.tuning = source.tuning.clone();
    // R5865303: and its printed numbers.
    copy.stamped = source.stamped.clone();
}

/// R2198001 (Training Grounds #37): `exact` adds R57's full copy (R385, R429) and the kept price (R78, R766),
/// unless `costOverride` is stated.
pub(crate) fn exact_riders(copy: &mut CardInstance, source: &CardInstance, priced: bool) {
    copy.buffs = source.buffs;
    copy.granted_keywords = source.granted_keywords.clone();
    // R6554000: with what they cancelled.
    copy.given_luck_cancelled = source.given_luck_cancelled.clone();
    copy.vanilla = source.vanilla;
    if !priced {
        copy.cost_mod = source.cost_mod;
        copy.cost_override = source.cost_override;
        copy.embiggen_cost_override = source.embiggen_cost_override;
        copy.no_embiggen_premium = source.no_embiggen_premium;
        copy.fixed_x = source.fixed_x;
    }
}

/// `add_to_hand`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct AddToHandArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub def_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instance: Option<TargetSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_override: Option<i32>,
    /// R1181003: the Embiggened version's own price in hand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub embiggen_cost_override: Option<i32>,
    /// R4350000: no Embiggen premium in hand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub no_embiggen_premium: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_mod: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temporary: Option<bool>,
    /// R5238000: Temporary N in hand (R2179001), replacing any Temporary; none if burned.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temporary_count: Option<i32>,
    /// ME-CN, R1300: a copy of a Chinese card (T-AI-5…), so Chinese.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chinese: Option<bool>,
    /// R57: a remade copy's layer-1 face, without every `copyOf` rider.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stats_override: Option<AttackHealth>,
    /// R175: the Bread Token's Armor X with its copied X/X face.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub armor_override: Option<i32>,
    /// R57: tuning a remade copy keeps.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tuning: Option<Tuning>,
    /// R1438: Lucky X in hand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lucky: Option<i32>,
    /// R1242: copy this instance instead (Meditative #95) with R57's riders; the original stays.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copy_of: Option<String>,
    /// R2198001: with `copyOf`, an exact copy: R57's whole copy plus the price (`exact_riders`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exact: Option<bool>,
    /// ME-SECRET, R862: the new card's starting memory.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory: Option<IndexMap<String, Value>>,
    /// R1848003 (Stinkyscape #102): an X-cost card's X is set at this (`CardInstance.fixed_x`); none if no X
    /// or burned.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fixed_x: Option<i32>,
    /// R5865303 (VG #62.1): numbers printed on the made card (`CardInstance.stamped`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stamped: Option<IndexMap<String, i32>>,
    /// R8973000: the numbers printed on the card this one is a copy of (`copied_numbers`), kept even if burned;
    /// their `cost` sets an X-cost copy's X unless `costOverride` prices it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copied_stamp: Option<StampedNumbers>,
    /// R5865304 (VG #75, #80.3–#80.5): one of `count` effects fixed on the made card at random, as it is made.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stamp_random: Option<crate::effects::stamp::StampRandom>,
    /// R3558000: the hand end taken: left, or absent, the right as usual (§3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<HandSide>,
}

impl AddToHandArgs {
    fn riders(&self) -> HandRiders {
        HandRiders {
            player: self.player,
            at: self.at,
            radiant: self.radiant,
            cost_override: self.cost_override,
            embiggen_cost_override: self.embiggen_cost_override,
            no_embiggen_premium: self.no_embiggen_premium,
            cost_mod: self.cost_mod,
            cost_mod_up_to: None,
            temporary: self.temporary,
            temporary_count: self.temporary_count,
            chinese: self.chinese,
            copied_stamp: self.copied_stamp.clone(),
            stats_override: self.stats_override,
            armor_override: self.armor_override,
            tuning: self.tuning.clone(),
            lucky: self.lucky,
            memory: self.memory.clone(),
            fixed_x: self.fixed_x,
            keywords: None,
            tribute: None,
            no_overload: None,
            enters_evolved: None,
            enchantments: None,
            mighty: None,
            mighty_unforced: None,
        }
    }
}

/// §6.3 Add to hand: `defId` creates (R57), `instance` moves (#51, #72) keeping identity and riders (R78),
/// `copyOf` copies with R57's riders (R1242). No card or one in a hand fizzles; a moved card goes to its
/// owner's hand (§3.2). Not `bounce` (R78).
pub fn add_to_hand(args: AddToHandArgs) -> Effect {
    Effect::new("addToHand", move |ctx| {
        let mut riders = args.riders();
        let sets_x = riders.fixed_x.is_none() && riders.cost_override.is_none();
        if let Some(source_id) = &args.copy_of {
            let Some(source) = find_instance(ctx.state, source_id).cloned() else {
                return;
            };
            let player = player_of(ctx, riders.player.unwrap_or(PlayerSpec::SelfSide));
            let mut copy = new_instance(&mut *ctx.state, &source.def_id, player, Zone::Hand { player });
            copy_riders(&mut copy, &source);
            if args.exact == Some(true) {
                exact_riders(&mut copy, &source, args.cost_override.is_some());
            } else if sets_x {
                riders.fixed_x = copied_x(ctx.state, &copy.def_id, copy.stamped.as_ref());
            }
            crate::generators::record_generator(ctx, &copy);
            let id = copy.id.clone();
            put_in_hand_with(ctx, copy, &riders);
            crate::generators::credit_creator(ctx, &id);
            return;
        }
        if let Some(spec) = &args.instance {
            let Some(card) = instance_of(ctx, spec) else {
                return;
            };
            if card.zone.z() == ZoneName::Hand {
                return;
            }
            put_in_hand_with(ctx, card, &riders);
            return;
        }
        let Some(def_id) = &args.def_id else {
            return;
        };
        if sets_x {
            riders.fixed_x = copied_x(ctx.state, def_id, riders.copied_stamp.as_ref());
        }
        if let Some(id) = create_in_hand(ctx, def_id, &riders) {
            crate::effects::stamp::stamp_card(ctx, &id, args.stamped.as_ref(), args.stamp_random.as_ref());
        }
    })
}

/// §5.1: a random pool never offers its generator, `ctx.self_` as in `discover_from_catalog` (a resolving
/// Spell is findable, §10.5; R387).
fn pool_query(ctx: &EffectContext<'_>, args: Option<&CatalogQueryArgs>) -> CatalogQueryArgs {
    let none = CatalogQueryArgs::default();
    let args = args.unwrap_or(&none);
    let generating = ctx
        .self_
        .as_ref()
        .map(|card| card.def_id.as_str())
        .or(ctx.def_id.as_deref());
    excluding_def_id(Some(&*ctx.state), args, generating)
}

/// `add_random_from_catalog`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct AddRandomFromCatalogArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub query: Option<CatalogQueryArgs>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_override: Option<i32>,
    /// R1181003: the Embiggened version's own price in hand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub embiggen_cost_override: Option<i32>,
    /// R4350000: no Embiggen premium in hand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub no_embiggen_premium: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_mod: Option<i32>,
    /// R1704003: a `costMod` raise's cap (M #37's "(up to (4))"); X-cost cards take none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_mod_up_to: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temporary: Option<bool>,
    /// R5238000: each card added is Temporary N in hand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temporary_count: Option<i32>,
    /// ME-CN, R921: the cards added are shown in Chinese (Meditative #33).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chinese: Option<bool>,
    /// R1438: Lucky X for each card added (Meditative #101).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lucky: Option<i32>,
    /// R1878003: keywords for each card added (Stinkyscape #130).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keywords: Option<Vec<Keyword>>,
    /// R3565000 (Stinkyscape #129, #138): each card's Tribute X in hand or deck (0: none).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tribute: Option<i32>,
    /// R5382004 (Stinkyscape+ #129): each card added waives its Overload
    /// (`play_choices::overload_waived_on`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub no_overload: Option<bool>,
    /// R3570001 (Stinkyscape+ #142): each card enters evolved (R3536002) if it prints an Evolve hook.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enters_evolved: Option<bool>,
    /// R7780004.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enchantments: Option<Vec<Enchantment>>,
    /// R7782008: each Heroic card added is marked Mighty; R8513000: a Mighty play asking no premium is forced.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mighty: Option<bool>,
    /// R8513000, R767000: marked Mighty as before #8513, the mark only opening the Mighty play; set only by
    /// the scripts kept for those versions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mighty_unforced: Option<bool>,
}

impl AddRandomFromCatalogArgs {
    fn riders(&self) -> HandRiders {
        HandRiders {
            player: self.player,
            at: None,
            radiant: self.radiant,
            cost_override: self.cost_override,
            embiggen_cost_override: self.embiggen_cost_override,
            no_embiggen_premium: self.no_embiggen_premium,
            cost_mod: self.cost_mod,
            cost_mod_up_to: self.cost_mod_up_to,
            temporary: self.temporary,
            temporary_count: self.temporary_count,
            chinese: self.chinese,
            copied_stamp: None,
            stats_override: None,
            armor_override: None,
            tuning: None,
            lucky: self.lucky,
            memory: None,
            fixed_x: None,
            keywords: self.keywords.clone(),
            tribute: self.tribute,
            no_overload: self.no_overload,
            enters_evolved: self.enters_evolved,
            enchantments: self.enchantments.clone(),
            mighty: self.mighty,
            mighty_unforced: self.mighty_unforced,
        }
    }
}

/// §6.3 Add to hand N times from a §10.7 pool (#54, #57, #59), overflow burned (§2.4, R4). Repeats allowed
/// (R60) unless `UNIQUE_RANDOM_DRAWS` (R3563000): `count` picks via the run's tally.
pub fn add_random_from_catalog(args: AddRandomFromCatalogArgs) -> Effect {
    Effect::new("addRandomFromCatalog", move |ctx| {
        // R6369000: every set's, the pick preferring the format.
        let pool = query_whole(&pool_query(ctx, args.query.as_ref()));
        if pool.is_empty() {
            return;
        }

        let riders = args.riders();
        let count = args.count.unwrap_or(1).max(0);
        for _ in 0..count {
            // R673: may be Glitch (`catalog::GlitchOdds`); R3563000: the run's tally.
            let Some(def) = pick_generated_unique(
                &mut *ctx.sink.rng,
                &pool,
                Some(&*ctx.sink.state),
                &mut ctx.draw_tally,
            ) else {
                return;
            };
            let def_id = def.id.clone();
            create_in_hand(ctx, &def_id, &riders);
        }
    })
}

/// `add_random_from_graveyard`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct AddRandomFromGraveyardArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exile: Option<bool>,
    /// R4589008 (IA #101): only this type is drawn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card_type: Option<CardType>,
}

/// `addMeetingPair`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct AddMeetingPairArgs {
    /// The left end's definition.
    pub left: String,
    /// The right end's definition.
    pub right: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant: Option<bool>,
    /// R3558002: the pair's price when they meet; absent, their own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub meet_cost: Option<i32>,
}

/// R3558002: add `left` and `right` to a hand's ends; they turn Radiant together once adjacent
/// (`hand_order::meet_pairs`); a burned one (§2.4, R4) never meets.
pub fn add_meeting_pair(args: AddMeetingPairArgs) -> Effect {
    Effect::new("addMeetingPair", move |ctx| {
        let spec = args.player.unwrap_or(PlayerSpec::SelfSide);
        let player = player_of(ctx, spec);
        let left = create_in_hand(
            ctx,
            &args.left,
            &HandRiders {
                player: Some(spec),
                at: Some(HandSide::Left),
                radiant: args.radiant,
                ..HandRiders::default()
            },
        );
        let right = create_in_hand(
            ctx,
            &args.right,
            &HandRiders {
                player: Some(spec),
                at: Some(HandSide::Right),
                radiant: args.radiant,
                ..HandRiders::default()
            },
        );
        if let (Some(left), Some(right)) = (left, right) {
            // Both in the side's hand, where the meet watches.
            if crate::query::hand_index(ctx.state, &left).is_some_and(|(side, _)| side == player)
                && crate::query::hand_index(ctx.state, &right).is_some_and(|(side, _)| side == player)
            {
                crate::hand_order::add_meet(
                    ctx.state,
                    crate::state::HandMeet {
                        player,
                        left,
                        right,
                        cost: args.meet_cost,
                    },
                );
            }
        }
    })
}

/// Move random cards from your graveyard (and exile, with `exile`) to your hand (#37, C #34, R684) until the
/// piles run dry; overflow burns (§2.4, R4).
pub fn add_random_from_graveyard(args: AddRandomFromGraveyardArgs) -> Effect {
    Effect::new("addRandomFromGraveyard", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        let count = args.count.unwrap_or(1).max(0);
        for _ in 0..count {
            let side = &ctx.state.players[player];
            let mut pool: Vec<CardInstance> = side.graveyard.clone();
            if args.exile == Some(true) {
                pool.extend(side.exile.iter().cloned());
            }
            // R4589008: a Spells pick draws only Spells.
            pool.retain(|card| {
                args.card_type
                    .is_none_or(|t| crate::faces::card_type_of(ctx.state, card) == t)
            });
            if pool.is_empty() {
                return;
            }
            let Some(mut card) = ctx.rng.pick(&pool).cloned() else {
                return;
            };
            let _ = crate::draw::add_to_hand(ctx, &mut card);
        }
    })
}

/// R5865312: the pool "a card from anywhere in the game" draws from: every definition of every set, tokens
/// included, each weighted 1, or `ANYWHERE_RARE_WEIGHT` when no ordinary random pool (the shipped sets'
/// cards, no token, §5.1) can offer it.
pub fn anywhere_pool() -> Vec<(&'static crate::wire::CardDef, i32)> {
    let every = query_whole(&CatalogQueryArgs {
        every_set: Some(true),
        with_tokens: Some(true),
        ..Default::default()
    });
    let ordinary: Vec<&str> = query_whole(&CatalogQueryArgs::default())
        .into_iter()
        .map(|def| def.id.as_str())
        .collect();
    every
        .into_iter()
        .map(|def| {
            let weight = if ordinary.contains(&def.id.as_str()) {
                1
            } else {
                crate::config::ANYWHERE_RARE_WEIGHT
            };
            (def, weight)
        })
        .collect()
}

/// `addFromAnywhere`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct AddFromAnywhereArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant: Option<bool>,
}

/// R5865312 (VG #80.3): "Add a card from ANYWHERE in the game to your hand, preferring cards that can't
/// normally appear": one weighted draw of `anywhere_pool`, never the running card's own definition.
pub fn add_from_anywhere(args: AddFromAnywhereArgs) -> Effect {
    Effect::new("addFromAnywhere", move |ctx| {
        let own = ctx.self_.as_ref().map(|card| card.def_id.clone());
        let pool: Vec<(&'static crate::wire::CardDef, i32)> = anywhere_pool()
            .into_iter()
            .filter(|(def, _)| Some(&def.id) != own.as_ref())
            .collect();
        let total: i32 = pool.iter().map(|(_, weight)| weight).sum();
        if total <= 0 {
            return;
        }
        let mut left = ctx.rng.next() * f64::from(total);
        let mut picked = pool[pool.len() - 1].0;
        for (def, weight) in &pool {
            if left < f64::from(*weight) {
                picked = def;
                break;
            }
            left -= f64::from(*weight);
        }
        let add = add_to_hand(AddToHandArgs {
            def_id: Some(picked.id.clone()),
            radiant: args.radiant,
            ..Default::default()
        });
        (add.apply)(ctx);
    })
}
