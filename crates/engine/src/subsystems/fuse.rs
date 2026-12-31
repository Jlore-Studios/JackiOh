//! Fuse and Craft a Card (SPEC §6.3 Fuse, R77): the transient definition two or three cards make (#85, #99).
//!
//! A definition (both faces fuse, so Make Radiant works, §5.2) in `state.transient_defs`, JSON match state
//! (§10.1). Its scripts are composed from the ingredients' (SURFACE §3, §6.6), and R179's id names the
//! ingredients, so a replay runs the same scripts (§9.3).
//!
//! R77 keeps a field ingredient's instance but for its def id, buffs and keywords. R468–R470 (B5 E23): digest
//! ids past `FUSED_ID_CAP`, Radiant-face ingredients (`*`), a kept hand/library card (`into`).

use std::sync::Arc;

use indexmap::{IndexMap, IndexSet};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::config::{
    CRAFTED_CARD_COST, FUSE_COST_CAP, FUSE_MIN_INGREDIENTS, FUSED_CARDS_CAP, FUSED_ID_CAP, FUSED_NAME_PREFIX,
    TRIGGER_EXTRA_NONE,
};
use crate::giga::Size;
use crate::script::{
    ActivationDecl, AttackMod, AttackModArgs, AttackModHook, AuraEntry, AuraHook, CardScripts,
    ConditionContext, ConditionHook, EchoXHook, Effect, EffectApply, EffectContext, EffectPart, EngineSink,
    FlagOrCount, Hook, HookArgs, ModeAllowedHook, PlagueMultiplierHook, PlayAllowedHook, PreviewHook,
    QuestBook, Script, SetStat, SetStatHook, SpellDamageAura, SpellEchoAura, StatMod, StaticFlags,
    TargetCheck, TributeWhenHook, TriggerDef, TriggerExtraHook, TriggerRun, TriggerWhen, TuneMultiplier,
    WouldAllureHook, WouldCounterHook, attack_mod_hook, aura_hook, condition_hook, hook, mode_allowed_hook,
    play_allowed_hook, read_hook, target_check, would_allure_hook, would_counter_hook,
};
use crate::state::{CardInstance, GameState, Grant, find_instance, find_instance_mut, new_instance};
use crate::wire::{
    ActivationSource, AttackHealth, CardCost, CardDef, CardFace, CardType, FusedIngredient, GameEvent,
    Keyword, KeywordKind, PlayerId, PrintedRarity, Rarity, Selection, SetName, Tag, TargetDecl, Zone,
    ZoneName, keyword_key,
};

/// The `Script` key of the step table (`prompts::RESUME_HOOK`).
const RESUME_KEY: &str = "resume";

/// List reads, built for every ingredient at once in the fused card's context (as R196): auras §10.4,
/// `preview` R280, `drawLimit` B5 E3 R457 (lowest holds), `costAura` R455, `graveyardPlay` R454.
const EAGER_KEYS: &[&str] = &[
    "aura",
    "preview",
    "drawLimit",
    "costAura",
    "graveyardPlay",
    "heroGuard",
    "conditionalKeywords",
];

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct FuseArgs {
    /// The ingredients, in order.
    pub ingredients: Vec<CardInstance>,
    /// R77: a field ingredient the result keeps as its instance.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<CardInstance>,
    /// Craft a Card: a fresh card in this player's hand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to_hand: Option<PlayerId>,
    /// R352: the hand card's price: absent `Free` (§8 #99), `Fused` R77's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hand_price: Option<HandPrice>,
    /// R352: a Radiant hand card (radiant Stitching); absent, R77's non-Radiant.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant: Option<bool>,
    /// R470: a hand or library card kept as the result's instance, typed per R77; elsewhere or Immutable
    /// (R23) it refuses; `target` wins.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub into: Option<CardInstance>,
    /// R469: ingredients, by instance id, going in on their Radiant face.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant_ingredients: Option<Vec<String>>,
    /// R9157001: `target` is fused together with the rest: the result keeps its instance, not its identity.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub together: Option<bool>,
    /// R4353003: the kept `target` was made for this fusion, so its being Immutable refuses nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fresh: Option<bool>,
}

/// R352: the two prices a fused hand card can have.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum HandPrice {
    Free,
    Fused,
}

// The fused definition (R77).

/// R77's unions: one per distinct keyword (R102), except kinds summing across sources
/// (`tuning::sums_across_sources`), added at the first one's place (R5359002).
fn union_keywords(keywords: &[Keyword]) -> Vec<Keyword> {
    let mut seen: IndexSet<String> = IndexSet::new();
    let mut out: Vec<Keyword> = Vec::new();
    for keyword in keywords {
        let kind = keyword.kind();
        if crate::tuning::sums_across_sources(kind)
            && let Some(n) = keyword.n()
        {
            match out.iter().position(|held| held.kind() == kind) {
                Some(at) => out[at] = Keyword::of_kind(kind, out[at].n().unwrap_or(0) + n),
                None => out.push(keyword.clone()),
            }
            continue;
        }
        if seen.insert(keyword_key(keyword)) {
            out.push(keyword.clone());
        }
    }
    out
}

/// R9157001: every ingredient's tags (R102) and `Token`.
fn union_tags(defs: &[CardDef]) -> Vec<Tag> {
    let mut seen: IndexSet<Tag> = IndexSet::new();
    for def in defs {
        seen.extend(def.tags.iter().filter(|tag| **tag != Tag::Token));
    }
    seen.insert(Tag::Token);
    seen.into_iter().collect()
}

/// R9157001: "Fused Felinor", the first ingredient's first tag all share, else the type ("Fused Unit").
fn fused_name(defs: &[CardDef], type_: CardType) -> String {
    let shared = defs.first().and_then(|first| {
        first
            .tags
            .iter()
            .find(|tag| **tag != Tag::Token && defs.iter().all(|def| def.tags.contains(tag)))
    });
    let of = shared.map_or(type_.as_str(), |tag| tag.as_str());
    format!("{FUSED_NAME_PREFIX}{of}")
}

/// R279, R102: every ingredient's referenced cards, as each face prints both texts; `None` when none names
/// any.
fn union_refs(defs: &[CardDef]) -> Option<Vec<String>> {
    let mut seen: IndexSet<String> = IndexSet::new();
    for def in defs {
        for reference in def.refs.iter().flatten() {
            seen.insert(reference.clone());
        }
    }
    if seen.is_empty() {
        None
    } else {
        Some(seen.into_iter().collect())
    }
}

/// A stat only if some ingredient had it: fused Spells get no 0/0 (§5, `CardFace`); number-only flags
/// (`echoGrant`, `luck`) alike.
fn sum_defined(values: impl IntoIterator<Item = Option<i32>>) -> Option<i32> {
    let defined: Vec<i32> = values.into_iter().flatten().collect();
    if defined.is_empty() {
        None
    } else {
        Some(defined.iter().sum())
    }
}

/// One ingredient's face as its instance wears it: a token's summoned X/X (`stats_override`,
/// `armor_override`) is its printed face (§7, R175, §10.4's layer 1), so a Fuse sums it, the X replacing only
/// that token's Armor.
fn worn_face(state: &GameState, def: &CardDef, card: Option<&CardInstance>, radiant: bool) -> CardFace {
    let face = if radiant { &def.radiant } else { &def.base };
    // R349: a token with no Radiant form doubles its X/X on the Radiant face.
    let stats = card.and_then(|card| {
        let worn = CardInstance {
            radiant,
            ..card.clone()
        };
        crate::layers::worn_stats_override(def, &worn)
    });
    let stats = stats.or_else(|| crate::skirmish::numbers_of(state, &def.id, radiant));
    let armor = card.and_then(|card| card.armor_override);
    let keywords = match armor {
        None => face.keywords.clone(),
        Some(n) => face
            .keywords
            .iter()
            .map(|keyword| {
                if keyword.kind() == KeywordKind::Armor {
                    Keyword::Armor { n }
                } else {
                    keyword.clone()
                }
            })
            .collect(),
    };
    CardFace {
        attack: stats.map_or(face.attack, |stats| Some(stats.attack)),
        health: stats.map_or(face.health, |stats| Some(stats.health)),
        keywords,
        ..face.clone()
    }
}

/// R77: one face: summed stats, united keywords, both texts; R469: a `forced` ingredient's Radiant face goes
/// into both forms.
fn fused_face(
    state: &GameState,
    ingredients: &[CardInstance],
    defs: &[CardDef],
    radiant: bool,
    forced: &[bool],
) -> CardFace {
    let faces: Vec<CardFace> = defs
        .iter()
        .enumerate()
        .map(|(at, def)| {
            let radiant = radiant || forced.get(at) == Some(&true);
            worn_face(state, def, ingredients.get(at), radiant)
        })
        .collect();
    let attack = sum_defined(faces.iter().map(|face| face.attack));
    let health = sum_defined(faces.iter().map(|face| face.health));
    let keywords: Vec<Keyword> = faces
        .iter()
        .flat_map(|face| face.keywords.iter().cloned())
        .collect();
    CardFace {
        type_: None,
        attack,
        health,
        x_stats: None,
        keywords: union_keywords(&keywords),
        text: faces
            .iter()
            .map(|face| face.text.as_str())
            .collect::<Vec<&str>>()
            .join("\n"),
        // ME-GRANT: grants resolve through the fused script's map (R102).
        grants: None,
    }
}

/// R77: the target's type, else the shared one, Field Trap if any (not consumed when it fires); mixed with no
/// target (#99), the first's.
fn fused_type(defs: &[CardDef], target_def: Option<&CardDef>) -> CardType {
    let types: Vec<CardType> = defs.iter().map(|def| def.type_).collect();
    let first = types.first().copied().unwrap_or(CardType::Unit);
    let shared = if types.iter().all(|t| *t == first) {
        Some(first)
    } else {
        None
    };
    let base = target_def.map(|def| def.type_).or(shared).unwrap_or(first);
    if crate::catalog::TRAP_TYPES.contains(&base) && types.contains(&CardType::FieldTrap) {
        return CardType::FieldTrap;
    }
    base
}

/// R77: "min(sum of the printed costs per R65, 5)" (R10343000), `printed_cost` being R65's reading.
fn fused_cost(state: &GameState, ingredients: &[CardInstance]) -> i32 {
    let sum: i32 = ingredients
        .iter()
        .map(|card| crate::mana::printed_cost(state, card))
        .sum();
    sum.min(crate::catalog::standard_cost_cap(FUSE_COST_CAP))
}

/// The rarest ingredient's rarity, a token's being its printed one; Common for tokens with none.
fn rarest_of(defs: &[CardDef]) -> PrintedRarity {
    defs.iter()
        .filter_map(|def| def.rarity.as_str().parse().ok().or(def.printed_rarity))
        .max()
        .unwrap_or(PrintedRarity::Common)
}

/// The id a transient def gets (R102, R179): `t-<n>:<a>+<b>`, n the count of transient defs, so the same
/// actions mint the same id (§9.3); a fused ingredient in parentheses (R179).
///
/// Naming the ingredients keeps the scripts right: one server process runs every match (§9.2), folding logs
/// to rebuild them (§9.3). R469: a Radiant-face ingredient takes `*`. R468: past `FUSED_ID_CAP`,
/// `t-<n>:#<digest>`, the list on `CardDef.ingredients`. R9157000: the kept one takes `!`, which
/// `catalog::identity_of` reads, a digest ending `!<identity>`.
fn next_transient_id(state: &GameState, specs: &[FusedIngredient]) -> String {
    let taken = |n: usize| {
        let bare = format!("t-{n}");
        let headed = format!("t-{n}:");
        state
            .transient_defs
            .keys()
            .any(|id| *id == bare || id.starts_with(&headed))
    };
    let mut n = state.transient_defs.len() + 1;
    while taken(n) {
        n += 1;
    }
    let body = specs
        .iter()
        .map(ingredient_name)
        .collect::<Vec<String>>()
        .join("+");
    if body.encode_utf16().count() <= FUSED_ID_CAP {
        format!("t-{n}:{body}")
    } else {
        let identity = specs
            .iter()
            .find(|spec| spec.kept == Some(true))
            .map_or_else(String::new, |spec| {
                format!(
                    "{}{}",
                    crate::catalog::KEPT_INGREDIENT_MARK,
                    crate::catalog::identity_of(&spec.def_id)
                )
            });
        format!(
            "t-{n}:{}{}{identity}",
            crate::catalog::FUSED_DIGEST_MARK,
            fused_digest(&body)
        )
    }
}

/// An ingredient as a fused id writes it: parentheses when fused (R179), `*` on its Radiant face (R469), `!`
/// when kept (R9157000).
fn ingredient_name(spec: &FusedIngredient) -> String {
    let mut name = if crate::catalog::fused_head_len(&spec.def_id).is_some() {
        format!("({})", spec.def_id)
    } else {
        spec.def_id.clone()
    };
    if spec.radiant == Some(true) {
        name.push_str(crate::catalog::RADIANT_INGREDIENT_MARK);
    }
    if spec.kept == Some(true) {
        name.push_str(crate::catalog::KEPT_INGREDIENT_MARK);
    }
    name
}

