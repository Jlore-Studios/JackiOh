//! Seeded whole-run walks on both contents: a few hundred random full runs that check every fight starts
//! and every count stays in bounds (§15.7, §15.8, R2701000, R2922001).
//!
//! Each walk draws its choices from the engine's `Rng` on a fixed seed per walk (CLAUDE.md rule 4), never
//! touching the run's `rng_cursor`, so the accepted log still `run_fold`s to the same end state. A refused
//! random pick is retried; the refusal-free `free_action` is the fallback, so no phase is a dead end.

use super::*;
use crate::config::{
    RUN_STARTER_CARDS, WALK_DAILY_SEEDS, WALK_DAMAGE_MAX, WALK_DRAWN_MAX, WALK_FORCE_WALKS, WALK_HEALING_MAX,
    WALK_LOSS_DAMAGE, WALK_LOSS_DRAWN, WALK_LOSS_HEALING, WALK_LOSS_PERCENT, WALK_LOSS_TURNS, WALK_MAX_STEPS,
    WALK_SEEDS, WALK_TRIES, WALK_TURNS_MAX, WALK_WAY_ON_PERCENT,
};
use crate::fight_tests::{catalog_content, engine_takes, fight_options};
use crate::invariants::{check_run_invariants, check_run_step};
use jackioh_engine::reduce::begin_game;
use jackioh_engine::rng::Rng;
use jackioh_engine::state::create_recorded_game;
use jackioh_engine::wire::PlayerId;
use std::collections::BTreeSet;

/// A walk's start: the placeholder's first starting cards with one Greedy (as `tests.rs`), or the catalog's
/// first with none (as `catalog_run`); both under a random subset of the content's curses (R2922001). Its
/// seed is `<prefix>-<tag>-<n>`; the map fuzz test starts here too. Draws come from the walk's own `Rng`,
/// never the run's `rng_cursor` (rule 4).
pub(crate) fn walk_setup(
    prefix: &str,
    tag: &str,
    n: usize,
    content: &RunContent,
    rng: &mut Rng,
) -> (RunSetup, RunUnlocks) {
    let starter = if tag == "placeholder" {
        content.starter_access[..RUN_STARTER_SIZE].to_vec()
    } else {
        RUN_STARTER_CARDS[..RUN_STARTER_SIZE]
            .iter()
            .map(|id| (*id).to_string())
            .collect()
    };
    let artifacts = if tag == "placeholder" {
        vec!["temp-greedy".to_string()]
    } else {
        Vec::new()
    };
    let curses = content
        .curses
        .iter()
        .filter(|_| rng.coin())
        .map(|curse| curse.id.clone())
        .collect();
    let setup = RunSetup {
        seed: run_seed(&format!("{prefix}-{tag}-{n}")),
        starter,
        artifacts,
        curses,
    };
    (setup, RunUnlocks::default())
}

/// The refusal-free way on from each phase: every clause is accepted while the run lives, so a refusal
/// names a dead end. The event's is the last option that costs nothing (the placeholder's "Walk away");
/// content without one fails loudly. Shared with the map fuzz test.
pub(crate) fn free_action(state: &RunState, content: &RunContent) -> RunAction {
    match &state.phase {
        RunPhase::Map => RunAction::Go {
            col: run_next_cols(state).first().copied().unwrap_or(0),
        },
        RunPhase::Fight => RunAction::FightOver {
            won: true,
            hp: state.hp,
            damage_dealt: 0,
            healing_done: 0,
            cards_drawn: 0,
            turns: 0,
        },
        RunPhase::Reward {
            artifact: Some(_), ..
        } => RunAction::TakeArtifact { take: false },
        RunPhase::Reward { .. } => RunAction::OpenPack { index: 0 },
        RunPhase::Pack { cards, keep } => RunAction::Keep {
            cards: cards[..*keep].to_vec(),
        },
        RunPhase::ExtractCard | RunPhase::ExtractArtifact => RunAction::Extract { index: None },
        RunPhase::Shop { .. } => RunAction::Leave,
        RunPhase::Campfire => RunAction::GainMaxHp,
        RunPhase::Event { id } => {
            let options = &content
                .events
                .iter()
                .find(|event| &event.id == id)
                .expect("walk: the event is content's")
                .options;
            let index = options
                .iter()
                .rposition(|option| option.max_hp >= 0 && option.coins >= 0 && option.tickets >= 0)
                .expect("walk: the event has a free option");
            RunAction::Choose { index }
        }
        RunPhase::Shrine { .. } => RunAction::Bless { index: None },
        RunPhase::Won | RunPhase::Dead => unreachable!("walk: the run is over"),
    }
}

