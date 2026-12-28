//! Cast, from anywhere (SPEC §6.3's Cast row, docs/classic-sets.md B5 E12; R70, R452, R453), and a player's
//! price rules (B5 E15, E39; R455).
//!
//! A cast enters §10.5 at step 3 (`resolve.castCard`): free, a play (R70), choices its caster's or the rng's
//! (R452). Past RANDOM_CAST_CHAIN_CAP in a random cast's chain it is nothing (R452), like R28's cap.
//! Context-function arguments are enums; a struct holding a function derives `Clone` only.

use std::sync::Arc;

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::catalog::{CatalogQueryArgs, excluding_def_id, pick_generated_unique, query_whole};
use crate::effects::each::{ForEachCardArgs, for_each_card};
use crate::effects::stamp::{StampedNumbers, numbers_of, print_on_copy};
use crate::effects::summon::SummonArgs;
use crate::effects::targets::{PlayerSpec, TargetSpec, instance_of, player_of};
use crate::modifiers::add_modifier;
use crate::random_cast::may_cast_now;
use crate::recursion_log::FaceUpPlay;
use crate::resolve::{CastAfterward, CastOptions, cast_card, lazy_part};
use crate::script::{Effect, EffectContext, EffectPart, EngineSink};
use crate::state::{CardInstance, CostRule, ModifierExpiry, ModifierKind, find_instance_mut, new_instance};
use crate::subsystems::call_to_chaos::{CHAOS_CHAIN_KEY, CHAOS_TAG, chaos_chain_of};
use crate::subsystems::perfect_hand::{RankPerfectHandOptions, rank_perfect_hand};
use crate::wire::{CardType, Enchantment, PlayerId, Zone, ZoneName};

/// How a cast verb casts (`resolve.CastOptions` minus R70's choices).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct CastHow {
    /// R452: every choice at random.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub random: Option<bool>,
    /// R452, R656: picks aim by declaration (harm at enemies, help at home).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_enemies: Option<bool>,
    /// MD-B22, R946: the first declaration's named pick (Meditative #98): an id or a prompt key, R1180005.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aim_at: Option<String>,
    /// R1180005 (Meditative+ #17): cast nothing unless the aim is a legal first pick as the cast begins.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aim_only: Option<bool>,
    /// R453: a resolved Spell goes to exile, not its graveyard.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub afterward: Option<CastAfterward>,
    /// R1850004 (Stinkyscape #139): only the caster's hero or field cards; none passes the declaration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub friends_only: Option<bool>,
    /// R7767008 (VG #142, #215.7): `castNew`'s caster, relative to the running card's controller ("enemy": a
    /// Cast for the opponent, its card theirs and its choices theirs); absent, the controller.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub caster: Option<PlayerSpec>,
    /// R7782007: the modes the cast chooses, asked of no one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub modes: Option<Vec<String>>,
    /// R7782007: a new card's X, asked of no one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x: Option<i32>,
    /// R9663095: a new card's starting memory.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory: Option<IndexMap<String, Value>>,
}

/// Piles an existing card casts from: never the field.
const CASTABLE_ZONES: &[ZoneName] = &[
    ZoneName::Hand,
    ZoneName::Library,
    ZoneName::Graveyard,
    ZoneName::Exile,
];

fn sink_of<'b>(ctx: &'b mut EffectContext<'_>) -> EngineSink<'b> {
    ctx.sink.reborrow()
}

fn options_of(how: &CastHow) -> CastOptions {
    CastOptions {
        random: if how.random == Some(true) {
            Some(true)
        } else {
            None
        },
        target_enemies: if how.target_enemies == Some(true) {
            Some(true)
        } else {
            None
        },
        friends_only: if how.friends_only == Some(true) {
            Some(true)
        } else {
            None
        },
        afterward: how.afterward,
        aim_at: how.aim_at.clone(),
        modes: how.modes.clone(),
        ..CastOptions::default()
    }
}

/// `cast`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct CastArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<TargetSpec>,
    #[serde(flatten)]
    pub how: CastHow,
}

