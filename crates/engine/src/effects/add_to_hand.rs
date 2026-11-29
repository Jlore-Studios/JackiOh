//! Add to hand: creates a card or moves one into a hand; a full hand burns it (§2.4, R4).
//!
//! §6.3's Add to hand row is one verb that creates or moves the card, so there is no `moveToHand`.
//! Both routes end in `crate::draw`'s `add_to_hand`, so §2.4's hand cap and R4's burn apply in one
//! place, and R11's unit-token card ceases to exist instead of reaching the graveyard.

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::targets::{PlayerSpec, TargetSpec, instance_of, player_of};
use crate::catalog::{CatalogQueryArgs, excluding_def_id, pick_generated_unique, query};
use crate::query::HandSide;
use crate::script::{Effect, EffectContext};
use crate::state::{CardInstance, find_instance, find_instance_mut, new_instance};
use crate::wire::{AttackHealth, CardType, Keyword, Tuning, Zone, ZoneName};

/// The riders a card reaches a hand with. R65 starts the cost from `costOverride` in place of the
/// printed cost, so a discount that must stack with other modifiers is a `costMod` (#7, #39), never a
/// `costOverride` (#54's "they cost 1"). R78 keeps `costMod`, `costOverride` and `radiant` in every
/// zone, except that R766 takes the two prices off a card that reaches a graveyard or an exile pile.
#[derive(Clone, Debug, Default, PartialEq)]
struct HandRiders {
    player: Option<PlayerSpec>,
    /// R3558000: the end of the hand the card takes, absent the right end.
    at: Option<HandSide>,
    radiant: Option<bool>,
    cost_override: Option<i32>,
    /// R1181003: the Embiggened version's own price (Meditative+ #23 through v0.6.8d).
    embiggen_cost_override: Option<i32>,
    /// R4350000: no Embiggen premium (Meditative+ #23).
    no_embiggen_premium: Option<bool>,
    cost_mod: Option<i32>,
    /// R1704003: a raise by `cost_mod` stops at this cost, and leaves an X-cost card as it is.
    cost_mod_up_to: Option<i32>,
    /// R637: the card is Temporary (a granted keyword) while it is in a hand.
    temporary: Option<bool>,
    /// R5238000: the card is Temporary N (a granted keyword) while it is in a hand, its count N.
    temporary_count: Option<i32>,
    /// ME-CN, R1300: the card is a copy of a Chinese card, so it is Chinese too.
    chinese: Option<bool>,
    /// R57: a definition-remade copy's layer-1 face, without `copyOf` (Classic #14; not Chinese, R1300).
    stats_override: Option<AttackHealth>,
    /// R175: the Bread Token's Armor X travels with its X/X face.
    armor_override: Option<i32>,
    /// R57: tuning is one of the instance riders a fresh copy keeps.
    tuning: Option<Tuning>,
    /// R1438: the card is given Lucky X (a granted keyword) as it reaches the hand.
    lucky: Option<i32>,
    /// ME-SECRET, R862: what the new card remembers from the start.
    memory: Option<IndexMap<String, Value>>,
    /// R1848003: an X-cost card reaches the hand with its X set at this.
    fixed_x: Option<i32>,
    /// R1878003: the card is given these keywords as it reaches the hand.
    keywords: Option<Vec<Keyword>>,
    /// R3565000: the Tribute X the card has while it is in a hand or a deck (0: none).
    tribute: Option<i32>,
    /// R5382004: the card has no Overload: its own "Overload (X)" pays nothing.
    no_overload: Option<bool>,
    /// R3570001: the card is marked to enter the field evolved (R3536002), when its text prints an Evolve hook.
    enters_evolved: Option<bool>,
}

