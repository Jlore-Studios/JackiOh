//! Jlore Jlards (§19.7, R10374000 to R10374003): `decide` in a game of the mode. The games that hold its
//! strengths apart are `jlards_gate.rs`'s.

use std::sync::OnceLock;

use jackioh_ai::*;
use jackioh_engine::jlards::deal::starting_deck;
use jackioh_engine::jlards::levels::draft_level_of;
use jackioh_engine::jlards::pool::DRAFT_POOL;
use jackioh_engine::jlards::{BoughtCard, JlardsSetup, owned_cards_of, valor_of};
use jackioh_engine::testkit::*;
use jackioh_engine::{ReplayInput, fold, seat_to_act};

use super::support::{ai_options, det, register_cards};

const COPPER: &str = "jlorejlards-001";
const SILVER: &str = "jlorejlards-002";
const GOLD: &str = "jlorejlards-003";
const TIX: &str = "jlorejlards-005";
const ROBUX: &str = "jlorejlards-006";
/// Units of (2) and (8).
const CHEAP: &str = "core-030";
const DEAR: &str = "meditative-074";
const COIN: &str = "core-t-coin";

const P1: PlayerId = PlayerId::P1;
const P2: PlayerId = PlayerId::P2;

/// A game of the mode around `setup`.
fn game(setup: Value) -> Scenario {
    register_cards();
    let mut s = scenario(setup);
    s.jlards();
    s
}

/// What `seat` does with the rest of its turn at the full budget.
fn turn_of(state: &GameState, seat: PlayerId) -> Vec<ActionBody> {
    let mut options = ai_options("jlards-turn", AI_BUDGET);
    play_ai_turn(state, seat, &mut options)
        .actions
        .into_iter()
        .map(|action| action.body)
        .collect()
}

fn bought(actions: &[ActionBody]) -> Vec<(String, bool)> {
    actions
        .iter()
        .filter_map(|action| match action {
            ActionBody::Buy { pile, radiant } => Some((pile.clone(), *radiant == Some(true))),
            _ => None,
        })
        .collect()
}

fn quick() -> JlardsPolicy {
    JlardsPolicy::parse("ai").expect("a policy")
}

/// One cheap game, which every test of played states shares.
fn played() -> &'static JlardsRecord {
    static RECORD: OnceLock<JlardsRecord> = OnceLock::new();
    RECORD.get_or_init(|| {
        register_cards();
        play_jlards("jlards-shared", &PerPlayer::new(quick(), quick()))
    })
}

/// `count` states of that game, evenly spread, each a decision.
fn states(count: usize) -> Vec<GameState> {
    let record = played();
    let mut state = begin_game(&create_game(&CreateGameOptions {
        seed: record.seed.clone(),
        jlards: Some(JlardsSetup::default()),
        ..CreateGameOptions::default()
    }))
    .state;
    let every = (record.log.len() / count).max(1);
    let mut states = Vec::new();
    for (at, action) in record.log.iter().enumerate() {
        if at % every == every / 2 {
            states.push(state.clone());
        }
        state = reduce(&state, action).state;
    }
    states
}

#[test]
fn play_jlards_on_the_dealt_piles_is_play_jlards() {
    let dealt = played();
    let policies = PerPlayer::new(quick(), quick());
    let again = play_jlards_on("jlards-shared", Some(&dealt.piles), &policies);
    assert_eq!(&again, dealt);
}

#[test]
fn r10374000_a_game_of_two_ais_ends_with_no_refusal_and_folds_from_its_log() {
    let record = played();
    assert_eq!(record.faults, Vec::<String>::new());
    assert_eq!(record.fallbacks, 0);
    assert!(record.result.is_some());
    assert!(
        !record.bought.p1.is_empty() && !record.bought.p2.is_empty(),
        "each side buys"
    );
    let folded = fold(&ReplayInput {
        seed: record.seed.clone(),
        jlards: Some(JlardsSetup::default()),
        log: record.log.clone(),
        ..ReplayInput::default()
    });
    assert_eq!(folded.errors.len(), 0);
    let folded = folded.state;
    assert_eq!(folded.result, record.result);
    assert_eq!(
        PerPlayer::new(valor_of(&folded, P1), valor_of(&folded, P2)),
        record.valor
    );
}

