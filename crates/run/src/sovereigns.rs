//! #6063 part 6: the Vainglorious Sovereigns in the dungeon run (`docs/vainglorious-sovereigns-set.md`,
//! §15.15): `sovereigns.json`'s auras and encounters (R6063502), dealt onto the map (R6063503) at their
//! difficulty step (R6063504), their fight's setup (R6063505) and the tiered campfire (R6063506).

use jackioh_engine::catalog::made_by_a_rule;
use jackioh_engine::config::{DRAWS_PER_TURN, HAND_CAP, HUMAN_HANDICAP, Handicap, ManaCurve};
use jackioh_engine::rng::Rng;
use jackioh_engine::setup::opening_draw_for;
use jackioh_engine::state::{ArtifactSeed, DeckOrder};
use jackioh_engine::wire::{CardCost, CardDefs, CardType, DeckMark, PlayerId, PrintedRarity, SetName};
use serde::{Deserialize, Serialize};

use crate::config::{
    RUN_ACT_ROWS, RUN_ARTIFACT_RARITY_TIERS, RUN_CAMPFIRE_TIERS, RUN_ENCOUNTER_STEP_MAX,
    RUN_ENCOUNTER_WEIGHTS, RUN_FORAGE_OFFERS, RUN_FORAGE_TIERS, RUN_MEDITATE_REMOVE, RUN_PREPARE,
    RUN_REST_COSTS, RUN_SMITH_TIERS,
};
use crate::{
    RunAction, RunContent, RunCurseDef, RunEnemy, RunFightEffect, RunNodeKind, RunPassiveDef, RunPassiveKind,
    RunPhase, RunState, RunTier, by, card_def, distinct, gain_artifact, held_ids, make_radiant, passive_def,
    run_catalog_content, weighted,
};

/// VS2: a Boss Aura, an enemy's resources (R6063505 turns it into the enemy's handicap).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RunAuraDef {
    pub id: String,
    /// Its Artifact card (#O1–#O6), which the fight's rail shows.
    pub card: String,
    /// The seat's max mana at each of its turns, the last held (R6063000).
    pub curve: Vec<i32>,
    /// The cards of its opening hand.
    pub opening_hand: i32,
    /// The cards it draws at the start of each turn.
    pub draws: i32,
    pub hand_cap: i32,
    /// Whether it is dealt The Coin as the second seat.
    pub coin: bool,
}

/// One tier an encounter stands on: its hero health there and the difficulty step it plays (VS8).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RunEncounterTier {
    pub tier: usize,
    #[serde(default)]
    pub health: i32,
    #[serde(default)]
    pub step: u8,
}

/// A row of an encounter's decklist: a catalog id, Tokens included (VS7.2), and its copies.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RunDeckRow {
    pub card: String,
    pub count: usize,
}

/// An artifact an encounter carries at a step.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RunStepArtifact {
    pub id: String,
    #[serde(default)]
    pub radiant: bool,
}

/// VS8: one difficulty step, written out whole: its own artifacts and the cards its deck deals Radiant.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RunEncounterStep {
    pub artifacts: Vec<RunStepArtifact>,
    #[serde(default)]
    pub radiant: Vec<String>,
    /// For the designer: what the step leaves out, read by no code.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub note: Option<String>,
}

/// VS7: an encounter. One with no deck is not written yet and never dealt; nor is a loot room.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RunEncounterDef {
    /// The designer's number, #1–#64.
    pub number: u32,
    pub id: String,
    pub name: String,
    /// The fight node it stands on: a fight, an elite, a mini-boss or a boss.
    pub kind: RunNodeKind,
    /// How often it is dealt (VS9's weights).
    pub rarity: PrintedRarity,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub loot: bool,
    pub tiers: Vec<RunEncounterTier>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub aura: Option<String>,
    /// It carries the Regenerating Deck (#O7).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub regenerating: bool,
    /// Its deck's stated size, which its rows sum to.
    #[serde(default)]
    pub size: usize,
    #[serde(default)]
    pub deck: Vec<RunDeckRow>,
    /// Its opening-hand rules (R6063501).
    #[serde(default)]
    pub opening: DeckOrder,
    #[serde(default)]
    pub steps: Vec<RunEncounterStep>,
}