/// R468: a pure 64-bit digest, 16 hex digits over UTF-16 code units (rule 4: no crypto; it names a list, not
/// a secret).
pub fn fused_digest(text: &str) -> String {
    let units: Vec<u16> = text.encode_utf16().collect();
    let length = units.len() as u32;
    let mut h1: u32 = 0xdead_beef ^ length;
    let mut h2: u32 = 0x41c6_ce57 ^ length;
    for &code in &units {
        h1 = (h1 ^ u32::from(code)).wrapping_mul(2_654_435_761);
        h2 = (h2 ^ u32::from(code)).wrapping_mul(1_597_334_677);
    }
    h1 = (h1 ^ (h1 >> 16)).wrapping_mul(2_246_822_507) ^ (h2 ^ (h2 >> 13)).wrapping_mul(3_266_489_909);
    h2 = (h2 ^ (h2 >> 16)).wrapping_mul(2_246_822_507) ^ (h1 ^ (h1 >> 13)).wrapping_mul(3_266_489_909);
    format!("{h2:08x}{h1:08x}")
}

/// R179: a fused def id's ingredient ids, split at `+` outside parentheses (R387 reads this too), a digest's
/// off its definition (R468); `None` for an id no Fuse minted.
pub fn fused_ingredients(state: &GameState, def_id: &str) -> Option<Vec<String>> {
    let parts: Vec<String> = crate::catalog::fused_id_specs(Some(state), def_id)?
        .into_iter()
        .map(|spec| spec.def_id)
        .collect();
    if parts.len() >= FUSE_MIN_INGREDIENTS {
        Some(parts)
    } else {
        None
    }
}

/// R179, R468, R469: `fused_ingredients` with each ingredient's Radiant mark.
pub fn fused_ingredient_specs(state: &GameState, def_id: &str) -> Option<Vec<FusedIngredient>> {
    let specs = crate::catalog::fused_id_specs(Some(state), def_id)?;
    if specs.len() >= FUSE_MIN_INGREDIENTS {
        Some(specs)
    } else {
        None
    }
}

/// R874000: the cards a definition holds, a fusion's counted through its ingredients (R468). It stops
/// once past `FUSED_CARDS_CAP`, so callers can refuse a count over it.
pub fn fused_card_count(state: &GameState, def_id: &str) -> usize {
    let Some(specs) = crate::catalog::find_def(Some(state), def_id).and_then(|def| def.ingredients.as_ref())
    else {
        return 1;
    };
    let mut count = 0;
    for spec in specs {
        count += fused_card_count(state, &spec.def_id);
        if count > FUSED_CARDS_CAP {
            break;
        }
    }
    count.max(1)
}

/// E36: a fusion's lines of code are its ingredients' sum, absent when none has any.
fn summed_loc(defs: &[CardDef]) -> Option<i32> {
    let counted: Vec<i32> = defs.iter().filter_map(|def| def.loc).collect();
    if counted.is_empty() {
        None
    } else {
        Some(counted.iter().sum())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Keeps {
    /// R9157001: a card made anew.
    Nothing,
    /// R9157001: fused together, as this field card's instance.
    Instance(usize),
    /// R9157000: fused into this card.
    Card(usize),
}

impl Keeps {
    fn index(self) -> Option<usize> {
        match self {
            Keeps::Nothing => None,
            Keeps::Instance(at) | Keeps::Card(at) => Some(at),
        }
    }

    fn card(self) -> Option<usize> {
        match self {
            Keeps::Card(at) => Some(at),
            Keeps::Nothing | Keeps::Instance(_) => None,
        }
    }
}

struct Identity {
    name: String,
    set: SetName,
    tags: Vec<Tag>,
    rarity: Rarity,
    printed_rarity: Option<PrintedRarity>,
    token: bool,
    cost: CardCost,
}

/// R9157000: a kept card's cost is its own, a played X card's the X it paid (R65).
fn kept_cost(state: &GameState, card: &CardInstance, def: &CardDef) -> CardCost {
    if def.cost == CardCost::X && card.zone.z() == ZoneName::Field {
        return CardCost::Fixed(crate::mana::printed_cost(state, card));
    }
    def.cost
}

fn identity_for(
    state: &GameState,
    ingredients: &[CardInstance],
    defs: &[CardDef],
    kept: Option<(&CardInstance, &CardDef)>,
    type_: CardType,
) -> Identity {
    match kept {
        Some((card, kept)) => Identity {
            name: kept.name.clone(),
            set: kept.set,
            tags: kept.tags.clone(),
            rarity: kept.rarity,
            printed_rarity: kept.printed_rarity,
            token: kept.token,
            cost: kept_cost(state, card, kept),
        },
        None => Identity {
            name: fused_name(defs, type_),
            set: defs.first().map_or(SetName::Core, |def| def.set),
            tags: union_tags(defs),
            rarity: Rarity::Token,
            printed_rarity: Some(rarest_of(defs)),
            token: true,
            cost: CardCost::Fixed(fused_cost(state, ingredients)),
        },
    }
}

fn build_def(
    state: &GameState,
    ingredients: &[CardInstance],
    defs: &[CardDef],
    keeps: Keeps,
    forced: &[bool],
    fixed_id: Option<&str>,
) -> CardDef {
    let target_def = keeps.index().and_then(|at| defs.get(at));
    let kept = keeps.card().and_then(|at| ingredients.get(at).zip(defs.get(at)));
    let specs: Vec<FusedIngredient> = defs
        .iter()
        .enumerate()
        .map(|(at, def)| FusedIngredient {
            def_id: def.id.clone(),
            radiant: (forced.get(at) == Some(&true)).then_some(true),
            kept: (keeps.card() == Some(at)).then_some(true),
        })
        .collect();
    let id = match fixed_id {
        Some(id) => id.to_string(),
        None => next_transient_id(state, &specs),
    };
    let refs = union_refs(defs);
    let loc = summed_loc(defs);
    let type_ = fused_type(defs, target_def);
    let identity = identity_for(state, ingredients, defs, kept, type_);
    CardDef {
        // No catalog card, so no pool or Discover reaches it (§5.1); the id keeps `def_by_index` unambiguous.
        index: id.clone(),
        id,
        name: identity.name,
        set: identity.set,
        type_,
        tags: identity.tags,
        rarity: identity.rarity,
        printed_rarity: identity.printed_rarity,
        flavor: None,
        token: identity.token,
        cost: identity.cost,
        refs,
        params: None,
        deals_damage: None,
        spell_damage: None,
        uses_plague: None,
        // R9455000: a kept Resource is one still; a card a Resource was fused into is none.
        resource: kept.and_then(|(_, def)| def.resource),
        loc,
        radiant_fallback: None,
        // R179, R468: to rebuild the scripts from a digest id.
        ingredients: Some(specs),
        craft: None,
        snapshot_of: None,
        look_of: None,
        base: kept_piece_only(
            fused_face(state, ingredients, defs, false, forced),
            target_def.map(|def| &def.base),
        ),
        radiant: kept_piece_only(
            fused_face(state, ingredients, defs, true, forced),
            target_def.map(|def| &def.radiant),
        ),
    }
}

/// R1852001: with a kept card, Starship Piece only from its own face (R77 otherwise).
fn kept_piece_only(mut face: CardFace, kept: Option<&CardFace>) -> CardFace {
    if let Some(kept) = kept
        && !kept
            .keywords
            .iter()
            .any(|keyword| keyword.kind() == KeywordKind::StarshipPiece)
    {
        face.keywords
            .retain(|keyword| keyword.kind() != KeywordKind::StarshipPiece);
    }
    face
}

// What a fused card remembers of its ingredients (private copies).

/// How much of `PART_KEY`'s path the hooks above have used (`PART_DEPTH_KEY`).
fn part_depth(data: &IndexMap<String, Value>) -> usize {
    data.get(crate::work::PART_DEPTH_KEY)
        .and_then(Value::as_u64)
        .and_then(|depth| usize::try_from(depth).ok())
        .unwrap_or(0)
}

// The concatenated scripts (R77).

/// As an `EffectApply`, for the higher-ranked signature.
fn effect_apply(f: impl Fn(&mut EffectContext<'_>) + Send + Sync + 'static) -> EffectApply {
    Arc::new(f)
}

/// As a `TriggerRun`, for the higher-ranked signature.
fn trigger_run(
    f: impl Fn(&mut EffectContext<'_>, &GameEvent) -> Vec<Effect> + Send + Sync + 'static,
) -> TriggerRun {
    Arc::new(f)
}

/// A static kind name, read only by debug output.
fn part_kind(index: usize) -> &'static str {
    const KINDS: [&str; 8] = [
        "fused:part0",
        "fused:part1",
        "fused:part2",
        "fused:part3",
        "fused:part4",
        "fused:part5",
        "fused:part6",
        "fused:part7",
    ];
    KINDS.get(index).copied().unwrap_or("fused:part")
}

/// A second context reborrowed over the same sink, the run's facts copied.
fn derive_context<'b>(ctx: &'b mut EffectContext<'_>) -> EffectContext<'b> {
    let events_from = ctx.events_from;
    let exits_from = ctx.exits_from;
    let chosen_from = ctx.chosen_from;
    let event_stay = ctx.event_stay.clone();
    let summoned = ctx.summoned.clone();
    let draw_tally = ctx.draw_tally.clone();
    let self_resolving = ctx.self_resolving;
    let controller = ctx.controller;
    let self_ = ctx.self_.clone();
    let def_id = ctx.def_id.clone();
    let radiant = ctx.radiant;
    let targets = ctx.targets.clone();
    let modes = ctx.modes.clone();
    let x = ctx.x;
    let embiggened = ctx.embiggened;
    let data = ctx.data.clone();
    let mana_before_play = ctx.mana_before_play;
    EffectContext {
        sink: ctx.sink.reborrow(),
        events_from,
        exits_from,
        chosen_from,
        event_stay,
        summoned,
        draw_tally,
        self_resolving,
        controller,
        self_,
        def_id,
        radiant,
        targets,
        modes,
        x,
        embiggened,
        data,
        mana_before_play,
        // R5432000: events are the running card's, in its context's span.
        #[cfg(feature = "testkit")]
        run_from: None,
        frame_at: None,
    }
}

/// §10.4 layer 5: each ingredient's aura, reading "this" as the fused card at its price (R102,
/// `as_ingredient`): #46 played for 4 stays "paid 4: −5/−5" fused onto a Mana Well. Asked again per unit (a
/// pure read).
fn fused_aura(faces: &[Face]) -> Option<AuraHook> {
    let hooks: Vec<Option<AuraHook>> = faces.iter().map(|face| face.script.aura.clone()).collect();
    if hooks.iter().all(Option::is_none) {
        return None;
    }
    Some(aura_hook(move |args| {
        let mut out = Vec::new();
        for (index, aura) in hooks.iter().enumerate() {
            let Some(aura) = aura else {
                continue;
            };
            let recorded =
                crate::scripts::ingredients_of(args.self_).is_some_and(|records| records.len() > index);
            if !recorded {
                out.extend(aura(args));
                continue;
            }
            let card = Arc::new(crate::scripts::as_ingredient(args.self_, index));
            let mods: Vec<StatMod> = aura(HookArgs {
                state: args.state,
                self_: &card,
                radiant: args.radiant,
            })
            .into_iter()
            .map(|entry| entry.mod_)
            .collect();
            for (at, mod_) in mods.into_iter().enumerate() {
                let aura = aura.clone();
                let card = card.clone();
                let state = args.state;
                let radiant = args.radiant;
                out.push(AuraEntry {
                    applies: Box::new(move |unit: &CardInstance| {
                        aura(HookArgs {
                            state,
                            self_: &card,
                            radiant,
                        })
                        .get(at)
                        .is_some_and(|entry| (entry.applies)(unit))
                    }),
                    mod_,
                });
            }
        }
        out
    }))
}

/// Ingredient `index`'s context (R102): its place on the path (`work::PART_KEY`), named from the top so a
/// question two fusions down returns to its ingredient (`work::PART_DEPTH_KEY`).
fn part_data(data: &IndexMap<String, Value>, index: usize) -> IndexMap<String, Value> {
    let depth = part_depth(data);
    let named = crate::work::part_path_of(data).unwrap_or_default();
    let path: Vec<usize> = if named.get(depth) == Some(&index) {
        named
    } else {
        let mut path: Vec<usize> = named.into_iter().take(depth).collect();
        path.push(index);
        path
    };
    let mut patch = IndexMap::new();
    patch.insert(crate::work::PART_KEY.to_string(), json!(path));
    patch.insert(crate::work::PART_DEPTH_KEY.to_string(), json!(depth + 1));
    patch
}

/// An ingredient text's context: its place, and its price as `embiggened` (R102, `ingredient_paid`; #59 reads
/// it).
fn in_place<'b>(ctx: &'b mut EffectContext<'_>, patch: &IndexMap<String, Value>) -> EffectContext<'b> {
    let path = crate::work::part_path_of(patch).unwrap_or_default();
    let embiggened = match ctx.live_self() {
        None => ctx.embiggened,
        Some(card) => crate::scripts::ingredient_paid(card, &path),
    };
    let mut data = ctx.data.clone();
    for (key, value) in patch {
        data.insert(key.clone(), value.clone());
    }
    let mut inner = derive_context(ctx);
    inner.embiggened = embiggened;
    inner.data = data;
    inner
}

/// An effect applying and building in its ingredient's place (R102).
fn in_ingredient(effect: Effect, patch: IndexMap<String, Value>) -> Effect {
    let patch = Arc::new(patch);
    let apply = effect.apply.clone();
    let apply_patch = patch.clone();
    let run = move |ctx: &mut EffectContext<'_>| {
        // R3563000: draws join the outer tally.
        let tally = {
            let mut inner = in_place(ctx, &apply_patch);
            apply(&mut inner);
            std::mem::take(&mut inner.draw_tally)
        };
        ctx.draw_tally = tally;
    };
    match effect.expand.clone() {
        None => Effect::new(effect.kind, run),
        Some(expand) => Effect::with_expand(effect.kind, run, move |ctx, memo| {
            // R3563000: draws join the outer tally.
            let (built, tally) = {
                let mut inner = in_place(ctx, &patch);
                let built = expand(&mut inner, memo);
                (built, std::mem::take(&mut inner.draw_tally))
            };
            ctx.draw_tally = tally;
            EffectPart {
                effects: built
                    .effects
                    .into_iter()
                    .map(|inner| in_ingredient(inner, (*patch).clone()))
                    .collect(),
                memo: built.memo,
            }
        }),
    }
}

/// One ingredient's list as a part built when reached, in its place (`lazy_part`, R102).
fn ingredient_part(
    index: usize,
    build: impl Fn(&mut EffectContext<'_>) -> Vec<Effect> + Send + Sync + 'static,
) -> Effect {
    crate::resolve::lazy_part(part_kind(index), move |at, _memo| {
        let patch = part_data(&at.data, index);
        // R3563000: draws join the outer tally.
        let (effects, tally) = {
            let mut inner = in_place(at, &patch);
            let effects = build(&mut inner);
            (effects, std::mem::take(&mut inner.draw_tally))
        };
        at.draw_tally = tally;
        // `null`, not absent: an absent memo comes back from JSON as `null`, so the round trip would differ
        // (§9.3).
        EffectPart {
            effects: effects
                .into_iter()
                .map(|effect| in_ingredient(effect, patch.clone()))
                .collect(),
            memo: Some(Value::Null),
        }
    })
}

/// Each ingredient's list in turn, as parts (R102, R113). A continuation names its ingredient
/// (`work::PART_KEY`) and returns to that list alone: one Anguish Amulet's "choose one" is that Amulet's.
fn combined_hook(fns: Vec<Option<Hook>>, step: bool) -> Hook {
    let fns = Arc::new(fns);
    hook(move |ctx| {
        let depth = part_depth(&ctx.data);
        // A `resume` step naming no part (as R43's power prompt) returns once to the first ingredient having
        // it (R43, R102).
        let first = fns.iter().position(Option::is_some);
        let routed: Option<usize> = crate::work::part_path_of(&ctx.data)
            .and_then(|path| path.get(depth).copied())
            .or(if step { first } else { None });
        let indices: Vec<usize> = fns
            .iter()
            .enumerate()
            .filter(|(index, f)| f.is_some() && routed.is_none_or(|routed| routed == *index))
            .map(|(index, _)| index)
            .collect();
        indices
            .into_iter()
            .filter_map(|index| {
                let f = fns.get(index).cloned().flatten()?;
                Some(ingredient_part(index, move |built| f(built)))
            })
            .collect()
    })
}

/// One named target predicate across ingredients (§10.6, R102), each having to admit the candidate. Not a
/// hook: its filter has no instance data to route a part by.
fn combined_checks(checks: Vec<TargetCheck>) -> TargetCheck {
    if checks.len() == 1
        && let Some(only) = checks.first()
    {
        return only.clone();
    }
    target_check(move |args| checks.iter().all(|check| check(args)))
}

/// A hook-valued key: each in turn, so "both Cry and Death lists run" (R77), each built once the one before
/// resolved (`lazy_part`, R102), reading the board it left (#68 after Reno). An `EAGER_KEYS` key runs each at
/// once.
fn combine_hooks(values: Vec<Option<Hook>>, key: &str, parent: &str) -> Option<Hook> {
    if values.iter().all(Option::is_none) {
        return None;
    }
    if EAGER_KEYS.contains(&key) {
        let defined: Vec<Hook> = values.into_iter().flatten().collect();
        if defined.len() == 1 {
            return defined.into_iter().next();
        }
        return Some(hook(move |ctx| {
            let mut out = Vec::new();
            for f in &defined {
                out.extend(f(ctx));
            }
            out
        }));
    }
    Some(combined_hook(values, parent == RESUME_KEY))
}

type ReadListHook<R> = Arc<dyn for<'a> Fn(HookArgs<'a>) -> Vec<R> + Send + Sync>;
type ConditionListHook<R> = Arc<dyn for<'a> Fn(ConditionContext<'a>) -> Vec<R> + Send + Sync>;

/// An `EAGER_KEYS` read: one stays, several become their lists in order.
fn eager_read<R: 'static>(values: Vec<Option<ReadListHook<R>>>) -> Option<ReadListHook<R>> {
    let defined: Vec<ReadListHook<R>> = values.into_iter().flatten().collect();
    match defined.len() {
        0 => None,
        1 => defined.into_iter().next(),
        _ => Some(read_hook(move |args| {
            defined.iter().flat_map(|f| f(args)).collect::<Vec<R>>()
        })),
    }
}