fn deck_index(rng: &mut Rng, len: usize) -> usize {
    rng.int(len as i32) as usize
}

/// One random action of the phase's kinds with random indices (a fight mostly won at a random HP,
/// sometimes lost; a kept subset; and so on). The caller retries refusals. Shared with the map fuzz test.
pub(crate) fn random_action(state: &RunState, content: &RunContent, rng: &mut Rng) -> RunAction {
    match &state.phase {
        RunPhase::Map => {
            let row = state.row.map_or(0, |r| r + 1);
            let width = state.map.get(row).map_or(0, Vec::len) as i32;
            RunAction::Go {
                col: rng.int(width) as usize,
            }
        }
        RunPhase::Fight => {
            if rng.int(PERCENT) < WALK_LOSS_PERCENT {
                RunAction::FightOver {
                    won: false,
                    hp: 0,
                    damage_dealt: WALK_LOSS_DAMAGE,
                    healing_done: WALK_LOSS_HEALING,
                    cards_drawn: WALK_LOSS_DRAWN,
                    turns: WALK_LOSS_TURNS,
                }
            } else {
                RunAction::FightOver {
                    won: true,
                    hp: 1 + rng.int(run_max_hp(state, content)),
                    damage_dealt: rng.int(WALK_DAMAGE_MAX),
                    healing_done: rng.int(WALK_HEALING_MAX),
                    cards_drawn: rng.int(WALK_DRAWN_MAX),
                    turns: rng.int(WALK_TURNS_MAX),
                }
            }
        }
        RunPhase::Reward {
            artifact: Some(_), ..
        } => RunAction::TakeArtifact { take: true },
        RunPhase::Reward { packs, .. } => RunAction::OpenPack {
            index: rng.int(packs.len() as i32) as usize,
        },
        RunPhase::Pack { cards, keep } => RunAction::Keep {
            cards: rng.shuffle(cards).into_iter().take(*keep).collect(),
        },
        RunPhase::ExtractCard => RunAction::Extract {
            index: rng.coin().then(|| deck_index(rng, state.deck.len())),
        },
        RunPhase::ExtractArtifact => RunAction::Extract {
            index: rng.coin().then(|| rng.int(state.artifacts.len() as i32) as usize),
        },
        RunPhase::Shop { stock } => match rng.int(6) {
            0 => RunAction::Leave,
            1 => RunAction::Buy {
                index: rng.int(stock.len() as i32) as usize,
            },
            2 => RunAction::RemoveCard {
                index: deck_index(rng, state.deck.len()),
            },
            3 => RunAction::MakeRadiant {
                index: deck_index(rng, state.deck.len()),
            },
            4 => RunAction::Buff {
                index: deck_index(rng, state.deck.len()),
            },
            _ => RunAction::LevelArtifact {
                index: rng.int(state.artifacts.len() as i32) as usize,
            },
        },
        RunPhase::Campfire => match rng.int(4) {
            0 => RunAction::GainMaxHp,
            1 => RunAction::MakeRadiant {
                index: deck_index(rng, state.deck.len()),
            },
            2 => RunAction::Buff {
                index: deck_index(rng, state.deck.len()),
            },
            _ => {
                let len = state.deck.len() as i32;
                let first = rng.int(len);
                let mut second = rng.int(len - 1);
                if second >= first {
                    second += 1;
                }
                RunAction::RemoveCards {
                    indices: vec![first as usize, second as usize],
                }
            }
        },
        RunPhase::Event { id } => {
            let len = content
                .events
                .iter()
                .find(|event| &event.id == id)
                .map_or(0, |event| event.options.len()) as i32;
            RunAction::Choose {
                index: rng.int(len) as usize,
            }
        }
        RunPhase::Shrine { offers } => RunAction::Bless {
            index: rng.coin().then(|| rng.int(offers.len() as i32) as usize),
        },
        RunPhase::Won | RunPhase::Dead => unreachable!("walk: the run is over"),
    }
}

