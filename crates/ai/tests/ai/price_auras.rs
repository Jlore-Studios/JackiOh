//! R9125000 (issue #9125): the evaluation counts the crystals the acting price Auras and the waiting "until
//! used" price rules take off each side's next plays: the seat's hand card by card, the opponent's by its size.

use jackioh_ai::*;
use jackioh_engine::config::GLITCH_DEF_ID;
use jackioh_engine::numbers::log2_utility;
use jackioh_engine::testkit::*;

use super::support::{
    AI, HUMAN, act, budget_counter, card_by_id, close, decision_prices_at, on_field, register_cards,
};

const CORE_IA: &str = "infiniteassault-058";
const CORE_FVH: &str = "felinorsvshumans-153";
const JAMMER: &str = "infiniteassault-129";
const LOBBYIST: &str = "classic-068";
const MONKEY: &str = "classic-077";
const CRACKER: &str = "classic-006";
const RUNAWAY: &str = "infiniteassault-237";
const TRICKSTER: &str = "classic-002";
const CURVATURE: &str = "core-077";
const COST_INJECTION: &str = "infiniteassault-123";
const LOG_2: &str = "felinorsvshumans-092";
const HIT_JOB: &str = "core-016";
const FIENDER: &str = "core-092";
const VANILLA: &str = "core-008";
const COIN: &str = "core-t-coin";
const TESLA: &str = "classic-005"; // a (2) Field Trap
const TWO_TRAP: &str = "classic-052";
const THREE_TRAP: &str = "core-085";
const X_SPELL: &str = "core-012";
const SPELL_1: &str = "stand-in (1) Spell";
const SPELL_3: &str = "stand-in (3) Spell";
const SPELL_4: &str = "stand-in (4) Spell";
const UNIT_4: &str = "stand-in (4) 4/4";
const FIELD_SPELL: &str = "stand-in (3) Field Spell";
const LIBRARY: [&str; 12] = [SPELL_1; 12];

const OFF: EvalWeights = EvalWeights {
    price_aura: 0.0,
    waiting_discount: 0.0,
    ..AI_EVAL
};

/// Turn 9 of the AI's, `own` and `enemy` laid over each side's 5 crystals and textless library.
fn table(own: Value, enemy: Value) -> GameState {
    register_cards();
    laid(own, enemy)
}

fn laid(own: Value, enemy: Value) -> GameState {
    let side = |over: Value| {
        let mut side = json!({ "hand": [], "mana": 5, "library": LIBRARY });
        for (key, value) in over.as_object().expect("a side") {
            side[key.as_str()] = value.clone();
        }
        side
    };
    scenario(json!({
        "seed": "r9125000", "active": AI, "turn": 9, "p1": side(own), "p2": side(enemy),
    }))
    .state()
    .clone()
}

fn score(state: &GameState, seat: PlayerId, w: &EvalWeights) -> f64 {
    evaluate(state, seat, NextSwing::Enemy, w)
}

fn term(state: &GameState, seat: PlayerId) -> f64 {
    score(state, seat, &AI_EVAL) - score(state, seat, &OFF)
}

fn aura(crystals: f64) -> f64 {
    AI_EVAL.next_turn_mana * AI_EVAL.price_aura * crystals
}

fn waiting(crystals: f64) -> f64 {
    AI_EVAL.next_turn_mana * AI_EVAL.waiting_discount * crystals
}

fn after_play(state: &GameState, def_id: &str) -> GameState {
    let held = state.players[AI].hand.iter().find(|card| card.def_id == def_id);
    let id = held.unwrap_or_else(|| panic!("{def_id} in hand")).id.clone();
    let play = legal_actions(state, AI)
        .into_iter()
        .find(|action| matches!(action, ActionBody::Play { instance_id, .. } if *instance_id == id))
        .unwrap_or_else(|| panic!("{def_id} is playable"));
    act(state, AI, &play)
}