/// R1878001: fused texts lend no Starship Piece; R1852001 keeps only the kept card's, made a grant
/// (`keep_instance`), not an ingredient's at the host's price (Embiggened S #129).
fn without_lent_piece(lend: Option<ReadListHook<Keyword>>) -> Option<ReadListHook<Keyword>> {
    lend.map(|lend| {
        read_hook(move |args| {
            lend(args)
                .into_iter()
                .filter(|keyword| keyword.kind() != KeywordKind::StarshipPiece)
                .collect()
        })
    })
}

/// R1045: the largest of several ingredients' number reads (`revealEcho`, R1864004's `tradesPerTurn`), as
/// Radiant Paranoias add one Echo.
fn largest_read(values: Vec<Option<crate::script::RevealEchoHook>>) -> Option<crate::script::RevealEchoHook> {
    let defined: Vec<crate::script::RevealEchoHook> = values.into_iter().flatten().collect();
    match defined.len() {
        0 => None,
        1 => defined.into_iter().next(),
        _ => Some(Arc::new(move |args| {
            defined.iter().map(|f| f(args)).max().unwrap_or(0)
        })),
    }
}

/// `eager_read` for a read of the condition context (`preview`, R280).
fn eager_condition<R: 'static>(values: Vec<Option<ConditionListHook<R>>>) -> Option<ConditionListHook<R>> {
    let defined: Vec<ConditionListHook<R>> = values.into_iter().flatten().collect();
    match defined.len() {
        0 => None,
        1 => defined.into_iter().next(),
        _ => Some(condition_hook(move |ctx| {
            defined.iter().flat_map(|f| f(ctx)).collect::<Vec<R>>()
        })),
    }
}

/// A list key: the lists in ingredient order.
fn concat<T: Clone>(lists: impl IntoIterator<Item = Vec<T>>) -> Vec<T> {
    lists.into_iter().flatten().collect()
}

/// `resume`: combined even for one ingredient, so a part path (`work::PART_KEY`) counts each nesting level,
/// as `param` walks it (R102); keys in first-seen order.
fn combine_resume(records: &[Script]) -> IndexMap<&'static str, Hook> {
    let mut keys: IndexSet<&'static str> = IndexSet::new();
    for record in records {
        for key in record.resume.keys() {
            keys.insert(*key);
        }
    }
    let mut out = IndexMap::new();
    for key in keys {
        let values = records
            .iter()
            .map(|record| record.resume.get(key).cloned())
            .collect();
        if let Some(combined) = combine_hooks(values, key, RESUME_KEY) {
            out.insert(key, combined);
        }
    }
    out
}

/// `targetChecks`: combined name by name (`combined_checks`).
fn combine_target_checks(records: &[Script]) -> IndexMap<&'static str, TargetCheck> {
    let defined: Vec<&IndexMap<&'static str, TargetCheck>> = records
        .iter()
        .map(|record| &record.target_checks)
        .filter(|table| !table.is_empty())
        .collect();
    match defined.len() {
        0 => IndexMap::new(),
        1 => defined[0].clone(),
        _ => {
            let mut keys: IndexSet<&'static str> = IndexSet::new();
            for table in &defined {
                for key in table.keys() {
                    keys.insert(*key);
                }
            }
            let mut out = IndexMap::new();
            for key in keys {
                let checks: Vec<TargetCheck> = defined
                    .iter()
                    .filter_map(|table| table.get(key).cloned())
                    .collect();
                if !checks.is_empty() {
                    out.insert(key, combined_checks(checks));
                }
            }
            out
        }
    }
}

fn any_flag(values: impl IntoIterator<Item = Option<bool>>) -> Option<bool> {
    let defined: Vec<bool> = values.into_iter().flatten().collect();
    if defined.is_empty() {
        None
    } else {
        Some(defined.iter().any(|flag| *flag))
    }
}

/// R2396000: "Whenever this attacks" runs for any attacker, "After this attacks" only for a survivor
/// (R2285001).
fn after_attack_part(record: &Script) -> Option<Hook> {
    let run = record.after_attack.clone()?;
    if record.after_attack_even_if_gone {
        return Some(run);
    }
    Some(hook(move |ctx| {
        if crate::combat::after_attack_of(ctx).is_some_and(|facts| !facts.survived) {
            Vec::new()
        } else {
            run(ctx)
        }
    }))
}

/// The larger: one stricter requirement, not doubled.
fn max_number(values: impl IntoIterator<Item = Option<i32>>) -> Option<i32> {
    values.into_iter().flatten().max()
}

/// R1181002: the least acts (two Mountaintop Gardens: the cheaper).
fn least_number(values: impl IntoIterator<Item = Option<i32>>) -> Option<i32> {
    values.into_iter().flatten().min()
}

/// Amounts a text does (#79's Echo +1, #38's Combo, #84's hero Armor) add up (R102; Twinspell onto Twinspell:
/// Echo +2, R124), a `true` counting one; a quality (`castOnDraw`) is had once. Tribute X too (R5359003).
fn summed_count(values: impl IntoIterator<Item = Option<FlagOrCount>>) -> Option<FlagOrCount> {
    let defined: Vec<FlagOrCount> = values.into_iter().flatten().collect();
    if defined.is_empty() {
        None
    } else {
        Some(FlagOrCount::Count(defined.iter().map(|flag| flag.count()).sum()))
    }
}

/// R1180000 (Meditative+ #9): Spell Damage auras add, reaching the opponent if either does.
fn summed_spell_damage_aura(
    values: impl IntoIterator<Item = Option<SpellDamageAura>>,
) -> Option<SpellDamageAura> {
    let defined: Vec<SpellDamageAura> = values.into_iter().flatten().collect();
    if defined.is_empty() {
        return None;
    }
    Some(SpellDamageAura {
        amount: defined.iter().map(|aura| aura.amount).sum(),
        both: defined.iter().any(|aura| aura.both == Some(true)).then_some(true),
    })
}

/// R3556001 (Stinkyscape+ #62, #63): Spell Echo auras add, reaching the opponent if either does.
fn summed_spell_echo_aura(values: impl IntoIterator<Item = Option<SpellEchoAura>>) -> Option<SpellEchoAura> {
    let defined: Vec<SpellEchoAura> = values.into_iter().flatten().collect();
    if defined.is_empty() {
        return None;
    }
    Some(SpellEchoAura {
        amount: defined.iter().map(|aura| aura.amount).sum(),
        both: defined.iter().any(|aura| aura.both == Some(true)).then_some(true),
    })
}

/// R1160 (ME-TUNEMULT): tune multipliers multiply per direction.
fn multiplied_tune(values: impl IntoIterator<Item = Option<TuneMultiplier>>) -> Option<TuneMultiplier> {
    let defined: Vec<TuneMultiplier> = values.into_iter().flatten().collect();
    if defined.is_empty() {
        return None;
    }
    let product = |read: fn(&TuneMultiplier) -> Option<i32>| {
        let factors: Vec<i32> = defined.iter().filter_map(read).collect();
        if factors.is_empty() {
            None
        } else {
            Some(factors.iter().product())
        }
    };
    Some(TuneMultiplier {
        upgrade: product(|flags| flags.upgrade),
        degrade: product(|flags| flags.degrade),
    })
}

