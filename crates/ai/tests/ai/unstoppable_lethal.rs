//! R2660000: the ladder bots' concession check (`unstoppable_lethal`, SPEC §9.12): whether a lethal shows on
//! the opponent's board that nothing the bot does this turn stops. Both turns are played through the engine,
//! and every doubt plays on. The bot is p1; p2's board is Tempo Timmy 3/3 and Mr. Vanilla 4/4, 7 to the face.

use std::cell::Cell;

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN, register_cards};

fn board(seed: &str, active: PlayerId, p1: Value, p2: Value) -> GameState {
    register_cards();
    scenario(json!({ "seed": seed, "active": active, "p1": p1, "p2": p2 }))
        .state()
        .clone()
}

fn seven(extra: Value) -> Value {
    let mut p2 = json!({ "field": ["core-011", "core-008"] });
    if let (Some(side), Some(extra)) = (p2.as_object_mut(), extra.as_object()) {
        side.extend(extra.clone());
    }
    p2
}

const SMALL: &str = "stand-in (1) 1/1 Can't Defend";

fn facing(p1: Value, p2: Value) -> GameState {
    board("unstoppable", AI, p1, seven(p2))
}

/// R2660000: 7 to the face of a bot on 6 or 7 with nothing to play, or a card that changes no board (Core #10
/// Rapid Replenish, Combo unmet), kills it
#[test]
fn r2660000_a_board_that_kills_the_bot_whatever_it_does_is_unstoppable() {
    for p1 in [
        json!({ "health": 6 }),
        json!({ "health": 7 }),
        json!({ "health": 6, "hand": ["core-010"] }),
    ] {
        let state = facing(p1.clone(), json!({}));
        assert!(unstoppable_lethal(&state, AI, None), "{p1}");
    }
}

#[test]
fn r2660000_a_board_short_of_lethal_is_not_unstoppable() {
    let state = facing(json!({ "health": 8 }), json!({}));
    assert!(!unstoppable_lethal(&state, AI, None));
}

#[test]
fn r2660000_lethal_only_with_the_opponents_hand_is_not_unstoppable() {
    let state = facing(
        json!({ "health": 8 }),
        json!({ "hand": ["core-044", "core-035"] }),
    );
    assert!(!unstoppable_lethal(&state, AI, None));
}

/// R2660000, §4.1: a unit played in Defense Position has Taunt, which walls the face
#[test]
fn r2660000_a_unit_played_into_defense_walls_the_lethal() {
    let state = facing(json!({ "health": 6, "hand": ["core-008"] }), json!({}));
    assert!(!unstoppable_lethal(&state, AI, None));
}

/// R2660000: Core #16 Hit Job destroys the 4/4; 3 to the face leaves a bot on 6 standing
#[test]
fn r2660000_removal_in_hand_stops_the_lethal() {
    let state = facing(json!({ "health": 6, "hand": ["core-016"] }), json!({}));
    assert!(!unstoppable_lethal(&state, AI, None));
}

#[test]
fn r2660000_a_taunt_on_the_bots_board_walls_the_lethal() {
    let state = facing(json!({ "health": 6, "field": ["core-019"] }), json!({}));
    assert!(!unstoppable_lethal(&state, AI, None));
}

const PLESIOSIZE: &str = "stinkyscapeplus-100";
const WALL: &str = "stand-in (1) 1/1 Taunt";

/// R4793000: a bot on 3 with 3 mana holds Plesiosize, a 1/1 Taunt and a 1/1: Plesiosize on the Taunt (a 9/9)
/// is the one escape
#[test]
fn r4793000_plesiosize_on_the_second_hand_unit_is_an_escape_the_walk_tries() {
    let state = facing(
        json!({ "health": 3, "mana": 3, "hand": [PLESIOSIZE, WALL, SMALL] }),
        json!({}),
    );
    assert!(!unstoppable_lethal(&state, AI, None));
}

