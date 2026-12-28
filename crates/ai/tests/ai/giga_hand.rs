//! R5309000: the AI's hand probes set a card that enters GIGA where a play would anchor it. A hand card's
//! turn-hook price (R2477000) is probed with the card spawned on a sandbox first (R923001); a GIGA card
//! fills four zones from its anchor (R3546000), so it is set at the leftmost lane it fits, else at the
//! leftmost its Tribute can clear (R391), those Units removed first. A card without GIGA is set as before.
//!
//! The cards: Airblast Drill (S+ #52), a (5) GIGA Field Spell that fills the hand at end of turn, with no
//! Tribute since #9280; Laser Drill (S+ #53), a (5) GIGA Field Spell with an Activate; Pneumatic Drill
//! (S+ #54), a (3) Field Spell without GIGA; Mr. Vanilla and a textless (2) Field Spell in the way; and three
//! test-only (4) GIGA tokens, "End of turn: Draw a card": a Unit, a Field Spell in Laser Drill's place since
//! R5888007, and a Field Spell with Tribute 1 in the place of Airblast Drill as it was before #9280.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, ai_options, budget_counter, close, is_legal, register_cards};

const LASER_DRILL: &str = "stinkyscapeplus-053";
const AIRBLAST_DRILL: &str = "stinkyscapeplus-052";
const PNEUMATIC_DRILL: &str = "stinkyscapeplus-054";
const VANILLA: &str = "core-008";
const FILLER: &str = "stand-in (2) Field Spell";
const LIBRARY: [&str; 4] = [VANILLA; 4];
const DECK: [&str; 3] = ["core-008", "core-011", "core-020"];
const GIGA_DRAWER: &str = "ai-test-giga-drawer";
/// A test-only (4) GIGA Field Spell token.
const GIGA_FIELD_DRAWER: &str = "ai-test-giga-field-drawer";
/// The same with Tribute 1, which no shipped GIGA Field Spell with a turn hook has since #9280.
const GIGA_TRIBUTE_DRAWER: &str = "ai-test-giga-tribute-drawer";

fn board(seed: &str, hand: Value, field: Value, backrow: Value) -> GameState {
    register_cards();
    scenario(json!({
        "seed": seed,
        "p1": { "hand": hand, "field": field, "backrow": backrow, "library": LIBRARY },
        "p2": { "hand": [VANILLA], "library": LIBRARY },
    }))
    .state()
    .clone()
}

fn priced(state: &GameState) -> (Vec<TurnHookPrice>, usize) {
    let counter = budget_counter();
    let prices = turn_hook_prices(state, AI, &counter);
    (prices, counter.used())
}

fn price_of(prices: &[TurnHookPrice], def_id: &str, radiant: bool) -> Option<f64> {
    prices
        .iter()
        .find(|entry| entry.def_id == def_id && entry.radiant == radiant)
        .map(|entry| entry.price)
}

fn vanillas(lanes: &[i32]) -> Value {
    lanes
        .iter()
        .map(|lane| json!({ "def": VANILLA, "lane": lane }))
        .collect()
}

fn fillers(lanes: &[i32]) -> Value {
    lanes
        .iter()
        .map(|lane| json!({ "def": FILLER, "lane": lane }))
        .collect()
}

fn install_giga_drawers() {
    register_cards();
    let unit = json!({
        "attack": 2,
        "health": 6,
        "keywords": [{ "kind": "GIGA" }],
        "text": "GIGA\nEnd of turn: Draw a card.",
    });
    let field_spell = json!({
        "keywords": [{ "kind": "GIGA" }],
        "text": "GIGA\nEnd of turn: Draw a card.",
    });
    let mut catalog = (*jackioh_cards::CATALOG).clone();
    let mut scripts = jackioh_cards::scripts_of();
    let script = Script {
        end_of_turn: Some(hook(|_ctx| vec![effects::draw(json_as(json!({ "count": 1 })))])),
        ..Script::default()
    };
    for (id, name, kind, face) in [
        (GIGA_DRAWER, "Giga Drawer (AI test)", "Unit", unit),
        (
            GIGA_FIELD_DRAWER,
            "Giga Field Drawer (AI test)",
            "Field Spell",
            field_spell.clone(),
        ),
        (
            GIGA_TRIBUTE_DRAWER,
            "Giga Tribute Drawer (AI test)",
            "Field Spell",
            field_spell,
        ),
    ] {
        let mut script = script.clone();
        if id == GIGA_TRIBUTE_DRAWER {
            script.static_flags = Some(json_as(json!({ "tribute": 1 })));
        }
        let def: CardDef = json_as(json!({
            "id": id,
            "index": format!("{id}-1"),
            "name": name,
            "set": "Core",
            "type": kind,
            "tags": [],
            "rarity": "Token",
            "token": true,
            "cost": 4,
            "base": face,
            "radiant": face,
        }));
        catalog.insert(id.to_string(), def);
        scripts.insert(
            id.to_string(),
            CardScripts {
                base: script.clone(),
                radiant: script.clone(),
            },
        );
    }
    register_catalog_as(catalog, jackioh_cards::catalog_version());
    register_scripts(scripts);
}

