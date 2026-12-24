// R768 (#508): step k of a finished game shows a seat `view_for` after k accepted actions, a page or
// step costing at most REPLAY_CHECKPOINT_EVERY `reduce` calls; a rejected action is no step; another
// catalog version or final hash is refused.
//
// R767000 (#767): a game on a shipped version the build carries replays under its cards and kept
// scripts; any other version is still `earlier_patch`.

use std::panic::{AssertUnwindSafe, catch_unwind};

use jackioh_engine::config::{REPLAY_CHECKPOINT_EVERY, REPLAY_PAGE_STEPS};
use jackioh_engine::testkit::PlayerId::P1;
use jackioh_engine::testkit::*;

use crate::rules::fixtures::harness::{RandomGame, play_random_game, setup_catalog};
use crate::rules::fixtures::scripts::scripts as fixture_scripts;

/// The build's and the games' catalog version.
const BUILD: &str = "v-replay";

fn replay_input(seed: &str, decks: &(Vec<String>, Vec<String>), log: Vec<Action>) -> ReplayInput {
    ReplayInput {
        seed: seed.to_string(),
        decks: decks.clone(),
        log,
        ..Default::default()
    }
}

fn record(hash: &str) -> ReplayRecord {
    ReplayRecord {
        catalog_version: BUILD.to_string(),
        final_hash: hash.to_string(),
    }
}

fn opened(input: &ReplayInput, hash: &str) -> (usize, ReplayCheckpoints) {
    match replay_open(input, &record(hash), BUILD) {
        ReplayOpen::Ready { steps, checkpoints } => (steps, checkpoints),
        ReplayOpen::Refused { reason } => panic!("{}: the replay was refused: {reason}", input.seed),
    }
}

fn all_steps(checkpoints: &ReplayCheckpoints, seat: PlayerId) -> Vec<ReplayStep> {
    let total = checkpoints.accepted.len() + 1;
    let mut steps: Vec<ReplayStep> = Vec::new();
    while steps.len() < total {
        let page = replay_page(checkpoints, seat, steps.len(), REPLAY_PAGE_STEPS);
        assert!(
            page.reduces <= REPLAY_CHECKPOINT_EVERY,
            "a page made {} reduces",
            page.reduces
        );
        assert!(!page.steps.is_empty(), "no step at {}", steps.len());
        steps.extend(page.steps);
    }
    steps
}

/// Steps `log` from the empty-log `fold`, one accepted `reduce` at a time, showing `visit` every step's
/// state. Returns the last one's hash.
fn each_step(
    seed: &str,
    decks: &(Vec<String>, Vec<String>),
    log: &[Action],
    mut visit: impl FnMut(usize, &GameState),
) -> String {
    let mut state = fold(&replay_input(seed, decks, Vec::new())).state;
    visit(0, &state);
    for (i, action) in log.iter().enumerate() {
        let result = reduce(&state, action);
        assert!(result.error.is_none(), "{seed} step {}", i + 1);
        state = result.state;
        visit(i + 1, &state);
    }
    hash_state(&state)
}

/// The hash of one `fold` of the whole log, which refuses nothing.
fn folded_hash(seed: &str, decks: &(Vec<String>, Vec<String>), log: &[Action]) -> String {
    let folded = fold(&replay_input(seed, decks, log.to_vec()));
    assert!(folded.errors.is_empty(), "{seed}");
    hash_state(&folded.state)
}

#[test]
fn r768_every_step_is_view_for_after_its_prefix() {
    for seed in ["replay-steps-1", "replay-steps-2", "replay-steps-3"] {
        let live = play_random_game(seed, None);
        setup_catalog();
        let (steps, checkpoints) = opened(
            &replay_input(seed, &live.decks, live.log.clone()),
            &hash_state(&live.state),
        );
        assert_eq!(steps, live.log.len() + 1, "{seed}");
        assert_eq!(
            checkpoints.states.len(),
            live.log.len() / REPLAY_CHECKPOINT_EVERY + 1,
            "{seed}"
        );

        let shown = PLAYER_IDS.map(|seat| (seat, all_steps(&checkpoints, seat)));
        for (seat, seat_steps) in &shown {
            assert_eq!(seat_steps.len(), steps, "{seed} {seat}");
        }
        // One stepped state for both seats: a fold per prefix is too slow (#2090, #9062).
        let stepped = each_step(seed, &live.decks, &live.log, |k, state| {
            for (seat, seat_steps) in &shown {
                let step = &seat_steps[k];
                assert_eq!(step.step, k, "{seed} {seat}");
                assert_eq!(step.turn, state.turn, "{seed} {seat} step {k}");
                assert_eq!(step.view, view_for(state, *seat), "{seed} {seat} step {k}");
            }
        });
        assert_eq!(folded_hash(seed, &live.decks, &live.log), stepped, "{seed}");
    }
}

