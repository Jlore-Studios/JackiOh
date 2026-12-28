//! The Zephyrs scorer (SPEC §10.7, R29, §8 #97): ranks every shipped non-token definition but Zephyrs (R1446)
//! for the Discover's top `DISCOVER_OPTIONS`.
//!
//! §10.7's priorities: lethal → max; clears the enemy board → high; hero below 10 and the card heals → high;
//! else stats per mana plus draw value, read from printed data (§5) and §10.7's dry run.
//!
//! Pure in (state, viewer) for R29 and §9.3's replay: the dry run uses its own seed, on a copy where cards
//! §9.1 hides are inert stand-ins and unreadable records are dropped (R222, R1714000). Weights:
//! `crate::config` (CLAUDE.md rule 9, SURFACE §6.4).

use std::borrow::Borrow;
use std::cmp::Ordering;

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

use crate::catalog::index_rank;
use crate::config::{
    DISCOVER_OPTIONS, SCORER_DRY_RUN_PLAYS, SCORER_LOW_HEALTH, SCORER_SEARCH_SAMPLE, SCORER_WEIGHTS,
    WINDFURY_ATTACKS,
};
use crate::damage::DamageTarget;
use crate::layers::AuraTable;
use crate::play_choices::{PlayAction, graveyard_play_actions_for};
use crate::prompts::ANSWER_KEY;
use crate::rng::Rng;
use crate::script::EngineSink;
use crate::state::{CardInstance, GameState, find_instance};
use crate::wire::{
    CardCost, CardDef, CardFace, CardType, Counters, KeywordKind, Phase, PlayerId, Rarity, Row, Selection,
    SetName, Winner, Zone, ZoneChoice, has_keyword, opponent_of,
};

/// #97's Core §5 index, to find the id the perfect pool omits (R29, R387, R1446).
pub const ZEPHYRS_INDEX: &str = "97";

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct ScorerOptions {
    /// #97 radiant: scores the radiant face (§5.2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant: Option<bool>,
}

/// The highest §10.7 priority that applied.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub enum ScorePriority {
    Lethal,
    Clear,
    Heal,
    Value,
}

/// Each priority's contribution, for tuning and the client's tooltip.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct ScoredParts {
    pub lethal: f64,
    pub clear: f64,
    pub kills: f64,
    pub heal: f64,
    pub stats: f64,
    pub draw: f64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Scored {
    pub def: CardDef,
    pub score: f64,
    pub priority: ScorePriority,
    pub parts: ScoredParts,
}

/// R1446: the perfect pool of #97 and C+ #27: every shipped non-token card (R380, R1420, §5.1,
/// `SHIPPED_SETS`) less the asker's def ids, fusion ingredients included (R387, `catalog::self_def_ids`).
pub fn perfect_pool(state: Option<&GameState>, self_def_id: Option<&str>) -> Vec<&'static CardDef> {
    let args =
        crate::catalog::excluding_def_id(state, &crate::catalog::CatalogQueryArgs::default(), self_def_id);
    crate::catalog::query(&args)
}

/// R29, R1446: the perfect pool less #97, by its id (R387).
pub fn candidate_defs() -> Vec<&'static CardDef> {
    let zephyrs = crate::catalog::def_id_by_index(SetName::Core, ZEPHYRS_INDEX);
    perfect_pool(None, zephyrs.as_deref())
}

fn face_for(def: &CardDef, radiant: bool) -> &CardFace {
    if radiant { &def.radiant } else { &def.base }
}

/// The viewer's hits at the enemy hero this turn, `(attack, pierces)` (R44, R346): one per attack each Unit
/// that may attack the hero has left this turn, Windfury's second included (R636, each a full attack).
fn board_hits(auras: &AuraTable<'_>, viewer: PlayerId) -> Vec<(i32, bool)> {
    let state = auras.state();
    let at_hero = DamageTarget::Hero {
        player: opponent_of(viewer),
    };
    crate::zones::active_units_of(state, viewer)
        .iter()
        .filter(|unit| crate::combat::can_attack_in(auras, unit, &at_hero))
        .flat_map(|unit| {
            let hit = (
                auras.unit_view(unit).attack,
                crate::damage::pierces(state, Some(unit), None),
            );
            let left = crate::combat::attacks_left_in(auras, unit);
            std::iter::repeat_n(hit, usize::try_from(left).unwrap_or(0))
        })
        .collect()
}

