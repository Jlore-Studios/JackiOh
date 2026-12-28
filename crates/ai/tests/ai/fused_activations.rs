//! R7405000: an Activate that fuses a definition into its Field Spell priced with the text it fuses in
//! (`evaluate::activation_prices`), Meditative #75 Ever Growing Tree's; R7405001: the fused card keeps it.
//! R9740000: so does a card a line makes Radiant, and an open quest on either (its Deaths are `deaths.rs`'s).

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{
    AI, HUMAN, act, ai_options, budget_counter, card_by_id, close, decision_prices_at, edited, fused_into,
    register_cards,
};

const TREE: &str = "meditative-075";
const MANA_WELL: &str = "core-006";
const VANILLA: &str = "core-008";
const LIBRARY: &[&str] = &[VANILLA, VANILLA, VANILLA, VANILLA];

/// The catalog's Field Spells narrowed to the Tree and `keep` on this thread, so the Tree's Discover offers
/// `keep` alone (R387); the production catalog is back on drop.
struct Narrowed;

impl Narrowed {
    fn to(keep: &str) -> Self {
        register_cards();
        let catalog: CardDefs = registered_catalog()
            .iter()
            .filter(|(id, def)| {
                def.type_ != CardType::FieldSpell || id.as_str() == TREE || id.as_str() == keep
            })
            .map(|(id, def)| (id.clone(), def.clone()))
            .collect();
        register_catalog(catalog);
        Narrowed
    }
}

impl Drop for Narrowed {
    fn drop(&mut self) {
        clear_overrides();
    }
}

fn tree_board(seed: &str) -> GameState {
    scenario(json!({
        "seed": seed,
        "active": "p1",
        "turn": 5,
        "p1": { "backrow": [TREE], "library": LIBRARY },
        "p2": { "hand": [VANILLA], "library": LIBRARY },
    }))
    .state()
    .clone()
}

fn tree_price(prices: &[ActivationPrice]) -> Option<f64> {
    prices
        .iter()
        .find(|entry| entry.def_id == TREE && entry.controller == AI)
        .map(|entry| entry.price)
}

#[test]
fn r7405000_the_tree_counts_the_turn_hook_it_fuses_in() {
    let _narrowed = Narrowed::to(MANA_WELL);
    let state = tree_board("ai-tree-mana-well");
    let counter = budget_counter();
    let prices = activation_prices(&state, AI, &counter);
    // Mana Well's start of turn, fused in, is one firing more each turn.
    assert!(
        tree_price(&prices).is_some_and(|price| price > 0.0),
        "the Tree's grow is priced by the Field Spell it fuses in: {prices:?}"
    );
}

#[test]
fn r7405000_a_decision_passes_the_trees_price() {
    let _narrowed = Narrowed::to(MANA_WELL);
    let state = tree_board("ai-tree-decision");
    let prices = decision_prices_at(&state, AI);
    assert!(
        tree_price(&prices.activations).is_some_and(|price| price > 0.0),
        "{:?}",
        prices.activations
    );
}

#[test]
fn r7405001_a_grown_tree_keeps_reading_the_roots_price() {
    let _narrowed = Narrowed::to(MANA_WELL);
    let state = tree_board("ai-tree-grown");
    let prices = decision_prices_at(&state, AI);
    let tree = state.players[AI]
        .backrow
        .iter()
        .flatten()
        .find(|card| card.def_id == TREE)
        .expect("the Tree")
        .id
        .clone();
    let grow = legal_actions(&state, AI)
        .into_iter()
        .find(|action| matches!(action, ActionBody::Activate { instance_id, .. } if *instance_id == tree))
        .expect("the Tree's Activate");
    let asked = act(&state, AI, &grow);
    let answer = legal_actions(&asked, AI)
        .into_iter()
        .find(|action| matches!(action, ActionBody::Answer { .. }))
        .expect("a Field Spell to fuse");
    let grown = act(&asked, AI, &answer);
    assert_ne!(card_by_id(&grown, &tree).expect("the Tree").def_id, TREE);
    let read = |prices: &Prices| evaluate_priced(&grown, AI, NextSwing::Enemy, &AI_EVAL, prices);
    assert!(read(&prices) > read(Prices::NONE));
}