/// `costMod` adds (R65 sums it); `costOverride` and `radiant` replace. The Radiant flag goes on first,
/// as a card made Radiant is Radiant wherever it ends up (R74); a cost rider is a price for the card
/// in the hand, so it goes on only once there: a burned card (§2.4, R4) would otherwise carry it into
/// every later zone (R78).
fn apply_radiant_rider(card: &mut CardInstance, riders: &HandRiders) {
    if riders.radiant == Some(true) {
        card.radiant = true;
    }
    // ME-SECRET, R862: the link rides the instance from the start, so even a burned card keeps it.
    if let Some(memory) = &riders.memory {
        for (key, value) in memory {
            card.memory.insert(key.clone(), value.clone());
        }
    }
    // ME-CN, R1300: like the face it wears, so a burned card keeps it too.
    if riders.chinese == Some(true) {
        card.chinese = Some(true);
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
    // R637: a keyword for the card's stay in the hand, so it goes on with the prices.
    if riders.temporary == Some(true)
        && !card
            .granted_keywords
            .iter()
            .any(|keyword| matches!(keyword, Keyword::Temporary { .. }))
    {
        card.granted_keywords.push(Keyword::TEMPORARY);
    }
    // R5238000: Temporary N goes on as plain Temporary does, in place of any Temporary given before it, and
    // its count starts at N (`CardInstance.temporary`, R2179001), so the card is discarded at the Nth end of
    // its owner's turn it spends in the hand whatever Temporary it prints. Below 1 gives nothing.
    if let Some(n) = riders.temporary_count
        && n > 0
    {
        card.granted_keywords
            .retain(|keyword| !matches!(keyword, Keyword::Temporary { .. }));
        card.granted_keywords.push(Keyword::Temporary { n: Some(n) });
        card.temporary = Some(n);
    }
    // R1438: given Lucky goes on with the prices (a burned card gets none) and sums with any Lucky the
    // card has (§6.1). The view shows it to the hand's owner alone (B5 E38), and no event says it.
    if let Some(n) = riders.lucky
        && n > 0
    {
        card.granted_keywords.push(Keyword::Lucky { n });
    }
    // R1878003: given in the hand as Lucky is; R78's reset takes a granted keyword off only as the card
    // leaves the field, so it rides the card onto the field, where the layers read it (§10.4).
    for keyword in riders.keywords.iter().flatten() {
        card.granted_keywords.push(keyword.clone());
    }
    // R3565000: a Tribute set in place of the printed one is a price for the card in the hand, so it
    // goes on with the other prices and a burned card takes none.
    if let Some(tribute) = riders.tribute {
        card.memory.insert(
            crate::play_choices::TRIBUTE_SET_KEY.to_string(),
            Value::from(tribute.max(0)),
        );
    }
    // R5382004: "It has no Overload" is a price too, so it goes on as the Tribute does.
    if riders.no_overload == Some(true) {
        card.memory.insert(
            crate::play_choices::NO_OVERLOAD_KEY.to_string(),
            Value::Bool(true),
        );
    }
}

/// §2.4's pipeline, with the riders applied around it as `apply_radiant_rider` explains.
///
/// `card` is the card as found (or the fresh instance), so the radiant rider goes on it before it
/// moves, and on the card in its pile too when it already is in one; the cost riders go on the card
/// where the move put it. Whether it reached the hand is `crate::draw::add_to_hand`'s outcome: a card
/// a full hand burns (§2.4, R4, R1143, `query::room_in`) takes no price.
fn put_in_hand_with(ctx: &mut EffectContext<'_>, mut card: CardInstance, riders: &HandRiders) -> bool {
    apply_radiant_rider(&mut card, riders);
    if let Some(live) = find_instance_mut(&mut *ctx.state, &card.id) {
        apply_radiant_rider(live, riders);
    }
    let reaches_hand =
        crate::draw::add_to_hand_at(ctx, &mut card, riders.at) == crate::draw::AddToHandOutcome::Hand;
    if reaches_hand && let Some(live) = find_instance_mut(&mut *ctx.state, &card.id) {
        apply_cost_riders(live, riders);
    }
    // R1848003: a hand price like the other cost riders, and only an X-cost card has an X to set.
    if reaches_hand
        && let Some(fixed) = riders.fixed_x
        && find_instance(&*ctx.state, &card.id).is_some_and(|live| crate::mana::is_x_cost(&*ctx.state, live))
        && let Some(live) = find_instance_mut(&mut *ctx.state, &card.id)
    {
        // R5148000: a set X is at most `MANA_CEILING`.
        live.fixed_x = Some(fixed.clamp(0, crate::config::MANA_CEILING));
    }
    // R1704003: the raise is taken back as far as it went over the cap, and whole from an X-cost card (R65).
    if reaches_hand
        && let (Some(cap), Some(raise)) = (riders.cost_mod_up_to, riders.cost_mod)
        && let Some(live) = find_instance(&*ctx.state, &card.id)
    {
        let back = match crate::numbers::own_cost(&*ctx.state, live) {
            None => raise,
            Some(after) => (after - cap).clamp(0, raise.max(0)),
        };
        if let Some(live) = find_instance_mut(&mut *ctx.state, &card.id) {
            live.cost_mod -= back;
        }
    }
    reaches_hand
}

/// The one creation path, shared by `add_to_hand` and `add_random_from_catalog`: a fresh card of
/// `defId` with these riders, into that player's hand through §2.4's pipeline. Hands back the id
/// when the card reached the hand, `None` for a burned one.
fn create_in_hand(ctx: &mut EffectContext<'_>, def_id: &str, riders: &HandRiders) -> Option<String> {
    let player = player_of(ctx, riders.player.unwrap_or(PlayerSpec::SelfSide));
    let mut card = new_instance(&mut *ctx.state, def_id, player, Zone::Hand { player });
    // R3570001: R3536002's mark, which rides the card from the hand to the field; a card whose text
    // prints no Evolve hook is given none.
    if riders.enters_evolved == Some(true) && crate::evolution::can_evolve(&*ctx.state, &card) {
        card.enters_evolved = Some(true);
    }
    crate::generators::record_generator(ctx, &card);
    let id = card.id.clone();
    let reaches_hand = put_in_hand_with(ctx, card, riders);
    crate::generators::credit_creator(ctx, &id);
    reaches_hand.then(|| id.clone())
}

/// R57, R1242: what a copy made into a hand carries of the card copied, as `library_copies`'s do.
fn copy_riders(copy: &mut CardInstance, source: &CardInstance) {
    copy.radiant = source.radiant;
    // ME-CN, R1300: a copy of a Chinese card is Chinese.
    copy.chinese = source.chinese;
    // MD-B15, R923: a copy keeps the granted tags of the card copied.
    copy.granted_tags = source.granted_tags.clone();
    copy.stats_override = source.stats_override;
    copy.armor_override = source.armor_override;
    copy.tuning = source.tuning.clone();
}

/// R2198001 (Training Grounds #37 Seance): what `exact` adds to `copy_riders`, the rest of R57's copy
/// (R385, R429) and the price a card keeps from the hand onto the field and back (R78, R766), unless
/// the effect states one (`costOverride`).
fn exact_riders(copy: &mut CardInstance, source: &CardInstance, priced: bool) {
    copy.buffs = source.buffs;
    copy.granted_keywords = source.granted_keywords.clone();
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
    /// R1181003: the Embiggened version's own price, once the card is in the hand; the normal version
    /// keeps its price.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub embiggen_cost_override: Option<i32>,
    /// R4350000: once in the hand the card has no Embiggen premium: its Embiggened version costs its
    /// normal price.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub no_embiggen_premium: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_mod: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temporary: Option<bool>,
    /// R5238000: the card is Temporary N once it is in the hand: discarded at the Nth end of its owner's
    /// turn it spends there (R2179001), in place of any Temporary it had. A card a full hand burns takes none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temporary_count: Option<i32>,
    /// ME-CN, R1300: the card made is a copy of a Chinese card (T-AI-5, Counterspell, Recycling
    /// Initiative), so it is Chinese too.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chinese: Option<bool>,
    /// R57: the layer-1 face a definition-remade copy keeps without taking every `copyOf` rider.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stats_override: Option<AttackHealth>,
    /// R175: the Bread Token's Armor X beside its copied X/X face.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub armor_override: Option<i32>,
    /// R57: tuning a definition-remade copy keeps.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tuning: Option<Tuning>,
    /// R1438: give the card Lucky X once it is in the hand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lucky: Option<i32>,
    /// R1242: create a copy of this instance instead (Meditative #95's fused card), a fresh card of
    /// its definition carrying R57's riders: the radiant flag, the `chinese` flag, granted tags,
    /// `statsOverride` and `tuning`. The card copied stays where it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copy_of: Option<String>,
    /// R2198001: with `copyOf`, an exact copy: R57's whole copy and the copied card's price as well
    /// (`exact_riders`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exact: Option<bool>,
    /// ME-SECRET, R862: what the new card remembers from the start.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory: Option<IndexMap<String, Value>>,
    /// R1848003 (Stinkyscape #102 Book of Nono-Words, "their prices are set at 1, 2, 3, 4"): an X-cost
    /// card reaches the hand with its X set at this (`CardInstance.fixed_x`), so it is played for that X
    /// and costs it. Nothing on a card that has no X, or one a full hand burns.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fixed_x: Option<i32>,
    /// R3558000: the end of the hand the card takes — the left end, or, absent, the right end every
    /// other arrival takes (§3).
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
        }
    }
}