/// The definitions the AI plays and what its Spells aim at, over its turn from `state`.
fn turn(state: &GameState, seed: usize) -> (Vec<String>, Vec<String>, GameState) {
    let mut options = AiOptions::with_budget(create_rng(&format!("r9125000-{seed}"), 0), AI_BUDGET);
    let mut current = state.clone();
    let (mut plays, mut targets) = (Vec::new(), Vec::new());
    for _ in 0..8 {
        if current.active != AI || current.result.is_some() {
            break;
        }
        let decision = decide(&current, AI, &mut options).expect("the AI acts");
        assert_ne!(decision.reason, DecisionReason::Fallback, "seed {seed}");
        assert_eq!(decision.stats.sim_panics, 0, "seed {seed}");
        let named = |id: &str| card_by_id(&current, id).map(|card| card.def_id.clone());
        if let ActionBody::Play { instance_id, .. } = &decision.action {
            plays.extend(named(instance_id));
            let action = serde_json::to_value(&decision.action).expect("an action serializes");
            for target in action["targets"].as_array().into_iter().flatten() {
                targets.extend(target["instanceId"].as_str().and_then(named));
            }
        }
        current = act(&current, AI, &decision.action);
    }
    (plays, targets, current)
}

fn top_unit(state: &mut GameState, player: PlayerId) -> &mut CardInstance {
    let pile = state.players[player].units[0].as_mut();
    pile.and_then(|pile| pile.last_mut()).expect("a Unit in lane 1")
}

/// Registers `def_id`'s twin: its body and its other text, with no price Aura.
fn twin_of(def_id: &str) -> String {
    register_cards();
    let twin = format!("ai-test-no-price-{def_id}");
    let mut catalog = registered_catalog().clone();
    let mut def = catalog[def_id].clone();
    def.id = twin.clone();
    def.index = format!("{twin}-1");
    def.name = format!("{} (no price Aura)", def.name);
    catalog.insert(twin.clone(), def);
    register_catalog(catalog);
    let mut scripts = registered_scripts().clone();
    let mut card = scripts[def_id].clone();
    card.base.cost_aura = None;
    card.radiant.cost_aura = None;
    scripts.insert(twin.clone(), card);
    register_scripts(scripts);
    twin
}

#[test]
fn r9125000_overclocked_core_outscores_its_body_with_only_the_self_damage() {
    for core in [CORE_IA, CORE_FVH] {
        let twin = twin_of(core);
        for radiant in [false, true] {
            let priced = |def_id: &str, hand: Value| {
                let own = json!({ "hand": hand, "field": [{ "def": def_id, "radiant": radiant }] });
                let state = laid(own, json!({}));
                let prices = decision_prices_at(&state, AI);
                assert!(!prices.turn_hooks.is_empty(), "the self-damage is priced");
                evaluate_priced(&state, AI, NextSwing::Enemy, &AI_EVAL, &prices)
            };
            let gain = |hand: Value| priced(core, hand.clone()) - priced(&twin, hand);
            assert!(gain(json!([SPELL_3])) > 0.0, "{core} is above its twin");
            close(gain(json!([SPELL_3])), aura(1.0));
            close(gain(json!([SPELL_3, SPELL_1, SPELL_3])), aura(2.0));
            // Nothing for no Spell, an X one (R65), or one the next turn's crystals never pay.
            close(gain(json!([UNIT_4, TWO_TRAP])), 0.0);
            close(gain(json!([X_SPELL, "stand-in (9) Spell"])), 0.0);
        }
    }
}

#[test]
fn r9125000_the_ai_removes_signal_jammer_before_a_blank_twin() {
    let twin = twin_of(JAMMER);
    for (lanes, field) in [[JAMMER, twin.as_str()], [twin.as_str(), JAMMER]]
        .iter()
        .enumerate()
    {
        let state = laid(
            json!({ "hand": [HIT_JOB, SPELL_3, SPELL_3] }),
            json!({ "field": field }),
        );
        let without = |def_id: &str| {
            let mut left = state.clone();
            for unit in &mut left.players[HUMAN].units {
                if unit.iter().flatten().any(|card| card.def_id == def_id) {
                    *unit = None;
                }
            }
            score(&left, AI, &AI_EVAL)
        };
        close(without(JAMMER) - without(&twin), aura(2.0));
        for seed in 0..3 {
            let (_, targets, end) = turn(&state, seed);
            assert_eq!(targets, [JAMMER], "lanes {lanes}, seed {seed}");
            assert!(!on_field(&end, HUMAN, JAMMER));
        }
    }
}