/// Every fight's setup is one the run can start, curses and Combat artifacts included (R2922001). On the
/// catalog the engine takes it: `validate_setup` first (`begin_game` alone is infallible), then the game's
/// hero carries the setup's health and armor. The placeholder's pseudo cards are in no engine catalog, so
/// it checks the enemy's deck and health.
fn check_fight(state: &RunState, content: &RunContent, engine: bool, tag: &str, n: usize) {
    let setup =
        run_fight_setup(state, content).unwrap_or_else(|| panic!("walk {tag} {n}: the fight has no setup"));
    if !engine {
        assert_eq!(
            setup.enemy.deck.len(),
            RUN_ENEMY_DECK_SIZE,
            "walk {tag} {n}: the enemy's deck"
        );
        assert!(
            setup.enemy_handicap.hero_health.is_some_and(|health| health > 0),
            "walk {tag} {n}: the enemy's health"
        );
        return;
    }
    engine_takes(&setup).unwrap_or_else(|e| panic!("walk {tag} {n}: the engine refuses the setup: {e}"));
    let begun = begin_game(&create_recorded_game(&fight_options(&setup)));
    let hero = &begun.state.players[PlayerId::P1].hero;
    assert_eq!(
        hero.health,
        setup.human_handicap.hero_health.unwrap(),
        "walk {tag} {n}: P1's health"
    );
    assert_eq!(
        hero.armor,
        setup.human_handicap.hero_armor.unwrap_or(0),
        "walk {tag} {n}: P1's armor"
    );
}

pub(crate) fn phase_name(phase: &RunPhase) -> &'static str {
    match phase {
        RunPhase::Map => "Map",
        RunPhase::Fight => "Fight",
        RunPhase::Reward { .. } => "Reward",
        RunPhase::Pack { .. } => "Pack",
        RunPhase::ExtractCard => "ExtractCard",
        RunPhase::ExtractArtifact => "ExtractArtifact",
        RunPhase::Shop { .. } => "Shop",
        RunPhase::Campfire => "Campfire",
        RunPhase::Event { .. } => "Event",
        RunPhase::Shrine { .. } => "Shrine",
        RunPhase::Won => "Won",
        RunPhase::Dead => "Dead",
    }
}

fn walk(
    content: &RunContent,
    tag: &str,
    n: usize,
    engine: bool,
    seen: &mut Vec<&'static str>,
) -> (RunState, Vec<RunAction>) {
    let mut rng = Rng::new(&format!("walk-2979-{tag}-{n}"), 0);
    let (setup, unlocks) = walk_setup("walk-2979", tag, n, content, &mut rng);
    let mut state =
        run_create(&setup, &unlocks, content).unwrap_or_else(|e| panic!("walk {tag} {n}: no run: {e}"));
    let mut log = Vec::new();
    while !matches!(state.phase, RunPhase::Won | RunPhase::Dead) {
        if log.len() >= WALK_MAX_STEPS {
            panic!("walk {tag} {n}: past {WALK_MAX_STEPS} steps at {:?}", state.phase);
        }
        let name = phase_name(&state.phase);
        if !seen.contains(&name) {
            seen.push(name);
        }
        let free = free_action(&state, content);
        run_reduce(&state, content, &free).unwrap_or_else(|e| {
            panic!("walk {tag} {n}: dead end at {name}: {e}");
        });
        check_run_invariants(&state, content).unwrap_or_else(|e| panic!("walk {tag} {n} at {name}: {e}"));
        if matches!(state.phase, RunPhase::Fight) {
            check_fight(&state, content, engine, tag, n);
        }
        let mut action = free;
        if rng.int(PERCENT) >= WALK_WAY_ON_PERCENT {
            for _ in 0..WALK_TRIES {
                let tried = random_action(&state, content, &mut rng);
                if run_reduce(&state, content, &tried).is_ok() {
                    action = tried;
                    break;
                }
            }
        }
        let prior = state;
        state = run_reduce(&prior, content, &action).unwrap_or_else(|e| {
            panic!("walk {tag} {n}: the picked action fails at {name}: {e}");
        });
        check_run_invariants(&state, content).unwrap_or_else(|e| panic!("walk {tag} {n} after {name}: {e}"));
        check_run_step(&prior, content, &action, &state)
            .unwrap_or_else(|e| panic!("walk {tag} {n} step at {name}: {e}"));
        log.push(action);
    }
    let folded = run_fold(
        &RunFile {
            setup,
            unlocks,
            log: log.clone(),
        },
        content,
    )
    .unwrap_or_else(|e| panic!("walk {tag} {n}: no fold: {e}"));
    assert_eq!(folded, state, "walk {tag} {n}: the log folds back");
    (state, log)
}

