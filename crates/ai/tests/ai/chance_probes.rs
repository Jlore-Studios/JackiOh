//! R7485000: a card that prints a `chance` is priced at its odds by the trap, activation and trigger probes,
//! as R7388000 prices a turn hook: staged at a miss (`chance` 0) and at a hit (`chance` 100), counted
//! `(1 − p)·miss + p·hit`, not by the one die the single staging rolls.
//!
//! The cards: IA #47 Unreal Estate (a Trap, `chance` 50, cancels an attack), M #97.2 Wishing Well (a Unit
//! token, `chance` 10, its Activate adds a card) and M #97.8 Prison (a Unit token, `chance` 50, captures
//! a Unit the opponent plays). Each price is read at every seed the table holds: before R7485000 it was
//! the hit's price at the seeds whose die hit and about nothing at the others, so the tests pin it equal at
//! every seed, and equal to the blend of the same card tuned to a certain miss and a certain hit.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, budget_counter, every_card, register_cards};

const UNREAL_ESTATE: &str = "infiniteassault-047";
const WISHING_WELL: &str = "meditative-097-2";
const PRISON: &str = "meditative-097-8";
const VANILLA: &str = "core-008";
const LIBRARY: &[&str] = &[VANILLA, VANILLA, VANILLA, VANILLA];
const SEEDS: &[&str] = &[
    "ai-chance-probes-a",
    "ai-chance-probes-b",
    "ai-chance-probes-c",
    "ai-chance-probes-d",
    "ai-chance-probes-e",
    "ai-chance-probes-f",
];
const CHANCE: &str = "chance";
/// How far from its odds the declared price's share of the hit's may sit: the miss at `chance` 1 is about
/// nothing, not exactly, so a point of the hit's price.
const TOLERANCE: f64 = 0.02;
/// The most of the hit's price the least odds (`chance` 1) may price at.
const LEAST_SHARE: f64 = 0.05;
const PERCENT: i32 = 100;

fn board(seed: &str, mut p1: Value, mut p2: Value) -> GameState {
    register_cards();
    p1["library"] = json!(LIBRARY);
    p2["library"] = json!(LIBRARY);
    scenario(json!({ "seed": seed, "turn": 9, "p1": p1, "p2": p2 }))
        .state()
        .clone()
}

/// `state` with every `def_id` card's `chance` set to `percent`, as a Nerf or a Buff would.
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

fn price_of<T>(prices: &[T], def_id: &str, read: impl Fn(&T) -> (&str, PlayerId, f64)) -> f64 {
    prices
        .iter()
        .map(&read)
        .find(|(def, controller, _)| *def == def_id && *controller == AI)
        .map(|(_, _, price)| price)
        .unwrap_or_else(|| panic!("the AI's {def_id} is priced"))
}

fn trap_price(state: &GameState) -> f64 {
    let prices = trap_prices(state, AI, &budget_counter());
    price_of(&prices, UNREAL_ESTATE, |p| {
        (p.def_id.as_str(), p.controller, p.price)
    })
}

fn activation_price(state: &GameState) -> f64 {
    let prices = activation_prices(state, AI, &budget_counter());
    price_of(&prices, WISHING_WELL, |p| {
        (p.def_id.as_str(), p.controller, p.price)
    })
}

fn trigger_price(state: &GameState) -> f64 {
    let prices = trigger_prices(state, AI, &budget_counter());
    price_of(&prices, PRISON, |p| (p.def_id.as_str(), p.controller, p.price))
}

fn estate_board(seed: &str) -> GameState {
    board(
        seed,
        json!({ "backrow": [UNREAL_ESTATE] }),
        json!({ "field": [VANILLA, VANILLA, VANILLA] }),
    )
}

fn well_board(seed: &str) -> GameState {
    board(
        seed,
        json!({ "field": [WISHING_WELL] }),
        json!({ "field": [VANILLA] }),
    )
}

fn prison_board(seed: &str) -> GameState {
    board(seed, json!({ "field": [PRISON] }), json!({ "field": [VANILLA] }))
}

/// What `read` gives on `make(seed)`, its `def_id` card's `chance` left as declared or set to `percent`.
fn price_at(
    make: fn(&str) -> GameState,
    seed: &str,
    def_id: &str,
    percent: Option<i32>,
    read: fn(&GameState) -> f64,
) -> f64 {
    let state = make(seed);
    read(&match percent {
        Some(percent) => tuned(state, def_id, percent),
        None => state,
    })
}

