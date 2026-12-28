//! R9090000: the AI prices the good cards its own searched line shuffles into its library. `material` adds,
//! for the deciding seat only, `AI_EVAL.library_created` × the chance of the draw × a card's worth for each
//! library card made since the decision's root (`CreatedSince`), and the beam signs those cards. That worth is
//! the whole `hand_card_value` for a Cast on draw card, which draws again, and for any other what it gives past
//! the library's mean card at the root, whose draw it takes.
//!
//! The scenes: 10 cards or more in each library, so its size adds nothing (`library_comfort`), and an empty
//! enemy hand, as a hidden card in it is a guess from the whole pool (R380).

use jackioh_ai::*;
use jackioh_engine::own_library::show_to_owner;
use jackioh_engine::registered_catalog;
use jackioh_engine::state::{new_dealt_instance, new_instance};
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN, act, budget_counter, close, decision_prices_at, register_cards};

const PROPAGATION: &str = "stinkyscapeplus-024";
const BONES: &str = "classicplus-036";
const BONE_STORM: &str = "classicplus-036-1";
const LOVE_BOMB: &str = "meditative-030-1";
const SOLARIUS: &str = "classicplus-038";
const CAT_EARS: &str = "meditative-067";
const RECYCLE: &str = "classic-030";
const SPELL: &str = "stand-in (3) Spell";
const STRONG: &str = "stand-in (6) Spell";
const WEAK: &str = "stand-in (1) Spell";
const TAUNT: &str = "stand-in (2) 2/2 Taunt";
const LIBRARY: usize = 12;
const SEEDS: usize = 6;
const OFF: EvalWeights = EvalWeights {
    library_created: 0.0,
    ..AI_EVAL
};

/// Turn 9 of the AI's with `hand`, `mana` crystals and `library` textless Spells in each library.
fn table(hand: Value, mana: i32, library: usize, own: Value, enemy: Value) -> GameState {
    register_cards();
    scenario(json!({
        "seed": "r9090000",
        "active": "p1",
        "turn": 9,
        "p1": { "hand": hand, "mana": mana, "library": vec![SPELL; library], "field": own },
        "p2": { "hand": [], "library": vec![SPELL; library], "field": enemy },
    }))
    .state()
    .clone()
}

/// `root`, a library of (3) Spells, as the only thing priced, `draws` expected.
fn since(root: &GameState, seat: PlayerId, draws: f64) -> Prices {
    Prices {
        created_since: Some(CreatedSince {
            seat,
            next_id: root.next_id,
            draws,
            draw_worth: hand_worth(3.0),
        }),
        ..Prices::default()
    }
}

fn score(state: &GameState, seat: PlayerId, prices: &Prices) -> f64 {
    evaluate_priced(state, seat, NextSwing::Enemy, &AI_EVAL, prices)
}

/// What the term adds to `state` for the AI.
fn term(state: &GameState, prices: &Prices) -> f64 {
    score(state, AI, prices) - score(state, AI, Prices::NONE)
}

/// A textless hand card's worth at `cost`.
fn hand_worth(cost: f64) -> f64 {
    AI_EVAL.hand_card + AI_EVAL.hand_per_cost * cost
}

fn hand_id(state: &GameState, seat: PlayerId, def_id: &str) -> String {
    state.players[seat]
        .hand
        .iter()
        .find(|card| card.def_id == def_id)
        .unwrap_or_else(|| panic!("{def_id} in hand"))
        .id
        .clone()
}

/// `state` after `seat` plays `def_id` from hand, by the first legal play of it that costs its base.
fn after_play(state: &GameState, seat: PlayerId, def_id: &str) -> GameState {
    let id = hand_id(state, seat, def_id);
    let play = legal_actions(state, seat)
        .into_iter()
        .find(|action| matches!(action, ActionBody::Play { instance_id, .. } if *instance_id == id))
        .unwrap_or_else(|| panic!("{def_id} is playable"));
    act(state, seat, &play)
}

/// Puts `def_id`, made now and shown to its owner, into `seat`'s library.
fn shuffle_in(state: &mut GameState, seat: PlayerId, def_id: &str) {
    let mut card = new_instance(state, def_id, seat, Zone::Library { player: seat });
    show_to_owner(&mut card);
    state.players[seat].library.push(card);
}