#[test]
fn walks_play_whole_runs_in_bounds_start_every_fight_and_replay() {
    for (tag, engine) in [("placeholder", false), ("catalog", true)] {
        let content = if tag == "placeholder" {
            run_placeholder_content()
        } else {
            catalog_content()
        };
        let mut seen: Vec<&'static str> = Vec::new();
        for n in 0..WALK_SEEDS {
            let (end, _) = walk(&content, tag, n, engine, &mut seen);
            if end.phase == RunPhase::Won {
                assert!(
                    (RUN_ROUTE_FIGHTS_MIN..=RUN_ROUTE_FIGHTS_MAX).contains(&end.stats.fights_won),
                    "walk {tag} {n}: R3583001: {} fights on the route",
                    end.stats.fights_won
                );
            }
        }
        for phase in [
            "Map",
            "Fight",
            "Reward",
            "Pack",
            "ExtractCard",
            "ExtractArtifact",
            "Shop",
            "Campfire",
            "Event",
            "Shrine",
        ] {
            assert!(seen.contains(&phase), "{tag}: no walk visited {phase}");
        }
    }
}

/// What no catalog walk has met yet: enemy, passive, event and curse ids. Passives count as met
/// when offered (a fight's reward, a shop's stock, a shrine's offers) or held (a take, a buy, a
/// blessing, a chest's or an event's grant), so a walk that leaves every offer still marks them; a
/// boss's own relics count when their fight is met, since nothing else ever deals them.
#[derive(Debug, Default)]
struct Unused {
    enemies: BTreeSet<String>,
    passives: BTreeSet<String>,
    events: BTreeSet<String>,
    curses: BTreeSet<String>,
}

impl Unused {
    fn new(content: &RunContent) -> Self {
        Self {
            enemies: content.enemies.iter().map(|enemy| enemy.id.clone()).collect(),
            passives: content
                .passives
                .iter()
                .map(|passive| passive.id.clone())
                .collect(),
            events: content.events.iter().map(|event| event.id.clone()).collect(),
            curses: content.curses.iter().map(|curse| curse.id.clone()).collect(),
        }
    }

    fn is_empty(&self) -> bool {
        self.enemies.is_empty()
            && self.passives.is_empty()
            && self.events.is_empty()
            && self.curses.is_empty()
    }
}

/// One walk's meeting: the fight's enemy and what it carries, the offer on show, what the run
/// holds, the event's id and the setup's curses.
fn mark_used(state: &RunState, unused: &mut Unused) {
    if let Some(enemy) = run_enemy(state) {
        unused.enemies.remove(&enemy.id);
        for id in &enemy.artifacts {
            unused.passives.remove(id);
        }
    }
    match &state.phase {
        RunPhase::Reward {
            artifact: Some(id), ..
        } => {
            unused.passives.remove(id);
        }
        RunPhase::Shop { stock } => {
            for item in stock {
                if let RunShopGood::Artifact { id } = &item.good {
                    unused.passives.remove(id);
                }
            }
        }
        RunPhase::Shrine { offers } => {
            for id in offers {
                unused.passives.remove(id);
            }
        }
        RunPhase::Event { id } => {
            unused.events.remove(id);
        }
        _ => {}
    }
    for artifact in &state.artifacts {
        unused.passives.remove(&artifact.id);
    }
    for id in &state.blessings {
        unused.passives.remove(id);
    }
    for id in &state.curses {
        unused.curses.remove(id);
    }
}

/// A forced walk's rig of the node stepped on: a fight node carries an unused enemy of its own
/// tier and no other, an event node an unused event. Only the id and name move; the dealt
/// deck and relics stay, so the fight setup stays one the engine takes. An enemy whose tier never
/// deals is never rigged, so it stays unused and the report names it.
fn rig_map_target(state: &mut RunState, content: &RunContent, col: usize, unused: &Unused) {
    let row = state.row.map_or(0, |r| r + 1);
    let Some(node) = state.map.get_mut(row).and_then(|nodes| nodes.get_mut(col)) else {
        return;
    };
    if node.kind.is_fight() && node.kind != RunNodeKind::Ghost && node.enemy.is_some() {
        let pick = content
            .enemies
            .iter()
            .find(|def| def.tier == node.kind && unused.enemies.contains(&def.id));
        if let (Some(def), Some(enemy)) = (pick, node.enemy.as_mut()) {
            enemy.id = def.id.clone();
            enemy.name = def.name.clone();
        }
    } else if node.kind == RunNodeKind::Event
        && let Some(id) = unused.events.iter().next().cloned()
    {
        node.event = Some(id);
    }
}

