//! R1714000: the concealed copy dry runs (R222) and autopilot tries (R1183003) play on holds nothing its
//! viewer may not read; states differing only there give one copy and score.

use jackioh_engine::effects::{answered_correctly, choose_answer, damage, guess_secret};
use jackioh_engine::subsystems::autopilot;
use jackioh_engine::subsystems::board_history::record_board_snapshot;
use jackioh_engine::subsystems::scorer::{
    HIDDEN_CARD_DEF_ID, HIDDEN_TRAP_DEF_ID, ScorerOptions, concealed_copy, dry_run_base, rank,
};
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

use crate::rules::fixtures::catalog::{spell_def, unit_def};
use crate::rules::fixtures::harness::run_effect;
use crate::rules::fixtures::outside_data::register_outside_data;

const SNARE: &str = "cc-snare";
const OTHER_SNARE: &str = "cc-other-snare";
const QUIZ: &str = "cc-quiz";
/// A vanilla Unit in both seats' hands and libraries.
const FILLER: &str = "fx-10";
const OWN_BOARD: &str = "fx-3";
const ANSWERED: &str = "answered";
const PRIZE: i32 = 3;
/// C #88 Siphon Squad, which reveals itself (R686).
const SIPHON: &str = "classic-088";
/// Ground Truth's stand-in (R4592003).
const GROUND_TRUTH: &str = "cc-ground-truth";

fn register() {
    register_outside_data();
    let mut catalog = registered_catalog().clone();
    for def in [
        spell_def(
            17140,
            json!({ "id": SNARE, "name": "Snare (fixture)", "type": "Trap" }),
        ),
        spell_def(
            17141,
            json!({ "id": OTHER_SNARE, "name": "Other Snare (fixture)", "type": "Trap" }),
        ),
        spell_def(17142, json!({ "id": QUIZ, "name": "Quiz (fixture)" })),
    ] {
        catalog.insert(def.id.clone(), def);
    }
    register_catalog(catalog);
    let script = Script {
        cry: Some(hook(|_ctx| {
            vec![choose_answer(json_as(json!({
                "step": ANSWERED,
                "statement": "2 + 2 = ?",
                "options": ["3", "5", "4", "22"],
                "correct": 2,
                "shuffle": false,
            })))]
        })),
        resume: IndexMap::from([(
            ANSWERED,
            hook(|ctx| {
                if answered_correctly(ctx) {
                    vec![damage(json_as(
                        json!({ "to": { "of": "enemyHero" }, "amount": PRIZE }),
                    ))]
                } else {
                    vec![]
                }
            }),
        )]),
        ..Script::default()
    };
    let mut scripts = registered_scripts().clone();
    scripts.insert(
        QUIZ.to_string(),
        CardScripts {
            base: script.clone(),
            radiant: script,
        },
    );
    register_scripts(scripts);
}

/// p2's face-down `trap` in lane 1 with two Plague Counters, the board in history (R419).
fn board(trap: &str) -> GameState {
    register();
    let s = scenario(json!({
        "seed": "r1714000-board",
        "p1": { "hand": [FILLER], "library": [FILLER, FILLER] },
        "p2": {
            "hand": [FILLER],
            "backrow": [{ "def": trap, "lane": 1, "counters": { "plague": 2 } }],
            "library": [FILLER],
        },
    }));
    let mut state = s.state().clone();
    record_board_snapshot(&mut state);
    state
}

fn entry(def_id: &str) -> LastBoardEntry {
    LastBoardEntry {
        def_id: def_id.to_string(),
        radiant: false,
    }
}