/// R6063502: the Sovereigns' data a run deals them from.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct RunSovereigns {
    pub auras: Vec<RunAuraDef>,
    /// The Regenerating Deck's Artifact card (#O7).
    pub regenerating_deck: String,
    pub encounters: Vec<RunEncounterDef>,
}

/// R6063503: an encounter as the map dealt it, at its step: what its fight's setup and the map show.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct RunEncounterAt {
    pub number: u32,
    pub step: u8,
    /// Its aura's id in `RunSovereigns.auras`.
    pub aura: String,
    pub health: i32,
    /// Its aura's card, the Regenerating Deck when it carries it, then its own at its step.
    pub artifacts: Vec<ArtifactSeed>,
    /// The cards its deck deals Radiant at its step.
    pub radiant: Vec<String>,
    pub order: DeckOrder,
}

/// VS5: a campfire's tier, by its act.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub enum RunCampfireTier {
    Comfy,
    Cozy,
    CozyComfy,
}

impl RunCampfireTier {
    /// Its row in `config.rs`'s campfire tables.
    pub fn index(self) -> usize {
        match self {
            RunCampfireTier::Comfy => 0,
            RunCampfireTier::Cozy => 1,
            RunCampfireTier::CozyComfy => 2,
        }
    }
}

/// R6063506: what a tier's five choices do, for the screens (CLAUDE.md rule 9).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct RunCampfireTierRow {
    pub tier: RunCampfireTier,
    /// `RUN_MEDITATE_REMOVE`.
    pub meditate: usize,
    /// `RUN_REST_COSTS`: none for any card.
    pub rest_costs: Option<(i32, i32)>,
    /// `RUN_SMITH_TIERS`: none for any.
    pub smith: Option<Vec<RunTier>>,
    /// `RUN_FORAGE_TIERS`: none for any.
    pub forage: Option<Vec<RunTier>>,
    /// `RUN_PREPARE`.
    pub prepare: i32,
}

/// `sovereigns.json` as written.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct SovereignsFile {
    pub(crate) auras: Vec<RunAuraDef>,
    pub(crate) regenerating_deck: String,
    pub(crate) unobtainable: Vec<String>,
    pub(crate) curses: Vec<RunCurseDef>,
    pub(crate) encounters: Vec<RunEncounterDef>,
}

pub(crate) fn sovereigns_file() -> SovereignsFile {
    serde_json::from_str(include_str!("sovereigns.json")).expect("sovereigns.json is valid")
}

/// R6063502: `run_catalog_content`, plus the Sovereigns: their auras and every encounter whose cards the
/// catalog holds, their cards in the pool (boss cards, §15.6), their Obtainable Artifacts as player
/// artifacts of their rarity's tier (VS4), and their curses.
pub fn run_sovereigns_content(catalog: &CardDefs) -> RunContent {
    let file = sovereigns_file();
    let mut content = run_catalog_content(catalog);
    let set = |def: &&jackioh_engine::wire::CardDef| def.set == SetName::VaingloriousSovereigns;
    for def in catalog.values().filter(set) {
        let Ok(rarity) = def.rarity.as_str().parse::<PrintedRarity>() else {
            continue;
        };
        if def.type_ == CardType::Artifact {
            if !file.unobtainable.contains(&def.id) {
                content.passives.push(RunPassiveDef {
                    id: def.id.clone(),
                    name: def.name.clone(),
                    kind: RunPassiveKind::Combat,
                    text: def.base.text.clone(),
                    tier: Some(by_rarity(rarity)),
                    effect: None,
                    fight_effect: None,
                    starter: false,
                    unobtainable: false,
                    god: None,
                    card: true,
                });
            }
        } else if !made_by_a_rule(def) {
            content.pool.push(crate::fight::pool_card(def, rarity));
        }
    }
    content.curses.extend(file.curses);
    let known = |id: &String| catalog.contains_key(id);
    let encounters = file
        .encounters
        .into_iter()
        .filter(|e| e.deck.iter().all(|row| known(&row.card)))
        .filter(|e| e.steps.iter().flat_map(|s| &s.artifacts).all(|a| known(&a.id)))
        .collect();
    content.sovereigns = Some(RunSovereigns {
        auras: file.auras,
        regenerating_deck: file.regenerating_deck,
        encounters,
    });
    content
}