#[test]
fn r768_a_step_or_a_page_costs_at_most_the_checkpoint_spacing() {
    let seed = "replay-steps-4";
    let live = play_random_game(seed, None);
    setup_catalog();
    let (steps, checkpoints) = opened(
        &replay_input(seed, &live.decks, live.log.clone()),
        &hash_state(&live.state),
    );
    assert!(
        steps > 2 * REPLAY_CHECKPOINT_EVERY,
        "the game is too short to test checkpoints"
    );

    let singles = all_steps(&checkpoints, P1);
    for from in 0..steps {
        let one = replay_page(&checkpoints, P1, from, 1);
        assert_eq!(one.steps.len(), 1, "step {from}");
        assert_eq!(one.steps[0].step, from);
        assert_eq!(one.reduces, from % REPLAY_CHECKPOINT_EVERY, "step {from}");

        let page = replay_page(&checkpoints, P1, from, REPLAY_PAGE_STEPS);
        assert!(!page.steps.is_empty(), "page {from}");
        assert!(
            page.reduces <= REPLAY_CHECKPOINT_EVERY,
            "page {from}: {} reduces",
            page.reduces
        );
        assert!(page.steps.len() <= REPLAY_PAGE_STEPS, "page {from}");
        for (offset, step) in page.steps.iter().enumerate() {
            assert_eq!(step.step, from + offset, "page {from}");
            assert_eq!(
                *step,
                singles[from + offset],
                "page {from} step {}",
                from + offset
            );
        }
        if from % REPLAY_PAGE_STEPS == 0 {
            assert_eq!(
                page.steps.len(),
                REPLAY_PAGE_STEPS.min(steps - from),
                "page {from}"
            );
        }
    }

    for (from, count) in [(steps, 1), (0, 0)] {
        let page = replay_page(&checkpoints, P1, from, count);
        assert!(page.steps.is_empty(), "page {from}+{count}");
        assert_eq!(page.reduces, 0, "page {from}+{count}");
    }
    let capped = replay_page(&checkpoints, P1, 0, 3 * REPLAY_PAGE_STEPS);
    assert!(capped.steps.len() <= REPLAY_PAGE_STEPS);
}

#[test]
fn r768_a_rejected_action_is_not_a_step() {
    let seed = "replay-steps-5";
    let live = play_random_game(seed, None);
    setup_catalog();
    let hash = hash_state(&live.state);

    // The log, a refused action before each fifth entry and after the last.
    let mut state = fold(&replay_input(seed, &live.decks, Vec::new())).state;
    let mut junked: Vec<Action> = Vec::new();
    let mut junk = 0;
    for (i, action) in live.log.iter().enumerate() {
        if i % 5 == 2 {
            junked.push(refused_action(&state, i));
            junk += 1;
        }
        state = reduce(&state, action).state;
        junked.push(action.clone());
    }
    junked.push(refused_action(&state, live.log.len()));
    junk += 1;
    assert_eq!(hash_state(&state), hash, "the replayed game is the live one");

    let folded = fold(&replay_input(seed, &live.decks, junked.clone()));
    assert_eq!(folded.errors.len(), junk);

    let (steps, checkpoints) = opened(&replay_input(seed, &live.decks, junked), &hash);
    assert_eq!(steps, live.log.len() + 1);
    assert_eq!(checkpoints.accepted, live.log);

    let (clean_steps, clean) = opened(&replay_input(seed, &live.decks, live.log.clone()), &hash);
    assert_eq!(clean_steps, steps);
    for seat in PLAYER_IDS {
        assert_eq!(all_steps(&checkpoints, seat), all_steps(&clean, seat), "{seat}");
    }
}

/// An end of turn by the inactive seat, which `reduce` refuses.
fn refused_action(state: &GameState, i: usize) -> Action {
    let action = Action::new(ActionBody::EndTurn, state.active.opponent(), format!("junk-{i}"));
    assert!(reduce(state, &action).error.is_some(), "junk-{i} was accepted");
    action
}