/// The viewer's board damage to the enemy hero this turn after Armor and the cap (R44): hits smallest first,
/// each wearing the hero's Armor (R5183000; `damage::hero_hits_wearing`), backrow grants (#84, R124), Pierce
/// (R346) and divisors (B5 E6).
pub fn projected_board_damage(state: &GameState, viewer: PlayerId) -> i32 {
    projected_board_damage_in(&AuraTable::lazy(state), viewer)
}

/// Through a sweep's `AuraTable` (#892).
pub fn projected_board_damage_in(auras: &AuraTable<'_>, viewer: PlayerId) -> i32 {
    crate::damage::hero_hits_wearing(auras.state(), opponent_of(viewer), &board_hits(auras, viewer))
}

/// §10.7 priority 1: an affordable Charge Unit (§6.1; Rush may not) with a zone and clear path: its hero hits
/// `(attack, pierces)`, one series with the board's (R5183000), two when its face prints Windfury (R636) and
/// none when it may not swing. Only the face is read: no Windfury an aura would grant it on entry.
fn charge_hit(
    auras: &AuraTable<'_>,
    viewer: PlayerId,
    def: &CardDef,
    face: &CardFace,
) -> Option<Vec<(i32, bool)>> {
    let state = auras.state();
    if def.type_ != CardType::Unit {
        return None;
    }
    if !has_keyword(&face.keywords, KeywordKind::Charge) {
        return None;
    }
    // R1223, R3548004: borrowed or infinite mana may buy lethal.
    if !crate::credit::can_pay(state, viewer, crate::catalog::query_cost(def)) {
        return None;
    }
    // §3.2; Stack onto an occupied zone (#92).
    if !has_room_to_play(state, viewer, face) {
        return None;
    }
    // §4.2 step 3 (R3543002, R3551003, R446); future-zone bars still wall (R3546001, R3554003).
    let enemy = opponent_of(viewer);
    let wall: Vec<&CardInstance> = crate::zones::active_units_of(state, enemy)
        .into_iter()
        .filter(|unit| crate::combat::walls_any_attacker(auras, unit))
        .collect();
    if wall
        .iter()
        .any(|unit| !crate::restrictions::flies_aloft(auras, unit))
    {
        return None;
    }
    // R783002, R783003: an all-aloft wall binds only a body that reaches it.
    if !wall.is_empty() && charge_body_reaches_aloft(auras, viewer, face) {
        return None;
    }
    // R346: Pierce skips step 2.
    let hit = (
        face.attack.unwrap_or(0),
        has_keyword(&face.keywords, KeywordKind::Pierce),
    );
    // R636: each Windfury attack is a full attack, and a hero strikes nothing back.
    let attacks = if has_keyword(&face.keywords, KeywordKind::Windfury) {
        WINDFURY_ATTACKS
    } else {
        1
    };
    Some(vec![hit; usize::try_from(attacks).unwrap_or(0)])
}

/// R783002, R783003: whether a Charge body not yet on the field may attack a Flying Unit in Attack Position.
fn charge_body_reaches_aloft(auras: &AuraTable<'_>, viewer: PlayerId, face: &CardFace) -> bool {
    [KeywordKind::Flying, KeywordKind::Ranged]
        .into_iter()
        .any(|kind| has_keyword(&face.keywords, kind) || crate::layers::player_may_grant(auras, viewer, kind))
}

/// §3.2: whether this Unit face fits the viewer's unit row now.
fn has_room_to_play(state: &GameState, viewer: PlayerId, face: &CardFace) -> bool {
    if crate::zones::first_free_zone(state, viewer, Row::Units).is_some() {
        return true;
    }
    if !has_keyword(&face.keywords, KeywordKind::Stack) {
        return false;
    }
    crate::zones::slots_of(viewer, Row::Units)
        .iter()
        .any(|slot| !crate::zones::is_locked(state, slot) && !crate::zones::is_reserved(state, slot))
}

/// §10.7 priority 2: kills through Armor, or Poisonous (§6.1); Divine Shield and Indestructible block both;
/// Cleave answers three (§3.1).
fn killable_units<C: Borrow<CardInstance>>(auras: &AuraTable<'_>, enemy_units: &[C], face: &CardFace) -> i32 {
    let attack = face.attack.unwrap_or(0);
    let poisonous = has_keyword(&face.keywords, KeywordKind::Poisonous);
    let answered = enemy_units
        .iter()
        .filter(|unit| {
            let unit: &CardInstance = <C as Borrow<CardInstance>>::borrow(*unit);
            let view = auras.unit_view(unit);
            if has_keyword(&view.keywords, KeywordKind::Indestructible) {
                return false;
            }
            if has_keyword(&view.keywords, KeywordKind::DivineShield)
                && unit.divine_shield_spent != Some(true)
            {
                return false;
            }
            if poisonous {
                return attack > view.armor;
            }
            attack - view.armor >= view.health
        })
        .count() as i32;

    let reach = if has_keyword(&face.keywords, KeywordKind::Cleave) {
        3
    } else {
        1
    };
    answered.min(reach)
}

