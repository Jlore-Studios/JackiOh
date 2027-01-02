//! DR14 part B: the run's content from the catalog, a fight's game setup and its report. The run plays no
//! game itself: the caller starts one from `run_fight_setup` and sends the `RunAction::FightOver` that
//! `run_fight_report` folds from the finished game.

use std::collections::BTreeSet;

use jackioh_engine::catalog::{deckable_pool, registered_catalog};
use jackioh_engine::combat::attack_target_of;
use jackioh_engine::config::{HUMAN_HANDICAP, Handicap};
use jackioh_engine::damage::DamageTarget;
use jackioh_engine::layers::immutable_face;
use jackioh_engine::reduce::{begin_game, reduce};
use jackioh_engine::replay::ReplayInput;
use jackioh_engine::state::{
    CreateGameOptions, GameState, SetupKind, create_recorded_game, starting_hero_health, validate_setup,
};
use jackioh_engine::wire::{CardDefs, DeckMark, GameEvent, GameOverReason, PlayerId, Winner};
use serde::{Deserialize, Serialize};

use crate::config::{RUN_ELITE_TIERS, RUN_STARTER_CARDS, RUN_TIERS};
use crate::{
    RunAction, RunContent, RunEnemy, RunFightEffect, RunNodeKind, RunPassiveKind, RunPoolCard, RunState,
    passive_def, run_enemy, run_node, run_placeholder_content,
};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct RunFightSetup {
    /// The game's seed, `"{run seed}-{row}-{col}"`: one deal per node (DR2).
    pub seed: String,
    pub human_deck: Vec<String>,
    /// `HUMAN_HANDICAP` with `deck_size` the deck's length and `hero_health` the run's HP (DR5), then each
    /// Combat artifact held, once per level (R2922001).
    pub human_handicap: Handicap,
    pub human_marks: Vec<DeckMark>,
    pub enemy_deck: Vec<String>,
    /// R3586001: its tier's `RUN_TIERS` row (an elite's `RUN_ELITE_TIERS`), hero health included, `deck_size`
    /// the enemy deck's length, then each curse taken (R2922001).
    pub enemy_handicap: Handicap,
    pub enemy: RunEnemy,
}

/// DR14: the content for a run on the shipping cards. The pool is every card a deck may hold (`deckable`:
/// no token, a shipping set, no rule-only card) with its rarity, set, type, tags and Immutable faces
/// (R9069000). The starting cards are
/// `RUN_STARTER_CARDS`. Enemies, passives, events and curses are `run_placeholder_content`'s, each enemy's
/// own cards kept only where the pool holds them, so no pseudo boss card is dealt while the Boss set
/// has none.
pub fn run_catalog_content(catalog: &CardDefs) -> RunContent {
    let pool: Vec<RunPoolCard> = deckable_pool(catalog)
        .filter_map(|def| {
            Some(RunPoolCard {
                id: def.id.clone(),
                name: def.name.clone(),
                rarity: def.rarity.as_str().parse().ok()?,
                set: def.set,
                card_type: def.type_,
                tags: def.tags.iter().map(|tag| tag.as_str().to_string()).collect(),
                immutable: immutable_face(def, false),
                immutable_radiant: immutable_face(def, true),
            })
        })
        .collect();
    let placeholder = run_placeholder_content();
    let mut enemies = placeholder.enemies;
    let pooled: BTreeSet<&str> = pool.iter().map(|card| card.id.as_str()).collect();
    for enemy in &mut enemies {
        enemy.deck.retain(|id| pooled.contains(id.as_str()));
    }
    RunContent {
        pool,
        starter_access: RUN_STARTER_CARDS.iter().map(|id| (*id).to_string()).collect(),
        enemies,
        passives: placeholder.passives,
        events: placeholder.events,
        curses: placeholder.curses,
    }
}

fn deck_size(deck: &[String]) -> i32 {
    crate::saturating_len(deck.len())
}

/// R2922001: one fight effect, `times` over, on the two handicaps; a negative amount counts as none, so
/// every setup stays one the engine takes.
fn apply_fight_effect(effect: RunFightEffect, times: i32, human: &mut Handicap, enemy: &mut Handicap) {
    let grow = |n: i32| n.max(0).saturating_mul(times.max(0));
    match effect {
        RunFightEffect::EnemyHealth { n } => {
            enemy.hero_health = Some(starting_hero_health(Some(enemy)).saturating_add(grow(n)));
        }
        RunFightEffect::EnemyOpeningCards { n } => {
            enemy.extra_opening_cards = enemy.extra_opening_cards.saturating_add(grow(n));
        }
        RunFightEffect::EnemyMana { n } => {
            enemy.mana_bonus = enemy.mana_bonus.saturating_add(grow(n));
            enemy.mana_cap = enemy.mana_cap.saturating_add(grow(n));
        }
        RunFightEffect::OwnOpeningCards { n } => {
            human.extra_opening_cards = human.extra_opening_cards.saturating_add(grow(n));
        }
        RunFightEffect::OwnArmor { n } => {
            let armor = human.hero_armor.unwrap_or(0).saturating_add(grow(n));
            human.hero_armor = (armor > 0).then_some(armor);
        }
    }
}

