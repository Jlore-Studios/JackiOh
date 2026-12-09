//! DR14 part B: the run's content from the catalog, a fight's game setup, and its report. The run
//! still plays no game itself: the caller starts one from `run_fight_setup` and sends the
//! `RunAction::FightOver` that `run_fight_report` folds from the finished game.

use jackioh_engine::catalog::{deckable, registered_catalog};
use jackioh_engine::combat::attack_target_of;
use jackioh_engine::config::{HUMAN_HANDICAP, Handicap, ManaCurve};
use jackioh_engine::damage::DamageTarget;
use jackioh_engine::reduce::{begin_game, reduce};
use jackioh_engine::replay::ReplayInput;
use jackioh_engine::state::{
    ArtifactSeed, CreateGameOptions, DeckOrder, GameState, SetupKind, create_recorded_game,
    starting_hero_health, validate_setup,
};
use jackioh_engine::wire::{
    CardDef, CardDefs, DeckMark, GameEvent, GameOverReason, PerPlayerOpt, PlayerId, PrintedRarity, Winner,
};
use serde::{Deserialize, Serialize};

use crate::config::{RUN_ELITE_TIERS, RUN_STARTER_CARDS, RUN_TIERS};
use crate::sovereigns::{encounter_side, printed_cost};
use crate::{
    RunAction, RunContent, RunEnemy, RunFightEffect, RunNodeKind, RunPassiveKind, RunPoolCard, RunState,
    passive_def, run_enemy, run_node, run_placeholder_content,
};

/// What the caller hands `createGame` for the fight being played: the human is P1, the enemy P2.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct RunFightSetup {
    /// The game's seed, `"{run seed}-{row}-{col}"`: one run meets one deal at each node (DR2).
    pub seed: String,
    /// The run deck's ids, in the run's order, which `human_marks` index.
    pub human_deck: Vec<String>,
    /// `HUMAN_HANDICAP`, its `deck_size` the deck's length and its `hero_health` the run's HP (DR5),
    /// then each Combat artifact held, once per level (R2922001).
    pub human_handicap: Handicap,
    /// Each Radiant card of the run deck, and each buffed one with its buffs as upgrades.
    pub human_marks: Vec<DeckMark>,
    pub enemy_deck: Vec<String>,
    /// R3586001: its tier's row of `RUN_TIERS`, an elite's of `RUN_ELITE_TIERS`, hero health included,
    /// its `deck_size` the enemy deck's length, then each curse taken (R2922001).
    pub enemy_handicap: Handicap,
    pub enemy: RunEnemy,
    /// R6063505: the human's held artifacts that are cards, each Radiant once Smithed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<ArtifactSeed>>", optional))]
    pub human_artifacts: Vec<ArtifactSeed>,
    /// R6063505: an encounter's artifacts at its step: its aura's card, the Regenerating Deck, its own.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<ArtifactSeed>>", optional))]
    pub enemy_artifacts: Vec<ArtifactSeed>,
    /// R6063505: the encounter's cards its step deals Radiant, indexing `enemy_deck`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<DeckMark>>", optional))]
    pub enemy_marks: Vec<DeckMark>,
    /// R6063501: the encounter's opening-hand rules.
    #[serde(default, skip_serializing_if = "DeckOrder::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<DeckOrder>", optional))]
    pub enemy_order: DeckOrder,
}

/// DR14: the content a run on the cards that ship deals from. The pool is every card a deck may hold
/// (`deckable`: no token, a set that ships, no card only a rule makes), with its rarity, set, type and
/// tags. The starting cards are `RUN_STARTER_CARDS`. The enemies, passives, events and curses are
/// `run_placeholder_content`'s until the designer's lists land, each enemy's own cards kept only where
/// the pool holds them, so no pseudo boss card is dealt while the Boss set has none.
pub fn run_catalog_content(catalog: &CardDefs) -> RunContent {
    let pool: Vec<RunPoolCard> = catalog
        .values()
        .filter(|def| deckable(def))
        // A token's is the only rarity no card prints, and `deckable` has left out the tokens.
        .filter_map(|def| Some(pool_card(def, def.rarity.as_str().parse().ok()?)))
        .collect();
    let placeholder = run_placeholder_content();
    let mut enemies = placeholder.enemies;
    for enemy in &mut enemies {
        enemy.deck.retain(|id| pool.iter().any(|card| &card.id == id));
    }
    RunContent {
        pool,
        starter_access: RUN_STARTER_CARDS.iter().map(|id| (*id).to_string()).collect(),
        enemies,
        passives: placeholder.passives,
        events: placeholder.events,
        curses: placeholder.curses,
        sovereigns: None,
    }
}