/// §10.7 priority 3: Lifesteal, the only printed heal (§6.1, §4.4 step 8).
fn heals_from_printed_data(face: &CardFace) -> bool {
    has_keyword(&face.keywords, KeywordKind::Lifesteal)
}

/// §10.7's fallback, first half: stats per mana; a spell scores 0.
fn stats_per_mana(def: &CardDef, face: &CardFace) -> f64 {
    let stats = face.attack.unwrap_or(0) + face.health.unwrap_or(0);
    f64::from(stats) / f64::from(crate::catalog::query_cost(def).max(1))
}

/// §10.7's fallback, second half: printed "draw value": Reborn, Divine Shield, a lasting backrow card (§3.2).
fn draw_value(def: &CardDef, face: &CardFace) -> f64 {
    let mut value = 0.0;
    if has_keyword(&face.keywords, KeywordKind::Reborn) {
        value += 1.0;
    }
    if has_keyword(&face.keywords, KeywordKind::DivineShield) {
        value += 0.5;
    }
    if crate::catalog::BACKROW_TYPES.contains(&def.type_) {
        value += 0.5;
    }
    value
}

// The dry run (§10.7)

/// What playing a candidate did, read off a copy of the state.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct DryRun {
    pub lethal: bool,
    pub clears: bool,
    pub heals: bool,
}

const NOTHING: DryRun = DryRun {
    lethal: false,
    clears: false,
    heals: false,
};

/// Its own seed, leaving the match's rng alone (§9.3); the autopilot's trials share it (R1183003).
pub(crate) const DRY_RUN_SEED: &str = "zephyrs-dry-run";

/// A dry run's copy (only those carry `conceal_from`'s stand-ins): dry runs never nest
/// (`EngineSink::dry_running`, SURFACE §3, §6.5).
fn dry_running(state: &GameState) -> bool {
    state.transient_defs.contains_key(HIDDEN_CARD_DEF_ID)
}

pub(crate) struct PlayFields<'a> {
    x: i32,
    embiggen: bool,
    equip: bool,
    tributes: &'a [String],
    zone: Option<&'a ZoneChoice>,
    pub(crate) first_target: Option<&'a Selection>,
}

pub(crate) fn play_fields(action: &PlayAction) -> PlayFields<'_> {
    PlayFields {
        x: action.x.unwrap_or(0),
        embiggen: action.embiggen == Some(true),
        equip: action.equip == Some(true),
        tributes: action.tributes.as_deref().unwrap_or(&[]),
        zone: action.zone.as_ref(),
        first_target: action.targets.as_ref().and_then(|targets| targets.first()),
    }
}

/// The plays a dry run tries: `play_actions_for`'s strongest price (largest X, embiggened), one zone per
/// paying set; plays at a hero or enemy card, or tributing enemy units (#55, R101), first.
pub(crate) fn dry_run_plays(state: &GameState, viewer: PlayerId, card: &CardInstance) -> Vec<PlayAction> {
    // MD-D28, R1125: a graveyard card its player may play is tried from there.
    let in_graveyard = state.players[viewer]
        .graveyard
        .iter()
        .any(|held| held.id == card.id);
    let all = if in_graveyard {
        graveyard_play_actions_for(state, viewer, card)
    } else {
        crate::play_choices::play_actions_for(state, viewer, card)
    };
    if all.is_empty() {
        return vec![];
    }
    let x = all.iter().map(|action| play_fields(action).x).max().unwrap_or(0);
    let embiggen = all.iter().any(|action| play_fields(action).embiggen);
    // R391: each Tribute set gets a zone it leaves open; a set taking enemy units (#55) never gets one the
    // viewer's own set empties.
    let mut zone_for: IndexMap<String, String> = IndexMap::new();
    let priced: Vec<PlayAction> = all
        .into_iter()
        .filter(|action| {
            let fields = play_fields(action);
            if fields.x != x || fields.embiggen != embiggen {
                return false;
            }
            // Keyed by serde JSON (SURFACE §4.4.3); R1086: an Equip play keys apart.
            let paying = format!(
                "{}|{}",
                serde_json::to_string(fields.tributes).unwrap_or_default(),
                fields.equip
            );
            let zone = serde_json::to_string(&fields.zone).unwrap_or_default();
            let kept = zone_for.get(&paying).cloned();
            if kept.is_none() {
                zone_for.insert(paying, zone.clone());
            }
            kept.unwrap_or_else(|| zone.clone()) == zone
        })
        .collect();
    // Ties keep `play_actions_for`'s order.
    let mut ranked: Vec<(PlayAction, usize, i32, i32)> = priced
        .into_iter()
        .enumerate()
        .map(|(at, action)| {
            let rank = target_rank(state, viewer, &action);
            let tribute = enemy_tributes(state, viewer, &action);
            (action, at, rank, tribute)
        })
        .collect();
    ranked.sort_by(|a, b| a.2.cmp(&b.2).then(b.3.cmp(&a.3)).then(a.1.cmp(&b.1)));
    ranked
        .into_iter()
        .take(SCORER_DRY_RUN_PLAYS)
        .map(|(action, ..)| action)
        .collect()
}