/// E12, R453: cast an existing card (default first chosen) for the controller (R70); its owner keeps it.
pub fn cast(args: CastArgs) -> Effect {
    Effect::new("cast", move |ctx| {
        let spec = args.target.clone().unwrap_or(TargetSpec::Chosen { index: None });
        let Some(mut card) = instance_of(ctx, &spec) else {
            return;
        };
        if !CASTABLE_ZONES.contains(&card.zone.z()) {
            return;
        }
        if !may_cast_now(ctx.sink.state, ctx.controller) {
            return;
        }
        let controller = ctx.controller;
        // R1180005: an illegal aim casts nothing.
        if args.how.aim_only == Some(true)
            && !aim_is_legal(ctx.sink.state, controller, &card, args.how.aim_at.as_deref())
        {
            return;
        }
        if let Some(live) = find_instance_mut(ctx.sink.state, &card.id) {
            live.controller = controller;
        }
        card.controller = controller;
        let options = options_of(&args.how);
        cast_card(&mut sink_of(ctx), &card, options);
    })
}

/// R1180005: is `aimed` a legal first pick for `caster` now (R81, R90).
fn aim_is_legal(
    state: &crate::state::GameState,
    caster: PlayerId,
    card: &crate::state::CardInstance,
    aimed: Option<&str>,
) -> bool {
    let Some(aimed) = aimed else {
        return false;
    };
    let face = crate::subsystems::copied_text::text_face_of(state, card);
    let decls =
        crate::play_choices::active_target_decls(&crate::play_choices::declared_targets(state, &face), &[]);
    let Some(first) = decls.first() else {
        return false;
    };
    crate::play_choices::legal_selections_for(state, caster, &face, first)
        .iter()
        .any(|option| crate::targeted::aims_at_pick(option, aimed))
}

/// `castEach`'s set: card ids, read once.
pub type CastEachCards = Arc<dyn Fn(&mut EffectContext<'_>) -> Vec<String> + Send + Sync>;

/// `castEach`'s argument.
#[derive(Clone)]
pub struct CastEachArgs {
    pub cards: CastEachCards,
    pub how: CastHow,
}

/// E12, R453: `cast` each card of a set read once (`forEachCard`, R113), passing one gone by its turn
/// (Classic #56).
pub fn cast_each(args: CastEachArgs) -> Effect {
    let how = args.how.clone();
    for_each_card(ForEachCardArgs {
        cards: args.cards.clone(),
        each: Arc::new(move |instance_id: &str| {
            cast(CastArgs {
                target: Some(TargetSpec::Instance {
                    instance_id: instance_id.to_string(),
                }),
                how: how.clone(),
            })
        }),
    })
}

/// What `castNew` casts.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct CastDef {
    pub def_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant: Option<bool>,
}

/// `castNew`'s `def`: an id, a `CastDef`, or a Rust-only context read (#7), `None` casting nothing.
#[derive(Clone, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(untagged)]
pub enum CastNewDef {
    Id(String),
    Def(CastDef),
    #[serde(skip)]
    Read(CastDefReader),
    /// R8973000: a copy of a card, with its numbers (`cast_copy`).
    #[serde(skip)]
    Copy(CopiedCardReader),
}

/// `CastNewDef::Read`'s function.
pub type CastDefReader = Arc<dyn Fn(&mut EffectContext<'_>) -> Option<CastDef> + Send + Sync>;

/// R8973000: a card a cast copies: its definition, its face and the numbers printed on it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct CopiedCard {
    pub def_id: String,
    #[serde(default)]
    pub radiant: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stamped: Option<StampedNumbers>,
}

impl CopiedCard {
    pub fn of(card: &CardInstance) -> CopiedCard {
        CopiedCard {
            def_id: card.def_id.clone(),
            radiant: card.radiant,
            stamped: numbers_of(card),
        }
    }

    pub fn of_play(play: &FaceUpPlay) -> CopiedCard {
        CopiedCard {
            def_id: play.def_id.clone(),
            radiant: play.radiant,
            stamped: play.stamped.clone(),
        }
    }
}

/// `CastNewDef::Copy`'s function.
pub type CopiedCardReader = Arc<dyn Fn(&mut EffectContext<'_>) -> Option<CopiedCard> + Send + Sync>;

impl From<&str> for CastNewDef {
    fn from(def_id: &str) -> CastNewDef {
        CastNewDef::Id(def_id.to_string())
    }
}

impl From<String> for CastNewDef {
    fn from(def_id: String) -> CastNewDef {
        CastNewDef::Id(def_id)
    }
}

impl From<CastDef> for CastNewDef {
    fn from(def: CastDef) -> CastNewDef {
        CastNewDef::Def(def)
    }
}

/// `castNew`'s argument.
#[derive(Clone, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct CastNewArgs {
    pub def: CastNewDef,
    #[serde(default)]
    pub radiant: Option<bool>,
    #[serde(flatten)]
    pub how: CastHow,
}