/// VS4: an artifact card's run tier.
fn by_rarity(rarity: PrintedRarity) -> RunTier {
    RUN_ARTIFACT_RARITY_TIERS
        .iter()
        .find(|(at, _)| *at == rarity)
        .map_or(RunTier::Bronze, |(_, tier)| *tier)
}

/// R6063504: how many steps the run's curses raise every encounter.
pub(crate) fn step_raise(curses: &[String], content: &RunContent) -> u8 {
    let raise: i32 = curses
        .iter()
        .filter_map(|id| content.curses.iter().find(|c| &c.id == id))
        .filter_map(|c| match c.fight_effect {
            Some(RunFightEffect::EnemyStep { n }) => Some(n.max(0)),
            _ => None,
        })
        .sum();
    u8::try_from(raise).unwrap_or(u8::MAX)
}

/// R6063503: an encounter of `kind` whose tiers hold `tier` and that has a deck, by rarity, none in
/// `met` while another is left; `None` when none is written.
pub(crate) fn deal_encounter(
    data: &RunSovereigns,
    kind: RunNodeKind,
    tier: usize,
    raise: u8,
    met: &mut Vec<String>,
    rng: &mut Rng,
) -> Option<RunEnemy> {
    let open: Vec<&RunEncounterDef> = data
        .encounters
        .iter()
        .filter(|e| e.kind == kind && !e.loot && !e.deck.is_empty())
        .filter(|e| e.tiers.iter().any(|row| row.tier == tier))
        .collect();
    let fresh: Vec<&RunEncounterDef> = open.iter().copied().filter(|e| !met.contains(&e.id)).collect();
    let pool = if fresh.is_empty() { open } else { fresh };
    if pool.is_empty() {
        return None;
    }
    let weights: Vec<(usize, i32)> = pool
        .iter()
        .enumerate()
        .map(|(at, e)| (at, by(&RUN_ENCOUNTER_WEIGHTS, e.rarity)))
        .collect();
    let def = pool[weighted(&weights, rng)];
    met.push(def.id.clone());
    let step = def
        .tiers
        .iter()
        .find(|row| row.tier == tier)
        .map_or(1, |row| row.step.max(1))
        .saturating_add(raise);
    at_step(data, def, tier, step)
}

/// R6063504: the encounter `id` at `tier` and `step`, as the map would deal it: `step` is held to 1 up to
/// its last written step and `RUN_ENCOUNTER_STEP_MAX`. `None` for an id, tier or aura the content lacks.
/// One encounter's fight can be played headless from it (`run_fight_setup` on a node holding it).
pub fn run_encounter_enemy(content: &RunContent, id: &str, tier: usize, step: u8) -> Option<RunEnemy> {
    let data = content.sovereigns.as_ref()?;
    let def = data.encounters.iter().find(|e| e.id == id)?;
    at_step(data, def, tier, step)
}