fn target_rank(state: &GameState, viewer: PlayerId, action: &PlayAction) -> i32 {
    let Some(aim) = play_fields(action).first_target else {
        return 0;
    };
    match aim {
        Selection::Hero { player } => {
            if *player == viewer {
                1
            } else {
                0
            }
        }
        Selection::Instance { instance_id } => match crate::state::find_instance(state, instance_id) {
            Some(card) if card.controller != viewer => 2,
            _ => 3,
        },
        _ => 3,
    }
}

/// #55, R101.
fn enemy_tributes(state: &GameState, viewer: PlayerId, action: &PlayAction) -> i32 {
    play_fields(action)
        .tributes
        .iter()
        .filter(|id| crate::state::find_instance(state, id).is_some_and(|unit| unit.controller != viewer))
        .count() as i32
}

/// Whether a play can do now anything §10.7 asks (a Spell's script is its Cry, §10.9; a Trap answers later,
/// §5.1).
fn may_act_now(state: &GameState, def: &CardDef, radiant: bool) -> bool {
    if crate::catalog::TRAP_TYPES.contains(&def.type_) {
        return false;
    }
    // A Charge body hits on landing (§6.1) with the auras' attack (§10.4 layer 5).
    if def.type_ == CardType::Unit && has_keyword(&face_for(def, radiant).keywords, KeywordKind::Charge) {
        return true;
    }
    let scripts = crate::scripts::scripts_ref(state, &def.id);
    let script = if radiant { &scripts.radiant } else { &scripts.base };
    // #55, R101: a Tribute of enemy units changes their board.
    script
        .static_flags
        .as_ref()
        .and_then(|flags| flags.tribute_enemies)
        == Some(true)
        || script.cry.is_some()
        || script.aura.is_some()
        || script.attack_mods.is_some()
        || script.set_stat.is_some()
        || script.on_play_hook.is_some()
        || !script.triggers.is_empty()
}

/// §10.7's dry run of one candidate's plays, each on a copy of `base`. Lethal: the enemy hero dies or the
/// board can finish it; clear: the enemy's units are all gone; heal: the viewer's hero ends higher. A play
/// that asks is read at the question.
fn trial_plays(base: &GameState, viewer: PlayerId, card: &CardInstance) -> DryRun {
    let enemy = opponent_of(viewer);
    let enemy_units_before = crate::zones::active_units_of(base, enemy).len();
    let health_before = base.players[viewer].hero.health;
    // A play at one's own hero only answers heal.
    let heal_matters = health_before < SCORER_LOW_HEALTH;
    let mut outcome = NOTHING;
    for action in dry_run_plays(base, viewer, card) {
        if !heal_matters && target_rank(base, viewer, &action) == 1 {
            continue;
        }
        let mut trial = base.clone();
        crate::texts::index_texts(&mut trial);
        let mut events = Vec::new();
        let mut rng = Rng::new(DRY_RUN_SEED, 0);
        {
            let mut sink = EngineSink::new(&mut trial, &mut events, &mut rng);
            sink.dry_running = true;
            if crate::play_steps::run_play_steps(&mut sink, viewer, &action).is_err() {
                continue;
            }
            crate::triggers::settle(&mut sink, crate::triggers::SettleOptions::default());
        }

        // R1168003: Duos lethal counts the enemy's HP and team pool (§13.4).
        let enemy_health = crate::duos_life::effective_life(&trial, enemy);
        let won = trial
            .result
            .as_ref()
            .is_some_and(|result| result.winner == Winner::from(viewer));
        // R2201000: no lethal on a seat that cannot lose.
        let can_lose = crate::state::can_lose(&trial, enemy);
        if won
            || (trial.result.is_none() && can_lose && enemy_health <= projected_board_damage(&trial, viewer))
        {
            outcome.lethal = true;
        }
        if enemy_units_before > 0 && crate::zones::active_units_of(&trial, enemy).is_empty() {
            outcome.clears = true;
        }
        if trial.players[viewer].hero.health > health_before {
            outcome.heals = true;
        }
        if outcome.lethal && outcome.clears && outcome.heals {
            break;
        }
    }
    outcome
}