fn count(state: &GameState, def_id: &str) -> usize {
    state.players[AI]
        .library
        .iter()
        .filter(|card| card.def_id == def_id)
        .count()
}

/// The cards the AI plays over its turn from `state` on one seed, and the state it ends in.
fn turn(state: &GameState, seed: usize) -> (Vec<String>, GameState) {
    let mut options = AiOptions::with_budget(create_rng(&format!("r9090000-{seed}"), 0), AI_BUDGET);
    let mut current = state.clone();
    let mut plays = Vec::new();
    for _ in 0..8 {
        if current.active != AI || current.result.is_some() {
            break;
        }
        let decision = decide(&current, AI, &mut options).expect("the AI acts");
        assert_ne!(decision.reason, DecisionReason::Fallback, "seed {seed}");
        assert_eq!(decision.stats.sim_panics, 0, "seed {seed}");
        if let ActionBody::Play { instance_id, .. } = &decision.action {
            let played = current.players[AI]
                .hand
                .iter()
                .find(|card| card.id == *instance_id);
            plays.extend(played.map(|card| card.def_id.clone()));
        }
        current = act(&current, AI, &decision.action);
    }
    (plays, current)
}

#[test]
fn r9090000_a_line_that_creates_no_library_card_scores_and_signs_as_before() {
    let mut boards = vec![
        table(json!([SPELL]), 3, LIBRARY, json!([]), json!([])),
        table(
            json!([SPELL]),
            3,
            4,
            json!([SOLARIUS, "core-008"]),
            json!(["core-008"]),
        ),
    ];
    // A Created card that stood in the library at the root.
    let mut stood = table(json!([SPELL]), 3, LIBRARY, json!([]), json!([]));
    shuffle_in(&mut stood, AI, BONE_STORM);
    boards.push(stood);
    for state in &boards {
        let prices = since(state, AI, 4.0);
        assert_eq!(score(state, AI, &prices), score(state, AI, Prices::NONE));
        assert_eq!(
            lane_free_since(state, AI, &prices),
            lane_free_signature(state, AI)
        );
    }

    // Recycle puts the graveyard's old cards, a Created one among them, back in.
    register_cards();
    let mut root = scenario(json!({
        "seed": "r9090000-old",
        "active": "p1",
        "turn": 9,
        "p1": { "hand": [RECYCLE], "mana": 5, "library": vec![SPELL; 4], "graveyard": [STRONG, WEAK] },
        "p2": { "hand": [], "library": vec![SPELL; 4] },
    }))
    .state()
    .clone();
    for card in &mut root.players[AI].graveyard {
        card.created = Some(true);
    }
    let after = after_play(&root, AI, RECYCLE);
    let returned = |card: &&CardInstance| card.def_id != SPELL;
    let own = &after.players[AI];
    assert!(own.library.iter().chain(&own.hand).filter(returned).count() >= 2);
    let prices = since(&root, AI, 4.0);
    assert_eq!(score(&after, AI, &prices), score(&after, AI, Prices::NONE));
    assert_eq!(
        lane_free_since(&after, AI, &prices),
        lane_free_signature(&after, AI)
    );
}

#[test]
fn r9090000_a_created_card_adds_its_share_of_hand_worth_at_its_draw_chance() {
    let root = table(json!([BONES]), 2, LIBRARY, json!([]), json!([]));
    let after = after_play(&root, AI, BONES);
    let made = count(&after, BONE_STORM);
    assert!(made > 1, "Conjure Bones shuffles its Bone Storms in");
    let size = after.players[AI].library.len();
    assert_eq!(size, LIBRARY + made);
    let whole = AI_EVAL.library_created * made as f64 * hand_worth(1.0);
    let prices = since(&root, AI, 2.0);
    close(term(&after, &prices), whole * 2.0 / size as f64);

    // The chance stops at 1.
    let mut tiny = after.clone();
    tiny.players[AI].library.retain(|card| card.def_id == BONE_STORM);
    close(term(&tiny, &since(&root, AI, made as f64 + 5.0)), whole);

    // A mark on a new card is `library_marks`' alone (R5455000).
    let mut marked = after.clone();
    for card in &mut marked.players[AI].library {
        if card.def_id == BONE_STORM {
            card.radiant = true;
            card.cost_mod = -1;
        }
    }
    assert!(score(&marked, AI, Prices::NONE) > score(&after, AI, Prices::NONE));
    close(term(&marked, &prices), term(&after, &prices));

    // Kinds of card sum, a card that draws no other counted past the (3) whose draw it takes, and never below 0.
    let mut mixed = after.clone();
    shuffle_in(&mut mixed, AI, STRONG);
    let worth = made as f64 * hand_worth(1.0) + hand_worth(6.0) - hand_worth(3.0);
    close(
        term(&mixed, &prices),
        AI_EVAL.library_created * worth * 2.0 / (size + 1) as f64,
    );
    let mut weak = root.clone();
    shuffle_in(&mut weak, AI, WEAK);
    assert_eq!(term(&weak, &prices), 0.0);
}