/// A forced walk's rig of the offer on show, through the game's own channels only: a reward or a
/// shop names an offerable passive (a player's, not Unobtainable, not held, like
/// `matching_passives` deals), a shrine an unheld blessing. What nothing deals stays unused, and
/// the report names it.
fn rig_offer(state: &mut RunState, content: &RunContent, unused: &Unused) {
    let mut held: BTreeSet<String> = state.artifacts.iter().map(|a| a.id.clone()).collect();
    match &mut state.phase {
        RunPhase::Reward { artifact, .. } => {
            if artifact.as_ref().is_none_or(|id| !unused.passives.contains(id)) {
                let held_ref: BTreeSet<&str> = held.iter().map(String::as_str).collect();
                let pick = matching_passives(content, &held_ref, None)
                    .into_iter()
                    .find(|def| unused.passives.contains(&def.id))
                    .map(|def| def.id.clone());
                if let Some(id) = pick {
                    *artifact = Some(id);
                }
            }
        }
        RunPhase::Shop { stock } => {
            for item in stock.iter_mut() {
                if let RunShopGood::Artifact { id } = &mut item.good {
                    if unused.passives.contains(id) {
                        held.insert(id.clone());
                        continue;
                    }
                    let held_ref: BTreeSet<&str> = held.iter().map(String::as_str).collect();
                    let pick = matching_passives(content, &held_ref, None)
                        .into_iter()
                        .find(|def| unused.passives.contains(&def.id))
                        .map(|def| def.id.clone());
                    if let Some(next) = pick {
                        held.insert(next.clone());
                        *id = next;
                    }
                }
            }
        }
        RunPhase::Shrine { offers } => {
            let mut seen: BTreeSet<String> = state.blessings.iter().cloned().collect();
            for id in offers.iter_mut() {
                if unused.passives.contains(id) {
                    seen.insert(id.clone());
                    continue;
                }
                let pick = content
                    .passives
                    .iter()
                    .filter(|def| def.kind == RunPassiveKind::Blessing && !seen.contains(&def.id))
                    .map(|def| def.id.clone())
                    .find(|next| unused.passives.contains(next));
                if let Some(next) = pick {
                    seen.insert(next.clone());
                    *id = next;
                }
            }
        }
        _ => {}
    }
}

/// One random pick of the phase's kinds with random indices, retried until one is accepted, or the
/// refusal-free way on when none is.
fn pick_random(state: &RunState, content: &RunContent, rng: &mut Rng, free: RunAction) -> RunAction {
    let mut action = free;
    for _ in 0..WALK_TRIES {
        let tried = random_action(state, content, rng);
        if run_reduce(state, content, &tried).is_ok() {
            action = tried;
            break;
        }
    }
    action
}