/// At every seed, the card's price at its declared odds is `odds` of its certain hit's, within `TOLERANCE`,
/// and so neither the hit's price, which a single roll that hit read, nor the least odds' (`chance` 1, the
/// floor of a number), about nothing, which a single roll that missed read. The hit is worth something.
/// Returns the ratios of the declared price to the hit's at each seed.
fn assert_priced_at_its_odds(
    make: fn(&str) -> GameState,
    def_id: &str,
    odds: f64,
    read: fn(&GameState) -> f64,
) {
    for seed in SEEDS {
        let declared = price_at(make, seed, def_id, None, read);
        let hit = price_at(make, seed, def_id, Some(PERCENT), read);
        let least = price_at(make, seed, def_id, Some(1), read);
        assert!(hit > 0.0, "{def_id} at {seed}: the hit is worth something, {hit}");
        assert!(
            least < hit * LEAST_SHARE,
            "{def_id} at {seed}: the least odds' price {least} is about nothing beside the hit {hit}"
        );
        let ratio = declared / hit;
        assert!(
            (ratio - odds).abs() <= TOLERANCE,
            "{def_id} at {seed}: {declared} is {ratio} of the hit {hit}, not {odds} of it"
        );
        assert!(
            declared > least && declared < hit,
            "{def_id} at {seed}: {declared} sits between {least} and the hit {hit}"
        );
    }
}

#[test]
fn r7485000_unreal_estates_cancel_is_priced_at_its_50_percent_not_by_one_roll() {
    assert_priced_at_its_odds(estate_board, UNREAL_ESTATE, 0.5, trap_price);
}

#[test]
fn r7485000_wishing_wells_activate_is_priced_at_its_10_percent_not_by_one_roll() {
    assert_priced_at_its_odds(well_board, WISHING_WELL, 0.1, activation_price);
}

#[test]
fn r7485000_prisons_capture_is_priced_at_its_50_percent_not_by_one_roll() {
    assert_priced_at_its_odds(prison_board, PRISON, 0.5, trigger_price);
}

/// The audit R7485000 records: of every card the catalog prints, tokens and past versions included, whose
/// definition declares a `chance` number, which has text on a face that the attack-hook (R2688000), Death
/// (`death_prices`), awaken (R3064000) or evolve (R4648000) probe stages: an attack
/// hook, a Death hook, a trigger on `Awakened`, or an "Evolves when". Those probes stage one firing and
/// blend nothing, so a `chance`-keyed roll there would be the single die of R7485000. None is: the cards that
/// declare a `chance` answer an attack as a Trap (`trap_prices`), play out a turn hook
/// (R7388000), activate (`activation_prices`) or answer a played Unit (`trigger_prices`), the three
/// probes this ruling blends. A card that joins them with such text fails here, to be probed at its odds.
#[test]
fn r7485000_no_chance_param_roll_is_staged_by_the_attack_hook_death_awaken_or_evolve_probes() {
    register_cards();
    let state = board("ai-chance-probes-audit", json!({}), json!({}));
    let defs = query(&json_as::<CatalogQueryArgs>(json!({
        "withTokens": true,
        "everySet": true,
        "past": "also",
    })));
    let mut chance_cards = 0;
    let mut staged: Vec<String> = Vec::new();
    for def in defs {
        if !params_of(&state, &def.id).iter().any(|param| param.key == CHANCE) {
            continue;
        }
        chance_cards += 1;
        let scripts = script_of(&state, &def.id);
        for (face, script) in [("base", &scripts.base), ("radiant", &scripts.radiant)] {
            let probed = script.when_attacks.is_some()
                || script.after_attack.is_some()
                || script.death.is_some()
                || script.evolves_when.is_some()
                || script
                    .triggers
                    .iter()
                    .any(|trigger| trigger.on.contains(&GameEventType::Awakened));
            if probed {
                staged.push(format!("{} ({face})", def.id));
            }
        }
    }
    assert!(
        chance_cards >= 3,
        "the audit reads the catalog's chance cards, saw {chance_cards}"
    );
    assert!(staged.is_empty(), "chance cards on those four probes: {staged:?}");
}