/// Writes every record a viewer may not read into `state` (p2's secret holds `choice`).
fn hide_records(state: &mut GameState, deck: &str, their_board: &str, choice: SecretChoice) {
    state.opening = Some(OpeningRecord {
        decks: (vec![deck.to_string()], vec![deck.to_string()]),
        dealt: None,
        deck_marks: None,
        jlards: None,
    });
    state.glitch_boards = Some(PerPlayerOpt {
        p1: Some(vec![entry(their_board)]),
        p2: Some(vec![entry(their_board)]),
    });
    state.last_boards = Some(PerPlayerOpt {
        p1: Some(vec![entry(OWN_BOARD)]),
        p2: Some(vec![entry(their_board)]),
    });
    state.secrets = Some(vec![
        SecretRecord {
            id: "secret-theirs".to_string(),
            owner: P2,
            choice: Some(choice),
            revealed: None,
        },
        SecretRecord {
            id: "secret-revealed".to_string(),
            owner: P2,
            choice: Some(SecretChoice::Greed),
            revealed: Some(true),
        },
        SecretRecord {
            id: "secret-mine".to_string(),
            owner: P1,
            choice: Some(SecretChoice::Defend),
            revealed: None,
        },
    ]);
}

fn choice_of(state: &GameState, id: &str) -> Option<SecretChoice> {
    secret_of(state, id).expect("the secret is filed").choice
}

fn run(state: &mut GameState, player: PlayerId, effect: Effect) -> Vec<GameEvent> {
    run_effect(state, effect, player)
}

mod r1714000_a_dry_runs_concealed_copy {
    use super::*;

    #[test]
    fn r1714000_the_copy_keeps_no_record_its_viewer_may_not_read() {
        let mut state = board(SNARE);
        hide_records(&mut state, "fx-1", "fx-4", SecretChoice::Attack);
        {
            let card = &mut state.players[P2].hand[0];
            card.created = Some(true);
            card.chinese = Some(true);
            card.return_to_hand_at_end_of_turn = Some(true);
            card.counters.grade = Some(2);
            card.x = Some(3);
        }

        let copy = concealed_copy(&state, P1);
        assert_eq!(copy.opening, None);
        assert_eq!(copy.glitch_boards, None);
        assert_eq!(
            copy.last_boards,
            Some(PerPlayerOpt {
                p1: Some(vec![entry(OWN_BOARD)]),
                p2: None,
            })
        );
        assert_eq!(choice_of(&copy, "secret-theirs"), None);
        assert_eq!(choice_of(&copy, "secret-revealed"), Some(SecretChoice::Greed));
        assert_eq!(choice_of(&copy, "secret-mine"), Some(SecretChoice::Defend));

        let hidden = &copy.players[P2].hand[0];
        assert_eq!(hidden.def_id, HIDDEN_CARD_DEF_ID);
        assert_eq!(hidden.created, None);
        assert_eq!(hidden.chinese, None);
        assert_eq!(hidden.x, None);
        assert_eq!(hidden.return_to_hand_at_end_of_turn, None);
        assert_eq!(hidden.counters, Counters::default());

        // R471: a face-down card's Plague Counters are public: its stand-in keeps them.
        let trap = copy.players[P2].backrow[0]
            .as_ref()
            .expect("the trap is in lane 1");
        assert_eq!(trap.def_id, HIDDEN_TRAP_DEF_ID);
        assert_eq!(trap.counters.plague, Some(2));
        // R419: Rollback's field snapshot shows the same stand-in.
        let snapshot = copy.board_history.as_ref().and_then(|history| history.last());
        let held = snapshot.expect("the history holds a snapshot").sides[P2].backrow[0]
            .as_ref()
            .expect("the snapshot holds the trap");
        assert_eq!(held.def_id, HIDDEN_TRAP_DEF_ID);
        assert_eq!(held.counters.plague, Some(2));
        let real = state.board_history.as_ref().and_then(|history| history.last());
        let real = real.expect("the history holds a snapshot").sides[P2].backrow[0]
            .as_ref()
            .expect("the snapshot holds the trap");
        assert_eq!(real.def_id, SNARE);

        // The other seat reads its own secret and board.
        let theirs = concealed_copy(&state, P2);
        assert_eq!(choice_of(&theirs, "secret-theirs"), Some(SecretChoice::Attack));
        assert_eq!(choice_of(&theirs, "secret-mine"), None);
        assert_eq!(
            theirs.last_boards,
            Some(PerPlayerOpt {
                p1: None,
                p2: Some(vec![entry("fx-4")]),
            })
        );
    }