#[test]
fn r768_another_catalog_version_or_a_wrong_hash_is_refused_with_no_steps() {
    let seed = "replay-steps-6";
    let live = play_random_game(seed, None);
    setup_catalog();
    let hash = hash_state(&live.state);
    let game = replay_input(seed, &live.decks, live.log.clone());

    let earlier = ReplayRecord {
        catalog_version: "v-earlier".to_string(),
        final_hash: hash.clone(),
    };
    let refused = |reason| ReplayOpen::Refused { reason };
    assert_eq!(
        replay_open(&game, &earlier, BUILD),
        refused(ReplayRefusal::EarlierPatch)
    );
    let earlier_and_wrong = ReplayRecord {
        final_hash: "00000000".to_string(),
        ..earlier
    };
    assert_eq!(
        replay_open(&game, &earlier_and_wrong, BUILD),
        refused(ReplayRefusal::EarlierPatch)
    );

    assert_eq!(
        replay_open(&game, &record("00000000"), BUILD),
        refused(ReplayRefusal::RulesChanged)
    );
    let short = replay_input(seed, &live.decks, live.log[..live.log.len() - 1].to_vec());
    assert_eq!(
        replay_open(&short, &record(&hash), BUILD),
        refused(ReplayRefusal::RulesChanged)
    );

    // The wire shape the client's `ReplayOpen` types.
    assert_eq!(
        serde_json::to_value(refused(ReplayRefusal::RulesChanged)).expect("serializes"),
        json!({ "kind": "refused", "reason": "rules_changed" })
    );
}

/// R767000: the shipped catalogs' version below.
const OLD: &str = "v-old";

/// R767000: the fixture catalog on `OLD` (vanilla units one attack higher on both faces, `kept` its kept
/// scripts), carried by this thread's build. Call `setup_catalog` first.
fn old_catalog(kept: IndexMap<String, CardScripts>) -> &'static ShippedCatalog {
    let mut defs = registered_catalog().clone();
    for (id, def) in defs.iter_mut() {
        if id.strip_prefix("fx-").is_some_and(|n| n.parse::<i32>().is_ok()) {
            def.base.attack = def.base.attack.map(|attack| attack + 1);
            def.radiant.attack = def.radiant.attack.map(|attack| attack + 1);
        }
    }
    register_shipped(vec![ShippedCatalog::new(OLD, defs, kept)]);
    shipped_catalog(OLD).expect("the old catalog is carried")
}

/// R767000: a game on `OLD`, whose whole log folds to it under `old`.
fn played_on_old(seed: &str, old: &'static ShippedCatalog) -> RandomGame {
    with_shipped(Some(old), || {
        let live = play_random_game(seed, None);
        let folded = folded_hash(seed, &live.decks, &live.log);
        assert_eq!(folded, hash_state(&live.state), "{seed}");
        live
    })
}

/// R767000: both seats' view at every step of a game on `OLD`, stepped under `old`.
fn views_on_old(seed: &str, live: &RandomGame, old: &'static ShippedCatalog) -> Vec<[PlayerView; 2]> {
    with_shipped(Some(old), || {
        let mut views = Vec::new();
        let stepped = each_step(seed, &live.decks, &live.log, |_, state| {
            views.push(PLAYER_IDS.map(|seat| view_for(state, seat)));
        });
        assert_eq!(stepped, hash_state(&live.state), "{seed}");
        views
    })
}

fn on_old(hash: &str) -> ReplayRecord {
    ReplayRecord {
        catalog_version: OLD.to_string(),
        final_hash: hash.to_string(),
    }
}

fn assert_replays_under_old(seed: &str, old: &'static ShippedCatalog) {
    let live = played_on_old(seed, old);
    let views = views_on_old(seed, &live, old);
    let hash = hash_state(&live.state);
    let game = replay_input(seed, &live.decks, live.log.clone());
    let ReplayOpen::Ready { steps, checkpoints } = replay_open(&game, &on_old(&hash), BUILD) else {
        panic!("{seed}: a game on a carried version was refused");
    };
    assert_eq!(steps, live.log.len() + 1, "{seed}");
    assert_eq!(checkpoints.catalog_version.as_deref(), Some(OLD), "{seed}");
    for (at, seat) in PLAYER_IDS.into_iter().enumerate() {
        let shown = all_steps(&checkpoints, seat);
        assert_eq!(shown.len(), views.len(), "{seed} {seat}");
        for (k, step) in shown.iter().enumerate() {
            assert_eq!(step.step, k, "{seed} {seat}");
            assert_eq!(step.view, views[k][at], "{seed} {seat} step {k}");
        }
    }
    assert_ne!(
        hash_state(&fold(&game).state),
        hash,
        "{seed}: the build's catalog plays the game the same way, so the test proves nothing"
    );
    assert_eq!(catalog_version(), "test", "the fold put the catalog back");
}

