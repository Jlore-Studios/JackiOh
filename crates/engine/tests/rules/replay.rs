// M1's replay gate, over games from this suite's script-less fixture catalog. BUILD M5-T3's replay (a
// BROWSER's log, the real catalog and scripts) needs `jackioh-cards`, which depends on the engine: it is in
// `crates/tools/src/replay.rs`.

use std::ops::RangeInclusive;

use jackioh_engine::testkit::*;

use crate::rules::fixtures::harness::{play_random_game, setup_catalog};

fn seeds(numbers: RangeInclusive<u32>) -> Vec<String> {
    numbers.map(|i| format!("smoke-{i}")).collect()
}

/// M1 gate: folding a recorded log reaches exactly the same state.
mod replay_m1_gate {
    use super::*;

    // R389: the 60-turn cap doubles a capped game's length; most random ones hit it.
    fn folds_to_the_same_state_hash(numbers: RangeInclusive<u32>) {
        for seed in seeds(numbers) {
            let live = play_random_game(&seed, None);
            setup_catalog();
            let replayed = fold(&FoldArgs {
                seed: seed.clone(),
                decks: live.decks.clone(),
                log: live.log.clone(),
                ..Default::default()
            });

            assert_eq!(replayed.errors.len(), 0, "{seed}");
            assert_eq!(hash_state(&replayed.state), hash_state(&live.state), "{seed}");
            assert_eq!(replayed.state.result, live.state.result, "{seed}");
        }
    }

    // The 100 games, a quarter a test, so idle cores share them.
    #[test]
    fn folds_recorded_games_1_to_25_to_the_same_state_hash() {
        folds_to_the_same_state_hash(1..=25);
    }

    #[test]
    fn folds_recorded_games_26_to_50_to_the_same_state_hash() {
        folds_to_the_same_state_hash(26..=50);
    }

    #[test]
    fn folds_recorded_games_51_to_75_to_the_same_state_hash() {
        folds_to_the_same_state_hash(51..=75);
    }

    #[test]
    fn folds_recorded_games_76_to_100_to_the_same_state_hash() {
        folds_to_the_same_state_hash(76..=100);
    }

    #[test]
    fn a_different_seed_gives_a_different_hash() {
        let a = play_random_game("hash-a", None);
        let b = play_random_game("hash-b", None);
        assert_ne!(hash_state(&a.state), hash_state(&b.state));
    }
}