#[test]
fn r2660000_a_bot_that_wins_this_turn_is_not_doomed() {
    let state = facing(
        json!({ "health": 6, "field": ["core-008"] }),
        json!({ "health": 4 }),
    );
    assert!(!unstoppable_lethal(&state, AI, None));
}

/// R2660000: a clock that has run out stops the walk, and a stopped walk concedes nothing
#[test]
fn r2660000_a_search_the_clock_stops_proves_nothing() {
    let state = facing(json!({ "health": 6 }), json!({}));
    let stopped = || true;
    assert!(!unstoppable_lethal(&state, AI, Some(&stopped)));
    let running = || false;
    assert!(unstoppable_lethal(&state, AI, Some(&running)));
}

/// R2660000: the check walks every line where a decision's search walks a beam, so its budget is twice a
/// decision's: a doomed board whose walk spends more than `AI_BUDGET.nodes` is still proven
#[test]
fn r2660000_a_doomed_board_wider_than_one_decisions_budget_is_still_proven() {
    let state = board(
        "unstoppable",
        AI,
        json!({ "health": 6, "field": [SMALL, SMALL, SMALL, SMALL] }),
        json!({ "field": ["stand-in (1) 7/30"] }),
    );
    let polls = Cell::new(0_usize);
    let count = || {
        polls.set(polls.get() + 1);
        false
    };
    assert!(unstoppable_lethal(&state, AI, Some(&count)));
    assert!(polls.get() > AI_BUDGET.nodes, "{} nodes", polls.get());
}

#[test]
fn r2660000_off_the_bots_own_turn_nothing_is_unstoppable() {
    let state = board("unstoppable", HUMAN, json!({ "health": 6 }), seven(json!({})));
    assert!(!unstoppable_lethal(&state, AI, None));
}

/// R2660000, R185: states that differ only in p2's hand, its face-down trap and the seed redact alike and
/// give one answer
#[test]
fn r2660000_the_opponents_hidden_cards_change_nothing() {
    for health in [6, 8] {
        let a = board(
            "unstoppable-a",
            AI,
            json!({ "health": health }),
            seven(json!({
                "hand": ["core-044", "core-035"],
                "backrow": [{ "def": "core-041", "faceUp": false }],
            })),
        );
        let b = board(
            "unstoppable-b",
            AI,
            json!({ "health": health }),
            seven(json!({
                "hand": ["core-016", "core-002"],
                "backrow": [{ "def": "core-060", "faceUp": false }],
            })),
        );
        assert_ne!(hash_state(&a), hash_state(&b), "health {health}");
        assert_eq!(
            hash_state(&redact(&a, AI)),
            hash_state(&redact(&b, AI)),
            "health {health}"
        );
        let doomed = unstoppable_lethal(&a, AI, None);
        assert_eq!(unstoppable_lethal(&b, AI, None), doomed, "health {health}");
        assert_eq!(doomed, health == 6, "health {health}");
    }
}

/// R2660000: Core #23 Reoccurring Dream rolls for the Rapid Replenish beside it, and the walk sees one
/// outcome of a roll, so a line that rolls proves nothing. With nothing in hand to roll for, the bot is
/// doomed.
#[test]
fn r2660000_a_line_that_rolls_proves_nothing() {
    let rolls = facing(
        json!({ "health": 6, "hand": ["core-023", "core-010"] }),
        json!({}),
    );
    assert!(!unstoppable_lethal(&rolls, AI, None));
    let alone = facing(json!({ "health": 6, "hand": ["core-023"] }), json!({}));
    assert!(unstoppable_lethal(&alone, AI, None));
}

/// R2660000: Core #5 Stockpile draws 2 from a library whose order the bot cannot see, so a line that draws
/// proves nothing, whatever the library holds.
#[test]
fn r2660000_a_line_that_draws_proves_nothing() {
    for library in [
        json!(["core-010", "core-016", "core-010", "core-010"]),
        json!(["core-010", "core-010", "core-010", "core-010"]),
    ] {
        let state = facing(
            json!({ "health": 4, "hand": ["core-005"], "library": library }),
            json!({}),
        );
        assert!(!unstoppable_lethal(&state, AI, None), "{library}");
    }
    let bare = facing(
        json!({ "health": 4, "library": ["core-010", "core-010"] }),
        json!({}),
    );
    assert!(unstoppable_lethal(&bare, AI, None));
}