/// `staticFlags`, key by key: flags any-true, numbers the larger, amounts summed (R5359003), lists in order.
fn combine_static_flags(records: &[Script]) -> Option<StaticFlags> {
    let defined: Vec<&StaticFlags> = records
        .iter()
        .filter_map(|record| record.static_flags.as_ref())
        .collect();
    match defined.len() {
        0 => None,
        1 => Some(defined[0].clone()),
        _ => {
            let flags = |read: fn(&StaticFlags) -> Option<bool>| any_flag(defined.iter().map(|f| read(f)));
            let numbers = |read: fn(&StaticFlags) -> Option<i32>| max_number(defined.iter().map(|f| read(f)));
            let tagged: Vec<Vec<Tag>> = defined
                .iter()
                .filter_map(|f| f.radiant_plays_tagged.clone())
                .collect();
            Some(StaticFlags {
                cast_on_draw: flags(|f| f.cast_on_draw),
                // R5865010.
                cast_on_discard: flags(|f| f.cast_on_discard),
                discard_cast_rolls_modes: flags(|f| f.discard_cast_rolls_modes),
                // R7767000.
                unplayable: flags(|f| f.unplayable),
                // R7767009: each fused text grows the card.
                hand_growth: defined.iter().filter_map(|f| f.hand_growth).reduce(|a, b| {
                    crate::wire::AttackHealth {
                        attack: a.attack + b.attack,
                        health: a.health + b.health,
                    }
                }),
                // R8906000.
                hand_growth_printed: flags(|f| f.hand_growth_printed),
                exiles_costing_at_most: numbers(|f| f.exiles_costing_at_most),
                quickdraw: flags(|f| f.quickdraw),
                pays_credits: flags(|f| f.pays_credits),
                infinite_reserves: flags(|f| f.infinite_reserves),
                warhero_draws: flags(|f| f.warhero_draws),
                never_defense: flags(|f| f.never_defense),
                echo: numbers(|f| f.echo),
                echo_grant: sum_defined(defined.iter().map(|f| f.echo_grant)),
                quickstriker: summed_count(defined.iter().map(|f| f.quickstriker)),
                gifted_program: numbers(|f| f.gifted_program),
                // R5359003: Tribute X sums.
                tribute: sum_defined(defined.iter().map(|f| f.tribute)),
                tribute_worth: numbers(|f| f.tribute_worth),
                tributed_like_a_unit: flags(|f| f.tributed_like_a_unit),
                tribute_enemies: flags(|f| f.tribute_enemies),
                tribute_backrow: flags(|f| f.tribute_backrow),
                enemy_tribute_hands_over: flags(|f| f.enemy_tribute_hands_over),
                summon_for_opponent: flags(|f| f.summon_for_opponent),
                // R5238002.
                plays_on_either_side: flags(|f| f.plays_on_either_side),
                anti_oneshot: flags(|f| f.anti_oneshot),
                hero_armor: summed_count(defined.iter().map(|f| f.hero_armor)),
                counts_plays: flags(|f| f.counts_plays),
                reads_play_discounts: flags(|f| f.reads_play_discounts),
                reads_played_costs: flags(|f| f.reads_played_costs),
                reads_play_before: flags(|f| f.reads_play_before),
                return_keeps_price: flags(|f| f.return_keeps_price),
                carrier: flags(|f| f.carrier),
                fuses_carried: flags(|f| f.fuses_carried),
                radiant_plays_tagged: match tagged.len() {
                    0 => None,
                    _ => Some(concat(tagged)),
                },
                copies_last_spell: flags(|f| f.copies_last_spell),
                copy_fallback: defined.iter().find_map(|f| f.copy_fallback.clone()),
                judges_plays: flags(|f| f.judges_plays),
                hears_emotes: flags(|f| f.hears_emotes),
                exiles_on_damage: flags(|f| f.exiles_on_damage),
                tune_multiplier: multiplied_tune(defined.iter().map(|f| f.tune_multiplier)),
                cant_be_attacked: flags(|f| f.cant_be_attacked),
                attacked_only_from_lane: flags(|f| f.attacked_only_from_lane),
                cant_attack_or_be_attacked: flags(|f| f.cant_attack_or_be_attacked),
                // R4591002: the lowest attack-count limit holds.
                opponent_attack_limit: least_number(defined.iter().map(|f| f.opponent_attack_limit)),
                immune_to_tribal_hate: flags(|f| f.immune_to_tribal_hate),
                // R5237009: all, in order.
                harm_ignores_tags: {
                    let ignored: Vec<Tag> = defined
                        .iter()
                        .filter_map(|f| f.harm_ignores_tags.clone())
                        .flatten()
                        .collect();
                    if ignored.is_empty() { None } else { Some(ignored) }
                },
                // R5237010: the first's, as the first Dormant.
                immune_to_tag: defined.iter().find_map(|f| f.immune_to_tag),
                // R5237011: `All` over `Helpful`.
                log2_utility: defined
                    .iter()
                    .filter_map(|f| f.log2_utility)
                    .min_by_key(|mode| *mode != crate::script::Log2Utility::All),
                never_berserk: flags(|f| f.never_berserk),
                heal_to_damage: flags(|f| f.heal_to_damage),
                random_targets: flags(|f| f.random_targets),
                random_opponent_spell_targets: flags(|f| f.random_opponent_spell_targets),
                face_down_indestructible: flags(|f| f.face_down_indestructible),
                attack_from_hand: flags(|f| f.attack_from_hand),
                bounce_attacker: flags(|f| f.bounce_attacker),
                attack_joiners: flags(|f| f.attack_joiners),
                stack_base: flags(|f| f.stack_base),
                // R4665000: never stacking on a target.
                stacks_on_target: None,
                stack_base_buffs: numbers(|f| f.stack_base_buffs),
                end_of_each_turn: flags(|f| f.end_of_each_turn),
                stack_base_damage: numbers(|f| f.stack_base_damage),
                stacked_attacked_burn: numbers(|f| f.stacked_attacked_burn),
                // R7770005: the first's lanes.
                plays_in_lanes: defined.iter().find_map(|f| f.plays_in_lanes.clone()),
                tribute_cheap: numbers(|f| f.tribute_cheap),
                lane_multiplier: numbers(|f| f.lane_multiplier),
                sweep_lane: numbers(|f| f.sweep_lane),
                sweep_adjacent: numbers(|f| f.sweep_adjacent),
                credit_line: numbers(|f| f.credit_line),
                credit_instalments: numbers(|f| f.credit_instalments),
                credit_lapses: flags(|f| f.credit_lapses),
                no_natural_mana: flags(|f| f.no_natural_mana),
                mana_per_turn: sum_defined(defined.iter().map(|f| f.mana_per_turn)),
                feng_shui: flags(|f| f.feng_shui),
                luck: sum_defined(defined.iter().map(|f| f.luck)),
                spell_damage_aura: summed_spell_damage_aura(defined.iter().map(|f| f.spell_damage_aura)),
                doubles_healing: flags(|f| f.doubles_healing),
                answers_targeted_spells: flags(|f| f.answers_targeted_spells),
                embiggen_garden: least_number(defined.iter().map(|f| f.embiggen_garden)),
                // R1839000: the first ingredient's Dormant.
                slumber: defined.iter().find_map(|f| f.slumber.clone()),
                // R1852000: still the Dormant Starship's hull.
                starship_hull: any_flag(defined.iter().map(|f| f.starship_hull)),
                // R3539000: still no hand launch.
                no_hand_launch: flags(|f| f.no_hand_launch),
                // R3539004: still a yard.
                starship_yard: flags(|f| f.starship_yard),
                // R9253000.
                launches_starship_at: least_number(defined.iter().map(|f| f.launches_starship_at)),
                keeps_piece_gains: numbers(|f| f.keeps_piece_gains),
                immune_to_spell_damage: flags(|f| f.immune_to_spell_damage),
                immune_to_toxic: flags(|f| f.immune_to_toxic),
                destroyed_exiled: flags(|f| f.destroyed_exiled),
                enemy_destroyed_exiled: flags(|f| f.enemy_destroyed_exiled),
                reflects_damage: flags(|f| f.reflects_damage),
                reflects_to_attacker: flags(|f| f.reflects_to_attacker),
                // R1849004: the largest redirect cap.
                own_turn_redirect: defined
                    .iter()
                    .filter_map(|f| f.own_turn_redirect)
                    .max_by_key(|redirect| redirect.cap),
                gauntlet: flags(|f| f.gauntlet),
                units_never_defense: flags(|f| f.units_never_defense),
                reveal_chance: numbers(|f| f.reveal_chance),
                // R4586004: one flag.
                face_down_ward: flags(|f| f.face_down_ward),
                reveals_opponents_hand: flags(|f| f.reveals_opponents_hand),
                pilots_actions: numbers(|f| f.pilots_actions),
                pilots_turn: flags(|f| f.pilots_turn),
                hints_plays: flags(|f| f.hints_plays),
                scouts_plays: flags(|f| f.scouts_plays),
                lends_equip: flags(|f| f.lends_equip),
                burns_on_damage: sum_defined(defined.iter().map(|f| f.burns_on_damage)),
                toxic_on_damage: sum_defined(defined.iter().map(|f| f.toxic_on_damage)),
                damage_burns: flags(|f| f.damage_burns),
                damage_is_toxic: flags(|f| f.damage_is_toxic),
                // R4783001: so two add the Burn once.
                damage_also_burns: flags(|f| f.damage_also_burns),
                // R5239007: the Toxic once.
                damage_also_toxic: flags(|f| f.damage_also_toxic),
                // R5239006: Flashback without its Cry.
                flashback_without_cry: flags(|f| f.flashback_without_cry),
                infinite_mana: flags(|f| f.infinite_mana),
                // Stinkyscape+ E8 (#3558).
                starts_at_bottom: flags(|f| f.starts_at_bottom),
                // Stinkyscape+ E6 (#3550).
                attacks_per_turn: numbers(|f| f.attacks_per_turn),
                attacks_only_across: flags(|f| f.attacks_only_across),
                freezes_damaged: flags(|f| f.freezes_damaged),
                // R7759003.
                counts_subdued: flags(|f| f.counts_subdued),
                counts_launches: flags(|f| f.counts_launches),
                // A fusion drops `castFromDeckWhen` (R3558007), so this says nothing.
                deck_cast_from_hand: None,
                burns_duos_of: None,
                // R9663050.
                counts_hits: flags(|f| f.counts_hits),
                counts_summons: flags(|f| f.counts_summons),
                damage_pool: sum_defined(defined.iter().map(|f| f.damage_pool)),
                counters_ranged: numbers(|f| f.counters_ranged),
                counters_ranged_all: flags(|f| f.counters_ranged_all),
                // Stinkyscape+ S13 (#3560).
                graveyard_price: numbers(|f| f.graveyard_price),
                ignores_taunt: flags(|f| f.ignores_taunt),
                spell_echo_aura: summed_spell_echo_aura(defined.iter().map(|f| f.spell_echo_aura)),
                // R8566009: the extra uses add.
                activate_uses_aura: sum_defined(defined.iter().map(|f| f.activate_uses_aura)),
                // R8566013.
                disenchants_unit_tokens: flags(|f| f.disenchants_unit_tokens),
                // R5236030: rides the fusion.
                endless_evolve: flags(|f| f.endless_evolve),
                // R5482005: "X can be 0" rides the fusion, which R5262002 makes no X card.
                x_can_be_zero: flags(|f| f.x_can_be_zero),
                // R7203032: a fusion's Tribute is its parts' sum (R102).
                tribute_x: None,
                // Vainglorious E4 (#5865): the lowest cap, the sums, the first rarity list.
                hit_cap_percent: least_number(defined.iter().map(|f| f.hit_cap_percent)),
                hero_damage_cut_percent: sum_defined(defined.iter().map(|f| f.hero_damage_cut_percent)),
                hero_health_aura: sum_defined(defined.iter().map(|f| f.hero_health_aura)),
                hero_immune_to_spells: flags(|f| f.hero_immune_to_spells),
                heal_bonus_percent: sum_defined(defined.iter().map(|f| f.heal_bonus_percent)),
                attackable_only_by: defined.iter().find_map(|f| f.attackable_only_by.clone()),
                reads_damage_turns: flags(|f| f.reads_damage_turns),
                chains_enemies: numbers(|f| f.chains_enemies),
                spreads_enemies: numbers(|f| f.spreads_enemies),
                chains_allies: defined.iter().find_map(|f| f.chains_allies),
                delays_attack_damage: flags(|f| f.delays_attack_damage),
                chains_attack_damage: flags(|f| f.chains_attack_damage),
                first_attack_rider: defined.iter().find_map(|f| f.first_attack_rider.clone()),
                crits_freeze: flags(|f| f.crits_freeze),
                affected_by_spell_damage: flags(|f| f.affected_by_spell_damage),
                stands_wide: flags(|f| f.stands_wide),
                cant_be_frozen: flags(|f| f.cant_be_frozen),
                cant_be_exiled: flags(|f| f.cant_be_exiled),
                // R9234000: a death counts by what the card is, not by its ingredients' texts.
                death_name: None,
                tells_death_places: flags(|f| f.tells_death_places),
                weighs_coins: defined.iter().find_map(|f| f.weighs_coins),
                hears_enemy_attacks: flags(|f| f.hears_enemy_attacks),

                mighty: defined.iter().find_map(|f| f.mighty.clone()),
                // R7769000: bonuses add, as heal bonuses do; R7769003: the first shape.
                credit_bonus_percent: sum_defined(defined.iter().map(|f| f.credit_bonus_percent)),
                market_shape: defined.iter().find_map(|f| f.market_shape.clone()),
                // R7772000 to R7772002.
                holds_at_half: sum_defined(defined.iter().map(|f| f.holds_at_half)),
                lane_ward: flags(|f| f.lane_ward),
                indestructible_is_immutable: flags(|f| f.indestructible_is_immutable),
                near_attack_armor: sum_defined(defined.iter().map(|f| f.near_attack_armor)),
                // R9663010.
                takes_friendly_damage: numbers(|f| f.takes_friendly_damage),
                gains_past_stat_cap: flags(|f| f.gains_past_stat_cap),
                // R7772005.
                replaces_plays: defined.iter().find_map(|f| f.replaces_plays.clone()),
            })
        }
    }
}