    #[test]
    fn r1714000_states_differing_only_in_what_p1_may_not_read_conceal_and_score_alike() {
        let mut a = board(SNARE);
        hide_records(&mut a, "fx-1", "fx-4", SecretChoice::Attack);
        let mut b = board(OTHER_SNARE);
        hide_records(&mut b, "fx-2", "fx-5", SecretChoice::Defend);
        {
            let card = &mut b.players[P2].hand[0];
            card.def_id = "fx-11".to_string();
            card.created = Some(true);
            card.chinese = Some(true);
            card.counters.grade = Some(2);
        }
        assert_ne!(a, b);

        assert_eq!(concealed_copy(&a, P1), concealed_copy(&b, P1));
        let base = dry_run_base(&a, P1).expect("p1 may play now");
        assert_eq!(Some(base), dry_run_base(&b, P1));
        let options = ScorerOptions::default();
        assert_eq!(rank(&a, P1, &options), rank(&b, P1, &options));
    }

    #[test]
    fn r1714000_r865_a_guess_tried_on_the_copy_judges_nothing() {
        let mut state = board(SNARE);
        hide_records(&mut state, "fx-1", "fx-4", SecretChoice::Attack);
        let guess = || guess_secret(json_as(json!({ "secretId": "secret-theirs", "guess": "defend" })));

        let mut copy = concealed_copy(&state, P1);
        assert_eq!(run(&mut copy, P1, guess()), vec![]);
        assert_eq!(
            secret_of(&copy, "secret-theirs").map(|secret| secret.revealed),
            Some(None)
        );

        let events = run(&mut state, P1, guess());
        assert!(events.iter().any(|event| matches!(
            event,
            GameEvent::Predicted {
                outcome: PredictOutcome::Won,
                ..
            }
        )));
    }

    #[test]
    fn r1714000_r1183003_an_answer_trial_is_judged_by_no_key() {
        register();
        let mut s = scenario(json!({
            "seed": "r1714000-quiz",
            "p1": { "hand": [QUIZ], "library": [FILLER, FILLER], "mana": 4 },
            "p2": { "hand": [FILLER], "library": [FILLER] },
        }));
        s.play(QUIZ, json!({}));
        let state = s.state().clone();

        let real = state.pending.as_ref().expect("the problem is open");
        assert_eq!(real.resume.data.get(ANSWER_KEY), Some(&json!("C")));
        let copy = concealed_copy(&state, P1);
        let held = copy.pending.as_ref().expect("the copy holds the problem too");
        assert_eq!(held.resume.data.get(ANSWER_KEY), None);
        assert_eq!(held.options, real.options);
        assert_eq!(held.resume.step, real.resume.step);
        assert_eq!(held.resume.hook, real.resume.hook);

        // No answer is judged right on the copy: none outranks the first.
        let first = legal_actions(&state, P1)
            .into_iter()
            .find(|action| action.action_type() == ActionType::Answer)
            .expect("an answer is listed");
        assert_eq!(autopilot::choose(&state, P1), Some(first.clone()));
        // Nor does the real key move the choice.
        let mut other = state.clone();
        other
            .pending
            .as_mut()
            .expect("the problem is open")
            .resume
            .data
            .insert(ANSWER_KEY.to_string(), json!("D"));
        assert_eq!(autopilot::choose(&other, P1), Some(first));

        s.answer(json!("C"));
        s.expect_health("p2", HERO_HEALTH - PRIZE);
    }
}

fn register_revealing() {
    clear_overrides();
    jackioh_cards::register_all();
    let siphon = registered_catalog()
        .get(SIPHON)
        .cloned()
        .expect("Siphon Squad is in the catalog");
    let siphon_scripts = registered_scripts()
        .get(SIPHON)
        .cloned()
        .expect("Siphon Squad has a script");
    register();
    let mut catalog = registered_catalog().clone();
    catalog.insert(SIPHON.to_string(), siphon);
    catalog.insert(
        GROUND_TRUTH.to_string(),
        unit_def(
            17143,
            json!({ "id": GROUND_TRUTH, "name": "Ground Truth (fixture)", "attack": 1, "health": 1 }),
        ),
    );
    register_catalog(catalog);
    let reveals = Script {
        static_flags: Some(StaticFlags {
            reveals_opponents_hand: Some(true),
            ..StaticFlags::default()
        }),
        ..Script::default()
    };
    let mut scripts = registered_scripts().clone();
    scripts.insert(SIPHON.to_string(), siphon_scripts);
    scripts.insert(
        GROUND_TRUTH.to_string(),
        CardScripts {
            base: reveals.clone(),
            radiant: reveals,
        },
    );
    register_scripts(scripts);
}