fn at_step(data: &RunSovereigns, def: &RunEncounterDef, tier: usize, step: u8) -> Option<RunEnemy> {
    let row = def.tiers.iter().find(|row| row.tier == tier)?;
    let last = u8::try_from(def.steps.len())
        .unwrap_or(u8::MAX)
        .min(RUN_ENCOUNTER_STEP_MAX);
    let step = step.clamp(1, last.max(1));
    let written = def.steps.get(usize::from(step) - 1)?;
    let aura = data.auras.iter().find(|a| def.aura.as_ref() == Some(&a.id))?;
    let mut artifacts = vec![ArtifactSeed {
        id: aura.card.clone(),
        radiant: false,
    }];
    if def.regenerating {
        artifacts.push(ArtifactSeed {
            id: data.regenerating_deck.clone(),
            radiant: false,
        });
    }
    artifacts.extend(written.artifacts.iter().map(|a| ArtifactSeed {
        id: a.id.clone(),
        radiant: a.radiant,
    }));
    Some(RunEnemy {
        id: def.id.clone(),
        name: def.name.clone(),
        tier,
        deck: def
            .deck
            .iter()
            .flat_map(|row| std::iter::repeat_n(row.card.clone(), row.count))
            .collect(),
        artifacts: artifacts.iter().map(|a| a.id.clone()).collect(),
        encounter: Some(RunEncounterAt {
            number: def.number,
            step,
            aura: aura.id.clone(),
            health: row.health,
            artifacts,
            radiant: written.radiant.clone(),
            order: def.opening.clone(),
        }),
    })
}

/// R6063505: an encounter's side of its fight over `deck` (its deck as the fight deals it): its aura as
/// handicap fields, its health, its copies and Tokens (R6063500), the Regenerating Deck, and the marks of
/// the cards it deals Radiant. `None` when the content lacks its aura.
pub(crate) fn encounter_side(
    data: &RunSovereigns,
    at: &RunEncounterAt,
    deck: &[String],
) -> Option<(Handicap, Vec<DeckMark>)> {
    let aura = data.auras.iter().find(|a| a.id == at.aura)?;
    let most = deck
        .iter()
        .map(|id| deck.iter().filter(|other| *other == id).count())
        .max()
        .unwrap_or(1);
    let handicap = Handicap {
        deck_size: i32::try_from(deck.len()).unwrap_or(i32::MAX),
        hero_health: Some(at.health),
        mana_curve: ManaCurve::new(&aura.curve),
        extra_opening_cards: (aura.opening_hand - opening_draw_for(PlayerId::P2)).max(0),
        extra_draws_per_turn: (aura.draws - DRAWS_PER_TURN).max(0),
        hand_cap: (aura.hand_cap != HAND_CAP).then_some(aura.hand_cap),
        opening_coins: (!aura.coin).then_some(0),
        deck_copies: (most > 1).then(|| i32::try_from(most).unwrap_or(i32::MAX)),
        regenerating_deck: at
            .artifacts
            .iter()
            .any(|a| a.id == data.regenerating_deck)
            .then_some(true),
        written_deck: Some(true),
        ..HUMAN_HANDICAP
    };
    let marks = deck
        .iter()
        .enumerate()
        .filter(|(_, id)| at.radiant.contains(id))
        .map(|(index, _)| DeckMark {
            index,
            radiant: true,
            upgrades: 0,
        })
        .collect();
    Some((handicap, marks))
}

/// R6063505: a card's cost as a campfire's Rest reads it.
pub(crate) fn printed_cost(cost: &CardCost) -> i32 {
    match *cost {
        CardCost::Fixed(n) => n,
        CardCost::X => 0,
        CardCost::Embiggen { base, .. } => base,
    }
}

/// R6063506: a campfire as it is entered: a Sovereigns run's of its act's tier, its Forage offers dealt
/// (`RUN_FORAGE_OFFERS` artifacts of the tier's that the run does not hold); else §15.8's.
pub(crate) fn campfire(state: &RunState, content: &RunContent, rng: &mut Rng) -> RunPhase {
    if content.sovereigns.is_none() {
        return RunPhase::Campfire;
    }
    let act = state.row.map_or(0, |row| row / (RUN_ACT_ROWS + 1));
    let tier = RUN_CAMPFIRE_TIERS
        .get(act)
        .or(RUN_CAMPFIRE_TIERS.last())
        .copied()
        .unwrap_or(RunCampfireTier::Comfy);
    let held = held_ids(state);
    let open: Vec<String> = content
        .passives
        .iter()
        .filter(|p| matches!(p.kind, RunPassiveKind::Combat | RunPassiveKind::Economic))
        .filter(|p| !p.unobtainable && !held.contains(&p.id.as_str()))
        .filter(|p| of_tiers(RUN_FORAGE_TIERS[tier.index()], p.tier))
        .map(|p| p.id.clone())
        .collect();
    let forage = rng.shuffle(&open).into_iter().take(RUN_FORAGE_OFFERS).collect();
    RunPhase::TieredCampfire { tier, forage }
}