#[test]
fn r5309000_a_hand_giga_field_spell_is_priced_with_a_card_in_its_way() {
    install_giga_drawers();
    for radiant in [false, true] {
        let hand = json!([{ "def": GIGA_FIELD_DRAWER, "radiant": radiant }]);
        for (field, backrow) in [
            (vanillas(&[1]), json!([])),
            (vanillas(&[2]), json!([])),
            (json!([]), fillers(&[2])),
        ] {
            let state = board("r5309000-laser", hand.clone(), field.clone(), backrow.clone());
            let (prices, used) = priced(&state);
            let price = price_of(&prices, GIGA_FIELD_DRAWER, radiant);
            assert!(
                price.is_some_and(|price| price > 0.0),
                "radiant {radiant}, field {field}, backrow {backrow}: {price:?}"
            );
            assert_eq!(used, 4, "radiant {radiant}, field {field}, backrow {backrow}");
        }
    }
}

/// #9771: End of turn fills the hand, so the card is worth less the fuller the hand is.
#[test]
fn r5309000_a_hand_airblast_drill_is_priced_by_the_room_its_fill_finds() {
    let full = HAND_CAP as usize;
    for radiant in [false, true] {
        let prices: Vec<f64> = [1, 4, 7, full - 1, full]
            .into_iter()
            .map(|size| {
                let mut hand = vec![json!({ "def": AIRBLAST_DRILL, "radiant": radiant })];
                hand.resize(size, json!(VANILLA));
                let state = board("r5309000-airblast", json!(hand), json!([]), json!([]));
                price_of(&priced(&state).0, AIRBLAST_DRILL, radiant).expect("priced")
            })
            .collect();
        assert!(
            prices.windows(2).all(|pair| pair[0] > pair[1]),
            "radiant {radiant}: {prices:?}"
        );
        close(prices[prices.len() - 1], 0.0);
    }
}

#[test]
fn r5309000_a_hand_giga_field_spell_on_an_open_board_is_priced_as_before() {
    install_giga_drawers();
    let state = board("r5309000-laser", json!([GIGA_FIELD_DRAWER]), json!([]), json!([]));
    let (prices, used) = priced(&state);
    assert!(price_of(&prices, GIGA_FIELD_DRAWER, false).is_some_and(|price| price > 0.0));
    assert_eq!(used, 4, "R7391001: two chained firings that repeat");
}

#[test]
fn r5309000_a_hand_giga_with_no_fit_and_no_tribute_is_not_priced() {
    install_giga_drawers();
    let state = board(
        "r5309000-laser",
        json!([GIGA_FIELD_DRAWER]),
        json!([]),
        fillers(&[1, 2, 3, 4]),
    );
    let (prices, used) = priced(&state);
    assert_eq!(price_of(&prices, GIGA_FIELD_DRAWER, false), None);
    assert_eq!(used, 0);
}

#[test]
fn r5309000_a_hand_giga_field_spell_is_priced_by_clearing_the_unit_its_tribute_pays() {
    install_giga_drawers();
    for radiant in [false, true] {
        let state = board(
            "r5309000-tribute",
            json!([{ "def": GIGA_TRIBUTE_DRAWER, "radiant": radiant }]),
            vanillas(&[3]),
            fillers(&[1, 5]),
        );
        let (prices, used) = priced(&state);
        let price = price_of(&prices, GIGA_TRIBUTE_DRAWER, radiant);
        assert!(
            price.is_some_and(|price| price > 0.0),
            "radiant {radiant}: {price:?}"
        );
        assert_eq!(used, 5, "radiant {radiant}");
        assert_eq!(active_units_of(&state, AI).len(), 1);
    }
}