/// E12, R453: cast a new card (Classic #47) for the running card's controller, or (R7767008) the player
/// `caster` names, into their graveyard (R87); `radiant` is the face if `def` gives none.
pub fn cast_new(args: CastNewArgs) -> Effect {
    Effect::new("castNew", move |ctx| {
        let mut numbers = None;
        let named: Option<CastDef> = match &args.def {
            CastNewDef::Id(def_id) => Some(CastDef {
                def_id: def_id.clone(),
                radiant: None,
            }),
            CastNewDef::Def(def) => Some(def.clone()),
            CastNewDef::Read(read) => read(ctx),
            CastNewDef::Copy(read) => read(ctx).map(|copied| {
                numbers = copied.stamped;
                CastDef {
                    def_id: copied.def_id,
                    radiant: Some(copied.radiant),
                }
            }),
        };
        let Some(def) = named else {
            return;
        };
        let controller = args
            .how
            .caster
            .map_or(ctx.controller, |spec| player_of(ctx, spec));
        if !may_cast_now(ctx.sink.state, controller) {
            return;
        }
        let mut card = new_instance(
            &mut *ctx.sink.state,
            &def.def_id,
            controller,
            Zone::Resolving { player: controller },
        );
        card.radiant = def.radiant.or(args.radiant).unwrap_or(false);
        print_on_copy(ctx.sink.state, &mut card, numbers);
        if let Some(x) = args.how.x {
            card.x = Some(x);
            card.fixed_x = None;
        }
        if let Some(memory) = &args.how.memory {
            card.memory.extend(memory.clone());
        }
        // R1180005, R1875006: an illegal aim casts nothing (Stinkyscape #138).
        if args.how.aim_only == Some(true)
            && !aim_is_legal(ctx.sink.state, controller, &card, args.how.aim_at.as_deref())
        {
            return;
        }
        crate::generators::record_generator(ctx, &card);
        let options = options_of(&args.how);
        cast_card(&mut sink_of(ctx), &card, options);
    })
}

/// R8973000: `cast_new` of a copy of the card `read` names, with the numbers printed on it: a stamped cost is
/// its X (R1848003), asked of no one.
pub fn cast_copy(
    how: CastHow,
    read: impl Fn(&mut EffectContext<'_>) -> Option<CopiedCard> + Send + Sync + 'static,
) -> Effect {
    cast_new(CastNewArgs {
        def: CastNewDef::Copy(Arc::new(read)),
        radiant: None,
        how,
    })
}

/// R3558008: `times` `castNew` effects (Shadiris), each asking and resolving before the next (R113), pausing
/// on its own (R113).
pub fn cast_new_times(args: CastNewArgs, times: i32) -> Vec<Effect> {
    (0..times.max(0)).map(|_| cast_new(args.clone())).collect()
}

/// `helpful_cast`'s argument.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct HelpfulCastArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant: Option<bool>,
}

/// R1844002 (Stinkyscape #147.2): `castNew` of the perfect pool's top card for the caster
/// (`rank_perfect_hand`, own ids out, R387), Radiant with `radiant`; off its main phase, printed data only
/// (§10.7).
pub fn helpful_cast(args: HelpfulCastArgs) -> Effect {
    let radiant = args.radiant == Some(true);
    cast_new(CastNewArgs {
        def: CastNewDef::Read(Arc::new(move |ctx| {
            let self_def_id = ctx
                .live_self()
                .map(|card| card.def_id.clone())
                .or_else(|| ctx.def_id.clone());
            let ranked = rank_perfect_hand(
                ctx.sink.state,
                ctx.controller,
                RankPerfectHandOptions {
                    radiant: Some(radiant),
                    self_def_id,
                },
            );
            ranked.first().map(|top| CastDef {
                def_id: top.def.id.clone(),
                radiant: Some(radiant),
            })
        })),
        radiant: Some(radiant),
        how: CastHow::default(),
    })
}