/// One catalog walk that marks every content id it meets: like `walk` on the catalog (the engine
/// holds each fight), plus the `Unused` marks. A forced walk takes the leftover curses as its
/// setup, wins every fight so it reaches the final boss, steers onto nodes that still hold unused
/// ids and rigs every node stepped on and every offer on show; its states hold every invariant and
/// step check but skip the fold, since the rig overwrites dealt state the fold would re-deal.
fn cover_walk(content: &RunContent, n: usize, prefix: &str, unused: &mut Unused, force: bool) {
    let mut rng = Rng::new(&format!("{prefix}-catalog-{n}"), 0);
    let (mut setup, unlocks) = walk_setup(prefix, "catalog", n, content, &mut rng);
    if force {
        setup.curses = unused.curses.iter().cloned().collect();
    }
    let mut state =
        run_create(&setup, &unlocks, content).unwrap_or_else(|e| panic!("cover {n}: no run: {e}"));
    let mut log = Vec::new();
    mark_used(&state, unused);
    while !matches!(state.phase, RunPhase::Won | RunPhase::Dead) {
        if log.len() >= WALK_MAX_STEPS {
            panic!("cover {n}: past {WALK_MAX_STEPS} steps at {:?}", state.phase);
        }
        let free = free_action(&state, content);
        run_reduce(&state, content, &free).unwrap_or_else(|e| {
            panic!("cover {n}: dead end at {:?}: {e}", state.phase);
        });
        check_run_invariants(&state, content).unwrap_or_else(|e| panic!("cover {n}: {e}"));
        if matches!(state.phase, RunPhase::Fight) {
            check_fight(&state, content, true, "cover", n);
        }
        if force {
            rig_offer(&mut state, content, unused);
        }
        mark_used(&state, unused);
        // The rig can flip a Reward from none to some, which changes the refusal-free action
        // (`OpenPack` is refused once an artifact is on show), so the pick below re-derives it
        // from the rigged state instead of reusing the pre-rig one.
        let free = free_action(&state, content);
        let action = if force && matches!(state.phase, RunPhase::Map) {
            let row = state.row.map_or(0, |r| r + 1);
            let kinds: Vec<(usize, RunNodeKind)> = run_next_cols(&state)
                .into_iter()
                .filter_map(|col| {
                    state
                        .map
                        .get(row)
                        .and_then(|nodes| nodes.get(col))
                        .map(|node| (col, node.kind))
                })
                .collect();
            let pick: Option<usize> = kinds
                .iter()
                .copied()
                .find(|&(_, kind)| kind == RunNodeKind::Event && !unused.events.is_empty())
                .or_else(|| {
                    kinds.iter().copied().find(|&(_, kind)| {
                        matches!(
                            kind,
                            RunNodeKind::Fight
                                | RunNodeKind::Elite
                                | RunNodeKind::MiniBoss
                                | RunNodeKind::Boss
                        ) && content
                            .enemies
                            .iter()
                            .any(|def| def.tier == kind && unused.enemies.contains(&def.id))
                    })
                })
                .map(|(col, _)| col);
            match pick {
                Some(col) => {
                    rig_map_target(&mut state, content, col, unused);
                    RunAction::Go { col }
                }
                None => pick_random(&state, content, &mut rng, free_action(&state, content)),
            }
        } else if force && matches!(state.phase, RunPhase::Fight) {
            free
        } else if rng.int(PERCENT) >= WALK_WAY_ON_PERCENT {
            pick_random(&state, content, &mut rng, free)
        } else {
            free
        };
        let prior = state;
        state = run_reduce(&prior, content, &action).unwrap_or_else(|e| {
            panic!("cover {n}: the picked action fails at {:?}: {e}", prior.phase);
        });
        check_run_invariants(&state, content).unwrap_or_else(|e| panic!("cover {n} after: {e}"));
        check_run_step(&prior, content, &action, &state).unwrap_or_else(|e| panic!("cover {n} step: {e}"));
        log.push(action);
    }
    if !force {
        let folded = run_fold(
            &RunFile {
                setup,
                unlocks,
                log: log.clone(),
            },
            content,
        )
        .unwrap_or_else(|e| panic!("cover {n}: no fold: {e}"));
        assert_eq!(folded, state, "cover {n}: the log folds back");
    }
}

/// Every catalog enemy, passive, event and curse shows up across the seeded walks: the random ones
/// mark what they meet, forced walks after them rig what is left, and the report names whatever no
/// walk reached.
#[test]
fn catalog_walks_offer_every_enemy_passive_event_and_curse() {
    let content = catalog_content();
    let mut unused = Unused::new(&content);
    for n in 0..WALK_SEEDS {
        cover_walk(&content, n, "walk-2979", &mut unused, false);
    }
    for n in 0..WALK_FORCE_WALKS {
        if unused.is_empty() {
            break;
        }
        cover_walk(&content, n, "walk-force", &mut unused, true);
    }
    assert!(unused.is_empty(), "never met: {unused:?}");
}

/// One walk cannot meet everything (seed 3 leaves six enemies, all fifteen passives, an event and
/// two curses unmet), and the report names each id it never reached.
#[test]
fn a_walk_names_the_content_ids_no_walk_reached() {
    let content = catalog_content();
    let mut unused = Unused::new(&content);
    cover_walk(&content, 3, "walk-2979", &mut unused, false);
    assert!(
        unused.enemies.len() >= 3
            && unused.passives.len() >= 5
            && !unused.events.is_empty()
            && !unused.curses.is_empty(),
        "one walk leaves every kind unmet: {unused:?}"
    );
    let report = format!("{unused:?}");
    for id in unused
        .enemies
        .iter()
        .chain(unused.passives.iter())
        .chain(unused.events.iter())
        .chain(unused.curses.iter())
    {
        assert!(report.contains(id), "{id} is named in {report}");
    }
}

