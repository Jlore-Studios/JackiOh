//! SPEC §8.16 VG #193 Call to Chaos (Glorious Edition) (R5865100, R7758000).
//! STUB (#7758): runs no hook until slice VG-T (docs/vainglorious-set.md VG5) replaces it with its script and tests.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-193";

pub fn script() -> CardScripts {
    let base = Script::default();
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::{ID, script};

    /// R7758000: the foundation's stub holds its catalog entry and runs no hook until its slice builds it.
    #[test]
    fn r7758000_the_stub_holds_its_entry_and_runs_no_cry() {
        let scripts = script();
        assert!(scripts.base.cry.is_none() && scripts.radiant.cry.is_none());
        assert_eq!(crate::card_def(ID).id, ID);
    }
}