/// One random cast, drawn as it applies.
fn cast_one_random(asked: CatalogQueryArgs, radiant: bool, how: CastHow) -> Effect {
    Effect::new("castRandom:one", move |ctx| {
        if !may_cast_now(ctx.sink.state, ctx.controller) {
            return;
        }
        // B4.1, R387: never the caster's own definition.
        let own = ctx
            .self_
            .as_ref()
            .map(|card| card.def_id.clone())
            .or_else(|| ctx.def_id.clone());
        let pool = query_whole(&excluding_def_id(Some(&*ctx.sink.state), &asked, own.as_deref()));
        // R3563000: via the run's unique-draw tally.
        let Some(def) = pick_generated_unique(&mut *ctx.sink.rng, &pool, None, &mut ctx.draw_tally) else {
            return;
        };
        let def_id = def.id.clone();
        let chaos = def.tags.contains(&CHAOS_TAG);
        cast_generated(ctx, &def_id, chaos, radiant, &how);
    })
}

/// R3570003 (S+ #142 entry 4): a random pick, a Spell cast as `castRandom`'s (R452), a permanent summoned
/// without Cry (R1); picked as `cast_one_random` (R387, R3563000), a permanent finding no zone lands nowhere
/// (R64).
pub fn summon_or_cast_one_random(asked: CatalogQueryArgs) -> Effect {
    Effect::new("summonOrCastRandom:one", move |ctx| {
        if !may_cast_now(ctx.sink.state, ctx.controller) {
            return;
        }
        let own = ctx
            .self_
            .as_ref()
            .map(|card| card.def_id.clone())
            .or_else(|| ctx.def_id.clone());
        let pool = query_whole(&excluding_def_id(Some(&*ctx.sink.state), &asked, own.as_deref()));
        let Some(def) = pick_generated_unique(&mut *ctx.sink.rng, &pool, None, &mut ctx.draw_tally) else {
            return;
        };
        let def_id = def.id.clone();
        if def.type_ == CardType::Spell {
            let chaos = def.tags.contains(&CHAOS_TAG);
            cast_generated(ctx, &def_id, chaos, false, &CastHow::default());
            return;
        }
        let summon = crate::effects::summon::summon(SummonArgs {
            def_id: Some(def_id),
            ..SummonArgs::default()
        });
        (summon.apply)(ctx);
    })
}

/// R7769023: `def_id` cast for the controller at random (R452), as a random pick is (`cast_generated`).
pub(crate) fn cast_generated_at_random(ctx: &mut EffectContext<'_>, def_id: &str) {
    let chaos = crate::catalog::find_def(Some(&*ctx.sink.state), def_id)
        .is_some_and(|def| def.tags.contains(&CHAOS_TAG));
    cast_generated(ctx, def_id, chaos, false, &CastHow::default());
}

/// A random pick cast for the controller (R452), a real generated card (R60) §10.5 graveyards.
fn cast_generated(ctx: &mut EffectContext<'_>, def_id: &str, chaos: bool, radiant: bool, how: &CastHow) {
    let controller = ctx.controller;
    let mut card = new_instance(
        &mut *ctx.sink.state,
        def_id,
        controller,
        Zone::Resolving { player: controller },
    );
    card.radiant = radiant;
    crate::generators::record_generator(ctx, &card);
    // R28: one level deeper in the chain (Classic+ #47), counting against CALL_TO_CHAOS_CHAIN_CAP.
    if chaos {
        let depth = chaos_chain_of(ctx.self_.as_ref()) + 1;
        card.memory.insert(CHAOS_CHAIN_KEY.to_string(), json!(depth));
    }
    let options = CastOptions {
        random: Some(true),
        ..options_of(how)
    };
    cast_card(&mut sink_of(ctx), &card, options);
}