#[test]
fn r9125000_a_waiting_trickster_discount_counts_until_spent() {
    for (radiant, dear, saved) in [
        (false, TWO_TRAP, 2.0),
        (false, FIELD_SPELL, 2.0),
        (true, FIELD_SPELL, 3.0),
    ] {
        let trickster = json!({ "def": TRICKSTER, "radiant": radiant });
        let state = table(json!({ "hand": [trickster, dear, SPELL_3] }), json!({}));
        assert_eq!(term(&state, AI), 0.0, "no discount yet");
        let discounted = after_play(&state, TRICKSTER);
        close(term(&discounted, AI), waiting(saved));
        let ended = act(&discounted, AI, ActionBody::EndTurn);
        assert_eq!(ended.active, HUMAN);
        close(term(&ended, AI), waiting(saved));
        assert_eq!(term(&after_play(&discounted, dear), AI), 0.0, "{dear} spends it");
    }
    let state = table(json!({ "hand": [TRICKSTER, SPELL_3, UNIT_4] }), json!({}));
    assert_eq!(
        term(&after_play(&state, TRICKSTER), AI),
        0.0,
        "nothing it reaches"
    );
}

/// The discount leaves the score with the card that spends it, which must never make the AI hold the card.
#[test]
fn r9125000_a_cheapened_trap_is_still_played_the_same_turn() {
    for seed in 0..3 {
        // One crystal: only the discount pays for the Tesla.
        let state = table(json!({ "hand": [TRICKSTER, TESLA], "mana": 1 }), json!({}));
        let (plays, ..) = turn(&state, seed);
        assert_eq!(plays, [TRICKSTER, TESLA], "seed {seed}");
        let state = table(json!({ "hand": [TRICKSTER, TESLA], "mana": 3 }), json!({}));
        let (mut plays, ..) = turn(&state, seed);
        plays.sort();
        assert_eq!(plays, [TRICKSTER, TESLA], "seed {seed}");
    }
}

#[test]
fn r9125000_two_waiting_discounts_on_one_card_save_no_more_than_its_price() {
    let both = |hand: Value| {
        let state = table(json!({ "hand": hand }), json!({}));
        let first = state.players[AI].hand[0].def_id.clone();
        let second = state.players[AI].hand[1].def_id.clone();
        term(&after_play(&after_play(&state, &first), &second), AI)
    };
    // One Trap spends the two together, (2) to (0) and (3) to (0), so a second Trap saves nothing more.
    close(both(json!([TRICKSTER, TRICKSTER, TWO_TRAP])), waiting(2.0));
    close(
        both(json!([TRICKSTER, TRICKSTER, THREE_TRAP, TWO_TRAP])),
        waiting(3.0),
    );
    close(
        both(json!([TRICKSTER, CURVATURE, UNIT_4, TWO_TRAP])),
        waiting(3.0),
    );
    // The Aura's saving comes first: Toe Cracker's own (2) leaves the Trickster nothing.
    let own = json!({ "hand": [TRICKSTER, TWO_TRAP], "field": [CRACKER] });
    let state = after_play(&table(own, json!({})), TRICKSTER);
    close(term(&state, AI), aura(2.0));
}

#[test]
fn r9125000_a_sleeping_source_adds_nothing() {
    let hand = json!([TWO_TRAP, SPELL_3]);
    for source in [CRACKER, MONKEY] {
        let awake = table(json!({ "hand": hand, "field": [source] }), json!({}));
        assert_ne!(term(&awake, AI), 0.0, "{source} acts face-up");
        let set = |change: fn(&mut CardInstance)| {
            let mut state = awake.clone();
            change(top_unit(&mut state, AI));
            term(&state, AI)
        };
        assert_eq!(set(|card| card.vanilla = true), 0.0, "{source} Vanilla");
        let buried = json!([source, { "def": FIENDER, "stack": true }]);
        let state = table(json!({ "hand": hand, "field": buried }), json!({}));
        assert_eq!(term(&state, AI), 0.0, "{source} buried");
    }

    // Toe Cracker set face-down by its Cloaked, seen from either side.
    let state = table(
        json!({ "hand": [CRACKER, TWO_TRAP] }),
        json!({ "hand": [SPELL_1] }),
    );
    let id = state.players[AI].hand[0].id.clone();
    let cloaked = act(
        &state,
        AI,
        json_as::<ActionBody>(json!({
            "type": "play", "instanceId": id, "zone": { "row": "backrow", "lane": 1 }, "faceDown": "cloaked",
        })),
    );
    assert!(
        cloaked.players[AI]
            .backrow
            .iter()
            .flatten()
            .any(|card| card.def_id == CRACKER)
    );
    for seat in [AI, HUMAN] {
        assert_eq!(term(&cloaked, seat), 0.0);
    }
}