/// `quests`: key by key, in order; `first` the last ingredient's.
fn combine_quests(records: &[Script]) -> Option<QuestBook> {
    let defined: Vec<&QuestBook> = records
        .iter()
        .filter_map(|record| record.quests.as_ref())
        .collect();
    match defined.len() {
        0 => None,
        1 => Some(defined[0].clone()),
        _ => Some(QuestBook {
            first: defined[defined.len() - 1].first.clone(),
            quests: concat(defined.iter().map(|book| book.quests.clone())),
            rewards: concat(defined.iter().map(|book| book.rewards.clone())),
        }),
    }
}

/// The ingredients' scripts (`records` aligned with them) combined one rule per kind of value, so new
/// `Script` hooks combine too: hooks run each in turn (`combine_hooks`), auras at once; lists concatenate;
/// objects combine key by key; flags any-true, numbers the larger, amounts summed (`summed_count`).
///
/// `cost`, `setStat`, `conditionMet`, `tributeWhen`, `plagueMultiplier`, `wouldCounter`, `wouldAllure`,
/// `attackMods`, `echoX`, `cry` and `aura` combine apart (`script_record`); `targetingDiscards` and `recordsPlayAs` ride no
/// fusion, read per ingredient.
fn combine_objects(records: &[Script]) -> Script {
    let hooks = |read: fn(&Script) -> Option<Hook>, key: &str| {
        combine_hooks(records.iter().map(read).collect(), key, "")
    };
    let lists_of_triggers = |read: fn(&Script) -> Vec<TriggerDef>| concat(records.iter().map(read));
    Script {
        cost: None,
        cry: None,
        death: hooks(|s| s.death.clone(), "death"),
        // R8394000: a Death some ingredient's text always has holds always; else while a conditional one does.
        death_when: if records
            .iter()
            .any(|s| s.death.is_some() && s.death_when.is_none())
        {
            None
        } else {
            let holds: Vec<crate::script::HasHook> =
                records.iter().filter_map(|s| s.death_when.clone()).collect();
            (!holds.is_empty())
                .then(|| read_hook(move |args: HookArgs<'_>| holds.iter().any(|hold| hold(args))))
        },
        revealed: hooks(|s| s.revealed.clone(), "revealed"),
        start_of_game: hooks(|s| s.start_of_game.clone(), "startOfGame"),
        enters_hand: hooks(|s| s.enters_hand.clone(), "entersHand"),
        fused_into: hooks(|s| s.fused_into.clone(), "fusedInto"),
        resume: combine_resume(records),
        delayed: hooks(|s| s.delayed.clone(), "delayed"),
        set_stat: None,
        start_of_turn: hooks(|s| s.start_of_turn.clone(), "startOfTurn"),
        end_of_turn: hooks(|s| s.end_of_turn.clone(), "endOfTurn"),
        // ME-GRANT (MD-D13): grant maps merged (R102); keys name their definition, so never collide.
        grants: {
            let mut grants: IndexMap<&'static str, Hook> = IndexMap::new();
            for record in records {
                for (key, hook) in &record.grants {
                    grants.insert(*key, hook.clone());
                }
            }
            grants
        },
        aura: None,
        attack_mods: None,
        triggers: lists_of_triggers(|s| s.triggers.clone()),
        on_play_hook: hooks(|s| s.on_play_hook.clone(), "onPlayHook"),
        hand_triggers: lists_of_triggers(|s| s.hand_triggers.clone()),
        static_flags: combine_static_flags(records),
        targets: concat(records.iter().map(|s| s.targets.clone())),
        modes: concat(records.iter().map(|s| s.modes.clone())),
        mode_allowed: fused_mode_allowed(records),
        play_allowed: fused_play_allowed(records),
        // R865: modes stay secret when any ingredient's did.
        secret_modes: records.iter().any(|s| s.secret_modes),
        secret_option_counts: records.iter().any(|s| s.secret_option_counts),
        // R8688001: each ingredient's cards, so a fused prompt draws them too.
        mode_cards: concat(records.iter().map(|s| s.mode_cards.clone())),
        // R5698000: a fusion rolls no one edition's table of its own.
        chaos_table: None,
        condition_met: None,
        preview: eager_condition(records.iter().map(|s| s.preview.clone()).collect()),
        // R7203050: every ingredient's boards, in order.
        mode_preview: eager_condition(records.iter().map(|s| s.mode_preview.clone()).collect()),
        // R2321000: every ingredient's counts, in order.
        tallies: eager_condition(records.iter().map(|s| s.tallies.clone()).collect()),
        activations: concat(records.iter().map(|s| s.activations.clone())),
        activation_sources: concat(records.iter().map(|s| s.activation_sources.clone())),
        target_checks: combine_target_checks(records),
        cost_aura: eager_read(records.iter().map(|s| s.cost_aura.clone()).collect()),
        graveyard_play: eager_read(records.iter().map(|s| s.graveyard_play.clone()).collect()),
        reveal_echo: largest_read(records.iter().map(|s| s.reveal_echo.clone()).collect()),
        resolves_set_spells: records.iter().any(|s| s.resolves_set_spells),
        targeting_discards: None,
        records_play_as: None,
        draw_limit: eager_read(records.iter().map(|s| s.draw_limit.clone()).collect()),
        discard_guard: eager_read(records.iter().map(|s| s.discard_guard.clone()).collect()),
        replacements: concat(records.iter().map(|s| s.replacements.clone())),
        hero_guard: eager_read(records.iter().map(|s| s.hero_guard.clone()).collect()),
        conditional_keywords: without_lent_piece(eager_read(
            records.iter().map(|s| s.conditional_keywords.clone()).collect(),
        )),
        // R3778000: the first such ingredient's number.
        combat_keywords_follow: records.iter().find_map(|s| s.combat_keywords_follow),
        when_attacks: hooks(|s| s.when_attacks.clone(), "whenAttacks"),
        after_attack: hooks(after_attack_part, "afterAttack"),
        // R2396000: any "Whenever this attacks" runs for a gone attacker (`after_attack_part`).
        after_attack_even_if_gone: records.iter().any(|s| s.after_attack_even_if_gone),
        after_attacked: hooks(|s| s.after_attacked.clone(), "afterAttacked"),
        evolve: hooks(|s| s.evolve.clone(), "evolve"),
        ally_attacked: hooks(|s| s.ally_attacked.clone(), "allyAttacked"),
        ally_attack: hooks(|s| s.ally_attack.clone(), "allyAttack"),
        ally_attacks: hooks(|s| s.ally_attacks.clone(), "allyAttacks"),
        plague_multiplier: None,
        echo_x: None,
        // R3048002: when any ingredient's does.
        echo_keeps_targets: records.iter().any(|s| s.echo_keeps_targets),
        deck_triggers: lists_of_triggers(|s| s.deck_triggers.clone()),
        graveyard_triggers: lists_of_triggers(|s| s.graveyard_triggers.clone()),
        quests: combine_quests(records),
        // R1854000: the stages in order.
        stages: concat(records.iter().map(|s| s.stages.clone())),
        tribute_when: None,
        would_counter: None,
        would_allure: None,
        start_of_opponent_turn: hooks(|s| s.start_of_opponent_turn.clone(), "startOfOpponentTurn"),
        turn_hook_extra: None,
        cry_death_extra: None,
        death_extra: None,
        reborn_extra: None,
        hand_buff_extra: None,
        // R3536001, R3536003, R3542000: dropped, as `tributeWhen` (R403).
        evolves_when: None,
        evolve_extra: None,
        stat_line_when: None,
        // R5237004: sick while any ingredient keeps it so.
        stays_sick: {
            let holds: Vec<crate::script::HasHook> =
                records.iter().filter_map(|s| s.stays_sick.clone()).collect();
            if holds.is_empty() {
                None
            } else {
                Some(read_hook(move |args: HookArgs<'_>| {
                    holds.iter().any(|hold| hold(args))
                }))
            }
        },
        // R1487000, R767000: when any ingredient's did.
        live_face_down: records.iter().any(|s| s.live_face_down),
        preview_private: records.iter().any(|s| s.preview_private),
        // R1850002, R1850005: every exile aura; the first keyword count.
        exile_auras: concat(records.iter().map(|s| s.exile_auras.clone())),
        radiant_at_keywords: records.iter().find_map(|s| s.radiant_at_keywords),
        // R1864004: the most Trades a turn.
        trades_per_turn: largest_read(records.iter().map(|s| s.trades_per_turn.clone()).collect()),
        // R7203031: the largest Trade discount.
        cost_drop_when_traded: records.iter().filter_map(|s| s.cost_drop_when_traded).max(),
        // Stinkyscape+ E8 (#3558): every hand aura (R3558001); the deck-cast hook drops (R3558007).
        hand_aura: eager_read(records.iter().map(|s| s.hand_aura.clone()).collect()),
        cast_from_deck_when: None,
        // R7771006: the ranked texts as one.
        ranks: crate::ranks::combined(records.iter().filter_map(|s| s.ranks)),
    }
}

/// R831008: an option only every ingredient's check allows; a check allows options it does not know
/// (Meditative #98).
fn fused_mode_allowed(records: &[Script]) -> Option<ModeAllowedHook> {
    let checks: Vec<ModeAllowedHook> = records
        .iter()
        .filter_map(|record| record.mode_allowed.clone())
        .collect();
    if checks.is_empty() {
        return None;
    }
    Some(mode_allowed_hook(move |state, player, option| {
        checks.iter().all(|check| check(state, player, option))
    }))
}

/// R1851002: playable only while every play gate holds, needing every pick (R703).
fn fused_play_allowed(records: &[Script]) -> Option<PlayAllowedHook> {
    let gates: Vec<PlayAllowedHook> = records
        .iter()
        .filter_map(|record| record.play_allowed.clone())
        .collect();
    if gates.is_empty() {
        return None;
    }
    Some(play_allowed_hook(move |state, player| {
        gates.iter().all(|gate| gate(state, player))
    }))
}

/// MD-D4, R1120: every ingredient's combat attack modifiers (attacks added, Poisonous or-ed), each with its
/// ingredient as source.
fn fused_attack_mods(faces: &[Face]) -> Option<AttackModHook> {
    let hooks: Vec<Option<AttackModHook>> =
        faces.iter().map(|face| face.script.attack_mods.clone()).collect();
    if hooks.iter().all(Option::is_none) {
        return None;
    }
    Some(attack_mod_hook(move |args| {
        let mut out = AttackMod::default();
        for (index, hook) in hooks.iter().enumerate() {
            let Some(hook) = hook else {
                continue;
            };
            let recorded =
                crate::scripts::ingredients_of(args.self_).is_some_and(|records| records.len() > index);
            if !recorded {
                let got = hook(args);
                out.attack += got.attack;
                out.poisonous = out.poisonous || got.poisonous;
                continue;
            }
            let card = crate::scripts::as_ingredient(args.self_, index);
            let got = hook(AttackModArgs {
                state: args.state,
                self_: &card,
                radiant: args.radiant,
                attacker: args.attacker,
                defender: args.defender,
            });
            out.attack += got.attack;
            out.poisonous = out.poisonous || got.poisonous;
        }
        out
    }))
}

/// One ingredient's script, ready to combine: without `cost` (R77's min(sum, 4) over a Ceaseless Void hook,
/// R65) or the members combined apart: `setStat`, `conditionMet` (R195, R196), `tributeWhen`, `wouldCounter`,
/// `wouldAllure` (R403, R667, R10176000), `plagueMultiplier` (R471), `attackMods` (R1120), `echoX` (R802). Trigger ids and abilities
/// are namespaced so two "turn-end"s stay distinct, each in its place (R102, R384), each ability keeping its
/// printing card (R3291000).
fn script_record(script: &Script, def_id: &str, radiant: bool, index: usize) -> Script {
    let namespaced = |list: &[TriggerDef]| -> Vec<TriggerDef> {
        list.iter()
            .map(|trigger| TriggerDef {
                id: format!("{def_id}:{}", trigger.id),
                run: in_trigger_ingredient(trigger, index),
                when: trigger.when.as_ref().map(|when| in_when_ingredient(when, index)),
                ..trigger.clone()
            })
            .collect()
    };
    Script {
        cost: None,
        set_stat: None,
        condition_met: None,
        tribute_when: None,
        plague_multiplier: None,
        echo_x: None,
        would_counter: None,
        would_allure: None,
        turn_hook_extra: None,
        cry_death_extra: None,
        death_extra: None,
        reborn_extra: None,
        hand_buff_extra: None,
        evolves_when: None,
        evolve_extra: None,
        stat_line_when: None,
        triggers: namespaced(&script.triggers),
        hand_triggers: namespaced(&script.hand_triggers),
        deck_triggers: namespaced(&script.deck_triggers),
        graveyard_triggers: namespaced(&script.graveyard_triggers),
        activations: script
            .activations
            .iter()
            .map(|decl| in_activation_ingredient(decl, index))
            .collect(),
        activation_sources: activation_sources_of(script, def_id, radiant),
        preview: script
            .preview
            .clone()
            .map(|preview| in_preview_ingredient(preview, index)),
        ..script.clone()
    }
}

/// R3291000: the card printing each ability: a fused ingredient's own sources, else this one on its form.
fn activation_sources_of(script: &Script, def_id: &str, radiant: bool) -> Vec<ActivationSource> {
    if script.activation_sources.len() == script.activations.len() {
        return script.activation_sources.clone();
    }
    let own = ActivationSource {
        def_id: def_id.to_string(),
        radiant: radiant.then_some(true),
    };
    vec![own; script.activations.len()]
}

/// R280, R2476000: a `preview` reads the card as its ingredient's text (`as_ingredient_text`, R102): two
/// crafted Carnivorous Cubes show two meals.
fn in_preview_ingredient(preview: PreviewHook, index: usize) -> PreviewHook {
    condition_hook(move |ctx| {
        let card = as_ingredient_text(ctx.self_, index);
        preview(ConditionContext {
            state: ctx.state,
            self_: &card,
            controller: ctx.controller,
            radiant: ctx.radiant,
            zone: ctx.zone,
            your_turn: ctx.your_turn,
        })
    })
}

/// R102, R384: an Activate ability in its ingredient's place; `canActivate` and `has` read the card as its
/// text (`as_ingredient_text`).
fn in_activation_ingredient(decl: &ActivationDecl, index: usize) -> ActivationDecl {
    let run = decl.run.clone();
    let can_activate: Option<ConditionHook> = decl.can_activate.clone().map(|can_activate| {
        condition_hook(move |ctx| {
            let card = as_ingredient_text(ctx.self_, index);
            can_activate(ConditionContext {
                state: ctx.state,
                self_: &card,
                controller: ctx.controller,
                radiant: ctx.radiant,
                zone: ctx.zone,
                your_turn: ctx.your_turn,
            })
        })
    });
    let has = decl.has.clone().map(|has| {
        read_hook(move |args| {
            let card = as_ingredient_text(args.self_, index);
            has(HookArgs {
                state: args.state,
                self_: &card,
                radiant: args.radiant,
            })
        })
    });
    ActivationDecl {
        run: hook(move |ctx| {
            let patch = part_data(&ctx.data, index);
            let effects = {
                let mut inner = in_place(ctx, &patch);
                run(&mut inner)
            };
            effects
                .into_iter()
                .map(|effect| in_ingredient(effect, patch.clone()))
                .collect()
        }),
        can_activate,
        has,
        ..decl.clone()
    }
}

/// R102: the card as ingredient `index`'s text reads it: at its price, with its own memory
/// (`memory_of_part`).
pub(crate) fn as_ingredient_text(instance: &CardInstance, index: usize) -> CardInstance {
    let mut card = crate::scripts::as_ingredient(instance, index);
    card.memory = crate::work::memory_of_part(&card.memory, index);
    card
}

/// R9157000: a kept card's cost hook, reading the card as its own text does.
fn in_cost_ingredient(
    cost: Option<&crate::script::CostHook>,
    index: usize,
) -> Option<crate::script::CostHook> {
    let cost = cost?.clone();
    Some(crate::script::cost_hook(move |args| {
        let instance = as_ingredient_text(args.instance, index);
        cost(crate::script::CostArgs {
            state: args.state,
            instance: &instance,
        })
    }))
}

/// A trigger's list, built and applied in its ingredient's place (R102).
fn in_trigger_ingredient(trigger: &TriggerDef, index: usize) -> TriggerRun {
    let run = trigger.run.clone();
    trigger_run(move |ctx, event| {
        let patch = part_data(&ctx.data, index);
        let effects = {
            let mut inner = in_place(ctx, &patch);
            run(&mut inner, event)
        };
        effects
            .into_iter()
            .map(|effect| in_ingredient(effect, patch.clone()))
            .collect()
    })
}

/// R99, R102, R2271000: a trigger's condition in its ingredient's place (traps' dispatch,
/// `run_queued_trigger`).
fn in_when_ingredient(when: &TriggerWhen, index: usize) -> TriggerWhen {
    let when = when.clone();
    Arc::new(move |ctx, event| {
        let patch = part_data(&ctx.data, index);
        let mut inner = in_place(ctx, &patch);
        when(&mut inner, event)
    })
}

/// §10.4 layer 2 (#92): self-set stats sum (R77); a stat one sets is that one's.
fn fused_set_stat(scripts: &[&Script]) -> Option<SetStatHook> {
    let fns: Vec<SetStatHook> = scripts
        .iter()
        .filter_map(|script| script.set_stat.clone())
        .collect();
    match fns.len() {
        0 => None,
        1 => fns.into_iter().next(),
        _ => Some(read_hook(move |args| {
            let mut attack: Option<i32> = None;
            let mut max_health: Option<i32> = None;
            for f in &fns {
                let set = f(args);
                if let Some(value) = set.attack {
                    attack = Some(attack.unwrap_or(0) + value);
                }
                if let Some(value) = set.max_health {
                    max_health = Some(max_health.unwrap_or(0) + value);
                }
            }
            SetStat { attack, max_health }
        })),
    }
}

/// R802: the larger Echo X, each at its ingredient's price (`as_ingredient`, R102).
fn fused_echo_x(scripts: &[&Script]) -> Option<EchoXHook> {
    let hooks: Vec<Option<EchoXHook>> = scripts.iter().map(|script| script.echo_x.clone()).collect();
    if hooks.iter().all(Option::is_none) {
        return None;
    }
    Some(read_hook(move |args| {
        hooks
            .iter()
            .enumerate()
            .fold(0, |largest, (index, echo_x)| match echo_x {
                None => largest,
                Some(echo_x) => {
                    let card = crate::scripts::as_ingredient(args.self_, index);
                    largest.max(echo_x(HookArgs {
                        state: args.state,
                        self_: &card,
                        radiant: args.radiant,
                    }))
                }
            })
    }))
}

/// R471 (Classic #27): each ingredient multiplies Plague Counters placed (two Slimes quadruple), at its price
/// (`as_ingredient`, R102).
fn fused_plague_multiplier(scripts: &[&Script]) -> Option<PlagueMultiplierHook> {
    let hooks: Vec<Option<PlagueMultiplierHook>> = scripts
        .iter()
        .map(|script| script.plague_multiplier.clone())
        .collect();
    if hooks.iter().all(Option::is_none) {
        return None;
    }
    Some(read_hook(move |args| {
        hooks
            .iter()
            .enumerate()
            .fold(1, |product, (index, multiplier)| match multiplier {
                None => product,
                Some(multiplier) => {
                    let card = crate::scripts::as_ingredient(args.self_, index);
                    product
                        * multiplier(HookArgs {
                            state: args.state,
                            self_: &card,
                            radiant: args.radiant,
                        })
                }
            })
    }))
}

/// R820 (Meditative #9, #10): multipliers never stack: the higher extra, each at its price (R102).
fn fused_highest_extra(
    scripts: &[&Script],
    read: fn(&Script) -> Option<TriggerExtraHook>,
) -> Option<TriggerExtraHook> {
    let hooks: Vec<Option<TriggerExtraHook>> = scripts.iter().map(|script| read(script)).collect();
    if hooks.iter().all(Option::is_none) {
        return None;
    }
    Some(read_hook(move |args| {
        hooks
            .iter()
            .enumerate()
            .fold(TRIGGER_EXTRA_NONE, |highest, (index, extra)| match extra {
                None => highest,
                Some(extra) => {
                    let card = crate::scripts::as_ingredient(args.self_, index);
                    highest.max(extra(HookArgs {
                        state: args.state,
                        self_: &card,
                        radiant: args.radiant,
                    }))
                }
            })
    }))
}

/// One ingredient's face script; `radiant` its form (R469), named by `ActivationSource` (R3291000).
#[derive(Clone)]
struct Face {
    def_id: String,
    radiant: bool,
    script: crate::scripts::ScriptRef,
}

/// An effect resolving with one ingredient's own play choices.
fn with_choices(effect: Effect, targets: Vec<Selection>, modes: Vec<String>) -> Effect {
    let apply = effect.apply.clone();
    Effect {
        kind: effect.kind,
        apply: effect_apply(move |ctx| {
            // R3563000: draws join the outer tally.
            let tally = {
                let mut inner = derive_context(ctx);
                inner.targets = targets.clone();
                inner.modes = modes.clone();
                apply(&mut inner);
                std::mem::take(&mut inner.draw_tally)
            };
            ctx.draw_tally = tally;
        }),
        expand: effect.expand,
    }
}

/// R102 concatenates declared targets and modes in order and R90 reads them declaration by declaration, so
/// each ingredient's Cry gets its own slice (else each reads the first slot): modes by mode-declaration
/// counts, targets by R90 over the active declarations (`forModes`) with §10.5 step 1's lengths from `data`
/// (`DECLARATION_SLICES_KEY`), as the board has changed. A Cry with no play measures the board.
///
/// Effects are bound to their slice (`ctx.targets` reads at apply time); each Cry is its own part
/// (`lazy_part`, R102), a pause resuming into the rest of it, then later parts (R113).
fn fused_cry(faces: &[Face]) -> Option<Hook> {
    if !faces.iter().any(|face| face.script.cry.is_some()) {
        return None;
    }
    let faces: Arc<Vec<Face>> = Arc::new(faces.to_vec());
    Some(hook(move |ctx| {
        let mut modes_of: Vec<Vec<String>> = Vec::new();
        let mut mode_at = 0;
        for face in faces.iter() {
            let count = face.script.modes.len();
            modes_of.push(ctx.modes.iter().skip(mode_at).take(count).cloned().collect());
            mode_at += count;
        }
        let decls_of: Vec<Vec<TargetDecl>> = faces
            .iter()
            .enumerate()
            .map(|(index, face)| {
                crate::play_choices::active_target_decls(&face.script.targets, &modes_of[index])
            })
            .collect();
        let decls: Vec<TargetDecl> = decls_of.iter().flatten().cloned().collect();
        let stored = crate::play_choices::stored_declaration_slices(&ctx.data);
        let slices: Vec<Vec<Selection>> = match stored {
            Some(stored) if stored.len() == decls.len() => cut_slices(&ctx.targets, &stored),
            _ => match ctx.live_self().cloned() {
                None => decls.iter().map(|_| Vec::new()).collect(),
                Some(card) => crate::play_choices::selections_per_declaration(
                    ctx.sink.state,
                    ctx.controller,
                    &card,
                    &decls,
                    &ctx.targets,
                ),
            },
        };

        // Built when reached (`lazy_part`, R102); slices fixed now, as step 1 checked.
        let mut decl_at = 0;
        faces
            .iter()
            .enumerate()
            .map(|(index, face)| {
                let count = decls_of.get(index).map_or(0, Vec::len);
                let targets: Vec<Selection> = slices
                    .iter()
                    .skip(decl_at)
                    .take(count)
                    .flatten()
                    .cloned()
                    .collect();
                decl_at += count;
                let cry = face.script.cry.clone();
                let modes = modes_of.get(index).cloned().unwrap_or_default();
                ingredient_part(index, move |at| match &cry {
                    None => Vec::new(),
                    Some(cry) => {
                        // R3563000: draws join the outer tally.
                        let (built, tally) = {
                            let mut inner = derive_context(at);
                            inner.targets = targets.clone();
                            inner.modes = modes.clone();
                            let built = cry(&mut inner);
                            (built, std::mem::take(&mut inner.draw_tally))
                        };
                        at.draw_tally = tally;
                        built
                            .into_iter()
                            .map(|effect| with_choices(effect, targets.clone(), modes.clone()))
                            .collect()
                    }
                })
            })
            .collect()
    }))
}

/// Consecutive slices, the last taking the remainder (R90).
fn cut_slices(selections: &[Selection], lengths: &[usize]) -> Vec<Vec<Selection>> {
    let mut at = 0;
    lengths
        .iter()
        .enumerate()
        .map(|(index, length)| {
            let slice: Vec<Selection> = if index == lengths.len() - 1 {
                selections.iter().skip(at).cloned().collect()
            } else {
                selections.iter().skip(at).take(*length).cloned().collect()
            };
            at += slice.len();
            slice
        })
        .collect()
}

/// R196: glows when any ingredient's condition is exactly `true`, as `conditionActive` counts.
fn fused_condition_met(scripts: &[&Script]) -> Option<ConditionHook> {
    let hooks: Vec<ConditionHook> = scripts
        .iter()
        .filter_map(|script| script.condition_met.clone())
        .collect();
    match hooks.len() {
        0 => None,
        1 => hooks.into_iter().next(),
        _ => Some(condition_hook(move |ctx| hooks.iter().any(|hook| hook(ctx)))),
    }
}

/// R403, R102: any ingredient's that holds.
fn fused_tribute_when(scripts: &[&Script]) -> Option<TributeWhenHook> {
    let hooks: Vec<TributeWhenHook> = scripts
        .iter()
        .filter_map(|script| script.tribute_when.clone())
        .collect();
    if hooks.len() <= 1 {
        return hooks.into_iter().next();
    }
    Some(read_hook(move |args| hooks.iter().any(|hook| hook(args))))
}

/// R667, R102: counters what any ingredient would.
fn fused_would_counter(scripts: &[&Script]) -> Option<WouldCounterHook> {
    let hooks: Vec<WouldCounterHook> = scripts
        .iter()
        .filter_map(|script| script.would_counter.clone())
        .collect();
    if hooks.len() <= 1 {
        return hooks.into_iter().next();
    }
    Some(would_counter_hook(move |args| {
        hooks.iter().any(|hook| hook(args))
    }))
}

/// R10176000, R102: Allures what any ingredient would.
fn fused_would_allure(scripts: &[&Script]) -> Option<WouldAllureHook> {
    let hooks: Vec<WouldAllureHook> = scripts
        .iter()
        .filter_map(|script| script.would_allure.clone())
        .collect();
    if hooks.len() <= 1 {
        return hooks.into_iter().next();
    }
    Some(would_allure_hook(move |args| hooks.iter().any(|hook| hook(args))))
}

/// One form's fused script, each ingredient on that form or its Radiant one (R469), member by member.
fn fused_script(
    state: &GameState,
    specs: &[FusedIngredient],
    radiant: bool,
    seen: &IndexSet<String>,
) -> Script {
    let faces: Vec<Face> = specs
        .iter()
        .map(|spec| {
            let radiant = radiant || spec.radiant == Some(true);
            Face {
                def_id: spec.def_id.clone(),
                radiant,
                script: face_for(state, &spec.def_id, radiant, seen),
            }
        })
        .collect();
    let scripts: Vec<&Script> = faces.iter().map(|face| &*face.script).collect();
    let records: Vec<Script> = faces
        .iter()
        .enumerate()
        .map(|(index, face)| script_record(&face.script, &face.def_id, face.radiant, index))
        .collect();
    let mut combined = combine_objects(&records);
    combined.cost = specs
        .iter()
        .position(|spec| spec.kept == Some(true))
        .and_then(|index| in_cost_ingredient(faces[index].script.cost.as_ref(), index));
    combined.tribute_when = fused_tribute_when(&scripts);
    combined.would_counter = fused_would_counter(&scripts);
    combined.would_allure = fused_would_allure(&scripts);
    combined.set_stat = fused_set_stat(&scripts);
    combined.condition_met = fused_condition_met(&scripts);
    combined.aura = fused_aura(&faces);
    combined.attack_mods = fused_attack_mods(&faces);
    combined.cry = fused_cry(&faces);
    combined.plague_multiplier = fused_plague_multiplier(&scripts);
    combined.echo_x = fused_echo_x(&scripts);
    combined.turn_hook_extra = fused_highest_extra(&scripts, |script| script.turn_hook_extra.clone());
    combined.cry_death_extra = fused_highest_extra(&scripts, |script| script.cry_death_extra.clone());
    combined.death_extra = fused_highest_extra(&scripts, |script| script.death_extra.clone());
    combined.reborn_extra = fused_highest_extra(&scripts, |script| script.reborn_extra.clone());
    combined.hand_buff_extra = fused_highest_extra(&scripts, |script| script.hand_buff_extra.clone());
    combined
}

// Building a fused card's scripts on lookup (SURFACE §6.6).

/// R179, R468: a fused id's ingredients (definition's list, else the id), R77's minimum applied.
fn fused_specs(state: &GameState, def_id: &str) -> Option<Vec<FusedIngredient>> {
    let from_def = state
        .transient_defs
        .get(def_id)
        .and_then(|def| def.ingredients.as_ref())
        .map(|list| {
            list.iter()
                .map(crate::catalog::copy_spec)
                .collect::<Vec<FusedIngredient>>()
        });
    let specs = match from_def {
        Some(specs) => specs,
        None => crate::catalog::fused_id_specs(Some(state), def_id)?,
    };
    if specs.len() >= FUSE_MIN_INGREDIENTS {
        Some(specs)
    } else {
        None
    }
}

/// An ingredient's script on one form; `seen` stops a self-naming id. Only that form: both would cost 2^14
/// per `script_of` on golden seed 68's fourteen-deep Fuse.
fn face_for(
    state: &GameState,
    def_id: &str,
    radiant: bool,
    seen: &IndexSet<String>,
) -> crate::scripts::ScriptRef {
    match fused_specs(state, def_id) {
        None => crate::scripts::face_ref(state, def_id, radiant),
        Some(_) if seen.contains(def_id) => crate::scripts::ScriptRef::Composed(Arc::new(Script::default())),
        Some(specs) => {
            let mut inside = seen.clone();
            inside.insert(def_id.to_string());
            crate::scripts::ScriptRef::Composed(Arc::new(fused_script(state, &specs, radiant, &inside)))
        }
    }
}

fn compose_specs(
    state: &GameState,
    def_id: &str,
    specs: &[FusedIngredient],
    seen: &IndexSet<String>,
) -> CardScripts {
    let mut inside = seen.clone();
    inside.insert(def_id.to_string());
    CardScripts {
        base: fused_script(state, specs, false, &inside),
        radiant: fused_script(state, specs, true, &inside),
    }
}

/// SURFACE §6.6: a fused definition's two scripts, from its id (R179) or a digest's definition list (R468);
/// none for a non-fusion.
pub fn compose_fused_scripts(state: &GameState, def: &CardDef) -> CardScripts {
    match fused_def_specs(state, def) {
        Some(specs) => compose_specs(state, &def.id, &specs, &IndexSet::new()),
        None => CardScripts::default(),
    }
}

/// One face of `compose_fused_scripts`, at half the work.
pub fn compose_fused_face(state: &GameState, def: &CardDef, radiant: bool) -> Script {
    let Some(specs) = fused_def_specs(state, def) else {
        return Script::default();
    };
    let mut inside: IndexSet<String> = IndexSet::new();
    inside.insert(def.id.clone());
    fused_script(state, &specs, radiant, &inside)
}

/// R2226000: whether fused `def_id`'s `trigger_id` is a Trap/Field Trap ingredient's text (`script_record`'s
/// `<def id>:<own id>`); `false` for a non-fusion.
pub fn is_trap_ingredient_trigger(state: &GameState, def_id: &str, trigger_id: &str) -> bool {
    let Some(specs) = fused_specs(state, def_id) else {
        return false;
    };
    specs.iter().any(|spec| {
        let Some(inner) = trigger_id
            .strip_prefix(spec.def_id.as_str())
            .and_then(|rest| rest.strip_prefix(':'))
        else {
            return false;
        };
        let is_trap = crate::catalog::find_def(Some(state), &spec.def_id)
            .is_some_and(|def| crate::catalog::TRAP_TYPES.contains(&def.type_));
        is_trap || is_trap_ingredient_trigger(state, &spec.def_id, inner)
    })
}

/// R3806002: whether fused `def_id`'s `endOfTurn` is only Spells' text (R469 for the face), so a permanent's,
/// working from the field (R153), never answers from a graveyard (R155). `true` for a non-fusion.
pub fn end_of_turn_is_spell_text(state: &GameState, def_id: &str, radiant: bool) -> bool {
    let Some(specs) = fused_specs(state, def_id) else {
        return true;
    };
    specs.iter().all(|spec| {
        let radiant = radiant || spec.radiant == Some(true);
        if fused_specs(state, &spec.def_id).is_some() {
            return end_of_turn_is_spell_text(state, &spec.def_id, radiant);
        }
        crate::scripts::face_ref(state, &spec.def_id, radiant)
            .end_of_turn
            .is_none()
            || crate::catalog::find_def(Some(state), &spec.def_id)
                .is_some_and(|def| def.type_ == CardType::Spell)
    })
}

/// The def's list (R468) with R77's minimum, else the id's.
fn fused_def_specs(state: &GameState, def: &CardDef) -> Option<Vec<FusedIngredient>> {
    let own = def
        .ingredients
        .as_ref()
        .map(|list| {
            list.iter()
                .map(crate::catalog::copy_spec)
                .collect::<Vec<FusedIngredient>>()
        })
        .filter(|specs| specs.len() >= FUSE_MIN_INGREDIENTS);
    match own {
        Some(specs) => Some(specs),
        None => fused_specs(state, &def.id),
    }
}

/// R179, R417, R564: the definition `def_id` names: a catalog card's, one held, or a fusion rebuilt from the
/// id, ingredients as printed and priced out of play (R65), keeping the one it marks (R9157000). `None` for a digest (R468),
/// bare `t-<n>` or unknown ingredient (C+ #29).
pub fn rebuild_fused_def(state: &mut GameState, def_id: &str, owner: PlayerId) -> Option<CardDef> {
    if let Some(known) = crate::catalog::find_def(Some(&*state), def_id).cloned() {
        return Some(known);
    }
    let specs = if crate::catalog::is_digest_id(def_id) {
        None
    } else {
        fused_ingredient_specs(state, def_id)
    }?;
    let mut defs: Vec<CardDef> = Vec::new();
    for spec in &specs {
        defs.push(rebuild_fused_def(state, &spec.def_id, owner)?);
    }
    // Scratch ids leave the state's untouched.
    let mut scratch: u32 = 0;
    let ingredients: Vec<CardInstance> = defs
        .iter()
        .map(|def| new_instance(&mut scratch, &def.id, owner, Zone::Gone { player: owner }))
        .collect();
    let forced: Vec<bool> = specs.iter().map(|spec| spec.radiant == Some(true)).collect();
    let keeps = specs
        .iter()
        .position(|spec| spec.kept == Some(true))
        .map_or(Keeps::Nothing, Keeps::Card);
    let def = build_def(state, &ingredients, &defs, keeps, &forced, Some(def_id));
    state.transient_defs.insert(def_id.to_string(), def.clone());
    crate::scripts::sync_fused_scripts(state);
    crate::texts::note_text(state, def_id);
    Some(def)
}

/// R4440006 (Stinkyscape+ #17, #18): the definition `ingredients` fuse into, no card kept, minted for a card
/// to run as its text (R179, `subsystems::unit_text`), Radiant per `forced` (R469). `None` where a Fuse
/// refuses (R874000).
pub fn mint_text_def(state: &mut GameState, ingredients: &[CardInstance], forced: &[bool]) -> Option<String> {
    if ingredients.len() < FUSE_MIN_INGREDIENTS {
        return None;
    }
    let held: usize = ingredients
        .iter()
        .map(|card| fused_card_count(state, &card.def_id))
        .sum();
    if held > FUSED_CARDS_CAP {
        return None;
    }
    let defs: Vec<CardDef> = ingredients
        .iter()
        .map(|card| crate::catalog::def_of(Some(&*state), &card.def_id).clone())
        .collect();
    let def = build_def(state, ingredients, &defs, Keeps::Nothing, forced, None);
    let id = def.id.clone();
    state.transient_defs.insert(id.clone(), def);
    crate::scripts::sync_fused_scripts(state);
    crate::texts::note_text(state, &id);
    Some(id)
}

// The result.

/// R77's keep-the-instance path: only the target's def id, buffs and granted keywords change. Its
/// `stats_override`/`armor_override` (§7, R175) are summed by `worn_face` and go, or §10.4's layer 1 reads
/// them over the fused face. The memory gains the ingredients' prices (R102).
fn keep_instance(
    state: &mut GameState,
    def: &CardDef,
    ingredients: &[CardInstance],
    kept: &CardInstance,
) -> CardInstance {
    let attack: i32 = ingredients.iter().map(|card| card.buffs.attack).sum();
    let health: i32 = ingredients.iter().map(|card| card.buffs.health).sum();
    let mut all_granted: Vec<Keyword> = ingredients
        .iter()
        .flat_map(|card| card.granted_keywords.iter().cloned())
        .collect();
    // R1878001: a self-lent Piece becomes a grant.
    let lent_itself = crate::layers::conditional_keywords_of(state, kept)
        .iter()
        .any(|keyword| keyword.kind() == KeywordKind::StarshipPiece);
    if lent_itself {
        all_granted.push(Keyword::StarshipPiece);
    }
    let mut granted = union_keywords(&all_granted);
    // R1852001: a granted Piece only if granted to the kept card.
    if !lent_itself
        && !kept
            .granted_keywords
            .iter()
            .any(|keyword| keyword.kind() == KeywordKind::StarshipPiece)
    {
        granted.retain(|keyword| keyword.kind() != KeywordKind::StarshipPiece);
    }
    let before = crate::catalog::def_of(Some(&*state), &kept.def_id).clone();

    // R102: prices recorded before ingredients cease to exist (`scripts::INGREDIENTS_KEY`).
    let record = crate::scripts::ingredient_record(kept, ingredients);
    let at = ingredients.iter().position(|card| card.id == kept.id);
    if let Some(live) = find_instance_mut(state, &kept.id) {
        // R1850000: a copier fused onto copies no more.
        live.memory
            .shift_remove(crate::subsystems::unit_text::UNIT_TEXT_KEY);
        // R77, R102: the kept texts become ingredient `index`, memory moved along (`reroot_remembered`).
        if let Some(at) = at {
            crate::work::reroot_remembered(&mut live.memory, at);
        }
        gain_printed_keywords(live, &before, def);
        live.def_id = def.id.clone();
        live.buffs = AttackHealth { attack, health };
        live.granted_keywords = granted;
        // R6554000.
        live.given_luck_cancelled = ingredients
            .iter()
            .flat_map(|card| card.given_luck_cancelled.iter().flatten())
            .fold(None, |sum: Option<IndexMap<String, i32>>, (key, amount)| {
                Some(crate::tuning::add_step(sum.as_ref(), key, *amount))
            })
            .filter(|sum| !sum.is_empty());
        carry_instance_data(live, ingredients);
        match record {
            None => {
                live.memory.shift_remove(crate::scripts::INGREDIENTS_KEY);
            }
            Some(record) => {
                live.memory.insert(
                    crate::scripts::INGREDIENTS_KEY.to_string(),
                    serde_json::to_value(record).unwrap_or(Value::Null),
                );
            }
        }
        // R77: a token face saved before Set Stats must not replace the fusion after Flicker or Reborn.
        crate::zones::forget_summoned_token_face(live);
        live.stats_override = None;
        live.armor_override = None;
    }

    // R1086, R1829000: an Equip ceasing uncovers its host, which never left and keeps its arrival turn.
    let arrived = find_instance(state, &kept.id).and_then(|card| card.summoned_turn);
    // R77, R86: unkept ingredients cease to exist (no graveyard, Death or destroy), field ones leaving it
    // (R174).
    for card in ingredients {
        if card.id == kept.id {
            continue;
        }
        crate::zones::cease_to_exist(state, &mut card.clone());
    }
    if let Some(live) = find_instance_mut(state, &kept.id) {
        live.summoned_turn = arrived;
    }
    crate::zones::live_or(state, kept)
}

/// §5.2: "newly gained keywords apply at once": a keyword the fused face newly prints (Jilliax's Divine
/// Shield) comes up fresh; one the kept face printed stays spent. A Vanilla unit prints nothing (§6.3).
fn gain_printed_keywords(kept: &mut CardInstance, before: &CardDef, after: &CardDef) {
    if kept.vanilla {
        return;
    }
    let radiant = kept.radiant;
    let prints = |def: &CardDef, kind: KeywordKind| -> bool {
        let face = if radiant { &def.radiant } else { &def.base };
        face.keywords.iter().any(|keyword| keyword.kind() == kind)
    };
    if prints(after, KeywordKind::DivineShield) && !prints(before, KeywordKind::DivineShield) {
        kept.divine_shield_spent = None;
    }
    if prints(after, KeywordKind::Reborn) && !prints(before, KeywordKind::Reborn) {
        kept.reborn_spent = None;
    }
}

/// R102, B3.4 rule 4, R443: tuning summed, enchantments and granted tags united (MD-B15, R923); a Brittle
/// count stays a kept-card counter (R77).
fn carry_instance_data(card: &mut CardInstance, ingredients: &[CardInstance]) {
    let tunings: Vec<_> = ingredients
        .iter()
        .map(|ingredient| ingredient.tuning.clone())
        .collect();
    card.tuning = crate::tuning::sum_tunings(&tunings);
    card.enchantments = crate::enchantments::united_enchantments(ingredients);
    // MD-B15, R923: in order.
    let mut seen: IndexSet<Tag> = IndexSet::new();
    for tags in std::iter::once(card.granted_tags.clone().unwrap_or_default()).chain(
        ingredients
            .iter()
            .map(|ingredient| ingredient.granted_tags.clone().unwrap_or_default()),
    ) {
        for tag in tags {
            seen.insert(tag);
        }
    }
    card.granted_tags = if seen.is_empty() {
        None
    } else {
        Some(seen.into_iter().collect())
    };
    // ME-GRANT (MD-D13): in order.
    let mut united: Vec<Grant> = card.grants.clone().unwrap_or_default();
    for ingredient in ingredients {
        for grant in ingredient.grants.clone().unwrap_or_default() {
            if !united.contains(&grant) {
                united.push(grant);
            }
        }
    }
    card.grants = if united.is_empty() { None } else { Some(united) };
}

/// The terms a crafted hand card is made on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct CraftTerms {
    hand_price: HandPrice,
    radiant: bool,
}