/// §10.7's dry run: the card joins the hand on `base`, is played on a copy, then leaves.
pub fn dry_run(
    state: &GameState,
    viewer: PlayerId,
    def: &CardDef,
    radiant: bool,
    base: Option<&mut GameState>,
) -> DryRun {
    let Some(base) = base else {
        return NOTHING;
    };
    if dry_running(state) || !may_act_now(state, def, radiant) {
        return NOTHING;
    }
    let mut card = crate::state::new_instance(&mut *base, &def.id, viewer, Zone::Hand { player: viewer });
    card.radiant = radiant;
    base.players[viewer].hand.push(card.clone());

    let outcome = trial_plays(base, viewer, &card);
    let hand = &mut base.players[viewer].hand;
    if let Some(at) = hand.iter().position(|held| held.id == card.id) {
        hand.remove(at);
    }
    outcome
}

/// MD-D28, R1125: §10.7's dry run of a viewer's card where it stands (hand or graveyard); the copy is the
/// judge's, so nothing is removed.
fn dry_run_card(state: &GameState, viewer: PlayerId, card: &CardInstance, base: &mut GameState) -> DryRun {
    if dry_running(state) {
        return NOTHING;
    }
    let Some(standing) = find_instance(base, &card.id).cloned() else {
        return NOTHING;
    };
    let def = crate::catalog::def_of(Some(base), &standing.def_id).clone();
    if !may_act_now(base, &def, standing.radiant) {
        return NOTHING;
    }
    trial_plays(base, viewer, &standing)
}

/// The copy one ranking's dry runs share; `None` unless the viewer is active in main, nothing open. History
/// is dropped (§9.3's nonce dedupe, §10.8's event window).
pub fn dry_run_base(state: &GameState, viewer: PlayerId) -> Option<GameState> {
    if state.result.is_some()
        || state.pending.is_some()
        || state.active != viewer
        || state.phase != Phase::Main
    {
        return None;
    }
    Some(concealed_copy(state, viewer))
}

/// R222, R1714000: the state as `viewer` may read it, minus history, for dry runs and the autopilot
/// (R1183003).
pub fn concealed_copy(state: &GameState, viewer: PlayerId) -> GameState {
    let mut base = state.clone();
    base.applied = Vec::new();
    conceal_from(&mut base, viewer);
    forget_hidden_records(state, &mut base, viewer);
    base
}

/// R222: the inert stand-in for a hidden card; it keeps every count the viewer sees.
pub const HIDDEN_CARD_DEF_ID: &str = "zephyrs:hidden-card";
pub const HIDDEN_TRAP_DEF_ID: &str = "zephyrs:hidden-trap";

fn stand_in(id: &str, type_: CardType) -> CardDef {
    let face = CardFace {
        type_: None,
        attack: None,
        health: None,
        x_stats: None,
        keywords: vec![],
        text: String::new(),
        grants: None,
    };
    CardDef {
        id: id.to_string(),
        index: id.to_string(),
        name: "Hidden card".to_string(),
        set: SetName::Core,
        type_,
        tags: vec![],
        rarity: Rarity::Common,
        printed_rarity: None,
        flavor: None,
        token: false,
        cost: CardCost::Fixed(0),
        refs: None,
        params: None,
        deals_damage: None,
        spell_damage: None,
        uses_plague: None,
        resource: None,
        loc: None,
        radiant_fallback: None,
        ingredients: None,
        craft: None,
        snapshot_of: None,
        look_of: None,
        base: face.clone(),
        radiant: face,
    }
}

/// R471: Plague Counters are public, so the stand-in keeps them.
fn hide_shown_trap(card: &mut CardInstance) {
    let plague = card.counters.plague;
    hide(card, HIDDEN_TRAP_DEF_ID);
    card.counters.plague = plague;
}

