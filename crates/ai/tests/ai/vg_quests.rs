//! Vainglorious wave 2's quests in the AI (#7996, slice VG-S's #96 Hero's Journey and #215 Frozen Through
//! Time). Hero's Journey's ban was a panic in `redact`, not its own fault (R7996000): the opponent's VG #103
//! Crystal Hoarder summed Spell Damage over a face-down backrow card `redact` had made a placeholder, which
//! R7985001's guard now skips. Frozen Through Time needs no list of its own (R7996001): the search plays it,
//! and its Winters, by their text, and holds The First Winter over a hand it would ruin (R9124000). R9126000: an
//! open quest counts by how far it has come and what its reward gives.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{
    AI, HUMAN, act, ai_options, budget_counter, card_by_id, close, decision_prices_at, in_graveyard,
    register_cards,
};

/// VG #96 Hero's Journey, a (2) Field Spell quest whose Cry adds a random Epic Disciple.
const HEROS_JOURNEY: &str = "vainglorious-096";
/// VG #103 Crystal Hoarder, a (1) 2/2 with +1/+1 for each Spell Damage its controller has.
const CRYSTAL_HOARDER: &str = "vainglorious-103";
/// Classic #23 Devil's Pact, a Field Spell printing Spell Damage +1 (R1563002).
const DEVILS_PACT: &str = "classic-023";
/// Core #41 Sheepish, a Trap that waits for an enemy Unit's play.
const SHEEPISH: &str = "core-041";
/// VG #215 Frozen Through Time, a (0) Field Spell quest whose Cry adds The First Winter.
const FROZEN_THROUGH_TIME: &str = "vainglorious-215";
/// VG #215.1 The First Winter, a (0) Spell: transform your hand into Permafrost.
const FIRST_WINTER: &str = "vainglorious-215-1";
const FILLER: &str = "core-005";
/// Core #8 Mr. Vanilla, a plain Unit to hold in hand.
const VANILLA: &str = "core-008";
/// Core #25 4-mana 7/7, a live Unit the AI cannot yet afford with two mana.
const SEVEN_SEVEN: &str = "core-025";
const TWO_DROP: &str = "stand-in (2) 6/6";
const THREE_DROP: &str = "stand-in (3) 2/2";

fn decided(state: &GameState, seed: &str) -> Decision {
    decide(state, AI, &mut ai_options(seed, AI_BUDGET)).expect("a decision")
}

fn played_def(state: &GameState, action: &ActionBody) -> Option<String> {
    match action {
        ActionBody::Play { instance_id, .. } => {
            card_by_id(state, instance_id).map(|card| card.def_id.clone())
        }
        _ => None,
    }
}

fn played(state: &GameState, decision: &Decision) -> Option<String> {
    played_def(state, &decision.action)
}

/// The opponent stands a Crystal Hoarder beside a face-up Devil's Pact and a face-down Sheepish; the AI
/// holds `hand` with `mana`.
fn hoarder_board(hand: &[&str], mana: i32) -> GameState {
    register_cards();
    scenario(json!({
        "seed": "ai-vg-quests-hoarder",
        "active": "p1",
        "turn": 7,
        "p1": { "hand": hand, "mana": mana, "library": [FILLER, FILLER, FILLER, FILLER] },
        "p2": {
            "field": [CRYSTAL_HOARDER],
            "backrow": [
                { "def": DEVILS_PACT, "faceUp": true, "lane": 1 },
                { "def": SHEEPISH, "faceUp": false, "lane": 2 },
            ],
            "library": [FILLER, FILLER, FILLER, FILLER],
        },
    }))
    .state()
    .clone()
}

fn hoarder_of(state: &GameState) -> CardInstance {
    state.players[HUMAN]
        .units
        .iter()
        .flatten()
        .filter_map(|pile| pile.first())
        .find(|card| card.def_id == CRYSTAL_HOARDER)
        .cloned()
        .expect("the Hoarder stands")
}

