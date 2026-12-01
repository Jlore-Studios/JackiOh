//! R3563000 (Stinkyscape+ E9): the testkit's one-call switch for `UNIQUE_RANDOM_DRAWS`, on since #3573. Not
//! handed to other threads: no test draws uniquely there.

use std::cell::Cell;

thread_local! {
    static UNIQUE: Cell<Option<bool>> = const { Cell::new(None) };
}

/// R3563000: this thread's override, if any.
pub fn unique_draws_override() -> Option<bool> {
    UNIQUE.with(Cell::get)
}

/// R3563000: `run` with unique draws `on` or off, then put back (a panic included).
pub fn with_unique_draws<T>(on: bool, run: impl FnOnce() -> T) -> T {
    struct Restore(Option<bool>);
    impl Drop for Restore {
        fn drop(&mut self) {
            UNIQUE.with(|cell| cell.set(self.0));
        }
    }
    let _restore = Restore(UNIQUE.with(|cell| cell.replace(Some(on))));
    run()
}