/// The card keeps its place, nothing else.
fn hide(card: &mut CardInstance, def_id: &str) {
    card.def_id = def_id.to_string();
    card.radiant = false;
    card.vanilla = false;
    card.cost_mod = 0;
    card.cost_override = None;
    card.memory = IndexMap::new();
    card.granted_keywords = vec![];
    // R6554000: what a given Lucky or Unlucky cancelled, which would tell that it had one.
    card.given_luck_cancelled = None;
    card.buffs.attack = 0;
    card.buffs.health = 0;
    // R311: the library's shown-card record names it too.
    card.known_as = None;
    // R1714000: as `jackioh_ai::observe::to_placeholder` keeps nothing.
    card.counters = Counters::default();
    card.granted_tags = None;
    card.chinese = None;
    card.set_as = None;
    card.created = None;
    // R3536002, CLAUDE.md rule 7: no Evolve mark.
    card.evolved = None;
    card.enters_evolved = None;
    card.damage = 0;
    card.embiggen_cost_override = None;
    card.no_embiggen_premium = None;
    card.x = None;
    card.embiggened = None;
    card.return_to_hand_at_end_of_turn = None;
    card.tuning = None;
    card.brittle = None;
    card.enchantments = None;
}

/// R222, §9.1, §10.8: libraries, the opponent's hand bar Ground Truth (R4592003) and the hidden backrow
/// (R33, R686) become stand-ins. R5865300, R7599000: cards revealed one at a time keep their faces.
fn conceal_from(base: &mut GameState, viewer: PlayerId) {
    let opponent = opponent_of(viewer);
    // R4592003, R5865300: read before anything is blanked, as `view_for` does.
    let hand_shown = crate::revealed_hand::hand_revealed_to(base, opponent, viewer);
    let revealed: Vec<String> = crate::revealed_hand::revealed_hand_of(base, opponent)
        .iter()
        .map(|card| card.id.clone())
        .collect();
    base.transient_defs.insert(
        HIDDEN_CARD_DEF_ID.to_string(),
        stand_in(HIDDEN_CARD_DEF_ID, CardType::Spell),
    );
    base.transient_defs.insert(
        HIDDEN_TRAP_DEF_ID.to_string(),
        stand_in(HIDDEN_TRAP_DEF_ID, CardType::Trap),
    );
    if !hand_shown {
        for card in base.players[opponent].hand.iter_mut() {
            // R5865300: a card revealed one at a time keeps its face.
            if revealed.contains(&card.id) {
                continue;
            }
            hide(card, HIDDEN_CARD_DEF_ID);
        }
    }
    for player in [viewer, opponent] {
        for card in base.players[player].library.iter_mut() {
            hide(card, HIDDEN_CARD_DEF_ID);
        }
        // B5 E21, R447: buried face-down cards hide too. Traps first: `card_type_of` reads the state.
        let traps: Vec<String> = {
            let state: &GameState = base;
            let side = &state.players[player];
            side.backrow
                .iter()
                .flatten()
                .chain(side.backrow_piles.iter().flatten().flatten())
                .filter(|card| !crate::preview::backrow_is_public(state, card, viewer))
                .map(|card| card.id.clone())
                .collect()
        };
        if traps.is_empty() {
            continue;
        }
        let side = &mut base.players[player];
        for card in side.backrow.iter_mut().flatten() {
            if traps.contains(&card.id) {
                hide_shown_trap(card);
            }
        }
        for card in side.backrow_piles.iter_mut().flatten().flatten() {
            if traps.contains(&card.id) {
                hide(card, HIDDEN_TRAP_DEF_ID);
            }
        }
    }
    // R419, R686, R1714000: a snapshot's face-down trap becomes the stand-in.
    let mut history = base.board_history.take();
    for snapshot in history.iter_mut().flatten() {
        for player in [viewer, opponent] {
            let side = &mut snapshot.sides[player];
            for card in side.backrow.iter_mut().flatten() {
                if !crate::preview::backrow_is_public(base, card, viewer) {
                    hide_shown_trap(card);
                }
            }
            for card in side.backrow_piles.iter_mut().flatten().flatten() {
                if !crate::preview::backrow_is_public(base, card, viewer) {
                    hide(card, HIDDEN_TRAP_DEF_ID);
                }
            }
        }
    }
    base.board_history = history;
    // R1845000: no seat reads a hidden Nerf, its own hand's included.
    crate::state::forget_hidden_nerfs(base);
    // R5238001: a secret grant shows its disguise.
    crate::effects::secret_grant::believe_secret_grants(base, viewer);
}