#[test]
fn r7405001_the_ai_grows_its_tree_on_most_seeds() {
    register_cards();
    let mut grown = 0;
    for k in ["k1", "k2", "k3", "k4", "k5"] {
        let mut state = scenario(json!({
            "seed": format!("ai-tree-grows-{k}"),
            "active": "p1",
            "turn": 5,
            "p1": { "backrow": [TREE], "hand": [VANILLA], "mana": 1, "library": LIBRARY },
            "p2": { "hand": [VANILLA], "library": LIBRARY },
        }))
        .state()
        .clone();
        let tree = state.players[AI]
            .backrow
            .iter()
            .flatten()
            .find(|card| card.def_id == TREE)
            .expect("the Tree")
            .id
            .clone();
        for _ in 0..6 {
            let Some(decision) = decide(&state, AI, &mut ai_options(k, AI_BUDGET)) else {
                break;
            };
            if matches!(&decision.action, ActionBody::Activate { instance_id, .. } if *instance_id == tree) {
                grown += 1;
                break;
            }
            let ended = matches!(decision.action, ActionBody::EndTurn);
            state = act(&state, AI, &decision.action);
            if ended || state.active != AI {
                break;
            }
        }
    }
    assert!(grown >= 3, "the Tree grew on {grown} of 5 seeds");
}

/// Meditative #83 Medina Enforcer, a (3) 4/7 whose Activate buffs its controller's hand.
const MEDINA: &str = "meditative-083";
/// VG #121 Cull, a quest counting destroyed Units in `cullKills`.
const CULL: &str = "vainglorious-121";
/// Classic #90 In Too Deep, a Field Spell of many quests.
const IN_TOO_DEEP: &str = "classic-090";
const SHEEPISH: &str = "core-041";
const GROWING_FELINOR: &str = "meditative-093";
const BAN_HAMMER: &str = "felinorsvshumans-011";

fn score(state: &GameState, prices: &Prices) -> f64 {
    evaluate_priced(state, AI, NextSwing::Enemy, &AI_EVAL, prices)
}

#[test]
fn r9740000_an_activate_keeps_its_price_once_radiant() {
    register_cards();
    let state = scenario(json!({
        "seed": "ai-radiant-activate",
        "active": "p1",
        "turn": 5,
        "p1": { "field": [MEDINA], "hand": [VANILLA, VANILLA, VANILLA], "library": LIBRARY },
        "p2": { "hand": [VANILLA], "library": LIBRARY },
    }))
    .state()
    .clone();
    let medina = active_units_of(&state, AI)[0].id.clone();
    let prices = decision_prices_at(&state, AI);
    let price = prices
        .activations
        .iter()
        .find(|entry| entry.def_id == MEDINA)
        .expect("Medina's Activate is priced")
        .price;
    assert!(price > 0.0, "{price}");
    let radiant = edited(&state, &medina, |card| card.radiant = true);
    let worth = |state: &GameState, prices: &Prices| {
        unit_worth(
            state,
            card_by_id(state, &medina).expect("Medina"),
            &AI_EVAL,
            prices,
        )
    };
    close(
        worth(&radiant, &prices) - worth(&radiant, Prices::NONE),
        AI_EVAL.activation * price,
    );
    assert!(worth(&radiant, &prices) > worth(&state, &prices));
    let vanilla = edited(&radiant, &medina, |card| card.vanilla = true);
    close(worth(&vanilla, &prices), worth(&vanilla, Prices::NONE));
}

/// `card` face-up in the AI's backrow with quests `open` and `count` in its memory, beside a Field Spell to
/// fuse into it.
fn quest_board(card: &str, open: &[(&str, i32)], count: Option<(&str, i32)>) -> (GameState, String, String) {
    register_cards();
    let state = scenario(json!({
        "seed": "ai-changed-quest",
        "active": "p1",
        "turn": 7,
        "p1": {
            "field": [VANILLA],
            "backrow": [{ "def": card, "faceUp": true, "lane": 1 }, { "def": MANA_WELL, "faceUp": true, "lane": 2 }],
            "graveyard": ["core-025", "core-025"],
            "library": LIBRARY,
        },
        "p2": { "hand": [VANILLA], "field": [VANILLA], "library": LIBRARY },
    }))
    .state()
    .clone();
    let id_of = |def_id: &str| {
        let mut row = state.players[AI].backrow.iter().flatten();
        row.find(|held| held.def_id == def_id)
            .expect("the backrow card")
            .id
            .clone()
    };
    let (quest, well) = (id_of(card), id_of(MANA_WELL));
    let ids: Vec<&str> = open.iter().map(|(id, _)| *id).collect();
    let progress: serde_json::Map<String, Value> =
        open.iter().map(|(id, n)| (id.to_string(), json!(n))).collect();
    let state = edited(&state, &quest, |held| {
        held.memory.insert(
            subsystems::QUEST_MEMORY_KEY.to_string(),
            json!({ "active": ids, "progress": progress, "done": [], "auras": [], "waiting": [] }),
        );
        if let Some((key, n)) = count {
            held.memory.insert(key.to_string(), json!(n));
        }
    });
    (state, quest, well)
}