#[test]
fn r9090000_a_redealt_deck_is_not_new() {
    let root = table(json!([]), 2, LIBRARY, json!([]), json!([]));
    let mut redealt = root.clone();
    redealt.players[AI].library.clear();
    for _ in 0..LIBRARY {
        let mut card = new_dealt_instance(&mut redealt, STRONG, AI, Zone::Library { player: AI });
        show_to_owner(&mut card);
        redealt.players[AI].library.push(card);
    }
    let prices = since(&root, AI, 4.0);
    assert_eq!(term(&redealt, &prices), 0.0);
    assert_eq!(
        lane_free_since(&redealt, AI, &prices),
        lane_free_signature(&redealt, AI)
    );
}

#[test]
fn r9090000_a_card_with_no_record_adds_nothing() {
    let root = table(json!([BONES]), 2, LIBRARY, json!([]), json!([]));
    let mut after = after_play(&root, AI, BONES);
    let prices = since(&root, AI, 2.0);
    assert!(term(&after, &prices) > 0.0);
    for card in &mut after.players[AI].library {
        card.known_as = None;
    }
    assert_eq!(term(&after, &prices), 0.0);
    assert_eq!(
        lane_free_since(&after, AI, &prices),
        lane_free_signature(&after, AI)
    );
}

#[test]
fn r9090000_the_enemys_library_is_never_read() {
    let root = table(json!([]), 2, LIBRARY, json!([]), json!([]));
    let prices = since(&root, AI, 4.0);
    let mut theirs = root.clone();
    shuffle_in(&mut theirs, HUMAN, STRONG);
    let mut ours = root.clone();
    shuffle_in(&mut ours, AI, STRONG);
    for seat in [AI, HUMAN] {
        assert_eq!(score(&theirs, seat, &prices), score(&theirs, seat, Prices::NONE));
    }
    assert_eq!(
        lane_free_since(&theirs, AI, &prices),
        lane_free_signature(&theirs, AI)
    );
    // The opponent's own scoring under the seat's prices (the reply) reads neither library.
    assert_eq!(score(&ours, HUMAN, &prices), score(&ours, HUMAN, Prices::NONE));
    assert!(score(&ours, AI, &prices) > score(&ours, AI, Prices::NONE));

    let facing = table(json!([]), 2, LIBRARY, json!([]), json!([SOLARIUS]));
    let deaths = decision_prices_at(&facing, AI).deaths;
    let entry = deaths
        .iter()
        .find(|entry| entry.def_id == SOLARIUS && entry.controller == HUMAN)
        .expect("the enemy Solarius is priced");
    close(entry.price, 0.0);
}

/// R9157000: a listed card with a card fused into it is as harmful; Love Bomb with one is still worth a draw.
#[test]
fn r9157000_a_harmful_card_with_a_card_fused_in_adds_nothing() {
    register_cards();
    let with_food = |def_id: &str| {
        let mut s = scenario(json!({
            "seed": "r9157000",
            "active": "p1",
            "turn": 9,
            "p1": { "hand": [def_id], "mana": 2, "library": vec![SPELL; LIBRARY] },
            "p2": { "hand": [], "library": vec![SPELL; LIBRARY] },
        }));
        let fused = s.fuse_in(def_id, STRONG).def_id;
        assert_ne!(fused, def_id);
        let root = s.state();
        let mut state = root.clone();
        shuffle_in(&mut state, AI, &fused);
        term(&state, &since(root, AI, 4.0))
    };
    for def_id in AI_HARMFUL_DRAWS {
        assert_eq!(with_food(def_id), 0.0, "{def_id}");
    }
    assert!(with_food(LOVE_BOMB) > 0.0, "Love Bomb heals its drawer");
}