#[test]
fn r10634000_a_game_keeps_a_row_per_decision() {
    let record = played();
    let rows = &record.decision_rows;
    for seat in [P1, P2] {
        let own: Vec<_> = rows.iter().filter(|row| row.seat == seat).collect();
        assert_eq!(own.len(), record.decisions[seat]);
        assert_eq!(own.iter().map(|row| row.nodes).sum::<usize>(), record.nodes[seat]);
        let buys: Vec<BoughtCard> = own
            .iter()
            .filter_map(|row| match &row.action {
                Some(ActionBody::Buy { pile, radiant }) => Some(BoughtCard {
                    def_id: pile.clone(),
                    radiant: *radiant == Some(true),
                    turn: row.turn,
                }),
                _ => None,
            })
            .collect();
        assert_eq!(buys, record.bought[seat], "the rows hold {seat}'s purchases");
    }
    assert!(rows.iter().all(|row| !row.fallback && row.sim_panics == 0));
    assert!(rows.iter().any(|row| {
        row.reason == Some(DecisionReason::Search) && row.nodes > 0 && row.determinizations > 0
    }));
}

#[test]
fn r10374000_mana_with_nothing_in_hand_to_play_buys() {
    let s = game(json!({ "seed": "jlards-buy", "turn": 5, "p1": { "mana": 2 } }));
    assert_eq!(bought(&turn_of(s.state(), P1)).len(), 1, "a Buy and 2 mana");
}

#[test]
fn r10374000_a_turn_plays_its_unit_and_buys_with_the_mana_left() {
    let mut s = game(json!({ "seed": "jlards-play", "turn": 9, "p1": { "mana": 4, "hand": ["core-030"] } }));
    if let Some(jlards) = s.state_mut().jlards.as_mut() {
        jlards.piles.retain(|pile| pile.id == GOLD);
    }
    let cost = |id: &str| find_def(None, id).map_or(0, query_cost);
    assert_eq!(cost("core-030") + cost(GOLD), 4, "its mana pays for both");
    let actions = turn_of(s.state(), P1);
    let plays = actions
        .iter()
        .any(|action| matches!(action, ActionBody::Play { .. }));
    assert!(
        plays && bought(&actions) == [(GOLD.to_string(), false)],
        "{actions:?}"
    );
}

/// What Player 1 would give for a copy of `def_id`, and for a point of Attack, at `weights`.
fn priced(s: &Scenario, def_id: &str, weights: JlardsWeights) -> (f64, f64) {
    let mind = JlardsMind {
        weights,
        ..JLARDS_MIND
    };
    let prices = JlardsPrices::root(s.state(), P1, 0.0, &mind).expect("a game of the mode");
    let pile = prices
        .piles
        .iter()
        .find(|pile| pile.pile == def_id && !pile.radiant);
    (pile.expect("on offer").worth, prices.attack.p1)
}

#[test]
fn r10374000_a_card_dearer_than_its_hand_is_worth_less() {
    let mut s = game(json!({ "seed": "jlards-dear", "turn": 9, "p1": { "library": starting_deck(4) } }));
    s.stock(CHEAP, 5).stock(DEAR, 5);
    // With a spread this wide half of every card's plays are paid for, whatever it costs.
    let blind = JlardsWeights {
        mana_spread: 1e6,
        ..JLARDS_WEIGHTS
    };
    let of = |def_id: &str| priced(&s, def_id, JLARDS_WEIGHTS).0 - priced(&s, def_id, blind).0;
    let (cheap, dear) = (of(CHEAP), of(DEAR));
    assert!(
        cheap > 0.0 && dear < 0.0,
        "a cheap card moves {cheap:.2}, a dear one {dear:.2}"
    );
}

