//! §17.4, R8445000, R8445001: the bounded search beside the full one over dealt plain positions, each goal set
//! where the best line only just reaches it, and the positions that are not plain.

use std::collections::BTreeMap;

use super::bound::Bound;
use super::plain::{PlainSpell, Seat, plain_play, plain_spell, plain_unit};
use super::*;
use jackioh_engine::catalog::{query_cost, registered_catalog};
use jackioh_engine::position::GamePosition;
use jackioh_engine::puzzle::{PuzzlePolicy, PuzzleStop, build_puzzle_game};
use jackioh_engine::reduce::{legal_actions, reduce};
use jackioh_engine::rng::Rng;
use jackioh_engine::state::GameState;
use jackioh_engine::wire::{Action, ActionBody, CardDef, PlayerId, opponent_of};
use serde_json::{Value, json};

const DEALS: u32 = 24;
const DAILY_DEALS: u32 = 300;
/// A full search past this is dropped: the comparison needs both to finish.
const FULL_NODES: u64 = 1_500;
const MOST_HEALTH: i32 = 30;
const TURN: i32 = 9;

type Class = Vec<&'static CardDef>;

/// The generator's plain cards, a class for each thing the bound reads apart, so a rare one is dealt as often as any.
struct Pool {
    own: Vec<Class>,
    enemy: Vec<Class>,
    hand: Vec<Class>,
}

fn classed(defs: impl Iterator<Item = (String, &'static CardDef)>) -> Vec<Class> {
    let mut classes: BTreeMap<String, Class> = BTreeMap::new();
    for (class, def) in defs {
        classes.entry(class).or_default().push(def);
    }
    classes.into_values().collect()
}

fn pool() -> Pool {
    jackioh_cards::register_all();
    let blank: GamePosition =
        serde_json::from_value(json!({ "seed": "blank", "turn": TURN, "active": "p1", "p1": {}, "p2": {} }))
            .expect("a position");
    let state = build_puzzle_game(&blank, PuzzleStop::AfterSubmit).expect("a blank board");
    let deckable = puzzle_pool(registered_catalog());
    let defs = || deckable.iter().copied();
    let keywords = |def: &CardDef| {
        let mut kinds: Vec<&str> = def
            .base
            .keywords
            .iter()
            .map(|keyword| keyword.kind().as_str())
            .collect();
        kinds.sort_unstable();
        kinds.join(",")
    };
    let units = |seat: Seat| {
        classed(
            defs()
                .filter(|def| plain_unit(&state, def, seat))
                .map(|def| (keywords(def), def)),
        )
    };
    let spell_class = |spell: PlainSpell| match spell {
        PlainSpell::Damage {
            hero,
            pierce,
            lifesteal,
            ..
        } => format!("damage {hero} {pierce} {lifesteal}"),
        PlainSpell::Destroy => "destroy".to_string(),
        PlainSpell::Buff { .. } => "buff".to_string(),
        PlainSpell::Set { .. } => "set".to_string(),
        PlainSpell::Double => "double".to_string(),
        PlainSpell::Heal { .. } => "heal".to_string(),
        PlainSpell::Mana { .. } => "mana".to_string(),
    };
    let mut hand =
        classed(defs().filter_map(|def| plain_spell(&state, def).map(|spell| (spell_class(spell), def))));
    hand.extend(classed(
        defs()
            .filter(|def| plain_play(&state, def))
            .map(|def| (keywords(def), def)),
    ));
    Pool {
        own: units(Seat::Solver),
        enemy: units(Seat::Enemy),
        hand,
    }
}

fn one(rng: &mut Rng, classes: &[Class]) -> &'static CardDef {
    let class = rng.pick(classes).expect("a class").clone();
    rng.pick(&class).expect("a card")
}

fn row(rng: &mut Rng, classes: &[Class], count: i32) -> Vec<Value> {
    (1..=count)
        .map(|lane| {
            let health = 1 + rng.int(8);
            let mut unit = json!({
                "def": one(rng, classes).id, "lane": lane, "damage": 0,
                "statsOverride": { "attack": 1 + rng.int(6), "health": health },
            });
            if rng.int(3) == 0 {
                unit["damage"] = json!(rng.int(health));
            }
            if rng.int(4) == 0 {
                unit["position"] = json!("DEF");
            }
            unit
        })
        .collect()
}