/// R2660000: Stinkyscape #53 Flak mk3's Activate deals each enemy a random 1 to 3, so p2's 7 kills a bot on 9
/// only by the roll: a line that rolls proves nothing, on 8 too. Without the Activate's 1, 7 falls short.
#[test]
fn r2660000_an_opponents_lethal_that_rolls_proves_nothing() {
    for health in [8, 9] {
        let state = facing(
            json!({ "health": health }),
            json!({ "field": ["core-011", "core-008", "stinkyscape-053"] }),
        );
        assert!(!unstoppable_lethal(&state, AI, None), "health {health}");
    }
}

/// `facing(p1, p2)` with the Marketplace open (R1853000), offering the bot `offers` at 40 Credits.
fn with_market(p1: Value, p2: Value, offers: &[&str]) -> GameState {
    let mut state = facing(p1, p2);
    state.players[AI].market_credits = Some(100);
    let offer = |def_id: &&str| MarketOffer {
        def_id: def_id.to_string(),
        radiant: None,
        base: 40,
        price: 40,
        stock: 1,
        bought: PerPlayer::new(0, 0),
        owner: Some(AI),
        fixed: None,
        buffs: None,
        upgrades: None,
        tuning: None,
        glitch: None,
    };
    state.marketplace = Some(Marketplace {
        offers: offers.iter().map(offer).collect(),
        quotes: Vec::new(),
    });
    state
}

/// R2660000, R1853000: the opponent's turn start rolls new Marketplace offers, which play no part in its
/// board; a Mr. Vanilla the bot can buy and play in Defense Position is still its way out
#[test]
fn r2660000_the_marketplace_neither_hides_nor_makes_the_lethal() {
    let open = with_market(json!({ "health": 6 }), json!({}), &[]);
    assert!(unstoppable_lethal(&open, AI, None));
    let buys_a_wall = with_market(json!({ "health": 6 }), json!({}), &["core-008"]);
    assert!(
        legal_actions(&buys_a_wall, AI).contains(&ActionBody::MarketBuy { offer: 0 }),
        "PREMISE: the bot can buy the offer"
    );
    assert!(!unstoppable_lethal(&buys_a_wall, AI, None));
}

/// R3047001: a card bought at the Marketplace costs (0), so a bot with no mana left still buys the offered
/// Mr. Vanilla and plays it in Defense Position; with nothing to buy it is doomed.
#[test]
fn r3047001_a_card_bought_costs_nothing_so_a_bot_without_mana_still_walls_the_lethal() {
    let broke = |offers: &[&str]| with_market(json!({ "health": 6, "mana": 0 }), json!({}), offers);
    let walled = broke(&["core-008"]);
    assert_eq!(walled.players[AI].mana.current, 0, "PREMISE: no mana");
    assert!(
        legal_actions(&walled, AI).contains(&ActionBody::MarketBuy { offer: 0 }),
        "PREMISE: the bot can buy the offer with Credits"
    );
    assert!(!unstoppable_lethal(&walled, AI, None));
    assert!(unstoppable_lethal(&broke(&[]), AI, None));
}

/// Classic+ #35 Rollback, a (3) Spell since #8566: return the board to how it was 1 to 3 turns ago.
const ROLLBACK: &str = "classicplus-035";

/// A board history (R419) holding neither side's field.
fn with_history_before_the_lethal(p1: Value) -> GameState {
    let mut state = facing(p1, json!({}));
    let mut before = board("unstoppable", AI, json!({}), json!({}));
    before.turn = state.turn - 1;
    subsystems::board_history::record_board_snapshot(&mut before);
    state.board_history = before.board_history;
    state
}

