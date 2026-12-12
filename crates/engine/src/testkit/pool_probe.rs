//! The pool probe (#3117) finds tests that pin where a random pool's roll lands, which one more card in the
//! pool would move (R380). Under the `pool-probe` feature every pool `catalog::query` returns is rotated
//! `POOL_PROBE_SHIFT` places, as if a card had joined it; `sh scripts/pool-probe.sh` runs the suites under
//! it. The shift is thread-local and 0 without the feature, so no game, replay or hash changes. A rotation,
//! unlike an extra card, changes no definition, script or deck.
//!
//! A failed test either reads a pool's content or order under `with_pool_shift(0, …)`, or finds its roll with
//! `seed_where` or `cursor_where`. Out of reach: one-card pools, which no rotation moves, and
//! `roll_weighted`'s tables, whose fixed entries (`GRAPE_ODDS`'s five Grapes per R382, `ICE_MINER_ODDS`'s
//! resource table) simulate nothing by rotating.

use std::cell::Cell;

use crate::config::POOL_PROBE_SHIFT;
use crate::wire::CardDef;

thread_local! {
    static SHIFT: Cell<usize> = const { Cell::new(if cfg!(feature = "pool-probe") { POOL_PROBE_SHIFT } else { 0 }) };
}

/// This thread's rotation: `POOL_PROBE_SHIFT` under `pool-probe` unless scoped otherwise, else 0.
pub fn pool_shift() -> usize {
    SHIFT.with(Cell::get)
}

/// `catalog::query`'s last step: rotate left by this thread's shift.
pub(crate) fn shift_pool(pool: &mut [&'static CardDef]) {
    let by = pool_shift() % pool.len().max(1);
    pool.rotate_left(by);
}

/// Holds this thread's pool shift until dropped (a panic included), for a test that cannot run in a closure.
#[must_use = "the shift is put back when the hold is dropped"]
pub struct PoolShiftHold(usize);

impl Drop for PoolShiftHold {
    fn drop(&mut self) {
        SHIFT.with(|cell| cell.set(self.0));
    }
}

/// Rotates this thread's pools `shift` places until the hold drops.
pub fn hold_pool_shift(shift: usize) -> PoolShiftHold {
    PoolShiftHold(SHIFT.with(|cell| cell.replace(shift)))
}

/// `run` with this thread's pools rotated `shift` places, put back after (a panic included).
pub fn with_pool_shift<T>(shift: usize, run: impl FnOnce() -> T) -> T {
    let _hold = hold_pool_shift(shift);
    run()
}

/// `ThreadOverrides::install`'s half: a test's blocking job draws from the test's pools.
pub(crate) fn install_pool_shift(shift: usize) {
    SHIFT.with(|cell| cell.set(shift));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::{CatalogQueryArgs, query};
    use crate::rng::Rng;
    use crate::testkit::scenario::{catalog_override, register_catalog};
    use crate::testkit::seed_search::seed_where;
    use crate::wire::{CardDefs, CardType};

    /// The real catalog via the override (this crate cannot link `jackioh_cards`).
    fn load_catalog() {
        if catalog_override().is_none() {
            let defs: CardDefs = serde_json::from_str(include_str!("../../../cards/catalog.json"))
                .expect("crates/cards/catalog.json parses as CardDefs");
            register_catalog(defs);
        }
    }

    fn pool() -> Vec<&'static CardDef> {
        query(&CatalogQueryArgs::default())
    }

    fn ids(pool: &[&CardDef]) -> Vec<String> {
        pool.iter().map(|def| def.id.clone()).collect()
    }

    #[test]
    fn a_shifted_pool_keeps_its_cards_and_its_length() {
        load_catalog();
        let mut expected = ids(&with_pool_shift(0, pool));
        assert!(
            expected.len() > 1,
            "the catalog's default pool holds several cards"
        );
        let by = POOL_PROBE_SHIFT % expected.len();
        expected.rotate_left(by);
        assert_eq!(ids(&with_pool_shift(POOL_PROBE_SHIFT, pool)), expected);
    }

    #[test]
    fn the_shift_is_scoped_and_restored_even_after_a_panic() {
        let before = pool_shift();
        with_pool_shift(5, || {
            assert_eq!(pool_shift(), 5);
            with_pool_shift(0, || assert_eq!(pool_shift(), 0));
            assert_eq!(pool_shift(), 5);
            let panicked = std::panic::catch_unwind(|| {
                with_pool_shift(9, || {
                    assert_eq!(pool_shift(), 9);
                    panic!("a test panics inside a shifted pool");
                })
            });
            assert!(panicked.is_err());
            assert_eq!(pool_shift(), 5);
        });
        assert_eq!(pool_shift(), before);
    }

    #[test]
    fn installing_a_threads_overrides_carries_its_shift() {
        // A blocking job draws from its test's pools; both ends run here.
        let handed = with_pool_shift(3, crate::testkit::scenario::thread_overrides);
        with_pool_shift(0, || {
            assert_eq!(pool_shift(), 0);
            handed.install();
            assert_eq!(pool_shift(), 3);
        });
        assert_eq!(
            pool_shift(),
            if cfg!(feature = "pool-probe") {
                POOL_PROBE_SHIFT
            } else {
                0
            }
        );
    }

    #[test]
    fn the_default_shift_follows_the_feature() {
        let expected = if cfg!(feature = "pool-probe") {
            POOL_PROBE_SHIFT
        } else {
            0
        };
        assert_eq!(pool_shift(), expected);
    }

    /// A pinned roll is what the probe must fail; a searched one still lands.
    #[test]
    fn a_test_that_pins_where_a_pool_roll_lands_fails_under_the_probe() {
        load_catalog();
        let roll = |seed: &str, shift: usize| {
            with_pool_shift(shift, || {
                let pool = pool();
                Rng::new(seed, 0)
                    .pick(&pool)
                    .map(|def| (def.id.clone(), def.type_))
            })
            .expect("the default pool is not empty")
        };
        let (pinned, _) = roll("pool-probe-canary", 0);
        let (moved, _) = roll("pool-probe-canary", POOL_PROBE_SHIFT);
        assert_ne!(
            pinned, moved,
            "the same roll lands elsewhere once the pool is rotated"
        );

        for shift in [0, POOL_PROBE_SHIFT] {
            let seed = seed_where("pool-probe-canary", |seed| roll(seed, shift).1 == CardType::Unit);
            assert_eq!(roll(&seed, shift).1, CardType::Unit);
        }
    }
}