/// Hundreds of seeded walks meet every catalog enemy, passive, event and curse: the random ones
/// mark what they meet, forced walks after them rig what is left, and the report names whatever no
/// walk reached.
#[test]
#[ignore = "daily: hundreds of seeded walks; catalog_walks_offer_every_enemy_passive_event_and_curse keeps the rule per pull request"]
fn many_catalog_walks_offer_everything() {
    let content = catalog_content();
    let mut unused = Unused::new(&content);
    for n in WALK_SEEDS..WALK_SEEDS + WALK_DAILY_SEEDS {
        cover_walk(&content, n, "walk-2979", &mut unused, false);
        if unused.is_empty() {
            break;
        }
    }
    for n in 0..WALK_FORCE_WALKS {
        if unused.is_empty() {
            break;
        }
        cover_walk(&content, n, "walk-force", &mut unused, true);
    }
    assert!(unused.is_empty(), "never met: {unused:?}");
}

fn started() -> (RunState, RunContent) {
    let content = run_placeholder_content();
    let setup = RunSetup {
        seed: run_daily_seed("2026-11-01", 1),
        starter: content.starter_access[..RUN_STARTER_SIZE].to_vec(),
        artifacts: vec!["temp-greedy".into()],
        curses: Vec::new(),
    };
    let state = run_create(&setup, &RunUnlocks::default(), &content).unwrap();
    (state, content)
}

#[test]
fn walk_hp_zero_while_alive_fails() {
    let (mut state, content) = started();
    state.hp = 0;
    let err = check_run_invariants(&state, &content).unwrap_err();
    assert!(err.contains("hp"), "{err}");
}

#[test]
fn walk_hp_past_the_max_fails() {
    let (mut state, content) = started();
    state.hp = run_max_hp(&state, &content) + 1;
    let err = check_run_invariants(&state, &content).unwrap_err();
    assert!(err.contains("hp"), "{err}");
}

#[test]
fn walk_negative_coins_fail() {
    let (mut state, content) = started();
    state.coins = -1;
    let err = check_run_invariants(&state, &content).unwrap_err();
    assert!(err.contains("coins"), "{err}");
}

#[test]
fn walk_negative_tickets_fail() {
    let (mut state, content) = started();
    state.tickets = -1;
    let err = check_run_invariants(&state, &content).unwrap_err();
    assert!(err.contains("tickets"), "{err}");
}

#[test]
fn walk_a_deck_past_the_max_fails() {
    let (mut state, content) = started();
    state.deck = (0..RUN_DECK_MAX + 1)
        .map(|i| RunCard {
            id: format!("walk-card-{i}"),
            radiant: false,
            buffs: 0,
        })
        .collect();
    let err = check_run_invariants(&state, &content).unwrap_err();
    assert!(err.contains("deck"), "{err}");
}

#[test]
fn walk_a_card_twice_fails() {
    let (mut state, content) = started();
    state.deck.push(state.deck[0].clone());
    let err = check_run_invariants(&state, &content).unwrap_err();
    assert!(err.contains("twice"), "{err}");
}

#[test]
fn walk_an_artifact_twice_fails() {
    let (mut state, content) = started();
    state.artifacts.push(state.artifacts[0].clone());
    let err = check_run_invariants(&state, &content).unwrap_err();
    assert!(err.contains("twice"), "{err}");
}

#[test]
fn walk_an_artifact_past_its_highest_level_fails() {
    let (mut state, content) = started();
    state.artifacts[0].level = RUN_ARTIFACT_LEVEL_MAX + 1;
    let err = check_run_invariants(&state, &content).unwrap_err();
    assert!(err.contains("level"), "{err}");
}

#[test]
fn walk_an_artifact_below_level_one_fails() {
    let (mut state, content) = started();
    state.artifacts[0].level = 0;
    let err = check_run_invariants(&state, &content).unwrap_err();
    assert!(err.contains("level"), "{err}");
}

#[test]
fn walk_a_blessing_twice_fails() {
    let (mut state, content) = started();
    state.blessings = vec!["temp-blessing-vitality".into(), "temp-blessing-vitality".into()];
    let err = check_run_invariants(&state, &content).unwrap_err();
    assert!(err.contains("blessing"), "{err}");
}

#[test]
fn walk_hp_above_the_max_while_dead_fails() {
    let (mut state, content) = started();
    state.phase = RunPhase::Dead;
    state.hp = run_max_hp(&state, &content) + 1;
    let err = check_run_invariants(&state, &content).unwrap_err();
    assert!(err.contains("dead"), "{err}");
}

#[test]
fn walk_hp_left_after_a_lost_fight_fails_the_step_check() {
    let (prior, content) = started();
    let lost = RunAction::FightOver {
        won: false,
        hp: 0,
        damage_dealt: 0,
        healing_done: 0,
        cards_drawn: 0,
        turns: 1,
    };
    let next = RunState {
        phase: RunPhase::Dead,
        hp: 3,
        ..prior.clone()
    };
    let err = check_run_step(&prior, &content, &lost, &next).unwrap_err();
    assert!(err.contains("lost fight"), "{err}");
}