/// R4796000: a bot holding Rollback, with the mana, can return the board to last turn's, before p2's lethal.
/// That history is no seat's to see in full (`redact`), so a step that returns to a snapshot proves nothing;
/// a crystal short of it, the bot is doomed.
#[test]
fn r4796000_a_bot_that_can_roll_the_board_back_plays_on() {
    let state = with_history_before_the_lethal(json!({ "health": 6, "hand": [ROLLBACK], "mana": 3 }));
    let rollback = state.players[AI].hand[0].id.clone();
    let takes_the_lethal_off = legal_actions(&state, AI).into_iter().any(|action| {
        let ours = matches!(&action, ActionBody::Play { instance_id, .. } if *instance_id == rollback);
        let played = reduce_unpiloted(&state, &Action::new(action, AI, "premise"));
        ours && played.error.is_none() && active_units_of(&played.state, HUMAN).is_empty()
    });
    assert!(
        takes_the_lethal_off,
        "PREMISE: in the game, the Rollback takes p2's units off the field"
    );
    assert!(!unstoppable_lethal(&state, AI, None));
    let short = with_history_before_the_lethal(json!({ "health": 6, "hand": [ROLLBACK], "mana": 2 }));
    assert!(unstoppable_lethal(&short, AI, None));
}

/// Meditative #22 Mind Games, a (2) Spell: a secret Greed, Attack or Defend; Attack deals 8 to each enemy.
const MIND_GAMES: &str = "meditative-022";
const FORTIFY_MIND: &str = "meditative-022-1";
const MIND_GAMES_LIBRARY_BOUND: usize = 64;

/// The bot, p1 on `health`, after p2 cast Mind Games choosing `choice`, with `library` Rapid Replenishes.
fn after_mind_games(choice: &str, health: i32, library: usize) -> GameState {
    register_cards();
    let mut s = scenario(json!({
        "seed": "unstoppable",
        "active": HUMAN,
        "p1": { "library": vec!["core-010"; library] },
        "p2": { "field": ["core-011", "core-008"], "hand": [MIND_GAMES], "mana": 2 },
    }));
    for player in [AI, HUMAN] {
        s.state_mut().players[player].auto_end_turn = Some(false);
    }
    s.play(MIND_GAMES, json!({ "modes": [choice] }));
    s.end_turn();
    let mut state = s.state().clone();
    state.players[AI].hand.retain(|card| card.def_id != FORTIFY_MIND);
    state.players[AI].hero.health = health;
    state
}

fn guessed_secrets(state: &GameState) -> Vec<Option<SecretChoice>> {
    let public = redact(state, AI);
    let ground = det_ground(&public, AI);
    let mut rng = Rng::new(UNSTOPPABLE_LETHAL_SEED, 0);
    (0..UNSTOPPABLE_LETHAL_DETERMINIZATIONS)
        .map(|_| {
            let world = determinize_on(&public, AI, &mut rng, DeterminizeOptions::default(), &ground);
            world.secrets.iter().flatten().find_map(|secret| secret.choice)
        })
        .collect()
}

/// The fewest Rapid Replenishes that put each world's guess on Attack; it moves with the bot's redaction
/// (R5344009), so it is searched.
fn mind_games_library() -> usize {
    (1..=MIND_GAMES_LIBRARY_BOUND)
        .find(|library| {
            guessed_secrets(&after_mind_games("defend", 12, *library))
                == vec![Some(SecretChoice::Attack); UNSTOPPABLE_LETHAL_DETERMINIZATIONS]
        })
        .unwrap_or_else(|| {
            panic!("no library of up to {MIND_GAMES_LIBRARY_BOUND} cards puts every world's guess on Attack")
        })
}