/// §6.3 Add to hand: `defId` creates a fresh card (R57), `instance` moves the card it names (#51's,
/// #72's) with its identity and riders (R78), `copyOf` creates a copy with R57's riders (R1242). A spec
/// naming no card, or one already in a hand, fizzles. A moved card goes to its owner's hand (§3.2), so
/// `player` names the hand only on creation. Not `bounce`, whose reset loses the riders (R78).
pub fn add_to_hand(args: AddToHandArgs) -> Effect {
    Effect::new("addToHand", move |ctx| {
        let riders = args.riders();
        if let Some(source_id) = &args.copy_of {
            let Some(source) = find_instance(ctx.state, source_id).cloned() else {
                return;
            };
            let player = player_of(ctx, riders.player.unwrap_or(PlayerSpec::SelfSide));
            let mut copy = new_instance(&mut *ctx.state, &source.def_id, player, Zone::Hand { player });
            copy_riders(&mut copy, &source);
            if args.exact == Some(true) {
                exact_riders(&mut copy, &source, args.cost_override.is_some());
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
        create_in_hand(ctx, def_id, &riders);
    })
}

/// §5.1: "a random pool never offers the card that generated it", computed as `discover_from_catalog`
/// in `choose.rs` does: off `ctx.self_`, since a Spell resolving its own Cry is still findable (§10.5
/// parks it in `resolving`), so no card file names its own id (R387).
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
    /// R1181003: the Embiggened version's own price, once the card is in the hand; the normal version
    /// keeps its price.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub embiggen_cost_override: Option<i32>,
    /// R4350000: once in the hand the card has no Embiggen premium: its Embiggened version costs its
    /// normal price.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub no_embiggen_premium: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_mod: Option<i32>,
    /// R1704003: a `costMod` raise stops at this cost (M #37's "(up to (4))"), and an X-cost card
    /// takes none of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_mod_up_to: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temporary: Option<bool>,
    /// R5238000: each card added is Temporary N once it is in the hand (`AddToHandArgs.temporary_count`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temporary_count: Option<i32>,
    /// ME-CN, R921: the cards added are shown in Chinese (Meditative #33).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chinese: Option<bool>,
    /// R1438: give each card added Lucky X once it is in the hand (Meditative #101 Gachaholic).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lucky: Option<i32>,
    /// R1878003: give each card added these keywords once it is in the hand (Stinkyscape #130's "It
    /// gains Starship Piece").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keywords: Option<Vec<Keyword>>,
    /// R3565000 (Stinkyscape #129's "it has no Tribute condition", #138's "they have Tribute 1"): the
    /// Tribute X each card added has while in a hand or a deck, in place of its printed one (0: none).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tribute: Option<i32>,
    /// R5382004 (Stinkyscape+ #129 Multiplicative Reconstructor's "It has no Overload", since issue
    /// #5382): each card added pays nothing for its own "Overload (X)" (`play_choices::overload_waived_on`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub no_overload: Option<bool>,
    /// R3570001 (Stinkyscape+ #142's "random Evolved Swarm cards"): each card added is marked to enter the
    /// field evolved (R3536002), when its text prints an Evolve hook; a card with none is added plain.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enters_evolved: Option<bool>,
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
        }
    }
}