fn dealt(pool: &Pool, rng: &mut Rng, alike: bool) -> Value {
    let count = 1 + rng.int(3);
    let own = row(rng, &pool.own, count);
    let facing = 1 + rng.int(3);
    let mut enemy = row(rng, &pool.enemy, if alike { count } else { facing });
    if alike {
        for (theirs, ours) in enemy.iter_mut().zip(&own) {
            for field in ["def", "statsOverride", "position"] {
                if rng.int(8) != 0 {
                    theirs[field] = ours[field].clone();
                }
            }
            if theirs["position"].is_null() {
                theirs["position"] = json!("ATK");
            }
            let health = theirs["statsOverride"]["health"].as_i64().expect("a health") as i32;
            theirs["damage"] = json!(rng.int(health));
        }
    }
    let hand: Vec<&CardDef> = (0..rng.int(3)).map(|_| one(rng, &pool.hand)).collect();
    let cost: i32 = hand.iter().map(|def| query_cost(def)).sum();
    let mana = (cost - i32::from(rng.int(4) == 0)).max(0);
    json!({
        "seed": "bound", "turn": TURN, "active": "p1",
        "p1": {
            "hand": hand.iter().map(|def| def.id.clone()).collect::<Vec<_>>(),
            "field": own, "library": [], "health": 20, "mana": mana,
        },
        "p2": { "field": enemy, "library": [], "health": 20 },
    })
}

#[derive(Debug, Default)]
struct Tally {
    compared: u32,
    reached: u32,
    pruned: u32,
}

/// The two searches beside each other: one count of solutions, one set of their values.
fn compare(position: &Value, goal: Goal, tally: &mut Tally) -> Option<bool> {
    let built: GamePosition = serde_json::from_value(position.clone()).expect("a position");
    let policy = PuzzlePolicy::V1;
    let root = build_puzzle_game(&built, goal.stop(policy)).expect("it builds");
    Bound::of(&built, &root, goal)?;
    let full = solve(&built, Some(goal), policy, FULL_NODES).expect("it builds");
    if !full.finished {
        return None;
    }
    let bounded = solve_bounded(&built, goal, policy, usize::MAX, FULL_NODES).expect("it builds");
    let found = |report: &SolveReport| {
        let goal = report.goal.as_ref().expect("a goal report");
        let mut values: Vec<String> = goal
            .solutions
            .iter()
            .map(|solution| format!("{:?}", solution.values))
            .collect();
        values.sort();
        // Past the cap the two may keep other end states.
        (
            goal.solutions.len(),
            goal.more,
            if goal.more { Vec::new() } else { values },
        )
    };
    assert!(bounded.finished, "{goal:?} {position}");
    assert_eq!(found(&bounded), found(&full), "{goal:?} {position}");
    assert!(bounded.nodes_used <= full.nodes_used, "{goal:?} {position}");
    let reached = !full.goal.as_ref().expect("a goal report").solutions.is_empty();
    tally.compared += 1;
    tally.reached += u32::from(reached);
    tally.pruned += u32::from(bounded.ruled_out > 0);
    Some(reached)
}

fn best(position: &Value) -> Option<FamilyValues> {
    let built: GamePosition = serde_json::from_value(position.clone()).expect("a position");
    let report = solve(&built, None, PuzzlePolicy::V1, FULL_NODES).expect("it builds");
    report.best.filter(|_| report.finished)
}