#[test]
fn r9125000_the_enemys_hidden_cards_never_move_the_score() {
    let facing = |field: Value, theirs: Value, hand: Value| {
        let mut state = table(
            json!({ "hand": [SPELL_3, TRICKSTER], "field": field }),
            json!({ "hand": hand, "field": theirs }),
        );
        // A waiting discount of the enemy's own (R169: public).
        state.players[HUMAN].mods = after_play(&state, TRICKSTER).players[AI].mods.clone();
        state
    };
    for (field, theirs) in [
        (json!([{ "def": JAMMER, "radiant": true }]), json!([])),
        (json!([{ "def": LOBBYIST, "radiant": true }]), json!([])),
        (json!([]), json!([CORE_IA, CRACKER])),
    ] {
        let hands = [
            json!([SPELL_1, SPELL_4]),
            json!([TWO_TRAP, FIELD_SPELL]),
            json!([UNIT_4, X_SPELL]),
        ];
        let terms = hands.map(|hand| term(&facing(field.clone(), theirs.clone(), hand), AI));
        assert_ne!(terms[0], 0.0, "{field} against {theirs}");
        for other in &terms[1..] {
            close(*other, terms[0]);
        }
        assert_eq!(term(&facing(field.clone(), theirs.clone(), json!([])), AI), {
            let mut alone = facing(field, theirs, json!([]));
            alone.players[HUMAN].mods.clear();
            term(&alone, AI)
        });
    }
}

#[test]
fn r9125000_an_unseen_hand_is_priced_by_its_size_and_the_rules_reach() {
    let unseen = AI_EVAL.opponent_hand_cost;
    let share = AI_LIMITED_PRICE_SHARE;
    let against = |source: Value, cards: usize| {
        let theirs = json!({ "hand": vec![SPELL_1; cards], "field": [source] });
        term(&table(json!({}), theirs), AI)
    };
    // Every card, then Spells alone at the share; at most `AI_AURA_PLAYS` plays.
    close(against(json!(RUNAWAY), 1), -aura(1.0));
    close(against(json!(RUNAWAY), 5), -aura(2.0));
    close(against(json!(CORE_IA), 1), -aura(share));
    // A set price saves the unseen card's whole price, a Created rule stops at its floor of (1).
    close(
        against(json!({ "def": CRACKER, "radiant": true }), 1),
        -aura(share * unseen),
    );
    close(against(json!("infiniteassault-018"), 1), -aura(share));
}

#[test]
fn r9125000_lobbyist_taxes_both_sides_and_its_radiant_ban_only_the_enemys_cards() {
    let board = |radiant: bool| {
        table(
            json!({ "hand": [SPELL_4, SPELL_1], "field": [{ "def": LOBBYIST, "radiant": radiant }] }),
            json!({ "hand": [SPELL_4, SPELL_1] }),
        )
    };
    // One (4) of the seat's own is dearer, and two unseen cards at the share: the tax cancels.
    let base = board(false);
    close(term(&base, AI), aura(-1.0 + 2.0 * AI_LIMITED_PRICE_SHARE));
    close(term(&base, HUMAN), aura(-1.0 + 2.0 * AI_LIMITED_PRICE_SHARE));
    // The ban costs its holder nothing, the unseen hand its least cost, and the seat facing it the card itself.
    let radiant = board(true);
    close(term(&radiant, AI), aura(2.0 * AI_LIMITED_PRICE_SHARE * 3.0));
    close(term(&radiant, HUMAN), aura(-4.0));
    let mut without = radiant.clone();
    without.players[HUMAN].hand.retain(|card| card.def_id != SPELL_4);
    assert!(score(&radiant, HUMAN, &AI_EVAL) > score(&without, HUMAN, &AI_EVAL));
}

#[test]
fn r9125000_a_threshold_reads_the_price_log_2_utility_left() {
    // (4) counts as 3 under it, so Curvature's (4)+ rule no longer reaches it.
    let state = |backrow: Value| {
        let own = json!({ "hand": [CURVATURE, SPELL_4], "backrow": backrow });
        after_play(&table(own, json!({})), CURVATURE)
    };
    assert_eq!(log2_utility(4), 3);
    close(term(&state(json!([])), AI), waiting(1.0));
    assert_eq!(term(&state(json!([{ "def": LOG_2, "faceUp": true }])), AI), 0.0);
}