#[test]
fn r10374000_attack_is_worth_more_with_nothing_in_its_way() {
    let mut open = game(json!({ "seed": "jlards-open", "turn": 9 }));
    let guard = json!({ "def": DEAR, "lane": 1 });
    let mut held = game(json!({ "seed": "jlards-open", "turn": 9, "p2": { "field": [guard] } }));
    open.stock(CHEAP, 5);
    held.stock(CHEAP, 5);
    let attack = |s: &Scenario| priced(s, CHEAP, JLARDS_WEIGHTS).1;
    let (open, held) = (attack(&open), attack(&held));
    assert!(held > 0.0 && open > held, "{open} and {held}");
}

#[test]
fn r10379000_a_hero_at_the_modes_health_is_a_whole_one_to_the_ai() {
    let mode = game(json!({ "seed": "jlards-life" }));
    assert_eq!(starting_life(mode.state(), P1), JLARDS_HERO_HEALTH);
    assert_eq!(starting_life(scenario(json!({})).state(), P1), HERO_HEALTH);
}

#[test]
fn r10374000_early_mana_buys_income_and_late_mana_valor() {
    // The starting deck and two bought Units, which the mana is for.
    let mut library: Vec<String> = starting_deck(4);
    library.extend(["core-030", "core-030"].map(str::to_string));
    let late = |valor: i32| {
        let mut s = game(json!({
            "seed": "jlards-phase",
            "turn": match valor { 0 => 3, 1 => 49, _ => 35 },
            "p1": { "mana": 2, "library": library },
        }));
        if let Some(jlards) = s.state_mut().jlards.as_mut() {
            jlards
                .piles
                .retain(|pile| [SILVER, GOLD, TIX, ROBUX].contains(&pile.id.as_str()));
        }
        s.set_valor(P1, valor, 0);
        bought(&turn_of(s.state(), P1))
    };
    let early = late(0);
    assert!(
        matches!(early[..], [(ref id, _)] if id == SILVER || id == GOLD),
        "{early:?}"
    );
    let capped = late(1);
    assert!(
        matches!(capped[..], [(ref id, _)] if id == TIX || id == ROBUX),
        "{capped:?} with the turn limit near"
    );
    let last = late(90);
    assert!(
        matches!(last[..], [(ref id, _)] if id == TIX || id == ROBUX),
        "{last:?}"
    );
}

#[test]
fn r10374000_prophet_that_pays_for_a_card_is_spent() {
    let mut s = game(json!({ "seed": "jlards-prophet", "turn": 7, "p1": { "mana": 0 } }));
    s.set_valor(P1, 0, 30);
    let actions = turn_of(s.state(), P1);
    assert!(!bought(&actions).is_empty(), "{actions:?}");
}

#[test]
fn r10374000_no_other_game_has_a_mode_score_or_signature_part() {
    register_cards();
    let s = scenario(json!({ "seed": "jlards-duel", "p1": { "hand": ["core-008"] } }));
    assert_eq!(JlardsPrices::root(s.state(), P1, 0.0, &JLARDS_MIND), None);
}

#[test]
fn r10374001_the_opponents_hidden_cards_are_those_of_the_deck_its_purchases_show() {
    let mut worlds = 0;
    for state in &states(12) {
        for seat in PLAYER_IDS {
            let opp = seat.opponent();
            let mut deck = starting_deck(4);
            if opp == P2 {
                deck.push(COIN.to_string());
            }
            deck.extend(side_bought(state, opp));
            deck.sort();
            let public = redact(state, seat);
            let world = det(
                &public,
                seat,
                &mut create_rng(&format!("jlards-world-{worlds}"), 0),
            );
            let mut dealt: Vec<String> = owned_cards_of(&world, opp)
                .iter()
                .map(|card| card.def_id.clone())
                .collect();
            dealt.sort();
            // A card an effect made, stole or removed is the one thing the count cannot know.
            let made = owned_cards_of(state, opp).len() as i64 - deck.len() as i64;
            let missing = deck.iter().filter(|id| !take(&mut dealt, id)).count() as i64;
            assert!(
                missing <= made.abs() + unseen_leavers(state, opp),
                "{deck:?} against {dealt:?}"
            );
            worlds += 1;
        }
    }
    assert!(worlds > 0);
}