/// A catalog card as the run's pool holds it.
pub(crate) fn pool_card(def: &CardDef, rarity: PrintedRarity) -> RunPoolCard {
    RunPoolCard {
        id: def.id.clone(),
        name: def.name.clone(),
        rarity,
        set: def.set,
        card_type: def.type_,
        tags: def.tags.iter().map(|tag| tag.as_str().to_string()).collect(),
        cost: printed_cost(&def.cost),
    }
}

/// A deck's length as a handicap's `deck_size`.
fn deck_size(deck: &[String]) -> i32 {
    i32::try_from(deck.len()).unwrap_or(i32::MAX)
}

/// R2922001: one fight effect, `times` over, on the two seats' handicaps. A negative amount counts as
/// none, so every setup stays one the engine takes.
fn apply_fight_effect(effect: RunFightEffect, times: i32, human: &mut Handicap, enemy: &mut Handicap) {
    let grow = |n: i32| n.max(0).saturating_mul(times.max(0));
    match effect {
        RunFightEffect::EnemyHealth { n } => {
            enemy.hero_health = Some(starting_hero_health(Some(enemy)).saturating_add(grow(n)));
        }
        RunFightEffect::EnemyOpeningCards { n } => {
            enemy.extra_opening_cards = enemy.extra_opening_cards.saturating_add(grow(n));
        }
        // R6063505: a seat on a mana curve gains the crystals at every turn of its curve.
        RunFightEffect::EnemyMana { n } => match enemy.mana_curve {
            Some(curve) => {
                let raised: Vec<i32> = curve
                    .turns()
                    .iter()
                    .map(|mana| mana.saturating_add(grow(n)))
                    .collect();
                enemy.mana_curve = ManaCurve::new(&raised);
            }
            None => {
                enemy.mana_bonus = enemy.mana_bonus.saturating_add(grow(n));
                enemy.mana_cap = enemy.mana_cap.saturating_add(grow(n));
            }
        },
        RunFightEffect::OwnOpeningCards { n } => {
            human.extra_opening_cards = human.extra_opening_cards.saturating_add(grow(n));
        }
        RunFightEffect::OwnArmor { n } => {
            let armor = human.hero_armor.unwrap_or(0).saturating_add(grow(n));
            human.hero_armor = (armor > 0).then_some(armor);
        }
        // R6063504: dealt with the map, so nothing at the fight.
        RunFightEffect::EnemyStep { .. } => {}
    }
}

/// R3586001: the enemy's handicap and hero health at `tier` on a node of `kind`: an elite's row of
/// `RUN_ELITE_TIERS`, every other fight's of `RUN_TIERS`; none for a tier its table lacks.
fn tier_handicap(kind: RunNodeKind, tier: usize) -> Option<Handicap> {
    if kind == RunNodeKind::Elite {
        RUN_ELITE_TIERS
            .iter()
            .find(|(at, _)| *at == tier)
            .map(|(_, row)| *row)
    } else {
        tier.checked_sub(1)
            .and_then(|index| RUN_TIERS.get(index))
            .copied()
    }
}