fn played_out(position: &Value, rng: &mut Rng) -> GameState {
    let built: GamePosition = serde_json::from_value(position.clone()).expect("a position");
    let mut state = build_puzzle_game(&built, PuzzleStop::AfterSubmit).expect("it builds");
    for step in 0.. {
        let moves: Vec<ActionBody> = legal_actions(&state, PlayerId::P1)
            .into_iter()
            .filter(super::judge::is_solver_move)
            .filter(|body| !matches!(body, ActionBody::EndTurn | ActionBody::Concede))
            .collect();
        let Some(body) = rng.pick(&moves).cloned() else {
            break;
        };
        let action = Action {
            player_id: PlayerId::P1,
            nonce: format!("n{step}"),
            body,
            judged: Vec::new(),
        };
        let result = reduce(&state, &action);
        if result.error.is_some() || result.state.result.is_some() {
            break;
        }
        state = result.state;
    }
    state
}

/// The enemy's damage set so the line `played_out` took leaves its row the solver's, where that line still can.
fn leveled(position: &Value, rng: &mut Rng) -> Value {
    let end = played_out(position, rng);
    let mut leveled = position.clone();
    let rows = [PlayerId::P1, opponent_of(PlayerId::P1)].map(|player| super::judge::unit_row(&end, player));
    for (lane, (ours, theirs)) in rows[0].iter().zip(&rows[1]).enumerate() {
        let (Some(ours), Some(theirs)) = (ours, theirs) else {
            continue;
        };
        let unit = &mut leveled["p2"]["field"][lane];
        let dealt = unit["damage"].as_i64().expect("a damage") as i32 + ours.damage - theirs.damage;
        let health = unit["statsOverride"]["health"].as_i64().expect("a health") as i32;
        if (0..health).contains(&dealt) {
            unit["damage"] = json!(dealt);
        }
        unit["position"] = json!(ours.position.map_or("ATK", |position| position.as_str()));
    }
    leveled
}

fn sweep(family: GoalFamily, seed: &str, deals: u32) -> Tally {
    let pool = pool();
    let mut rng = Rng::new(&format!("{seed}:{}", family.name()), 0);
    let mut tally = Tally::default();
    for _ in 0..deals {
        let mut position = dealt(&pool, &mut rng, family == GoalFamily::Mirror);
        match family {
            GoalFamily::Lethal => {
                let Some(best) = best(&position).filter(|best| best.enemy_damage > 0) else {
                    continue;
                };
                for health in [best.enemy_damage, best.enemy_damage + 1] {
                    position["p2"]["health"] = json!(health);
                    let reached = compare(&position, Goal::Lethal, &mut tally);
                    assert_ne!(reached, Some(health > best.enemy_damage), "{position}");
                }
            }
            GoalFamily::ReachHealth => {
                position["p1"]["health"] = json!(20);
                let Some(best) = best(&position).filter(|best| best.health > 20) else {
                    continue;
                };
                compare(&position, Goal::ReachHealth { n: best.health }, &mut tally);
                compare(&position, Goal::ReachHealth { n: best.health + 1 }, &mut tally);
            }
            GoalFamily::Survive => {
                for health in 1..MOST_HEALTH {
                    position["p1"]["health"] = json!(health);
                    if compare(&position, Goal::Survive, &mut tally) != Some(false) {
                        break;
                    }
                }
            }
            GoalFamily::Mirror => {
                let position = leveled(&position, &mut rng);
                compare(&position, Goal::Mirror, &mut tally);
            }
            GoalFamily::ClearBoard => {
                compare(&position, Goal::ClearBoard, &mut tally);
            }
            GoalFamily::ClearAll => {
                compare(&position, Goal::ClearAll, &mut tally);
            }
            GoalFamily::Win => unreachable!("Win has no bound"),
        }
    }
    println!("[puzzle-bound] {} {tally:?}", family.name());
    tally
}

fn families() -> impl Iterator<Item = GoalFamily> {
    GoalFamily::ALL
        .into_iter()
        .filter(|family| *family != GoalFamily::Win)
}

#[test]
fn r8445001_the_bounded_search_finds_what_the_full_one_does() {
    for family in families() {
        let tally = sweep(family, "bound", DEALS);
        assert!(
            tally.reached > 0 && tally.pruned > 0,
            "{} {tally:?}",
            family.name()
        );
    }
}