/// p2's Siphon Squad in lane 1 (`revealed` or not), a face-down Snare each in lane 2, Ground Truth if asked.
fn revealing_board(revealed: bool, ground_truth: bool) -> GameState {
    register_revealing();
    let mut p1_field = vec![json!(FILLER)];
    if ground_truth {
        p1_field.push(json!(GROUND_TRUTH));
    }
    let snare = json!({ "def": SNARE, "lane": 2, "counters": { "plague": 2 } });
    let s = scenario(json!({
        "seed": "r686-revealing-board",
        "p1": { "hand": [FILLER], "field": p1_field, "backrow": [snare], "library": [FILLER] },
        "p2": {
            "hand": [FILLER, OWN_BOARD],
            "field": [FILLER],
            "backrow": [{ "def": SIPHON, "lane": 1 }, snare],
            "library": [FILLER],
        },
    }));
    let mut state = s.state().clone();
    set_revealed(&mut state, P2, 1, revealed);
    state
}

/// R686: reveals `player`'s `lane` backrow card, or stops.
fn set_revealed(state: &mut GameState, player: PlayerId, lane: usize, revealed: bool) {
    let card = state.players[player].backrow[lane - 1]
        .as_mut()
        .expect("a backrow card in that lane");
    card.revealed = revealed.then_some(true);
}

fn backrow_def(state: &GameState, player: PlayerId, lane: usize) -> String {
    state.players[player].backrow[lane - 1]
        .as_ref()
        .expect("a backrow card in that lane")
        .def_id
        .clone()
}

fn hand_defs(state: &GameState, player: PlayerId) -> Vec<String> {
    state.players[player]
        .hand
        .iter()
        .map(|card| card.def_id.clone())
        .collect()
}

mod r686_r4592003_what_the_view_shows_the_copy_keeps {
    use super::*;

    #[test]
    fn r686_a_revealed_trap_keeps_its_face_on_the_concealed_copy() {
        for revealed in [false, true] {
            let state = revealing_board(revealed, false);
            let copy = concealed_copy(&state, P1);
            let expected = if revealed { SIPHON } else { HIDDEN_TRAP_DEF_ID };
            assert_eq!(backrow_def(&copy, P2, 1), expected, "revealed: {revealed}");
            // R1149000: the mark its aura reads goes with it.
            let squad = copy.players[P2].backrow[0]
                .as_ref()
                .expect("the Squad is in lane 1");
            assert_eq!(squad.revealed, revealed.then_some(true));
            // p2's Snare stays hidden; p1's own keeps its face.
            assert_eq!(backrow_def(&copy, P2, 2), HIDDEN_TRAP_DEF_ID);
            assert_eq!(backrow_def(&copy, P1, 2), SNARE);
            assert_eq!(backrow_def(&concealed_copy(&state, P2), P2, 1), SIPHON);
        }
    }

    #[test]
    fn r4592003_ground_truth_keeps_the_opponents_hand_on_the_concealed_copy() {
        for ground_truth in [false, true] {
            let state = revealing_board(false, ground_truth);
            let copy = concealed_copy(&state, P1);
            if ground_truth {
                assert_eq!(hand_defs(&copy, P2), hand_defs(&state, P2));
            } else {
                assert_eq!(hand_defs(&copy, P2), vec![HIDDEN_CARD_DEF_ID; 2]);
            }
            // SURFACE §6.5: stand-ins always defined.
            assert!(copy.transient_defs.contains_key(HIDDEN_CARD_DEF_ID));
            assert!(copy.transient_defs.contains_key(HIDDEN_TRAP_DEF_ID));
            // No Ground Truth for p2: p1's hand stays hidden.
            assert_eq!(
                hand_defs(&concealed_copy(&state, P2), P1),
                vec![HIDDEN_CARD_DEF_ID],
                "ground truth: {ground_truth}"
            );
        }
    }