/// Whether an artifact of `tier` is among `tiers`, none meaning any.
fn of_tiers(tiers: Option<&[RunTier]>, tier: Option<RunTier>) -> bool {
    tiers.is_none_or(|tiers| tier.is_some_and(|t| tiers.contains(&t)))
}

/// R6063506: one choice at a tiered campfire.
pub(crate) fn tend(
    state: &mut RunState,
    content: &RunContent,
    tier: RunCampfireTier,
    forage: &[String],
    action: &RunAction,
) -> Result<(), String> {
    let at = tier.index();
    match action {
        RunAction::RemoveCards { indices } => {
            let mut picked = distinct(indices.iter().copied());
            let most = RUN_MEDITATE_REMOVE[at];
            if picked.is_empty() || picked.len() != indices.len() || picked.len() > most {
                return Err(format!("meditate removes 1 to {most} different cards"));
            }
            if picked.iter().any(|i| *i >= state.deck.len()) || state.deck.len() <= picked.len() {
                return Err("no such cards to remove: one card always stays".into());
            }
            picked.sort_unstable_by(|a, b| b.cmp(a));
            for i in &picked {
                state.deck.remove(*i);
            }
            state.stats.cards_removed += i32::try_from(picked.len()).unwrap_or(0);
        }
        RunAction::MakeRadiant { index } => {
            let card = state.deck.get(*index).ok_or("no such card")?;
            if let Some((least, most)) = RUN_REST_COSTS[at] {
                let cost = card_def(content, &card.id).map_or(0, |c| c.cost);
                if cost < least || cost > most {
                    return Err(format!("rest makes a card costing {least} to {most} Radiant"));
                }
            }
            make_radiant(state, *index)?;
        }
        RunAction::Smith { index } => {
            let held = state.artifacts.get(*index).ok_or("no such relic")?;
            let def = passive_def(content, &held.id)
                .filter(|def| def.card)
                .ok_or("only a relic that is a card is smithed")?;
            if held.radiant {
                return Err(format!("{} is Radiant already", held.id));
            }
            if !of_tiers(RUN_SMITH_TIERS[at], def.tier) {
                return Err(format!("this campfire cannot smith {}", held.id));
            }
            state.artifacts[*index].radiant = true;
        }
        RunAction::Forage { index } => {
            if let Some(i) = index {
                let id = forage.get(*i).ok_or("no such relic")?.clone();
                gain_artifact(state, content, id);
            }
        }
        RunAction::Prepare => state.prepare = RUN_PREPARE[at],
        other => return Err(format!("{other:?} is not an answer to a {tier:?} campfire")),
    }
    Ok(())
}

/// R6063506: `config.rs`'s campfire tiers, for `run_constants`.
pub(crate) fn campfire_tier_rows() -> Vec<RunCampfireTierRow> {
    [
        RunCampfireTier::Comfy,
        RunCampfireTier::Cozy,
        RunCampfireTier::CozyComfy,
    ]
    .into_iter()
    .map(|tier| {
        let at = tier.index();
        RunCampfireTierRow {
            tier,
            meditate: RUN_MEDITATE_REMOVE[at],
            rest_costs: RUN_REST_COSTS[at],
            smith: RUN_SMITH_TIERS[at].map(<[RunTier]>::to_vec),
            forage: RUN_FORAGE_TIERS[at].map(<[RunTier]>::to_vec),
            prepare: RUN_PREPARE[at],
        }
    })
    .collect()
}