/// R7996000: `redact` hides the Sheepish and recomputes the layers, which runs the Hoarder's aura over
/// the placeholder; by R7985001 it reads the Devil's Pact's Spell Damage and no face of the placeholder.
#[test]
fn r7996000_redact_reads_crystal_hoarders_spell_damage_past_a_set_card() {
    let state = hoarder_board(&[VANILLA], 1);
    let hoarder = hoarder_of(&state);
    let truth = unit_view(&state, &hoarder);
    assert_eq!(
        (truth.attack, truth.health),
        (3, 3),
        "Devil's Pact's Spell Damage +1 counts"
    );

    let seen = redact(&state, AI);
    let set = seen.players[HUMAN]
        .backrow
        .iter()
        .flatten()
        .find(|card| card.def_id == HIDDEN_DEF_ID);
    assert!(set.is_some(), "the Sheepish is a placeholder");
    let shown = unit_view(&seen, &hoarder_of(&seen));
    assert_eq!((shown.attack, shown.health), (truth.attack, truth.health));
}

/// R7996000: sweep:easy:vainglorious-096:4's position, in short: the AI holds Hero's Journey and the mana for
/// it across that board, and its decision plays the quest rather than panicking in `redact` (R7985001).
#[test]
fn r7996000_the_ai_plays_heros_journey_with_no_search_panic() {
    let state = hoarder_board(&[HEROS_JOURNEY], 3);
    let decision = decided(&state, "ai-vg-quests-journey");
    assert_eq!(played(&state, &decision).as_deref(), Some(HEROS_JOURNEY));
}

/// R7996001: with its one mana and nothing else to spend it on, the AI casts Frozen Through Time, whose Cry
/// adds The First Winter.
#[test]
fn r7996001_the_ai_casts_frozen_through_time() {
    register_cards();
    let state = scenario(json!({
        "seed": "ai-vg-quests-winter",
        "active": "p1",
        "turn": 3,
        "p1": { "hand": [FROZEN_THROUGH_TIME], "mana": 1, "library": [FILLER, FILLER, FILLER, FILLER] },
        "p2": { "library": [FILLER, FILLER, FILLER, FILLER] },
    }))
    .state()
    .clone();
    let decision = decided(&state, "ai-vg-quests-winter");
    assert_eq!(played(&state, &decision).as_deref(), Some(FROZEN_THROUGH_TIME));
}

/// R10742009: with the quest on the field it casts all three Winters before its turn ends, over a hand it would
/// rather keep, and only after the plays it wanted first.
#[test]
fn r7996001_r9280009_r10742009_the_ai_sees_all_three_winters_through() {
    register_cards();
    let winters = [FIRST_WINTER, "vainglorious-215-2", "vainglorious-215-3"];
    let scene = |hand: &[&str], quest: bool| {
        let backrow = if quest {
            json!([{ "def": FROZEN_THROUGH_TIME, "faceUp": true, "lane": 1 }])
        } else {
            json!([])
        };
        scenario(json!({
            "seed": "ai-vg-quests-first-winter",
            "active": "p1",
            "turn": 7,
            "p1": { "hand": hand, "mana": 2, "backrow": backrow, "library": [FILLER, FILLER, FILLER, FILLER] },
            "p2": { "library": [FILLER, FILLER, FILLER, FILLER] },
        }))
        .state()
        .clone()
    };
    let cast = |state: &GameState| -> Vec<String> {
        let mut state = state.clone();
        let mut defs = Vec::new();
        for step in 0..12 {
            if state.active != AI {
                break;
            }
            let decision = decided(&state, &format!("ai-vg-quests-winters-{step}"));
            defs.extend(played(&state, &decision));
            state = super::support::act(&state, AI, &decision.action);
        }
        defs
    };
    let kept = [FIRST_WINTER, SEVEN_SEVEN, SEVEN_SEVEN, SEVEN_SEVEN];
    assert_eq!(cast(&scene(&kept, true)), winters);
    assert!(
        cast(&scene(&kept, false)).is_empty(),
        "no quest: the hand is kept (R9124000)"
    );
    assert_eq!(
        cast(&scene(&[FIRST_WINTER, TWO_DROP], true)),
        [TWO_DROP, winters[0], winters[1], winters[2]],
        "its Unit first"
    );
}