    #[test]
    fn r686_r1714000_a_rollback_snapshots_revealed_trap_keeps_its_face() {
        let mut state = revealing_board(true, false);
        record_board_snapshot(&mut state);
        // Each snapshot card is judged by its own mark.
        set_revealed(&mut state, P2, 1, false);

        let copy = concealed_copy(&state, P1);
        let snapshot = copy.board_history.as_ref().and_then(|history| history.last());
        let side = &snapshot.expect("the history holds a snapshot").sides[P2];
        let held = |lane: usize| {
            side.backrow[lane - 1]
                .as_ref()
                .expect("the snapshot holds the card")
        };
        assert_eq!(held(1).def_id, SIPHON);
        assert_eq!(held(2).def_id, HIDDEN_TRAP_DEF_ID);
        // R471: the stand-in keeps the public Plague Counters.
        assert_eq!(held(2).counters.plague, Some(2));
        assert_eq!(backrow_def(&copy, P2, 1), HIDDEN_TRAP_DEF_ID);
    }

    /// #7231 step 4: the copy blanks exactly what the hidden set hides.
    #[test]
    fn r1714000_the_copy_blanks_exactly_what_the_testkits_hidden_set_hides() {
        let mut states: Vec<(String, GameState)> = Vec::new();
        for revealed in [false, true] {
            for ground_truth in [false, true] {
                states.push((
                    format!("revealed {revealed}, ground truth {ground_truth}"),
                    revealing_board(revealed, ground_truth),
                ));
            }
        }
        // R419: revealed and hidden Trap snapshots.
        let mut snapshot = revealing_board(true, false);
        record_board_snapshot(&mut snapshot);
        set_revealed(&mut snapshot, P2, 1, false);
        states.push(("a snapshot".to_string(), snapshot));
        // B5 E21: p2's lane-3 pile, hidden atop revealed, and its snapshot.
        register_revealing();
        let s = scenario(json!({
            "seed": "r686-pile",
            "p1": { "hand": [FILLER], "field": [FILLER], "library": [FILLER] },
            "p2": {
                "hand": [FILLER],
                "backrow": [{ "def": SIPHON, "lane": 1 }, { "def": SNARE, "lane": 3 }, { "def": OTHER_SNARE, "stack": true }],
                "library": [FILLER],
            },
        }));
        let mut pile = s.state().clone();
        let beneath = pile.players[P2]
            .backrow_piles
            .iter_mut()
            .flatten()
            .flatten()
            .find(|card| card.def_id == SNARE)
            .expect("the Snare is beneath the Other Snare");
        beneath.revealed = Some(true);
        record_board_snapshot(&mut pile);
        assert_eq!(backrow_def(&concealed_copy(&pile, P1), P2, 3), HIDDEN_TRAP_DEF_ID);
        states.push(("a pile".to_string(), pile));

        for (name, state) in &states {
            for viewer in [P1, P2] {
                assert_eq!(
                    concealed_copy_findings(state, viewer),
                    Vec::<String>::new(),
                    "{name}, viewer {viewer}"
                );
            }
        }
    }
}

mod r7599000_a_seen_card_on_the_concealed_copy {
    use super::*;

    #[test]
    fn r7599000_the_concealed_copy_keeps_the_seen_cards_and_blanks_the_rest() {
        let mut state = revealing_board(false, false);
        let seen = state.players[P2].hand[1].id.clone();
        state.players[P2].revealed_hand_cards = Some(vec![seen.clone()]);
        let copy = concealed_copy(&state, P1);
        assert_eq!(
            hand_defs(&copy, P2),
            vec![HIDDEN_CARD_DEF_ID.to_string(), OWN_BOARD.to_string()],
            "the seen card keeps its face at its place"
        );
        assert_eq!(copy.players[P2].hand[1].id, seen);
        // p2's own copy forgets which of its cards p1 saw.
        assert_eq!(concealed_copy(&state, P2).players[P2].revealed_hand_cards, None);
        for viewer in [P1, P2] {
            assert_eq!(
                concealed_copy_findings(&state, viewer),
                Vec::<String>::new(),
                "viewer {viewer}"
            );
        }
    }
}