/// R4796000: p2's Mind Games secret is Defend, so its reward heals p2 and the bot on 12 lives through the 7;
/// a world that guessed Attack would make the lethal alone. An unrevealed secret is taken out with the
/// opponent's hand, so the bot plays on; on 6 it is doomed.
#[test]
fn r4796000_an_unrevealed_secret_neither_makes_nor_hides_the_lethal() {
    let library = mind_games_library();
    let defended = after_mind_games("defend", 12, library);
    assert_eq!(defended.active, AI, "PREMISE: the bot's turn");
    assert_eq!(
        guessed_secrets(&defended),
        vec![Some(SecretChoice::Attack); UNSTOPPABLE_LETHAL_DETERMINIZATIONS],
        "PREMISE: every world guesses Attack"
    );
    assert!(!unstoppable_lethal(&defended, AI, None));
    assert!(unstoppable_lethal(
        &after_mind_games("defend", 6, library),
        AI,
        None
    ));
}

/// R2660000: a card script that panics in the check's walk plays on, and the panic reaches the tally
/// (R7672000's counting): "end turn" is walked first and is doomed, then the Coin's play panics
#[test]
fn r2660000_a_panicking_card_script_plays_on_and_is_counted_once_on_the_tally() {
    let state = facing(json!({ "health": 6, "hand": [COIN_DEF_ID] }), json!({}));
    assert!(
        unstoppable_lethal(&state, AI, None),
        "PREMISE: the Coin changes no board"
    );
    super::sim_panics::install_panicking_coin();
    let tally = create_tally_counter();
    assert!(!unstoppable_lethal_counted(&state, AI, None, &tally));
    assert_eq!((tally.sim_panics(), tally.sim_errors()), (1, 1));
    assert_eq!(
        tally.first_sim_panic().as_deref(),
        Some(super::sim_panics::COIN_PANIC)
    );
    assert!(!unstoppable_lethal(&state, AI, None));
}

const STOP_PANIC: &str = "ai-test #7919: the concession check's clock panicked";

/// R2660000: a panic outside the simulations, caught by the check itself, plays on and is counted
#[test]
fn r2660000_a_panic_outside_the_simulations_plays_on_and_is_counted_on_the_tally() {
    let state = facing(json!({ "health": 6 }), json!({}));
    assert!(unstoppable_lethal(&state, AI, None), "PREMISE: doomed");
    let panicking = || -> bool { panic!("{STOP_PANIC}") };
    let tally = create_tally_counter();
    assert!(!unstoppable_lethal_counted(&state, AI, Some(&panicking), &tally));
    assert_eq!((tally.sim_panics(), tally.sim_errors()), (1, 1));
    assert_eq!(tally.first_sim_panic().as_deref(), Some(STOP_PANIC));
    assert!(!unstoppable_lethal(&state, AI, Some(&panicking)));
}

/// R2660000: on boards where nothing panics the counted check answers as `unstoppable_lethal` and counts
/// nothing
#[test]
fn r2660000_the_counted_check_answers_as_the_check_and_counts_nothing_on_calm_boards() {
    let stop = || true;
    let doomed = || facing(json!({ "health": 6 }), json!({}));
    let cases = [
        ("doomed", doomed(), false),
        ("short", facing(json!({ "health": 8 }), json!({})), false),
        (
            "off turn",
            board("unstoppable", HUMAN, json!({ "health": 6 }), seven(json!({}))),
            false,
        ),
        ("stopped", doomed(), true),
    ];
    let mut answers = Vec::new();
    for (case, state, stopped) in &cases {
        let should_stop: Option<&dyn Fn() -> bool> = stopped.then_some(&stop);
        let tally = create_tally_counter();
        let counted = unstoppable_lethal_counted(state, AI, should_stop, &tally);
        assert_eq!(counted, unstoppable_lethal(state, AI, should_stop), "{case}");
        assert_eq!((tally.sim_panics(), tally.sim_errors()), (0, 0), "{case}");
        assert_eq!(tally.first_sim_panic(), None, "{case}");
        answers.push(counted);
    }
    assert!(answers.contains(&true) && answers.contains(&false), "{answers:?}");
}