/// R77's Craft a Card path: "a fresh, non-Radiant hand card with `costOverride` 0". A full hand burns it
/// (§2.4, R4) as an ordinary graveyard card, though R78 would carry the price on.
fn craft_in_hand(
    sink: &mut EngineSink<'_>,
    def: &CardDef,
    player: PlayerId,
    ingredients: &[CardInstance],
    terms: CraftTerms,
) -> CardInstance {
    let mut card = new_instance(sink.state, &def.id, player, Zone::Hand { player });
    // R352: Radiant as made.
    if terms.radiant {
        card.radiant = true;
    }
    // R102, B3.4 rule 4, R443: as `keep_instance`'s.
    carry_instance_data(&mut card, ingredients);
    // ME-CN, R1300: Chinese when any ingredient was.
    if ingredients
        .iter()
        .any(|ingredient| ingredient.chinese == Some(true))
    {
        card.chinese = Some(true);
    }
    for ingredient in ingredients {
        crate::zones::cease_to_exist(sink.state, &mut ingredient.clone());
    }
    let _ = crate::draw::add_to_hand(sink, &mut card);
    if let Some(landed) = find_instance_mut(sink.state, &card.id)
        && landed.zone.z() == ZoneName::Hand
        && terms.hand_price == HandPrice::Free
    {
        landed.cost_override = Some(CRAFTED_CARD_COST);
    }
    find_instance(sink.state, &card.id).cloned().unwrap_or(card)
}