/// R10742009: a Winter the quest does not await yet is not cast for it.
#[test]
fn r10742009_only_the_awaited_winter_is_cast() {
    register_cards();
    let state = scenario(json!({
        "seed": "ai-vg-quests-awaited",
        "active": "p1",
        "turn": 7,
        "p1": {
            "hand": ["vainglorious-215-2"],
            "mana": 0,
            "backrow": [{ "def": FROZEN_THROUGH_TIME, "faceUp": true, "lane": 1 }],
            "library": [FILLER, FILLER, FILLER, FILLER],
        },
        "p2": { "library": [FILLER, FILLER, FILLER, FILLER] },
    }))
    .state()
    .clone();
    let decision = decided(&state, "ai-vg-quests-awaited");
    assert_eq!(played(&state, &decision), None, "decided {:?}", decision.action);
}

/// R9124000: the AI leaves its last two mana unspent.
#[test]
fn r9124000_the_ai_casts_its_unit_and_not_the_first_winter() {
    register_cards();
    let state = scenario(json!({
        "seed": "ai-vg-quests-unit-first",
        "active": "p1",
        "turn": 9,
        "p1": {
            "hand": [FIRST_WINTER, TWO_DROP, THREE_DROP, THREE_DROP],
            "mana": 4,
            "library": [FILLER, FILLER, FILLER, FILLER],
        },
        "p2": { "hand": [FILLER], "library": [FILLER, FILLER, FILLER, FILLER] },
    }))
    .state()
    .clone();
    for seed in [
        "ai-vg-quests-unit-1",
        "ai-vg-quests-unit-2",
        "ai-vg-quests-unit-3",
    ] {
        let turn = play_ai_turn(&state, AI, &mut ai_options(seed, AI_BUDGET));
        let plays: Vec<String> = turn
            .decisions
            .iter()
            .filter_map(|decision| match &decision.action {
                ActionBody::Play { instance_id, .. } => state.players[AI]
                    .hand
                    .iter()
                    .find(|card| card.id == *instance_id)
                    .map(|card| card.def_id.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(plays, [TWO_DROP], "{seed}");
    }
}

/// VG #121 Cull, a (1) Field Spell quest: destroy 10 Units for Credits, then Tribute it.
const CULL: &str = "vainglorious-121";
/// VG #200 In Pursuit of Arcane Dust: Disenchant 12 cards for an Activate.
const ARCANE_DUST: &str = "vainglorious-200";
/// Classic #90 In Too Deep, a (1) Field Spell whose quests follow each other.
const IN_TOO_DEEP: &str = "classic-090";
/// Stinkyscape #112 Job Application, whose Interview may ask for 2 different costs in one turn.
const JOB_APPLICATION: &str = "stinkyscape-112";
/// Core #16 Hit Job, a (3) Spell: destroy a Unit.
const HIT_JOB: &str = "core-016";
/// IA #232 Spaghettification, a (3) Spell: exile an enemy Unit and those beside it.
const SPAGHETTIFICATION: &str = "infiniteassault-232";
/// Stinkyscape #11.3 Flame Strike, a (2) Spell: deal 5 damage to all enemy Units.
const FLAME_STRIKE: &str = "stinkyscape-011-3";
const LIBRARY: [&str; 4] = [FILLER; 4];

/// `card` face-up in `player`'s backrow with quests `open` at their counts and `memory` beside the line.
fn quest_scene(
    player: PlayerId,
    card: (&str, bool),
    open: &[(&str, i32)],
    memory: &[(&str, Value)],
    mut own: Value,
    mut theirs: Value,
) -> GameState {
    register_cards();
    own["library"] = json!(LIBRARY);
    theirs["library"] = json!(LIBRARY);
    let side = if player == AI { &mut own } else { &mut theirs };
    // For In Too Deep's reward C, "return 2 random cards from your graveyard to your hand".
    side["graveyard"] = json!([SEVEN_SEVEN, SEVEN_SEVEN]);
    side["backrow"] = json!([{ "def": card.0, "radiant": card.1, "faceUp": true, "lane": 1 }]);
    let mut state = scenario(json!({
        "seed": "ai-quest-progress", "active": "p1", "turn": 7, "p1": own, "p2": theirs,
    }))
    .state()
    .clone();
    for side in PLAYER_IDS {
        state.players[side].auto_end_turn = Some(false);
    }
    let quest = quest_card(&mut state, player);
    let ids: Vec<&str> = open.iter().map(|(id, _)| *id).collect();
    let progress: serde_json::Map<String, Value> =
        open.iter().map(|(id, n)| (id.to_string(), json!(n))).collect();
    quest.memory.insert(
        subsystems::QUEST_MEMORY_KEY.to_string(),
        json!({ "active": ids, "progress": progress, "done": [], "auras": [], "waiting": [] }),
    );
    for (key, value) in memory {
        quest.memory.insert(key.to_string(), value.clone());
    }
    state
}

fn quest_card(state: &mut GameState, player: PlayerId) -> &mut CardInstance {
    state.players[player]
        .backrow
        .iter_mut()
        .flatten()
        .next()
        .expect("the quest card")
}

fn two_boards() -> (Value, Value) {
    (json!({ "field": [VANILLA] }), json!({ "field": [VANILLA] }))
}

fn cull_at(player: PlayerId, radiant: bool, kills: i32) -> GameState {
    let (own, theirs) = two_boards();
    let count = [("cullKills", json!(kills))];
    quest_scene(player, (CULL, radiant), &[("cull", 0)], &count, own, theirs)
}

fn deep_at(player: PlayerId, radiant: bool, open: &[(&str, i32)]) -> GameState {
    let (own, theirs) = two_boards();
    quest_scene(player, (IN_TOO_DEEP, radiant), open, &[], own, theirs)
}

fn score(state: &GameState, prices: &Prices) -> f64 {
    evaluate_priced(state, AI, NextSwing::Enemy, &AI_EVAL, prices)
}

/// `state`'s quest prices, and what they and the squared shares add to its score for the AI.
fn quest_term(state: &GameState) -> (Vec<QuestPrice>, f64) {
    let prices = decision_prices_at(state, AI);
    let bare = Prices {
        quests: Vec::new(),
        ..prices.clone()
    };
    let added = score(state, &prices) - score(state, &bare);
    (prices.quests, added)
}

/// The nodes the quest probe spends on `state`, and its prices.
fn probed(state: &GameState) -> (Vec<QuestPrice>, usize) {
    let counter = budget_counter();
    let (prices, _) = quest_prices(state, AI, &[], &counter);
    (prices, counter.used())
}

/// R9126000: Cull counts its kills by their squared share of the goal, on either face; its reward's price
/// leaves out the Cull it tributes, which is worth more than the base face's Credits.
#[test]
fn r9126000_cull_scores_higher_the_closer_it_is() {
    for radiant in [false, true] {
        let prices = decision_prices_at(&cull_at(AI, radiant, 0), AI);
        let [entry] = prices.quests.as_slice() else {
            panic!("one quest: {:?}", prices.quests);
        };
        let credits = if radiant { 120.0 } else { 50.0 };
        close(entry.price, AI_EVAL.market_credit * credits);
        let at = |kills: i32| score(&cull_at(AI, radiant, kills), &prices);
        assert!(at(0) < at(5) && at(5) < at(9), "radiant {radiant}");
        close(at(9) - at(0), AI_EVAL.quest * entry.price * 0.81);
    }
}

/// R9126000: Hit Job and Spaghettification take the same Unit for the same mana, and only the first counts
/// for "Destroy 3 enemy permanents".
#[test]
fn r9126000_the_ai_takes_the_trade_that_advances_its_quest() {
    let choice = |quest: (&str, i32), hand: [&str; 2]| {
        let state = quest_scene(
            AI,
            (IN_TOO_DEEP, false),
            &[quest],
            &[],
            json!({ "hand": hand, "mana": 3 }),
            json!({ "field": [SEVEN_SEVEN] }),
        );
        played(&state, &decided(&state, "ai-quest-trade"))
    };
    let orders = [[HIT_JOB, SPAGHETTIFICATION], [SPAGHETTIFICATION, HIT_JOB]];
    for hand in orders {
        assert_eq!(choice(("2", 1), hand).as_deref(), Some(HIT_JOB), "{hand:?}");
    }
    // With "Float 4 or more mana" open instead, nothing tells them apart but their order.
    let idle: Vec<Option<String>> = orders.map(|hand| choice(("4", 0), hand)).to_vec();
    assert!(
        idle.iter().any(|def| def.as_deref() == Some(SPAGHETTIFICATION)),
        "{idle:?}"
    );
}

/// R9126000: base Cull's reward is worth less than the Cull it spends; the AI still makes the last kill (a
/// destroy effect is no one's, R7769002).
#[test]
fn r9126000_the_ai_still_takes_culls_last_kill() {
    let sized = |n: i32| json!([{ "def": VANILLA, "statsOverride": { "attack": n, "health": n } }]);
    let decided_at = |kills: i32, own: &Value, theirs: &Value| {
        let count = [("cullKills", json!(kills))];
        let state = quest_scene(
            AI,
            (CULL, false),
            &[("cull", 0)],
            &count,
            own.clone(),
            theirs.clone(),
        );
        let action = decided(&state, "ai-quest-last-kill").action;
        (act(&state, AI, &action), action)
    };
    let attack = |own: i32, theirs: i32| (json!({ "field": sized(own) }), json!({ "field": sized(theirs) }));
    let strike = (
        json!({ "hand": [FLAME_STRIKE], "mana": 2 }),
        json!({ "field": [VANILLA] }),
    );
    for (own, theirs) in [attack(3, 1), attack(5, 2), attack(9, 4), strike] {
        let (after, action) = decided_at(9, &own, &theirs);
        assert!(in_graveyard(&after, AI, CULL), "{own}: {action:?}");
        // 2 Credits for the kill, 50 for the tenth.
        assert_eq!(market_credits_of(&after, AI), 2 + 50, "{own}: {action:?}");
    }
    for (own, theirs) in [attack(3, 1), attack(5, 2), attack(9, 4)] {
        for kills in [0, 5] {
            let (after, action) = decided_at(kills, &own, &theirs);
            assert!(matches!(action, ActionBody::Attack { .. }), "{own}: {action:?}");
            assert_eq!(market_credits_of(&after, AI), 0, "{own} at {kills}: {action:?}");
        }
    }
}

#[test]
fn r9126000_an_enemy_quest_is_a_threat_that_grows() {
    let prices = decision_prices_at(&deep_at(HUMAN, false, &[("2", 0)]), AI);
    assert_eq!(prices.quests.len(), 1, "{:?}", prices.quests);
    assert!(prices.quests[0].price > 0.0, "{:?}", prices.quests);
    let at = |kills: i32| score(&deep_at(HUMAN, false, &[("2", kills)]), &prices);
    let (first, second) = (at(0) - at(1), at(1) - at(2));
    assert!(first > 0.0 && second > first, "{first} then {second}");
}

/// R9126000: a goal met in one go, and different costs in one turn, have no partway: no price and no node.
#[test]
fn r9126000_goals_with_no_partway_add_nothing() {
    let costs = json!({ "behavioral": { "turn": 7, "costs": [1] } });
    for (card, quest) in [
        (FROZEN_THROUGH_TIME, "first-winter"),
        (HEROS_JOURNEY, "first-trial"),
        (IN_TOO_DEEP, "4"),
        (JOB_APPLICATION, "behavioral"),
    ] {
        let (own, theirs) = two_boards();
        let mut state = quest_scene(AI, (card, false), &[(quest, 0)], &[], own, theirs);
        if card == JOB_APPLICATION {
            let line = quest_card(&mut state, AI)
                .memory
                .get_mut(subsystems::QUEST_MEMORY_KEY)
                .expect("the line");
            line["costs"] = costs.clone();
        }
        assert_eq!(probed(&state), (Vec::new(), 0), "{card}");
        assert_eq!(quest_term(&state), (Vec::new(), 0.0), "{card}");
    }
}

#[test]
fn r9126000_face_down_and_vanilla_quests_count_nothing() {
    let standing = deep_at(AI, false, &[("2", 2)]);
    let prices = decision_prices_at(&standing, AI);
    let bare = Prices {
        quests: Vec::new(),
        ..prices.clone()
    };
    assert!(score(&standing, &prices) > score(&standing, &bare));

    let mut vanilla = standing.clone();
    quest_card(&mut vanilla, AI).vanilla = true;
    // R1046: set face-down as a Trap, as Cloaked sets a card.
    let mut set = standing.clone();
    let card = quest_card(&mut set, AI);
    card.set_as = Some(json_as(json!({ "reveal": "cloaked", "setTurn": 7 })));
    card.face_up = Some(false);
    assert!(is_face_down(&set, quest_card(&mut set.clone(), AI)));
    for (what, state) in [("vanilla", vanilla), ("face-down", set)] {
        assert_eq!(probed(&state), (Vec::new(), 0), "{what}");
        assert_eq!(
            score(&state, &prices).to_bits(),
            score(&state, &bare).to_bits(),
            "{what}"
        );
    }
}

/// R9126000: Radiant In Too Deep's open quests each count at their own price; one a line opens has none.
#[test]
fn r9126000_each_open_quest_counts_and_a_new_one_waits() {
    let state = deep_at(AI, true, &[("2", 2), ("5", 9)]);
    let (quests, added) = quest_term(&state);
    let price = |id: &str| {
        let entry = quests.iter().find(|entry| entry.quest == id);
        entry.unwrap_or_else(|| panic!("{id}: {quests:?}")).price
    };
    assert_eq!(quests.len(), 2, "{quests:?}");
    assert!(price("2") > 0.0 && price("5") > 0.0, "{quests:?}");
    close(added, AI_EVAL.quest * (price("2") * 4.0 / 9.0 + price("5") / 4.0));

    let prices = decision_prices_at(&state, AI);
    let next = deep_at(AI, true, &[("6", 0)]);
    let bare = Prices {
        quests: Vec::new(),
        ..prices.clone()
    };
    assert_eq!(score(&next, &prices).to_bits(), score(&next, &bare).to_bits());
}

/// R9126000: Arcane Dust's reward is an Activate, so one use of it is its price, and the finished card, whose
/// Activate the root priced too, is worth no less than one a Disenchant short.
#[test]
fn r9126000_arcane_dust_counts_the_activate_it_earns() {
    for player in PLAYER_IDS {
        let dust = |open: &[(&str, i32)], memory: &[(&str, Value)]| {
            let hand = json!({ "hand": [SEVEN_SEVEN, SEVEN_SEVEN], "field": [VANILLA] });
            quest_scene(player, (ARCANE_DUST, false), open, memory, hand.clone(), hand)
        };
        let state = dust(&[("dust", 11)], &[]);
        let prices = decision_prices_at(&state, AI);
        assert_eq!(prices.quests.len(), 1, "{player:?}: {:?}", prices.quests);
        assert!(prices.quests[0].price > 0.0, "{player:?}: {:?}", prices.quests);
        let sign = if player == AI { 1.0 } else { -1.0 };
        let at = |state: &GameState| sign * score(state, &prices);
        let fresh = at(&dust(&[("dust", 0)], &[]));
        let done = at(&dust(&[], &[("rewarded", json!(true))]));
        assert!(fresh < at(&state) && at(&state) <= done, "{player:?}");
    }
}

#[test]
fn r9126000_no_quest_card_costs_nothing() {
    let mut state = deep_at(AI, false, &[("2", 1)]);
    let (quests, used) = probed(&state);
    assert_eq!(quests.len(), 1);
    assert!((1..=AI_QUEST_PROBE_NODES).contains(&used), "{used} nodes");
    let prices = Prices {
        quests,
        ..Prices::default()
    };
    for zone in &mut state.players[AI].backrow {
        *zone = None;
    }
    assert_eq!(probed(&state), (Vec::new(), 0));
    assert_eq!(
        score(&state, &prices).to_bits(),
        score(&state, Prices::NONE).to_bits()
    );
}

#[test]
fn r9126000_greedy_reads_no_quest() {
    let state = cull_at(AI, true, 9);
    let prices = Prices {
        quests: decision_prices_at(&state, AI).quests,
        ..Prices::default()
    };
    let greedy = |prices: &Prices| evaluate_priced(&state, AI, NextSwing::Enemy, &GREEDY_EVAL, prices);
    assert_eq!(greedy(&prices).to_bits(), greedy(Prices::NONE).to_bits());
}