/// `castRandom`'s `query`: fixed (boxed: far larger) or a Rust-only context read.
#[derive(Clone, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(untagged)]
pub enum CastRandomQuery {
    Fixed(Box<CatalogQueryArgs>),
    #[serde(skip)]
    Read(Arc<dyn Fn(&mut EffectContext<'_>) -> CatalogQueryArgs + Send + Sync>),
}

impl From<CatalogQueryArgs> for CastRandomQuery {
    fn from(query: CatalogQueryArgs) -> CastRandomQuery {
        CastRandomQuery::Fixed(Box::new(query))
    }
}

/// `castRandom`'s `count`: fixed, or a Rust-only context read.
#[derive(Clone, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(untagged)]
pub enum CastRandomCount {
    Fixed(i32),
    #[serde(skip)]
    Read(Arc<dyn Fn(&mut EffectContext<'_>) -> i32 + Send + Sync>),
}

impl From<i32> for CastRandomCount {
    fn from(count: i32) -> CastRandomCount {
        CastRandomCount::Fixed(count)
    }
}

/// `castRandom`'s argument.
#[derive(Clone, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct CastRandomArgs {
    pub query: CastRandomQuery,
    #[serde(default)]
    pub count: Option<CastRandomCount>,
    #[serde(default)]
    pub radiant: Option<bool>,
    #[serde(default)]
    pub target_enemies: Option<bool>,
    #[serde(default)]
    pub afterward: Option<CastAfterward>,
}

/// E12, R452: cast `count` random cards of §5.1's `query` (no tokens unless asked, never its own definition),
/// X its caster's mana (R453), owned by the caster (R87); a list read once (Classic+ #47), so a paused one
/// resumes.
pub fn cast_random(args: CastRandomArgs) -> Effect {
    cast_random_with(args, None)
}

/// R1862004: each cast aimed at `aim_at` where legal, else random (R946; Stinkyscape #141).
pub fn cast_random_at(args: CastRandomArgs, aim_at: String) -> Effect {
    cast_random_with(args, Some(aim_at))
}

fn cast_random_with(args: CastRandomArgs, aim_at: Option<String>) -> Effect {
    lazy_part("castRandom", move |ctx, memo| {
        let count = match memo.as_ref().and_then(Value::as_i64) {
            Some(remembered) => remembered as i32,
            None => {
                let asked = match &args.count {
                    Some(CastRandomCount::Read(read)) => read(ctx),
                    Some(CastRandomCount::Fixed(count)) => *count,
                    None => 1,
                };
                asked.max(0)
            }
        };
        let asked = match &args.query {
            CastRandomQuery::Read(read) => read(ctx),
            CastRandomQuery::Fixed(query) => (**query).clone(),
        };
        let how = CastHow {
            random: None,
            target_enemies: args.target_enemies,
            afterward: args.afterward,
            aim_at: aim_at.clone(),
            aim_only: None,
            friends_only: None,
            caster: None,
            modes: None,
            x: None,
            memory: None,
        };
        let radiant = args.radiant == Some(true);
        EffectPart {
            effects: (0..count)
                .map(|_| cast_one_random(asked.clone(), radiant, how.clone()))
                .collect(),
            memo: Some(json!(count)),
        }
    })
}

// Price rules on a player (E15, E39, R455)

/// How long a price rule lasts: to its play, this turn, the named player's next turn (R48), or the game.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum CostRuleSpan {
    Used,
    ThisTurn,
    TheirNextTurn,
    Never,
}

fn expiry_of(ctx: &EffectContext<'_>, span: CostRuleSpan, player: PlayerId) -> ModifierExpiry {
    match span {
        CostRuleSpan::Used => ModifierExpiry::Used,
        CostRuleSpan::ThisTurn => ModifierExpiry::ThisTurn {
            turn: ctx.sink.state.turn,
        },
        CostRuleSpan::TheirNextTurn => ModifierExpiry::NextTurnOf {
            player,
            from_turn: ctx.sink.state.turn,
        },
        CostRuleSpan::Never => ModifierExpiry::Never,
    }
}

/// `addCostRule`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct AddCostRuleArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
    pub rule: CostRule,
    pub lasts: CostRuleSpan,
}

/// E15, R455: a price rule on a player's cards (Classic #2); one until used goes with its play, not a cast
/// (R70).
pub fn add_cost_rule(args: AddCostRuleArgs) -> Effect {
    Effect::new("addCostRule", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        let expiry = expiry_of(ctx, args.lasts, player);
        add_modifier(
            ctx,
            player,
            expiry,
            ModifierKind::CostRule {
                rule: args.rule.clone(),
            },
        );
    })
}

/// `enchantNextSpell`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct EnchantNextSpellArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
    pub enchantment: Enchantment,
}

/// E39, R455 (Classic+ #14): the next Spell played gets the enchantment (§10.5 step 4), whenever it comes.
pub fn enchant_next_spell(args: EnchantNextSpellArgs) -> Effect {
    Effect::new("enchantNextSpell", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        add_modifier(
            ctx,
            player,
            ModifierExpiry::Used,
            ModifierKind::EnchantNextSpell {
                enchantment: args.enchantment.clone(),
            },
        );
    })
}