/// What the quest prices add to `state`'s score.
fn quest_term(state: &GameState, prices: &Prices) -> f64 {
    let bare = Prices {
        quests: Vec::new(),
        ..prices.clone()
    };
    score(state, prices) - score(state, &bare)
}

#[test]
fn r9740000_an_open_quest_keeps_its_price_fused_or_radiant() {
    let (state, cull, well) = quest_board(CULL, &[("cull", 0)], Some(("cullKills", 2)));
    let prices = decision_prices_at(&state, AI);
    let before = quest_term(&state, &prices);
    assert!(before > 0.0, "{before}");
    let fused = fused_into(&state, &cull, &well);
    assert_ne!(card_by_id(&fused, &cull).expect("Cull").def_id, CULL);
    close(quest_term(&fused, &prices), before);
    let radiant = edited(&state, &cull, |card| card.radiant = true);
    assert!(quest_term(&radiant, &prices) > 0.0);
    let vanilla = edited(&fused, &cull, |card| card.vanilla = true);
    assert_eq!(quest_term(&vanilla, &prices), 0.0);
    let stolen = edited(&fused, &cull, |card| card.controller = HUMAN);
    assert_eq!(quest_term(&stolen, &prices), 0.0);

    // Two quests open on one card: each reads its own price.
    let (state, deep, well) = quest_board(IN_TOO_DEEP, &[("2", 2), ("5", 9)], None);
    let prices = decision_prices_at(&state, AI);
    let price = |id: &str| {
        let entry = prices.quests.iter().find(|entry| entry.quest == id);
        entry.unwrap_or_else(|| panic!("{id}: {:?}", prices.quests)).price
    };
    assert_ne!(price("2"), price("5"));
    let expected = AI_EVAL.quest * (price("2") * 4.0 / 9.0 + price("5") / 4.0);
    close(quest_term(&state, &prices), expected);
    close(quest_term(&fused_into(&state, &deep, &well), &prices), expected);
}

/// R185: each sampled world gives an enemy face-down card a definition of its own under one id.
#[test]
fn r9740000_an_unread_enemy_card_is_not_on_the_root_list() {
    register_cards();
    let state = scenario(json!({
        "seed": "ai-root-list",
        "active": "p1",
        "turn": 5,
        "p1": { "field": [VANILLA], "hand": [BAN_HAMMER], "backrow": [SHEEPISH], "library": LIBRARY },
        "p2": {
            "field": [GROWING_FELINOR],
            "hand": [VANILLA],
            "backrow": [{ "def": MANA_WELL, "faceUp": true, "lane": 1 }, { "def": SHEEPISH, "faceUp": false, "lane": 2 }],
            "library": LIBRARY,
        },
    }))
    .state()
    .clone();
    let listed: Vec<(String, PlayerId)> = decision_prices_at(&state, AI)
        .root_cards
        .into_iter()
        .map(|card| (card.def_id, card.controller))
        .collect();
    let expected = [
        (VANILLA, AI),
        (SHEEPISH, AI),
        (GROWING_FELINOR, HUMAN),
        (MANA_WELL, HUMAN),
        (BAN_HAMMER, AI),
    ]
    .map(|(def_id, player)| (def_id.to_string(), player));
    assert_eq!(listed, expected);
}

/// Beside Mr. Vanilla the Hammer goes onto either; on Growing Felinor alone, which lost its Death's price once
/// fused, the AI played it into a zone of its own.
#[test]
fn r9740000_the_hard_ai_equips_ban_hammer_beside_growing_felinor() {
    register_cards();
    for field in [json!([GROWING_FELINOR, VANILLA]), json!([GROWING_FELINOR])] {
        for k in ["k1", "k2", "k3", "k4"] {
            let state = scenario(json!({
                "seed": format!("ai-equips-ban-hammer-{k}"),
                "active": "p1",
                "turn": 5,
                "p1": { "field": field, "hand": [BAN_HAMMER], "mana": 1, "library": LIBRARY },
                "p2": { "hand": [VANILLA], "library": LIBRARY },
            }))
            .state()
            .clone();
            assert_eq!(hammer_play(state, k), Some(Some(true)), "{field} {k}");
        }
    }
}

/// How the AI plays the one card in its hand this turn: its play's `equip`, or `None` for no play.
fn hammer_play(mut state: GameState, seed: &str) -> Option<Option<bool>> {
    let hammer = state.players[AI].hand[0].id.clone();
    for _ in 0..8 {
        let decision = decide(&state, AI, &mut ai_options(seed, AI_BUDGET))?;
        match &decision.action {
            ActionBody::Play {
                instance_id, equip, ..
            } if *instance_id == hammer => return Some(*equip),
            ActionBody::EndTurn => return None,
            action => state = act(&state, AI, action),
        }
    }
    None
}