/// The state's copy, else the caller's (an ingredient consumed earlier, a Discovered definition, R86).
fn as_it_stands(state: &GameState, card: &CardInstance) -> CardInstance {
    match find_instance(state, &card.id) {
        Some(live) => live.clone(),
        None => CardInstance {
            zone: Zone::Gone { player: card.owner },
            ..card.clone()
        },
    }
}

/// R9762000: the size a kept card grows to as it becomes GIGA: its whole side if it is or enters wide.
fn grown_size(state: &GameState, card: &CardInstance) -> Size {
    Size::of(
        true,
        crate::giga::is_wide(card) || crate::giga::enters_wide(state, card),
    )
}

/// R5359000, R5359001: where `id` would grow as GIGA (`grow_kept_giga`) and the cards it would then cover,
/// itself aside, in R3546000's order; `None` when it would not grow: off the field, GIGA already, without
/// GIGA or without room. R5700061 reads it before a Spell grows one.
pub(crate) fn kept_giga_growth(
    state: &GameState,
    id: &str,
) -> Option<(crate::zones::ZoneSlot, Vec<CardInstance>)> {
    let card = find_instance(state, id)?;
    if !crate::giga::enters_giga(state, card) {
        return None;
    }
    giga_growth(state, id)
}

/// `kept_giga_growth` were the card GIGA: what a Spell about to make it so (R9983008) covers.
pub fn giga_growth(state: &GameState, id: &str) -> Option<(crate::zones::ZoneSlot, Vec<CardInstance>)> {
    let card = find_instance(state, id)?;
    if card.zone.z() != ZoneName::Field || crate::giga::is_giga(card) {
        return None;
    }
    let size = grown_size(state, card);
    let anchor = crate::giga::grown_anchor(state, card, size)?;
    let mut covers = Vec::new();
    for slot in size.slots(anchor)? {
        let mut here = crate::zones::zone_contents(state, slot);
        if here.is_empty()
            && let Some(cover) = crate::giga::covering(state, slot)
        {
            here.push(cover.clone());
        }
        covers.extend(here.into_iter().filter(|covered| covered.id != id));
    }
    Some((anchor, covers))
}