#[test]
fn r9090000_a_harmful_card_adds_nothing() {
    let root = table(json!([]), 2, LIBRARY, json!([]), json!([]));
    let prices = since(&root, AI, 4.0);
    let with = |def_id: &str| {
        let mut state = root.clone();
        shuffle_in(&mut state, AI, def_id);
        term(&state, &prices)
    };
    for def_id in AI_HARMFUL_DRAWS {
        assert_eq!(with(def_id), 0.0, "{def_id}");
    }
    assert!(with(LOVE_BOMB) > 0.0, "Love Bomb heals its drawer");

    // Every card whose draw damages its drawer or ends the turn is on the list.
    let harms = |text: &str| {
        text.lines().any(|line| {
            line.strip_prefix("Cast on draw: ").is_some_and(|draw| {
                draw.starts_with("Take {damage} damage")
                    || draw.contains("End the turn")
                    || draw.contains("your turn ends")
            })
        })
    };
    let found: Vec<&str> = registered_catalog()
        .iter()
        .filter(|(_, def)| harms(&def.base.text) || harms(&def.radiant.text))
        .map(|(id, _)| id.as_str())
        .collect();
    assert_eq!(found.len(), AI_HARMFUL_DRAWS.len(), "{found:?}");
    for def_id in found {
        assert!(AI_HARMFUL_DRAWS.contains(&def_id), "{def_id} is not listed");
    }
}

#[test]
fn r9090000_forced_propagation_copies_the_strong_card() {
    let state = table(
        json!([PROPAGATION, WEAK, STRONG]),
        1,
        LIBRARY,
        json!([]),
        json!([]),
    );
    for seed in 0..SEEDS {
        let (plays, end) = turn(&state, seed);
        assert_eq!(plays, [PROPAGATION], "seed {seed}");
        assert!(count(&end, STRONG) > 1, "seed {seed} copies the (6)");
        assert_eq!(count(&end, WEAK), 0, "seed {seed}");
    }

    // The two copies apart: told from each other only with the root.
    let copied = |def_id: &str| {
        let mut after = state.clone();
        for _ in 0..10 {
            shuffle_in(&mut after, AI, def_id);
        }
        after
    };
    let (strong, weak) = (copied(STRONG), copied(WEAK));
    let prices = since(&state, AI, 2.0);
    assert_eq!(lane_free_signature(&strong, AI), lane_free_signature(&weak, AI));
    assert_ne!(
        lane_free_since(&strong, AI, &prices),
        lane_free_since(&weak, AI, &prices)
    );
    let off = |after: &GameState| evaluate_priced(after, AI, NextSwing::Enemy, &OFF, &prices);
    assert_eq!(off(&strong), off(&weak));
    assert!(score(&strong, AI, &prices) > score(&weak, AI, &prices));
}

/// Both faces: the base one ties a pass without the term (its hand worth against two unspent crystals), and
/// the Radiant one, worth more held, loses to it.
#[test]
fn r9090000_conjure_bones_beats_passing() {
    for radiant in [false, true] {
        let state = table(
            json!([{ "def": BONES, "radiant": radiant }]),
            2,
            LIBRARY,
            json!([]),
            json!([]),
        );
        for seed in 0..SEEDS {
            assert_eq!(turn(&state, seed).0, [BONES], "Radiant {radiant}, seed {seed}");
        }
        let prices = decision_prices_at(&state, AI);
        // The cast leaves nothing to do, so the turn ends itself: read against ending it with 2 crystals left.
        let cast = after_play(&state, AI, BONES);
        let passed = act(&state, AI, &ActionBody::EndTurn);
        assert_eq!((cast.active, passed.active), (HUMAN, HUMAN));
        let gain = |w: &EvalWeights| {
            let of = |state: &GameState| evaluate_priced(state, AI, NextSwing::Enemy, w, &prices);
            of(&cast) - (of(&passed) - 2.0 * w.unspent_mana)
        };
        assert!(gain(&OFF) < 1e-9, "Radiant {radiant}: no gain without the term");
        assert!(gain(&AI_EVAL) > 1e-9, "Radiant {radiant}: a gain with it");
    }
}