/// R3586001: the enemy's handicap and hero health at `tier` on a node of `kind`: an elite's
/// `RUN_ELITE_TIERS` row, else `RUN_TIERS`'s; none for a tier its table lacks.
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

/// DR5, DR14: the setup of the fight being played; `None` outside `RunPhase::Fight` or at a tier no table
/// holds. R3586001: the enemy plays its tier's row. R2922001: each curse then strengthens the enemy once,
/// each Combat artifact helps the human once per level.
pub fn run_fight_setup(state: &RunState, content: &RunContent) -> Option<RunFightSetup> {
    let enemy = run_enemy(state)?;
    let row = state.row?;
    let tier = tier_handicap(run_node(state)?.kind, enemy.tier)?;
    // R3496000: a fight's game is built under the current catalog: a card the run holds that the catalog
    // no longer knows is left out of the fight's deck and stays in the run.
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
    let mut human_handicap = Handicap {
        deck_size: deck_size(&human_deck),
        hero_health: Some(state.hp),
        ..HUMAN_HANDICAP
    };
    let mut enemy_handicap = Handicap {
        deck_size: deck_size(&enemy_deck),
        ..tier
    };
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
    })
}

/// The seat whose side a damaged or healed target is on: the unit's controller as the step began, or, for
/// a unit the step brought in, as it ended.
fn side_of(target_id: &str, before: &GameState, after: &GameState) -> Option<PlayerId> {
    match attack_target_of(before, target_id).or_else(|| attack_target_of(after, target_id))? {
        DamageTarget::Hero { player } => Some(player),
        DamageTarget::Unit { instance } => Some(instance.controller),
    }
}

#[derive(Default)]
struct Tally {
    damage_dealt: i32,
    healing_done: i32,
    cards_drawn: i32,
}

impl Tally {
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

/// DR14: the `RunAction::FightOver` a finished fight sends, folded as `summarize_game` does (a refused
/// action is skipped). `hp` is the hero's final health; `damage_dealt` sums `damage` events on a target the
/// enemy controls; `healing_done` `healed` events on `human`'s side; `cards_drawn` `human`'s draws after the
/// opening deal. A setup the engine refuses, a game with no result or a Glitch-voided one (R4852000, R679:
/// it never happened and the run deals it again) is refused.
pub fn run_fight_report(game: &ReplayInput, human: PlayerId) -> Result<RunAction, String> {
    let (reason, action) = fight_report(game, human)?;
    // R4852000: a voided fight is no "other end" of §15.6: it reports nothing and the run stays on it.
    if reason == GameOverReason::Voided {
        return Err(VOIDED_FIGHT.to_string());
    }
    Ok(action)
}

/// SPEC §§15.6-15.7, §16.6: the one shared check behind the run and Assault fight-counter refusals.
/// Each counter in a fight report is a lifetime total's delta, so none may be below zero. The wording is
/// the rule's and stays byte-identical; `check_run_step` and `check_assault_step` add their `walk: `
/// prefix to the returned message, as they did to the inline copies. Assault reports only hold `turns`,
/// so their callers pass 0 for the other counters.
pub(crate) fn check_fight_counters(
    damage_dealt: i32,
    healing_done: i32,
    cards_drawn: i32,
    turns: i32,
) -> Result<(), String> {
    if damage_dealt < 0 {
        return Err(format!(
            "a fight deals no fewer than 0 damage, not {damage_dealt}"
        ));
    }
    if healing_done < 0 {
        return Err(format!("a fight heals no fewer than 0, not {healing_done}"));
    }
    if cards_drawn < 0 {
        return Err(format!("a fight draws no fewer than 0 cards, not {cards_drawn}"));
    }
    if turns < 0 {
        return Err(format!("a fight lasts no fewer than 0 turns, not {turns}"));
    }
    Ok(())
}

/// DR14: the fold behind `run_fight_report`: the `FightOver` and end reason of a finished game, a void read
/// as any other end (no winner). `run_fight_report` and `assault_fight_report` refuse a void (R4852000,
/// [[R4999000]]).
pub(crate) fn fight_report(
    game: &ReplayInput,
    human: PlayerId,
) -> Result<(GameOverReason, RunAction), String> {
    // The fold's JSON is `createGame`'s plus its `log` (as the browser's `fold` reads it), so every setup
    // field the record carries, the deck marks included, reaches the game.
    let options: CreateGameOptions = serde_json::to_value(game)
        .and_then(serde_json::from_value)
        .map_err(|e| e.to_string())?;
    let catalog: &CardDefs = match &options.catalog {
        Some(catalog) => catalog,
        None => registered_catalog(),
    };
    // `create_recorded_game` panics on a setup it refuses, so refuse it here.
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