#[test]
fn r9125000_a_reply_that_kills_the_source_keeps_no_credit() {
    // The enemy's 4/4s kill the Core, the seat's only Unit, which it must attack first.
    let own = json!({ "hand": [SPELL_3], "mana": 0, "field": [{ "def": CORE_IA }] });
    let mut state = table(own, json!({ "field": [VANILLA, VANILLA] }));
    let core = top_unit(&mut state, AI);
    core.granted_keywords.push(Keyword::Taunt);
    let end = act(&state, AI, ActionBody::EndTurn);
    close(term(&end, AI), aura(1.0));

    // `replied_score` puts back what `coming_mana` lost to the reply, so the term is no part of it.
    let mut asleep = end.clone();
    top_unit(&mut asleep, AI).vanilla = true;
    assert_eq!(
        coming_mana(&end, AI, &AI_EVAL),
        coming_mana(&asleep, AI, &AI_EVAL)
    );
    let hidden = IndexSet::new();
    let after = simulate_reply(&end, AI, &budget_counter(), &hidden, Prices::NONE).expect("the reply ends");
    assert!(!on_field(&after, AI, CORE_IA), "the reply kills it");
    assert_eq!(term(&after, AI), 0.0);
    let replied = reply_score(&end, AI, state.turn, &budget_counter(), &hidden, Prices::NONE);
    close(
        replied.expect("the reply is scored"),
        evaluate(&after, AI, NextSwing::Seat, &AI_EVAL) + coming_mana(&end, AI, &AI_EVAL)
            - coming_mana(&after, AI, &AI_EVAL),
    );
}

#[test]
fn r9125000_boards_without_a_price_rule_and_greedy_eval_score_as_before() {
    let hand = json!([SPELL_3, TWO_TRAP, UNIT_4]);
    let plain = table(
        json!({ "hand": hand, "field": [VANILLA] }),
        json!({ "hand": hand, "field": [VANILLA] }),
    );
    let own = json!({ "hand": [COST_INJECTION, SPELL_3] });
    let hiked = after_play(&table(own, json!({ "hand": hand })), COST_INJECTION);
    assert!(!hiked.players[HUMAN].mods.is_empty(), "the hike waits");
    for state in [&plain, &hiked] {
        for seat in [AI, HUMAN] {
            assert_eq!(score(state, seat, &AI_EVAL), score(state, seat, &OFF));
        }
    }

    const { assert!(GREEDY_EVAL.price_aura == 0.0 && GREEDY_EVAL.waiting_discount == 0.0) };
    let own = json!({ "hand": hand, "field": [CORE_IA] });
    let auras = table(own, json!({ "hand": hand, "field": [CRACKER] }));
    assert_ne!(term(&auras, AI), 0.0);
    let mut blank = auras.clone();
    for player in [AI, HUMAN] {
        top_unit(&mut blank, player).vanilla = true;
    }
    for seat in [AI, HUMAN] {
        assert_eq!(
            score(&auras, seat, &GREEDY_EVAL),
            score(&blank, seat, &GREEDY_EVAL)
        );
    }
}

/// R675, R9157000: a Glitch costs (0) whatever a rule adds, and with a card fused in it is still a Glitch.
#[test]
fn r9157000_a_glitch_with_a_card_fused_in_saves_nothing() {
    register_cards();
    let with = |def_id: &str| {
        let mut s = scenario(json!({
            "seed": "r9157000", "active": AI, "turn": 9,
            "p1": { "hand": [def_id], "mana": 5, "library": LIBRARY, "field": [CORE_IA] },
            "p2": { "hand": [], "mana": 5, "library": LIBRARY },
        }));
        let mut fused = s.fuse_in(def_id, SPELL_1);
        assert_ne!(fused.def_id, def_id);
        // Made dearer, to a cost the Aura would cut, were it any other card.
        fused.cost_mod = 3;
        s.state_mut().players[AI].hand[0] = fused.clone();
        (term(s.state(), AI), play_cost(s.state(), &fused))
    };
    assert_eq!(with(GLITCH_DEF_ID), (0.0, 0));
    let (saved, cost) = with(COIN);
    close(saved, aura(1.0));
    assert!(cost > 0, "{cost}");
}