/// §6.3 Add to hand, N times, from a §10.7 catalog pool (#54, #57, #59); the hand cap burns the
/// overflow (§2.4, R4). Repeats are allowed (R60) unless `UNIQUE_RANDOM_DRAWS` holds (R3563000), so it
/// picks `count` times through the run's tally rather than shuffling and slicing, as
/// `discover_from_catalog` does to draw "without replacement".
pub fn add_random_from_catalog(args: AddRandomFromCatalogArgs) -> Effect {
    Effect::new("addRandomFromCatalog", move |ctx| {
        let pool = query(&pool_query(ctx, args.query.as_ref()));
        if pool.is_empty() {
            return;
        }

        let riders = args.riders();
        let count = args.count.unwrap_or(1).max(0);
        for _ in 0..count {
            // R673: a card generated into a hand may be Glitch (`catalog::GlitchOdds` is the state).
            // R3563000: the pick draws through the run's tally, unique while `UNIQUE_RANDOM_DRAWS` holds.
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
    /// R4589008 (IA #101 Rewind Drone): only cards of this type are drawn from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card_type: Option<CardType>,
}

/// `addMeetingPair`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct AddMeetingPairArgs {
    /// The definition of the card taking the left end of the hand.
    pub left: String,
    /// The definition of the card taking the right end of the hand.
    pub right: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant: Option<bool>,
    /// R3558002: the price both cards take when they meet, absent keeping theirs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub meet_cost: Option<i32>,
}

/// R3558002: add a pair of cards to the two ends of a hand — `left` to its left end, `right` to
/// its right — that become Radiant together the moment they sit side by side ("when they meet",
/// `hand_order::meet_pairs`). When both reach the hand the pair starts waiting, even side by side
/// at once; a card a full hand burns (§2.4, R4) never meets its partner.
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
            // Both landed where the meet watches: the side's hand, in its order.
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

/// Move random cards from your graveyard (with `exile`, and your exile pile) to your hand (#37, C #34,
/// R684). Each draw picks uniformly from the cards still in the piles, so fewer cards than asked ends
/// it; the hand cap burns the overflow (§2.4, R4).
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
            // R4589008: a pick for Spells only draws the Spells.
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