/// R5359000, R5359001: a kept field card that leaves with GIGA (R3546002) grows in place, anchored in its
/// lane or one to its left (`giga::grown_anchor`); the other cards in its zones are Bounced (§6.3) in
/// R3546000's order, top first (R3546003), then it steps to a left anchor (no arrival, R638), all else as R77
/// kept it. No change if already GIGA, without room or topping no zone.
pub(crate) fn grow_kept_giga(sink: &mut EngineSink<'_>, id: &str) {
    let Some(card) = find_instance(sink.state, id).cloned() else {
        return;
    };
    let Some((anchor, covers)) = kept_giga_growth(sink.state, id) else {
        return;
    };
    for covered in covers {
        let Some(live) = find_instance(sink.state, &covered.id).cloned() else {
            continue;
        };
        if live.zone.z() == ZoneName::Field {
            crate::effects::move_::bounce_card(sink, &live);
        }
    }
    let mut moving = crate::zones::live_or(sink.state, &card);
    let size = grown_size(sink.state, &moving);
    if let Some(from) = crate::zones::slot_of(sink.state, &moving)
        && from != anchor
    {
        crate::zones::remove_from_field(sink.state, &moving, Default::default());
        if !crate::zones::place_standing_on_field(sink.state, &mut moving, anchor, Default::default()) {
            // Cannot happen; keeps the board legal.
            crate::zones::place_standing_on_field(sink.state, &mut moving, from, Default::default());
            return;
        }
    }
    if let Some(live) = find_instance_mut(sink.state, id) {
        live.giga = size.is_giga().then_some(true);
        live.wide = size.is_wide().then_some(true);
    }
}

/// §6.3 Fuse per R77: the fused card (kept target, kept hand/library card R470, or crafted hand card), or
/// `None` with nothing changed: fewer than two ingredients, a target off the field, an `into` outside hand
/// and library, an Immutable kept card (R23; R61: the trap fires and does nothing), or nowhere to keep it. A
/// target is an ingredient even unlisted, and a consumed one still fuses (radiant #85, R77).
///
/// R5359000, R5359001: a kept target left with GIGA then grows (`grow_kept_giga`).
pub fn fuse(sink: &mut EngineSink<'_>, args: FuseArgs) -> Option<CardInstance> {
    let target: Option<CardInstance> = args
        .target
        .as_ref()
        .or(args.into.as_ref())
        .map(|card| as_it_stands(sink.state, card));
    let to_hand = args.to_hand;

    let mut ingredients: Vec<CardInstance> = Vec::new();
    for card in args.ingredients.iter().chain(target.iter()) {
        if !ingredients.iter().any(|seen| seen.id == card.id) {
            ingredients.push(as_it_stands(sink.state, card));
        }
    }
    if ingredients.len() < FUSE_MIN_INGREDIENTS {
        return None;
    }

    if let Some(target) = &target {
        let zone = target.zone.z();
        let allowed = if args.target.is_some() {
            zone == ZoneName::Field
        } else {
            zone == ZoneName::Hand || zone == ZoneName::Library
        };
        if !allowed {
            return None;
        }
        if args.fresh != Some(true) && crate::layers::is_immutable(sink.state, target) {
            return None;
        }
    } else if to_hand.is_none() {
        return None;
    }

    let state: &GameState = sink.state;
    // R2280001: whether it stood ready to animate, so a fusion giving stats and Animated owes it that.
    let was = target
        .as_ref()
        .is_some_and(|target| crate::animated::ready_to_animate(state, &target.id));
    // R874000: refused before anything is built.
    let held: usize = ingredients
        .iter()
        .map(|card| fused_card_count(state, &card.def_id))
        .sum();
    if held > FUSED_CARDS_CAP {
        return None;
    }
    let defs: Vec<CardDef> = ingredients
        .iter()
        .map(|card| crate::catalog::def_of(Some(state), &card.def_id).clone())
        .collect();
    let keeps = target
        .as_ref()
        .and_then(|target| ingredients.iter().position(|card| card.id == target.id))
        .map_or(Keeps::Nothing, |at| {
            if args.together == Some(true) {
                Keeps::Instance(at)
            } else {
                Keeps::Card(at)
            }
        });
    let radiant_ids: IndexSet<String> = args
        .radiant_ingredients
        .clone()
        .unwrap_or_default()
        .into_iter()
        .collect();
    let forced: Vec<bool> = ingredients
        .iter()
        .map(|card| radiant_ids.contains(&card.id))
        .collect();
    let def = build_def(state, &ingredients, &defs, keeps, &forced, None);

    // Its id names the scripts (R179, SURFACE §6.6), a digest's list on it (R468).
    sink.state.transient_defs.insert(def.id.clone(), def.clone());
    crate::scripts::sync_fused_scripts(sink.state);
    crate::texts::note_text(sink.state, &def.id);

    let result: CardInstance = if let Some(target) = &target {
        let result = keep_instance(sink.state, &def, &ingredients, target);
        // R43, R151: the kept card now carries a #98 Heroic Power's text but not the rolled power (R77), and
        // "one created later rolls when it is created" (`hero_power::ensure_power` keeps one held).
        let controller = result.controller;
        let _ = crate::prompts::run_start_of_game(sink, &result, controller);
        // R781004: a self-drawing text (Keymaster Keenus's Aura) draws for this one.
        if let Some(live) = find_instance(sink.state, &result.id).cloned() {
            let _ = crate::prompts::run_fused_into(sink, &live, controller);
        }
        find_instance(sink.state, &result.id).cloned().unwrap_or(result)
    } else {
        let player = to_hand?;
        craft_in_hand(
            sink,
            &def,
            player,
            &ingredients,
            CraftTerms {
                hand_price: args.hand_price.unwrap_or(HandPrice::Free),
                // R469: all Radiant with no kept card (Classic+ #43).
                radiant: args.radiant == Some(true) || forced.iter().all(|is_radiant| *is_radiant),
            },
        )
    };

    // R6554000: the summed Lucky and Unlucky cancel at once (R5359002).
    crate::luck::settle(sink.state, &result.id);
    let result = crate::zones::live_or(sink.state, &result);
    if target.is_some() {
        crate::animated::owe_animation(sink.state, &result.id, was);
    }
    sink.events.push(GameEvent::Fused {
        instance_ids: ingredients.iter().map(|card| card.id.clone()).collect(),
        result_instance_id: result.id.clone(),
        def_id: def.id.clone(),
    });
    // R5359000, R5359001: a GIGA it made grows.
    if args.target.is_some() {
        grow_kept_giga(sink, &result.id);
        return Some(crate::zones::live_or(sink.state, &result));
    }
    Some(result)
}