#[test]
fn r767000_a_game_on_a_shipped_version_replays_step_for_step_under_its_cards() {
    setup_catalog();
    let old = old_catalog(IndexMap::new());
    assert_eq!(old.version(), OLD);
    assert_replays_under_old("replay-versions-1", old);
    clear_overrides();
}

#[test]
fn r767000_a_shipped_versions_kept_script_runs_in_its_fold() {
    setup_catalog();
    // On `OLD`, Fixture Unit 1 drew two when played (`<id>@<version>`, R388); the build has no script.
    let stockpile = fixture_scripts()["fx-stockpile"].clone();
    assert!(stockpile.base.cry.is_some());
    assert!(registered_scripts().get("fx-1").is_none());
    let old = old_catalog(IndexMap::from([("fx-1".to_string(), stockpile)]));
    with_shipped(Some(old), || {
        assert!(scripts::registered_entry("fx-1").is_some_and(|entry| entry.base.cry.is_some()));
    });
    assert!(scripts::registered_entry("fx-1").is_none());
    assert_replays_under_old("replay-versions-2", old);
    clear_overrides();
}

#[test]
fn r767000_an_uncarried_version_is_earlier_patch_and_a_missed_hash_rules_changed() {
    setup_catalog();
    let old = old_catalog(IndexMap::new());
    let refused = |reason| ReplayOpen::Refused { reason };
    let live = played_on_old("replay-versions-3", old);
    let hash = hash_state(&live.state);
    let game = replay_input("replay-versions-3", &live.decks, live.log.clone());

    assert_eq!(
        catalog_for(OLD, BUILD).map(|found| found.map(ShippedCatalog::version)),
        Ok(Some(OLD))
    );
    assert_eq!(catalog_for(BUILD, BUILD).map(|found| found.is_none()), Ok(true));
    assert_eq!(
        catalog_for("v-gone", BUILD).err(),
        Some(ReplayRefusal::EarlierPatch)
    );
    let gone = ReplayRecord {
        catalog_version: "v-gone".to_string(),
        final_hash: hash.clone(),
    };
    assert_eq!(
        replay_open(&game, &gone, BUILD),
        refused(ReplayRefusal::EarlierPatch)
    );
    assert_eq!(
        replay_open(&game, &on_old("00000000"), BUILD),
        refused(ReplayRefusal::RulesChanged)
    );
    // The `OLD` game recorded as the build's misses its hash under the build's cards.
    assert_eq!(
        replay_open(&game, &record(&hash), BUILD),
        refused(ReplayRefusal::RulesChanged)
    );
    clear_overrides();
}

#[test]
fn r767000_a_page_of_checkpoints_on_an_uncarried_version_has_no_step() {
    setup_catalog();
    let old = old_catalog(IndexMap::new());
    let live = played_on_old("replay-versions-4", old);
    let game = replay_input("replay-versions-4", &live.decks, live.log.clone());
    let ReplayOpen::Ready { mut checkpoints, .. } =
        replay_open(&game, &on_old(&hash_state(&live.state)), BUILD)
    else {
        panic!("a game on a carried version was refused");
    };
    assert!(
        !replay_page(&checkpoints, P1, 1, REPLAY_PAGE_STEPS)
            .steps
            .is_empty()
    );
    checkpoints.catalog_version = Some("v-gone".to_string());
    let page = replay_page(&checkpoints, P1, 1, REPLAY_PAGE_STEPS);
    assert!(page.steps.is_empty());
    assert_eq!(page.reduces, 0);
    clear_overrides();
}

#[test]
fn r767000_with_shipped_puts_the_catalog_back_after_a_panic() {
    setup_catalog();
    let old = old_catalog(IndexMap::new());
    assert_eq!(catalog_version(), "test");
    let panicked = catch_unwind(AssertUnwindSafe(|| {
        with_shipped(Some(old), || {
            assert_eq!(catalog_version(), OLD);
            // A nested build's-catalog call restores `OLD` after it.
            with_shipped(None, || assert_eq!(catalog_version(), "test"));
            assert_eq!(catalog_version(), OLD);
            panic!("a fold that panics");
        })
    }));
    assert!(panicked.is_err());
    assert_eq!(catalog_version(), "test");
    assert_eq!(find_def(None, "fx-1").and_then(|def| def.base.attack), Some(2));
    clear_overrides();
}
