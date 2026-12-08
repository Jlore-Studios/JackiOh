//! R5309000: the AI's hand probes set a card that enters GIGA where a play would anchor it. A hand
//! card's turn-hook price (R2477000) is probed with the card spawned on a sandbox first (R923001); a
//! GIGA card fills four zones from its anchor (R3546000), so it is set at the leftmost lane it fits,
//! else at the leftmost its Tribute can clear (R391), those Units removed first. A card without GIGA
//! is set where it was.
//!
//! The cards: Airblast Drill (S+ #52), a (4) GIGA Field Spell with Tribute 1, "End of turn: Fill your hand
//! with random Minerals and Resources"; Pneumatic Drill (S+ #54), a (2) Field Spell without GIGA, "End of
//! turn: Add a random Mineral or Resource"; Mr. Vanilla (core-008) and a textless (2) Field Spell stand-in in
//! the way; and two test-only GIGA tokens, "End of turn: Draw a card": a (4) Unit and a (4) Field Spell. The
//! Field Spell stands where Laser Drill (S+ #53) stood until issue #5888 made its hook an Activate
//! (R5888007): a GIGA Field Spell with a turn hook and no Tribute. Laser Drill is still the card the AI
//! plays where no probe could set it.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, ai_options, close, is_legal, register_cards};

const LASER_DRILL: &str = "stinkyscapeplus-053";
const AIRBLAST_DRILL: &str = "stinkyscapeplus-052";
const PNEUMATIC_DRILL: &str = "stinkyscapeplus-054";
const VANILLA: &str = "core-008";
/// A textless Field Spell, so a backrow card with no turn hook of its own.
const FILLER: &str = "stand-in (2) Field Spell";
const LIBRARY: [&str; 4] = [VANILLA; 4];
const DECK: [&str; 3] = ["core-008", "core-011", "core-020"];
/// A test-only (4) 2/6 GIGA Unit token, "End of turn: Draw a card".
const GIGA_DRAWER: &str = "ai-test-giga-drawer";
/// A test-only (4) GIGA Field Spell token, "End of turn: Draw a card", with no Tribute.
const GIGA_FIELD_DRAWER: &str = "ai-test-giga-field-drawer";

/// The AI's turn with `hand`, its `field` and `backrow`, and a Mr. Vanilla in the human's hand.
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

/// The AI's turn-hook prices on `state` and the nodes their probes spent.
fn priced(state: &GameState) -> (Vec<TurnHookPrice>, usize) {
    let counter = create_node_counter(AI_BUDGET.nodes, None);
    let prices = turn_hook_prices(state, AI, &counter);
    (prices, counter.used())
}

/// The price of `def_id`'s face `radiant`, if it is priced.
fn price_of(prices: &[TurnHookPrice], def_id: &str, radiant: bool) -> Option<f64> {
    prices
        .iter()
        .find(|entry| entry.def_id == def_id && entry.radiant == radiant)
        .map(|entry| entry.price)
}

/// A Mr. Vanilla in each of `lanes` of the unit row.
fn vanillas(lanes: &[i32]) -> Value {
    lanes
        .iter()
        .map(|lane| json!({ "def": VANILLA, "lane": lane }))
        .collect()
}

/// A textless Field Spell in each of `lanes` of the backrow.
fn fillers(lanes: &[i32]) -> Value {
    lanes
        .iter()
        .map(|lane| json!({ "def": FILLER, "lane": lane }))
        .collect()
}

/// `GIGA_DRAWER` and `GIGA_FIELD_DRAWER` on top of the real catalog and scripts, for this thread, as
/// `install_two_guns` does.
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
            field_spell,
        ),
    ] {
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
        // A Unit in the first lane's span, one in the second's, and a backrow card in the second's.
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
            // A spawn at the anchor and one firing of its end-of-turn hook.
            assert_eq!(used, 2, "radiant {radiant}, field {field}, backrow {backrow}");
        }
    }
}

#[test]
fn r5309000_a_hand_giga_field_spell_on_an_open_board_is_priced_as_before() {
    install_giga_drawers();
    let state = board("r5309000-laser", json!([GIGA_FIELD_DRAWER]), json!([]), json!([]));
    let (prices, used) = priced(&state);
    assert!(price_of(&prices, GIGA_FIELD_DRAWER, false).is_some_and(|price| price > 0.0));
    assert_eq!(used, 2);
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
fn r5309000_a_hand_airblast_drill_is_priced_by_clearing_the_unit_its_tribute_pays() {
    for radiant in [false, true] {
        // Lane 2's span is free but for the Unit in lane 3; every other anchor holds a backrow card.
        let state = board(
            "r5309000-airblast",
            json!([{ "def": AIRBLAST_DRILL, "radiant": radiant }]),
            vanillas(&[3]),
            fillers(&[1, 5]),
        );
        let (prices, used) = priced(&state);
        let price = price_of(&prices, AIRBLAST_DRILL, radiant);
        assert!(
            price.is_some_and(|price| price > 0.0),
            "radiant {radiant}: {price:?}"
        );
        // The Unit's remove, the spawn and one firing.
        assert_eq!(used, 3, "radiant {radiant}");
        // The probe ran on a sandbox copy: the Unit still stands.
        assert_eq!(active_units_of(&state, AI).len(), 1);
    }
}

#[test]
fn r5309000_a_tribute_frees_only_the_seats_own_units() {
    // Each anchor's span holds a backrow card, which no Tribute empties.
    let state = board(
        "r5309000-airblast",
        json!([AIRBLAST_DRILL]),
        vanillas(&[1]),
        fillers(&[2, 4]),
    );
    let (prices, used) = priced(&state);
    assert_eq!(price_of(&prices, AIRBLAST_DRILL, false), None);
    assert_eq!(used, 0);
}

#[test]
fn r5309000_a_tribute_never_pays_with_more_units_than_it_asks() {
    // Every anchor's span holds two Units, and Tribute 1 pays for one.
    let state = board(
        "r5309000-airblast",
        json!([AIRBLAST_DRILL]),
        vanillas(&[1, 2, 3, 4, 5]),
        json!([]),
    );
    let (prices, used) = priced(&state);
    assert_eq!(price_of(&prices, AIRBLAST_DRILL, false), None);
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
    assert_eq!(used, 2);
    for lanes in [[1], [5]] {
        let state = board(
            "r5309000-pneumatic",
            json!([PNEUMATIC_DRILL]),
            vanillas(&lanes),
            json!([]),
        );
        let (prices, used) = priced(&state);
        close(price_of(&prices, PNEUMATIC_DRILL, false).expect("priced"), base);
        assert_eq!(used, 2);
    }
}

#[test]
fn r5309000_the_ai_plays_laser_drill_where_the_probe_could_not_set_it() {
    register_cards();
    // A Unit in lane 1, so the first open backrow zone is no fit; a (4) 3/4 beside the drill, which
    // the AI plays instead while the drill reads as a blank card.
    let s = scenario(json!({
        "seed": "r5309000-scene",
        "active": AI,
        "turn": 9,
        "p1": { "hand": [LASER_DRILL, "stand-in (4) 3/4"], "field": vanillas(&[1]), "mana": 4, "library": DECK },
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