#[test]
fn r5309000_a_tribute_frees_only_the_seats_own_units() {
    install_giga_drawers();
    let state = board(
        "r5309000-tribute",
        json!([GIGA_TRIBUTE_DRAWER]),
        vanillas(&[1]),
        fillers(&[2, 4]),
    );
    let (prices, used) = priced(&state);
    assert_eq!(price_of(&prices, GIGA_TRIBUTE_DRAWER, false), None);
    assert_eq!(used, 0);
}

#[test]
fn r5309000_a_tribute_never_pays_with_more_units_than_it_asks() {
    install_giga_drawers();
    let state = board(
        "r5309000-tribute",
        json!([GIGA_TRIBUTE_DRAWER]),
        vanillas(&[1, 2, 3, 4, 5]),
        json!([]),
    );
    let (prices, used) = priced(&state);
    assert_eq!(price_of(&prices, GIGA_TRIBUTE_DRAWER, false), None);
    assert_eq!(used, 0);
}

#[test]
fn r5309000_a_hand_giga_unit_is_placed_where_its_summon_would_anchor_it() {
    install_giga_drawers();
    let state = board("r5309000-unit", json!([GIGA_DRAWER]), vanillas(&[2]), json!([]));
    let (prices, used) = priced(&state);
    assert!(price_of(&prices, GIGA_DRAWER, false).is_some_and(|price| price > 0.0));
    assert_eq!(used, 2);
}

#[test]
fn r5309000_a_hand_pneumatic_drill_is_priced_as_before() {
    let open = board(
        "r5309000-pneumatic",
        json!([PNEUMATIC_DRILL]),
        json!([]),
        json!([]),
    );
    let (prices, used) = priced(&open);
    let base = price_of(&prices, PNEUMATIC_DRILL, false).expect("priced on an open board");
    assert_eq!(used, 4, "R7391001: two chained firings that repeat");
    for lanes in [[1], [5]] {
        let state = board(
            "r5309000-pneumatic",
            json!([PNEUMATIC_DRILL]),
            vanillas(&lanes),
            json!([]),
        );
        let (prices, used) = priced(&state);
        close(price_of(&prices, PNEUMATIC_DRILL, false).expect("priced"), base);
        assert_eq!(used, 4, "R7391001: two chained firings that repeat");
    }
}

#[test]
fn r5309000_the_ai_plays_laser_drill_where_the_probe_could_not_set_it() {
    register_cards();
    // A Unit in lane 1, so the first open backrow zone is no fit; a (5) 3/4 beside the drill, which the AI
    // plays instead while the drill reads as a blank card.
    let s = scenario(json!({
        "seed": "r5309000-scene",
        "active": AI,
        "turn": 9,
        "p1": { "hand": [LASER_DRILL, "stand-in (5) 3/4"], "field": vanillas(&[1]), "mana": MAX_MANA, "library": DECK },
        "p2": { "hand": ["core-011"], "library": DECK },
    }));
    let drill = s.card(LASER_DRILL).id.clone();
    for budget in [AI_GATE_BUDGET, AI_BUDGET] {
        for seed in ["giga-a", "giga-b"] {
            let turn = play_ai_turn(s.state(), AI, &mut ai_options(seed, budget));
            let mut state = s.state().clone();
            for (decision, action) in turn.decisions.iter().zip(&turn.actions) {
                assert!(is_legal(&state, AI, &decision.action), "an illegal decision");
                assert_ne!(decision.reason, DecisionReason::Fallback, "a fallback");
                assert_eq!(decision.stats.sim_panics, 0, "a simulation panicked");
                state = super::support::act(&state, AI, &action.body);
            }
            assert!(
                turn.decisions.iter().any(|decision| matches!(&decision.action,
                    ActionBody::Play { instance_id, .. } if *instance_id == drill)),
                "Laser Drill is not played at {budget:?} on {seed}"
            );
        }
    }
}