/// R1714000: unreadable records go, as `redact` drops them (R185): opening decks (R676), Glitch boards
/// (R678), the other's last board (R417), secret choices (R865), a problem's key (R465), the other's
/// `secret_modes`. Continuations keep their shape.
fn forget_hidden_records(state: &GameState, base: &mut GameState, viewer: PlayerId) {
    let opponent = opponent_of(viewer);
    // R7599000: which of the viewer's own cards the opponent saw.
    base.players[viewer].revealed_hand_cards = None;
    base.opening = None;
    base.glitch_boards = None;
    if let Some(last_boards) = base.last_boards.as_mut() {
        *last_boards.slot(opponent) = None;
        if last_boards.is_empty() {
            base.last_boards = None;
        }
    }
    for secret in base.secrets.iter_mut().flatten() {
        if secret.owner == opponent && secret.revealed != Some(true) {
            secret.choice = None;
        }
    }
    let resumes = base
        .trigger_queue
        .iter_mut()
        .map(|entry| &mut entry.resume)
        .chain(base.work.iter_mut().map(|item| &mut item.resume))
        .chain(base.delayed.iter_mut().map(|entry| &mut entry.resume))
        .chain(base.pending.iter_mut().map(|pending| &mut pending.resume));
    for resume in resumes {
        resume.data.shift_remove(ANSWER_KEY);
        crate::secrets::scrub_secret_modes(state, resume, viewer);
    }
}

/// One candidate's score; `base`: `dry_run_base`'s copy.
pub fn score_def(
    state: &GameState,
    viewer: PlayerId,
    def: &CardDef,
    options: &ScorerOptions,
    base: Option<&mut GameState>,
) -> Scored {
    score_def_in(&AuraTable::lazy(state), viewer, def, options, base)
}

/// Through a sweep's `AuraTable` (#892).
pub fn score_def_in(
    auras: &AuraTable<'_>,
    viewer: PlayerId,
    def: &CardDef,
    options: &ScorerOptions,
    base: Option<&mut GameState>,
) -> Scored {
    let radiant = options.radiant == Some(true);
    let face = face_for(def, radiant);
    let has_base = base.is_some();
    let played = dry_run(auras.state(), viewer, def, radiant, base);
    score_parts(auras, viewer, def, face, played, has_base)
}

/// MD-D28, R1125: the judge's score of the viewer's own card, dry-run on `base`; `None` if not theirs to
/// play.
pub fn score_instance(
    state: &GameState,
    viewer: PlayerId,
    instance_id: &str,
    base: Option<&mut GameState>,
) -> Option<Scored> {
    let card = find_instance(state, instance_id)?.clone();
    if card.controller != viewer {
        return None;
    }
    let def = crate::catalog::def_of(Some(state), &card.def_id).clone();
    let face = face_for(&def, card.radiant).clone();
    let has_base = base.is_some();
    let played = match base {
        None => NOTHING,
        Some(base) => dry_run_card(state, viewer, &card, base),
    };
    let auras = AuraTable::lazy(state);
    Some(score_parts(&auras, viewer, &def, &face, played, has_base))
}

/// The shared half of `score_def` and `score_instance`.
fn score_parts(
    auras: &AuraTable<'_>,
    viewer: PlayerId,
    def: &CardDef,
    face: &CardFace,
    played: DryRun,
    has_base: bool,
) -> Scored {
    let state = auras.state();
    let enemy = opponent_of(viewer);
    let enemy_units = crate::zones::active_units_of(state, enemy);

    // A dry run's Charge swing beats the printed attack.
    let charge = if has_base {
        None
    } else {
        charge_hit(auras, viewer, def, face)
    };
    // R2201000: no lethal on a seat that cannot lose. R5183000: board and Charge hits are one series against
    // Armor; the body must add damage.
    let lethal = played.lethal
        || (crate::state::can_lose(state, enemy)
            && charge.is_some_and(|charge_hits| {
                let mut hits = board_hits(auras, viewer);
                let board = crate::damage::hero_hits_wearing(state, enemy, &hits);
                hits.extend(charge_hits);
                let total = crate::damage::hero_hits_wearing(state, enemy, &hits);
                total > board && total >= crate::duos_life::effective_life(state, enemy)
            }));

    let kills = killable_units(auras, &enemy_units, face);
    let clears = played.clears || (!enemy_units.is_empty() && kills >= enemy_units.len() as i32);

    let heals = state.players[viewer].hero.health < SCORER_LOW_HEALTH
        && (played.heals || heals_from_printed_data(face));

    let parts = ScoredParts {
        lethal: if lethal { SCORER_WEIGHTS.lethal } else { 0.0 },
        clear: if clears { SCORER_WEIGHTS.clears_board } else { 0.0 },
        kills: f64::from(kills) * SCORER_WEIGHTS.per_kill,
        heal: if heals { SCORER_WEIGHTS.heal } else { 0.0 },
        stats: stats_per_mana(def, face) * SCORER_WEIGHTS.stats_per_mana,
        draw: draw_value(def, face) * SCORER_WEIGHTS.draw_value,
    };

    let priority = if lethal {
        ScorePriority::Lethal
    } else if clears {
        ScorePriority::Clear
    } else if heals {
        ScorePriority::Heal
    } else {
        ScorePriority::Value
    };
    let score = parts.lethal + parts.clear + parts.kills + parts.heal + parts.stats + parts.draw;
    Scored {
        def: def.clone(),
        score,
        priority,
        parts,
    }
}