/// DR5, DR14: the setup of the fight being played, `None` outside `RunPhase::Fight` or at a tier no
/// table holds. R3586001: the enemy plays its tier's row. R2922001: then each curse taken strengthens
/// the enemy once and each Combat artifact held helps the human once per level.
pub fn run_fight_setup(state: &RunState, content: &RunContent) -> Option<RunFightSetup> {
    let enemy = run_enemy(state)?;
    let row = state.row?;
    // R3496000: a fight's game is built under the current catalog, as a fight started today is: a
    // card the run holds that the catalog no longer knows is left out of the fight's deck, and stays
    // in the run.
    let catalog = registered_catalog();
    let kept: Vec<usize> = state
        .deck
        .iter()
        .enumerate()
        .filter(|(_, card)| catalog.contains_key(&card.id))
        .map(|(index, _)| index)
        .collect();
    let human_deck: Vec<String> = kept.iter().map(|&index| state.deck[index].id.clone()).collect();
    let human_marks: Vec<DeckMark> = kept
        .iter()
        .enumerate()
        .filter(|&(_, &index)| state.deck[index].radiant || state.deck[index].buffs > 0)
        .map(|(index, &at)| DeckMark {
            index,
            radiant: state.deck[at].radiant,
            upgrades: state.deck[at].buffs,
        })
        .collect();
    let enemy_deck: Vec<String> = enemy
        .deck
        .iter()
        .filter(|id| catalog.contains_key(*id))
        .cloned()
        .collect();
    let prepare = (state.prepare > 0).then_some(state.prepare);
    let mut human_handicap = Handicap {
        deck_size: deck_size(&human_deck),
        hero_health: Some(state.hp),
        // R6063506: a campfire's Prepare.
        extra_opening_cards: HUMAN_HANDICAP.extra_opening_cards + prepare.unwrap_or(0),
        turn_one_mana: prepare,
        // R6063500: a Sovereigns run's deck may hold the held set's cards its packs dealt.
        written_deck: content.sovereigns.as_ref().map(|_| true),
        ..HUMAN_HANDICAP
    };
    // R6063505: an encounter plays its aura and its own health; any other enemy its tier's row.
    let (mut enemy_handicap, enemy_marks) = match (&enemy.encounter, &content.sovereigns) {
        (Some(at), Some(data)) => encounter_side(data, at, &enemy_deck)?,
        _ => {
            let tier = tier_handicap(run_node(state)?.kind, enemy.tier)?;
            let handicap = Handicap {
                deck_size: deck_size(&enemy_deck),
                ..tier
            };
            (handicap, Vec::new())
        }
    };
    let encounter = enemy.encounter.as_ref();
    let human_artifacts = state
        .artifacts
        .iter()
        .filter(|held| passive_def(content, &held.id).is_some_and(|def| def.card))
        .map(|held| ArtifactSeed {
            id: held.id.clone(),
            radiant: held.radiant,
        })
        .collect();
    // R2922001: after the tier's row, each curse taken once and each Combat artifact held once per
    // level.
    let curses = state
        .curses
        .iter()
        .filter_map(|id| content.curses.iter().find(|c| &c.id == id))
        .filter_map(|curse| curse.fight_effect.map(|effect| (effect, 1)));
    let artifacts = state.artifacts.iter().filter_map(|held| {
        passive_def(content, &held.id)
            .filter(|def| def.kind == RunPassiveKind::Combat)
            .and_then(|def| def.fight_effect)
            .map(|effect| (effect, held.level))
    });
    for (effect, times) in curses.chain(artifacts) {
        apply_fight_effect(effect, times, &mut human_handicap, &mut enemy_handicap);
    }
    Some(RunFightSetup {
        seed: format!("{}-{row}-{}", state.seed, state.col),
        human_handicap,
        human_deck,
        human_marks,
        enemy_deck,
        enemy_handicap,
        enemy: enemy.clone(),
        human_artifacts,
        enemy_artifacts: encounter.map(|at| at.artifacts.clone()).unwrap_or_default(),
        enemy_marks,
        enemy_order: encounter.map(|at| at.order.clone()).unwrap_or_default(),
    })
}

/// The `createGame` options a fight's setup makes, the human at `human`. A list with nothing in it is no
/// key, so a fight without marks, artifacts or an order is created and hashes as before (DR14 B3).
pub fn run_fight_options(setup: &RunFightSetup, human: PlayerId) -> CreateGameOptions {
    fn seats<T>(human: PlayerId, own: Option<T>, enemy: Option<T>) -> Option<PerPlayerOpt<T>> {
        let (p1, p2) = match human {
            PlayerId::P1 => (own, enemy),
            PlayerId::P2 => (enemy, own),
        };
        (p1.is_some() || p2.is_some()).then_some(PerPlayerOpt { p1, p2 })
    }
    fn listed<T: Clone>(list: &[T]) -> Option<Vec<T>> {
        (!list.is_empty()).then(|| list.to_vec())
    }
    let decks = match human {
        PlayerId::P1 => (setup.human_deck.clone(), setup.enemy_deck.clone()),
        PlayerId::P2 => (setup.enemy_deck.clone(), setup.human_deck.clone()),
    };
    let order = (!setup.enemy_order.is_empty()).then(|| setup.enemy_order.clone());
    CreateGameOptions {
        seed: setup.seed.clone(),
        decks,
        handicaps: seats(human, Some(setup.human_handicap), Some(setup.enemy_handicap)),
        deck_marks: seats(human, listed(&setup.human_marks), listed(&setup.enemy_marks)),
        artifacts: seats(
            human,
            listed(&setup.human_artifacts),
            listed(&setup.enemy_artifacts),
        ),
        deck_order: seats(human, None, order),
        ..CreateGameOptions::default()
    }
}