#[test]
fn r9090000_facing_lethal_the_ai_plays_the_taunt_over_conjure_bones() {
    let mut state = table(
        json!([BONES, TAUNT]),
        2,
        LIBRARY,
        json!([]),
        json!(["stand-in (5) 6/6"]),
    );
    state.players[AI].hero.health = 5;
    for seed in 0..SEEDS {
        assert_eq!(turn(&state, seed).0, [TAUNT], "seed {seed}");
    }
}

/// The Prime (2) among (1)s: its Death's only gain, as the library is past `library_comfort`.
#[test]
fn r9090000_a_prime_in_a_death_raises_its_price() {
    let among = |library: usize, zone: &str, card: &str| {
        let mut state = table(json!([]), 2, library, json!([SOLARIUS]), json!([]));
        if zone == "hand" {
            state = table(json!([SOLARIUS]), 2, library, json!([]), json!([]));
        }
        for held in &mut state.players[AI].library {
            held.def_id = card.to_string();
            show_to_owner(held);
        }
        state
    };
    let price = |state: &GameState| {
        let deaths = death_prices(state, AI, &budget_counter());
        let [entry] = &deaths[..] else {
            panic!("only Solarius is priced: {deaths:?}");
        };
        entry.price
    };
    let mut last = f64::INFINITY;
    for library in [LIBRARY, 2 * LIBRARY] {
        let state = among(library, "field", WEAK);
        let draws = CreatedSince::root(&state, AI).draws;
        close(
            price(&state),
            AI_EVAL.library_created * (hand_worth(2.0) - hand_worth(1.0)) * draws / (library + 1) as f64,
        );
        assert!(price(&state) > 0.0 && price(&state) < last);
        last = price(&state);
        // Among dearer cards it takes a draw as good as itself.
        close(price(&among(library, "field", STRONG)), 0.0);
    }
    // From the hand it is spawned first.
    assert!(price(&among(LIBRARY, "hand", WEAK)) > 0.0);
}

#[test]
fn r9090000_an_every_turn_shuffle_is_priced() {
    let state = table(json!([]), 2, LIBRARY, json!([CAT_EARS]), json!([]));
    let hooks = turn_hook_prices(&state, AI, &budget_counter());
    let draws = CreatedSince::root(&state, AI).draws;
    close(
        hooks[0].price,
        AI_EVAL.library_created * hand_worth(1.0) * draws / (LIBRARY + 1) as f64,
    );
    let theirs = table(json!([]), 2, LIBRARY, json!([]), json!([CAT_EARS]));
    close(turn_hook_prices(&theirs, AI, &budget_counter())[0].price, 0.0);
}

#[test]
fn r9090000_a_decision_carries_its_root() {
    let state = table(json!([BONES]), 2, LIBRARY, json!([]), json!([]));
    let root = decision_prices_at(&state, AI)
        .created_since
        .expect("a decision names its root");
    let world = redact(&state, AI);
    assert_eq!((root.seat, root.next_id), (AI, world.next_id));
    assert_eq!(Prices::NONE.created_since, None);
    close(root.draw_worth, hand_worth(3.0));
    // Discounted turns, so a quiet board's long game never counts more than four draws.
    let most = 1.0 / (1.0 - AI_EVAL.stay_turn_share);
    assert!(root.draws >= 1.0 && root.draws <= most, "{}", root.draws);
}

#[test]
fn r9090000_greedy_eval_reads_none() {
    assert_eq!(GREEDY_EVAL.library_created, 0.0);
    let root = table(json!([BONES]), 2, LIBRARY, json!([]), json!([]));
    let after = after_play(&root, AI, BONES);
    let greedy = |prices: &Prices| evaluate_priced(&after, AI, NextSwing::Enemy, &GREEDY_EVAL, prices);
    assert_eq!(greedy(&since(&root, AI, 4.0)), greedy(Prices::NONE));
}