/// Higher score, then §5 index, then catalog id: ids are unique, so the order is total.
pub fn compare_scored(a: &Scored, b: &Scored) -> Ordering {
    if a.score != b.score {
        return b.score.partial_cmp(&a.score).unwrap_or(Ordering::Equal);
    }
    let by_index = index_rank(&a.def.index) - index_rank(&b.def.index);
    // NaN (two infinite ranks): the pair keeps its order.
    if by_index.is_nan() {
        return Ordering::Equal;
    }
    if by_index != 0.0 {
        return if by_index > 0.0 {
            Ordering::Greater
        } else {
            Ordering::Less
        };
    }
    if a.def.index != b.def.index {
        return if a.def.index < b.def.index {
            Ordering::Less
        } else {
            Ordering::Greater
        };
    }
    if a.def.id < b.def.id {
        Ordering::Less
    } else {
        Ordering::Greater
    }
}

/// R29, R1446: `candidate_defs`, best first.
pub fn rank(state: &GameState, viewer: PlayerId, options: &ScorerOptions) -> Vec<Scored> {
    rank_of(state, viewer, options, &candidate_defs())
}

/// R9665000: whether a ranking of `pool` cards dry-runs its card number `at`: every one in a game, and in a
/// search's world one in so many that about `SCORER_SEARCH_SAMPLE` are; the rest score by printed data.
pub fn dry_runs_in(state: &GameState, pool: usize, at: usize) -> bool {
    !state.searched.0 || at.is_multiple_of(pool.div_ceil(SCORER_SEARCH_SAMPLE).max(1))
}

/// Each card of `pool` scored, in its order: one copy for every dry run, each put back, and one aura table
/// (#892).
pub(crate) fn score_pool(
    state: &GameState,
    viewer: PlayerId,
    options: &ScorerOptions,
    pool: &[&CardDef],
) -> Vec<Scored> {
    let mut base = dry_run_base(state, viewer);
    let auras = AuraTable::lazy(state);
    pool.iter()
        .enumerate()
        .map(|(at, def)| {
            let base = base.as_mut().filter(|_| dry_runs_in(state, pool.len(), at));
            score_def_in(&auras, viewer, def, options, base)
        })
        .collect()
}

/// `rank` of the cards of `pool` alone.
fn rank_of(state: &GameState, viewer: PlayerId, options: &ScorerOptions, pool: &[&CardDef]) -> Vec<Scored> {
    let mut scored = score_pool(state, viewer, options, pool);
    scored.sort_by(compare_scored);
    scored
}

/// R29, §8 #97: the top `DISCOVER_OPTIONS`. R2204001, R2511001: a card whose `catalog::pair_key` a better
/// card holds is skipped (only carried v0.5.5–v0.5.7 catalogs pair cards).
pub fn top_three(state: &GameState, viewer: PlayerId, options: &ScorerOptions) -> Vec<Scored> {
    first_three(rank(state, viewer, options))
}

/// R9663090 (VG+ #2): `top_three` of the cards of `set` alone.
pub fn top_three_of(
    state: &GameState,
    viewer: PlayerId,
    options: &ScorerOptions,
    set: SetName,
) -> Vec<Scored> {
    let pool: Vec<&CardDef> = candidate_defs()
        .into_iter()
        .filter(|def| def.set == set)
        .collect();
    first_three(rank_of(state, viewer, options, &pool))
}

fn first_three(ranked: Vec<Scored>) -> Vec<Scored> {
    let mut pairs: Vec<String> = Vec::new();
    ranked
        .into_iter()
        .filter(|scored| {
            let key = crate::catalog::pair_key(&scored.def).to_string();
            let fresh = !pairs.contains(&key);
            if fresh {
                pairs.push(key);
            }
            fresh
        })
        .take(DISCOVER_OPTIONS as usize)
        .collect()
}