#[test]
#[ignore = "daily: the bounded search beside the full one over DAILY_DEALS positions a goal; r8445001_the_bounded_search_finds_what_the_full_one_does keeps the rule over fewer per pull request"]
fn daily_bounded_search_matches_the_full_one() {
    for family in families() {
        let tally = sweep(family, "daily", DAILY_DEALS);
        assert!(
            tally.reached > 0 && tally.pruned > 0,
            "{} {tally:?}",
            family.name()
        );
    }
}

fn position(own: Value, enemy: Value) -> Value {
    let mut position = json!({ "seed": "bound", "turn": TURN, "active": "p1", "p1": { "library": [] }, "p2": { "library": [] } });
    for (side, fields) in [("p1", own), ("p2", enemy)] {
        for (field, value) in fields.as_object().expect("a side") {
            position[side][field] = value.clone();
        }
    }
    position
}

fn unit(def: &str, lane: i32, attack: i32, health: i32) -> Value {
    json!({ "def": def, "lane": lane, "statsOverride": { "attack": attack, "health": health } })
}

/// Rules a hit-counting bound could misread, each needed twice, so one is still owed after the first move.
#[test]
fn r8445001_what_a_shield_armor_and_a_heal_do_is_read_as_the_rules_have_it() {
    jackioh_cards::register_all();
    // Training Grounds #46, "Destroy a Unit."; Training Grounds #6, a Unit with Divine Shield; Classic #3, "Heal
    // a target 9."
    let (destroy, shielded, heal) = ("traininggrounds-046", "traininggrounds-006", "classic-003");
    let plain = "core-008";
    let defending = |mut unit: Value, damage: i32| {
        unit["position"] = json!("DEF");
        unit["damage"] = json!(damage);
        unit
    };
    let cases = [
        (
            "a Destroy passes a Divine Shield",
            Goal::ClearBoard,
            position(
                json!({ "hand": [destroy, destroy], "mana": 6 }),
                json!({ "field": [unit(shielded, 1, 1, 4), unit(shielded, 2, 1, 4)] }),
            ),
        ),
        (
            "a hit Armor soaks whole still spends a Divine Shield",
            Goal::ClearBoard,
            position(
                json!({ "field": [
                    unit(plain, 1, 1, 9), unit(plain, 2, 1, 9), unit(plain, 3, 5, 9), unit(plain, 4, 5, 9),
                ] }),
                json!({ "field": [
                    defending(unit(shielded, 1, 1, 4), 0), defending(unit(shielded, 2, 1, 4), 0),
                ] }),
            ),
        ),
        (
            "a heal on a Unit that defends counts",
            Goal::Survive,
            position(
                json!({
                    "hand": [heal, heal], "mana": 2, "health": 1,
                    "field": [defending(unit(plain, 1, 1, 30), 29)],
                }),
                json!({ "field": [unit(plain, 1, 14, 9), unit(plain, 2, 14, 9)] }),
            ),
        ),
        (
            // The spell takes the second Unit out of Defense for 4, not 3: the other attack adds the enemy's fourth.
            "a Unit that leaves Defense drops its Armor",
            Goal::Mirror,
            position(
                json!({ "hand": ["classic-012"], "mana": 1, "field": [
                    unit("stinkyscape-082", 1, 1, 2),
                    defending(unit("meditativeplus-021", 2, 3, 7), 0),
                    json!({ "def": "core-020", "lane": 3, "damage": 3, "statsOverride": { "attack": 6, "health": 8 } }),
                ] }),
                json!({ "field": [
                    json!({ "def": "stinkyscape-082", "lane": 1, "damage": 1, "statsOverride": { "attack": 1, "health": 2 } }),
                    json!({ "def": "meditativeplus-021", "lane": 2, "damage": 3, "statsOverride": { "attack": 3, "health": 7 } }),
                    defending(unit("core-020", 3, 6, 8), 3),
                ] }),
            ),
        ),
    ];
    for (what, goal, position) in cases {
        assert_eq!(
            compare(&position, goal, &mut Tally::default()),
            Some(true),
            "{what}"
        );
    }
}