/// The seat whose side a damaged or healed target (a hero or a unit) is on: the unit's controller as
/// the step began, or, for a unit the step brought in, as it ended.
fn side_of(target_id: &str, before: &GameState, after: &GameState) -> Option<PlayerId> {
    match attack_target_of(before, target_id).or_else(|| attack_target_of(after, target_id))? {
        DamageTarget::Hero { player } => Some(player),
        DamageTarget::Unit { instance } => Some(instance.controller),
    }
}

/// What a fight's report sums over its events.
#[derive(Default)]
struct Tally {
    damage_dealt: i32,
    healing_done: i32,
    cards_drawn: i32,
}

impl Tally {
    /// One step's events, `before` and `after` the states around them.
    fn read(&mut self, human: PlayerId, before: &GameState, events: &[GameEvent], after: &GameState) {
        for event in events {
            match event {
                GameEvent::Damage {
                    target_id, amount, ..
                } if side_of(target_id, before, after) == Some(human.opponent()) => {
                    self.damage_dealt += amount;
                }
                GameEvent::Healed {
                    target_id, amount, ..
                } if side_of(target_id, before, after) == Some(human) => {
                    self.healing_done += amount;
                }
                // A turn's draw or a card's: the opening deal has no `turnDraw`, and a fatigue draw
                // draws no card.
                GameEvent::Drawn {
                    player,
                    turn_draw: Some(_),
                    ..
                } if *player == human => self.cards_drawn += 1,
                _ => {}
            }
        }
    }
}

/// R4852000: `run_fight_report`'s refusal of a game a Glitch voided (R679), which has no result.
pub(crate) const VOIDED_FIGHT: &str = "a Glitch voided the fight, so it never happened: it is dealt again";

/// DR14: the `RunAction::FightOver` a finished fight sends, folded from its record as `summarize_game`
/// folds one (an action the engine refuses is skipped). `won` is `human`'s win; `hp` its hero's health
/// at the end; `damage_dealt` every `damage` event's amount on a target the enemy controls, its hero
/// or a unit; `healing_done` every `healed` event's on `human`'s side; `cards_drawn` `human`'s draws
/// after the opening deal; `turns` the game's. A setup the engine refuses, a game with no result, or
/// one a Glitch voided (R4852000: it never happened, R679, and the run deals it again), is refused.
pub fn run_fight_report(game: &ReplayInput, human: PlayerId) -> Result<RunAction, String> {
    let (reason, action) = fight_report(game, human)?;
    // R4852000: a voided fight is no "other end" of §15.6: it reports nothing, and the run stays on it.
    if reason == GameOverReason::Voided {
        return Err(VOIDED_FIGHT.to_string());
    }
    Ok(action)
}

/// DR14: the fold behind `run_fight_report`: the `FightOver` a finished game sends with the reason it
/// ended, a void read as any other end (no winner, so no win). `run_fight_report` refuses a void
/// (R4852000); `assault_fight_report` refuses a void too ([[R4999000]]).
pub(crate) fn fight_report(
    game: &ReplayInput,
    human: PlayerId,
) -> Result<(GameOverReason, RunAction), String> {
    // The fold's JSON is `createGame`'s plus its `log` (as the browser's `fold` reads it), so every
    // setup field the record carries, the deck marks among them, reaches the game unnamed here.
    let options: CreateGameOptions = serde_json::to_value(game)
        .and_then(serde_json::from_value)
        .map_err(|e| e.to_string())?;
    let catalog: &CardDefs = match &options.catalog {
        Some(catalog) => catalog,
        None => registered_catalog(),
    };
    // `create_recorded_game` panics on a setup it refuses: refuse it here instead.
    validate_setup(&options, catalog, SetupKind::Recorded).map_err(|e| e.to_string())?;

    let mut tally = Tally::default();
    let start = create_recorded_game(&options);
    let begun = begin_game(&start);
    tally.read(human, &start, &begun.events, &begun.state);
    let mut state = begun.state;
    for action in &game.log {
        let result = reduce(&state, action);
        if result.error.is_some() {
            continue;
        }
        tally.read(human, &state, &result.events, &result.state);
        state = result.state;
    }

    let outcome = state
        .result
        .ok_or("the game is not over: only a finished fight reports")?;
    let action = RunAction::FightOver {
        won: outcome.winner == Winner::from(human),
        hp: state.players[human].hero.health,
        damage_dealt: tally.damage_dealt,
        healing_done: tally.healing_done,
        cards_drawn: tally.cards_drawn,
        turns: state.turn,
    };
    Ok((outcome.reason, action))
}