/// R10807000: the worlds the AI deals hold no card of a level above the game's, and it plays and buys at each.
#[test]
fn r10807000_the_ai_knows_the_levels_cards() {
    register_cards();
    for complexity in 1..4 {
        let seed = format!("jlards-level-{complexity}");
        let record = play_jlards_at(&seed, complexity, None, &PerPlayer::new(quick(), quick()));
        assert!(
            !record.bought[P1].is_empty() && !record.bought[P2].is_empty(),
            "level {complexity} buys"
        );
        let mut state = begin_game(&create_game(&CreateGameOptions {
            seed: seed.clone(),
            jlards: Some(JlardsSetup::at(complexity)),
            ..CreateGameOptions::default()
        }))
        .state;
        for action in &record.log[..record.log.len() / 2] {
            state = reduce(&state, action).state;
        }
        assert_eq!(
            state.jlards.as_ref().expect("a game of the mode").complexity,
            complexity
        );
        for seat in PLAYER_IDS {
            let public = redact(&state, seat);
            let world = det(&public, seat, &mut create_rng(&seed, 0));
            for card in owned_cards_of(&world, seat.opponent()) {
                let above =
                    DRAFT_POOL.contains(&card.def_id.as_str()) && draft_level_of(&card.def_id) > complexity;
                assert!(!above, "level {complexity} deals {}", card.def_id);
            }
        }
    }
}

fn side_bought(state: &GameState, player: PlayerId) -> Vec<String> {
    let side = jackioh_engine::jlards::side_of(state, player).expect("a game of the mode");
    side.bought.iter().map(|bought| bought.def_id.clone()).collect()
}

fn take(from: &mut Vec<String>, id: &str) -> bool {
    from.iter()
        .position(|other| other == id)
        .map(|at| from.remove(at))
        .is_some()
}

/// The cards of `player`'s that are exiled, or on the field or in a zone as another card.
fn unseen_leavers(state: &GameState, player: PlayerId) -> i64 {
    state.players[player].exile.len() as i64
}

#[test]
fn r10374001_two_states_that_differ_in_hidden_cards_alone_get_one_decision() {
    let mut compared = 0;
    for state in &states(8) {
        let Some(seat) = seat_to_act(state) else {
            continue;
        };
        let opp = seat.opponent();
        let mut other = state.clone();
        // The opponent's hand and library change places card for card, and the seat's own library is reversed.
        let side = &mut other.players[opp];
        for (held, stacked) in side.hand.iter_mut().zip(side.library.iter_mut()) {
            if held.known_as.is_none() && stacked.known_as.is_none() {
                std::mem::swap(&mut held.def_id, &mut stacked.def_id);
                std::mem::swap(&mut held.radiant, &mut stacked.radiant);
            }
        }
        if hash_state(&redact(state, seat)) != hash_state(&redact(&other, seat)) {
            continue;
        }
        let act = |state: &GameState| {
            decide_jlards(
                state,
                seat,
                &mut ai_options("jlards-hidden", AI_BUDGET),
                Difficulty::Easy,
            )
            .map(|decision| decision.action)
        };
        assert_eq!(act(state), act(&other));
        compared += 1;
    }
    assert!(compared > 0, "a pair to compare");
}

#[test]
fn r10374002_the_next_hands_valor_does_not_move_the_score_of_an_end_turn() {
    // Two libraries of one deck, the Tix on top of one and at the bottom of the other.
    let scored = |top: bool, action: &ActionBody| {
        let mut library = vec![COPPER; 9];
        library.insert(if top { 0 } else { 9 }, TIX);
        let s = game(json!({ "seed": "jlards-deal", "turn": 5, "p1": { "mana": 2, "library": library } }));
        let root = held_still(s.state().clone());
        let prices = Prices {
            jlards: JlardsPrices::root(&root, P1, 0.0, &JLARDS_MIND),
            ..Prices::NONE.clone()
        };
        let ended = simulate(&root, P1, action, &create_node_counter(100, None), &prices);
        let ended = ended.expect("a node to spend").expect("a legal action");
        assert_eq!(
            ended.active, P2,
            "the turn ends, R82's way after the last purchase"
        );
        evaluate_priced(&ended, P1, NextSwing::Enemy, &AI_EVAL, &prices)
    };
    let gold = ActionBody::Buy {
        pile: GOLD.to_string(),
        radiant: None,
    };
    for action in [ActionBody::EndTurn, gold] {
        let apart = scored(true, &action) - scored(false, &action);
        assert!(apart.abs() < 1e-6, "{apart} by the deal after {action:?}");
    }
}