#[test]
fn walk_an_abandon_that_moves_coins_fails_the_step_check() {
    let (prior, content) = started();
    let next = RunState {
        phase: RunPhase::Dead,
        coins: prior.coins + 5,
        ..prior.clone()
    };
    let err = check_run_step(&prior, &content, &RunAction::Abandon, &next).unwrap_err();
    assert!(err.contains("abandon"), "{err}");
}

#[test]
fn walk_an_extraction_of_the_boss_relic_fails_the_step_check() {
    let (mut prior, content) = started();
    prior.artifacts.push(RunArtifact {
        id: "temp-final-relic".into(),
        level: 1,
    });
    prior.phase = RunPhase::ExtractArtifact;
    let index = prior.artifacts.len() - 1;
    let mut next = prior.clone();
    let gone = next.artifacts.remove(index);
    next.extracted_artifacts.push(gone.id);
    next.phase = RunPhase::Won;
    let action = RunAction::Extract { index: Some(index) };
    let err = check_run_step(&prior, &content, &action, &next).unwrap_err();
    assert!(err.contains("temp-final-relic"), "{err}");
}

#[test]
fn walk_a_choice_the_wallet_cannot_pay_fails_the_step_check() {
    let (mut prior, content) = started();
    prior.coins = 0;
    prior.tickets = 0;
    prior.phase = RunPhase::Event {
        id: "temp-event-stranger".into(),
    };
    let next = RunState {
        phase: RunPhase::Map,
        ..prior.clone()
    };
    let err = check_run_step(&prior, &content, &RunAction::Choose { index: 0 }, &next).unwrap_err();
    assert!(err.contains("spends what the wallet lacks"), "{err}");

    let mut content = content;
    let option = content
        .events
        .iter_mut()
        .find(|e| e.id == "temp-event-stranger")
        .expect("the stranger event is content's")
        .options
        .get_mut(0)
        .expect("the stranger event has an option");
    option.coins = 0;
    option.tickets = -1;
    prior.coins = 100;
    let next = RunState {
        phase: RunPhase::Map,
        ..prior.clone()
    };
    let err = check_run_step(&prior, &content, &RunAction::Choose { index: 0 }, &next).unwrap_err();
    assert!(err.contains("spends what the wallet lacks"), "{err}");
}

#[test]
fn walk_a_choice_below_one_max_hp_fails_the_step_check() {
    let (mut prior, content) = started();
    prior.max_hp_bonus -= run_max_hp(&prior, &content) - 5;
    prior.hp = 5;
    prior.phase = RunPhase::Event {
        id: "temp-event-stranger".into(),
    };
    assert_eq!(run_max_hp(&prior, &content), 5);
    let next = RunState {
        phase: RunPhase::Map,
        ..prior.clone()
    };
    let err = check_run_step(&prior, &content, &RunAction::Choose { index: 1 }, &next).unwrap_err();
    assert!(err.contains("choice"), "{err}");
    assert!(err.contains("max HP"), "{err}");
}

#[test]
fn walk_a_go_step_outside_the_map_phase_fails_the_step_check() {
    let (mut prior, content) = started();
    prior.phase = RunPhase::Fight;
    let next = prior.clone();
    let err = check_run_step(&prior, &content, &RunAction::Go { col: 0 }, &next).unwrap_err();
    assert!(err.contains("not on the map"), "{err}");
}

#[test]
fn walk_a_won_fight_outside_the_fight_phase_fails_the_step_check() {
    let (mut prior, content) = started();
    let (row, col) = prior
        .map
        .iter()
        .enumerate()
        .flat_map(|(r, nodes)| {
            nodes
                .iter()
                .enumerate()
                .filter(|(_, node)| node.kind.is_fight())
                .map(move |(c, _)| (r, c))
        })
        .next()
        .expect("the map holds a fight node");
    prior.row = Some(row);
    prior.col = col;
    assert!(matches!(prior.phase, RunPhase::Map));
    let won = RunAction::FightOver {
        won: true,
        hp: prior.hp,
        damage_dealt: 0,
        healing_done: 0,
        cards_drawn: 0,
        turns: 1,
    };
    let next = prior.clone();
    let err = check_run_step(&prior, &content, &won, &next).unwrap_err();
    assert!(err.contains("not a fight"), "{err}");
}
