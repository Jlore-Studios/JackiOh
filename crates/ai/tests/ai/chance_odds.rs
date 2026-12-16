//! R7388000, R7485000: every catalog card declaring a `chance` (R386) is staged for the AI, and the root's
//! prices read at its printed odds, at 1 and at 100: a blended probe's price is affine in the odds, a single
//! staging is off that line. A card no probe prices must be in `SINGLE_SAMPLES` with its reason; the frozen
//! greedy baseline, `skill_miss_action` and the search's replays sample single and are no card's entry.

use std::collections::BTreeSet;

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, decision_prices_at, every_card, register_cards};

const CHANCE: &str = "chance";
const PERCENT: i32 = 100;
const FLOOR: i32 = 1;
const VANILLA: &str = "core-008";
const LIBRARY: &[&str] = &[VANILLA, VANILLA, VANILLA, VANILLA];
const TOLERANCE: f64 = 1e-6;
const LEAST_GAP: f64 = 0.01;
const BLEND: &str = "rolled_odds";
const SEEDS: &[&str] = &[
    "ai-chance-odds-a",
    "ai-chance-odds-b",
    "ai-chance-odds-c",
    "ai-chance-odds-d",
];

/// Cards that declare a `chance` and that no price probe stages, each with why that is intended.
const SINGLE_SAMPLES: &[(&str, &str)] = &[
    (
        "core-023",
        "Reoccurring Dream rolls in its Cry as it is played: the search plays it on sampled worlds \
         (`search.rs`), the greedy baseline (`baselines.rs`) and skill-miss (`skill.rs`) sample it once; \
         no price probe stages a played Spell",
    ),
    (
        "core-042",
        "Selective Breeding rolls in its Cry as it is played: sampled by the search, the greedy baseline and \
         skill-miss, staged by no price probe",
    ),
    (
        "meditative-021",
        "API Key Fishing rolls in its Cry as it is played: sampled by the search, the greedy baseline and \
         skill-miss, staged by no price probe",
    ),
    (
        "meditative-081",
        "Deadman's Hand rolls in its Cry as it is played: sampled by the search, the greedy baseline and \
         skill-miss, staged by no price probe",
    ),
    (
        "stinkyscape-153",
        "Stimmycheck rolls in its Cry as it is played: sampled by the search, the greedy baseline and \
         skill-miss, staged by no price probe",
    ),
    (
        "traininggrounds-049",
        "Legacy: Reoccurring Dream rolls in its Cry as it is played: sampled by the search, the greedy \
         baseline and skill-miss, staged by no price probe",
    ),
    (
        "felinorsvshumans-025",
        "Book of Jade rolls in its Cry as it is played: sampled by the search, the greedy baseline and \
         skill-miss, staged by no price probe",
    ),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Probe {
    TurnHook,
    Activation,
    Trap,
    Trigger,
    PlayTrigger,
    Death,
    AttackHook,
    Awaken,
    Evolve,
}

impl Probe {
    const ALL: [Probe; 9] = [
        Probe::TurnHook,
        Probe::Activation,
        Probe::Trap,
        Probe::Trigger,
        Probe::PlayTrigger,
        Probe::Death,
        Probe::AttackHook,
        Probe::Awaken,
        Probe::Evolve,
    ];

    fn function(self) -> &'static str {
        match self {
            Probe::TurnHook => "turn_hook_prices (hook_firing_price)",
            Probe::Activation => "activation_prices (price_uses)",
            Probe::Trap => "trap_prices (trap_event_price)",
            Probe::Trigger => "trigger_prices (staged_price)",
            Probe::PlayTrigger => "play_trigger_prices (staged_price)",
            Probe::Death => "death_prices",
            Probe::AttackHook => "attack_hook_prices",
            Probe::Awaken => "awaken_prices",
            Probe::Evolve => "evolve_prices",
        }
    }

    fn blended(self) -> bool {
        matches!(
            self,
            Probe::TurnHook | Probe::Activation | Probe::Trap | Probe::Trigger | Probe::PlayTrigger
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Place {
    Hand,
    Board,
}

impl Place {
    const ALL: [Place; 2] = [Place::Hand, Place::Board];

    fn key(self, card_type: CardType) -> Option<&'static str> {
        match (self, card_type) {
            (Place::Hand, _) => Some("hand"),
            (Place::Board, CardType::Spell) => None,
            (Place::Board, CardType::Trap | CardType::FieldTrap) => Some("backrow"),
            (Place::Board, _) => Some("field"),
        }
    }
}

/// What a probe counts for `def_id`: its price, but for a Trap the evaluation's gain from it (`reveal_chance`, R7322000).
fn priced(state: &GameState, prices: &Prices, probe: Probe, def_id: &str) -> Option<f64> {
    macro_rules! sum {
        ($list:expr) => {{
            let mut found = false;
            let mut total = 0.0;
            for entry in $list.iter().filter(|e| e.def_id == def_id && e.controller == AI) {
                found = true;
                total += entry.price;
            }
            found.then_some(total)
        }};
    }
    match probe {
        Probe::TurnHook => {
            let mut found = false;
            let mut total = 0.0;
            for entry in prices
                .turn_hooks
                .iter()
                .filter(|e| e.def_id == def_id && e.controller == AI)
            {
                found = true;
                total += entry.price + entry.opponent_turn + entry.later.iter().sum::<f64>();
            }
            found.then_some(total)
        }
        Probe::Activation => sum!(prices.activations),
        Probe::Trap => sum!(prices.traps).map(|_| {
            evaluate_priced(state, AI, NextSwing::Enemy, &AI_EVAL, prices)
                - evaluate_priced(state, AI, NextSwing::Enemy, &AI_EVAL, Prices::NONE)
        }),
        Probe::Trigger => sum!(prices.triggers),
        Probe::PlayTrigger => sum!(prices.play_triggers),
        Probe::Death => sum!(prices.deaths),
        Probe::AttackHook => sum!(prices.attack_hooks),
        Probe::Awaken => sum!(prices.awakenings),
        Probe::Evolve => sum!(prices.evolutions),
    }
}

fn scene(seed: &str, def_id: &str, key: &str) -> GameState {
    register_cards();
    let mut p1 = json!({ "mana": 6, "library": LIBRARY });
    p1[key] = json!([def_id]);
    scenario(json!({
        "seed": seed,
        "active": "p1",
        "turn": 9,
        "p1": p1,
        "p2": { "field": [VANILLA, VANILLA, VANILLA], "library": LIBRARY },
    }))
    .state()
    .clone()
}

fn tuned(mut state: GameState, def_id: &str, percent: i32) -> GameState {
    let ids: Vec<String> = every_card(&state)
        .into_iter()
        .filter(|card| card.def_id == def_id)
        .map(|card| card.id.clone())
        .collect();
    for id in ids {
        let card = find_instance_mut(&mut state, &id).expect("the card stands");
        card.tuning
            .get_or_insert_with(Tuning::default)
            .set
            .get_or_insert_with(IndexMap::new)
            .insert(CHANCE.to_string(), percent);
    }
    state
}

fn chance_cards(state: &GameState) -> BTreeSet<String> {
    query(&json_as::<CatalogQueryArgs>(json!({
        "withTokens": true,
        "everySet": true,
    })))
    .into_iter()
    .filter(|def| params_of(state, &def.id).iter().any(|param| param.key == CHANCE))
    .map(|def| def.id.clone())
    .collect()
}

fn printed_odds(state: &GameState, def_id: &str) -> i32 {
    params_of(state, def_id)
        .iter()
        .find(|param| param.key == CHANCE)
        .map(|param| param.base)
        .expect("the card declares a chance")
}

struct Scene {
    probe: Probe,
    place: Place,
    seed: &'static str,
    printed: f64,
    floor: f64,
    certain: f64,
    /// A `revealChance` Trap is priced certain and weighted by `reveal_chance` (R1849009): that factor.
    reveal: Option<f64>,
}

#[derive(Default)]
struct Reading {
    scenes: Vec<Scene>,
}

fn read(def_id: &str) -> Reading {
    let card_type = query(&json_as::<CatalogQueryArgs>(json!({
        "withTokens": true,
        "everySet": true,
    })))
    .into_iter()
    .find(|def| def.id == def_id)
    .map(|def| def.type_)
    .expect("the catalog holds the card");
    let mut reading = Reading::default();
    for place in Place::ALL {
        let Some(key) = place.key(card_type) else {
            continue;
        };
        for seed in SEEDS {
            let base = scene(seed, def_id, key);
            let floor_state = tuned(base.clone(), def_id, FLOOR);
            let certain_state = tuned(base.clone(), def_id, PERCENT);
            let at_printed = decision_prices_at(&base, AI);
            let at_floor = decision_prices_at(&floor_state, AI);
            let at_certain = decision_prices_at(&certain_state, AI);
            let reveal = every_card(&base)
                .into_iter()
                .find(|card| card.def_id == def_id && card.controller == AI)
                .filter(|card| flags_of(&base, card).reveal_chance.is_some())
                .map(|card| reveal_chance(&base, card));
            for probe in Probe::ALL {
                let (Some(printed), Some(floor), Some(certain)) = (
                    priced(&base, &at_printed, probe, def_id),
                    priced(&floor_state, &at_floor, probe, def_id),
                    priced(&certain_state, &at_certain, probe, def_id),
                ) else {
                    continue;
                };
                reading.scenes.push(Scene {
                    probe,
                    place,
                    seed,
                    printed,
                    floor,
                    certain,
                    reveal,
                });
            }
        }
    }
    reading
}

#[test]
fn r7388000_guard_every_chance_roll_is_priced_at_its_odds() {
    register_cards();
    let state = scenario(json!({ "seed": "ai-chance-odds-catalog" }))
        .state()
        .clone();
    let cards = chance_cards(&state);
    assert!(cards.len() >= 13, "the catalog's chance cards: {cards:?}");

    let allowed: BTreeSet<&str> = SINGLE_SAMPLES.iter().map(|(id, _)| *id).collect();
    for id in &allowed {
        assert!(
            cards.contains(*id),
            "SINGLE_SAMPLES holds {id}, which declares no `chance`: drop the entry"
        );
    }
    for (id, reason) in SINGLE_SAMPLES {
        assert!(!reason.is_empty(), "SINGLE_SAMPLES entry {id} gives no reason");
    }

    let mut failures: Vec<String> = Vec::new();
    for def_id in &cards {
        let odds = f64::from(printed_odds(&state, def_id)) / f64::from(PERCENT);
        let reading = read(def_id);
        let probes: BTreeSet<Probe> = reading.scenes.iter().map(|scene| scene.probe).collect();
        if probes.is_empty() {
            if !allowed.contains(def_id.as_str()) {
                failures.push(format!(
                    "{def_id} declares a `chance` and no price probe stages it, and it is not in SINGLE_SAMPLES: \
                     if it rolls in a hook a probe reads (a turn hook, an Activate, a trap's or a Unit's trigger) \
                     route the probe through `{BLEND}` (a probe that stages the roll once drops a firing that gave \
                     nothing, so prices the card at nothing), else add it to SINGLE_SAMPLES with the reason"
                ));
            }
            continue;
        }
        if allowed.contains(def_id.as_str()) {
            failures.push(format!(
                "{def_id} is in SINGLE_SAMPLES but {probes:?} price it: drop the entry, it is blended"
            ));
        }
        for probe in &probes {
            if !probe.blended() {
                failures.push(format!(
                    "{def_id} (`chance` {odds}) is priced by {} from one staging: route it through `{BLEND}` \
                     (stage it at `chance` 0 and 100 and count `(1 - p)·miss + p·hit`, as `hook_firing_price` \
                     does, R7388000)",
                    probe.function()
                ));
                continue;
            }
            let mut proves = false;
            for scene in reading.scenes.iter().filter(|scene| scene.probe == *probe) {
                let Scene {
                    place,
                    seed,
                    printed,
                    floor,
                    certain,
                    ..
                } = scene;
                let expected = match scene.reveal {
                    // Priced as a certain reveal, weighted by `reveal_chance` (`trap_reveal_worth`).
                    Some(reveal) => certain * reveal,
                    // Affine in p: the line through the floor's price (1%) and the certain hit's.
                    None => {
                        let floor_odds = f64::from(FLOOR) / f64::from(PERCENT);
                        floor + (certain - floor) * (odds - floor_odds) / (1.0 - floor_odds)
                    }
                };
                if (printed - expected).abs() > TOLERANCE {
                    failures.push(format!(
                        "{def_id} ({place:?}, {seed}): {} counted {printed} at `chance` {odds}, not the {expected} \
                         its odds give ({floor} at the floor, {certain} at certain): it stages the roll once, \
                         route it through `{BLEND}` (R7388000, R7485000)",
                        probe.function()
                    ));
                }
                let shown = match scene.reveal {
                    Some(_) => (certain - expected).abs(),
                    None => (certain - floor).abs(),
                };
                proves |= shown > LEAST_GAP;
            }
            if !proves {
                failures.push(format!(
                    "{def_id}: {} priced it, but its certain hit is never worth more than {LEAST_GAP} from its floor \
                     in the test's scenes: either the probe stages the roll once (route it through `{BLEND}`) or the \
                     scenes do not show the card's roll (give it one)",
                    probe.function()
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