#[test]
fn r10374003_each_strength_searches_more_and_buys_straighter_than_the_one_below() {
    let [easy, medium, hard] = [Difficulty::Easy, Difficulty::Medium, Difficulty::Hard].map(jlards_tier);
    for (below, above) in [(easy, medium), (medium, hard)] {
        assert!(below.budget.nodes < above.budget.nodes);
        assert!(below.style.temperature > above.style.temperature);
        assert!(below.style.missed_lethal_chance > above.style.missed_lethal_chance);
        assert!(below.skill < above.skill);
    }
    assert_eq!(hard.budget, AI_BUDGET);
    assert_eq!((hard.style, hard.skill), (AI_STYLE_EXACT, 1.0));
}

/// training/improve.md's Jlards screen: `JLARDS_BUY_ERROR`, times the temperature, moves Medium and not Hard or the
/// `money` opponent, and a weight is screened as `hard:name=value` against `hard`.
#[test]
fn the_jlards_screens_matchups_read_what_they_screen() {
    let temperature = |text: &str| match JlardsPolicy::parse(text).expect("a policy") {
        JlardsPolicy::Ai(tier) => tier.style.temperature,
        JlardsPolicy::Random => panic!("{text} is a strength"),
    };
    assert_eq!((temperature("hard"), temperature("money")), (0.0, 0.0));
    assert!(temperature("medium") > 0.0 && temperature("easy") > 0.0);
    let mut heavy = jlards_tier(Difficulty::Hard);
    heavy.mind.weights.valor = 60.0;
    assert_eq!(JlardsPolicy::parse("hard:valor=60"), Ok(JlardsPolicy::Ai(heavy)));
}

#[test]
fn a_hard_decision_with_the_shop_open_keeps_to_the_duels_node_budget() {
    // Nodes are the budget a decision's time follows.
    let mut asked = 0;
    for state in &states(6) {
        let Some(seat) = seat_to_act(state) else {
            continue;
        };
        let mut options = ai_options("jlards-budget", AI_BUDGET);
        let decision =
            decide_jlards(state, seat, &mut options, Difficulty::Hard).expect("the seat owes an action");
        assert!(
            decision.stats.nodes <= AI_BUDGET.nodes,
            "{} nodes",
            decision.stats.nodes
        );
        assert_eq!(decision.stats.sim_panics, 0);
        asked += 1;
    }
    assert!(asked > 0);
}

#[test]
fn a_policys_name_is_a_plan_a_strength_or_both() {
    let parsed = |text: &str| JlardsPolicy::parse(text).expect("a policy");
    let of = |mut tier: JlardsTier, plan: JlardsPlan| {
        tier.mind.plan = plan;
        JlardsPolicy::Ai(tier)
    };
    assert_eq!(parsed("random"), JlardsPolicy::Random);
    assert_eq!(parsed("hard"), of(jlards_tier(Difficulty::Hard), JlardsPlan::All));
    assert_eq!(parsed("money"), of(JLARDS_QUICK, JlardsPlan::Money));
    assert_eq!(
        parsed("no-valor@easy"),
        of(jlards_tier(Difficulty::Easy), JlardsPlan::NoValor)
    );
    let mut heavy = JLARDS_QUICK;
    heavy.mind.weights.deck = 0.9;
    assert_eq!(parsed("ai:deck=0.9"), JlardsPolicy::Ai(heavy));
    for wrong in [
        "",
        "best",
        "money@best",
        "best@hard",
        "random@hard",
        "ai:deck",
        "ai:deal=1",
        "ai:deck=x",
    ] {
        assert!(JlardsPolicy::parse(wrong).is_err(), "{wrong}");
    }
}
