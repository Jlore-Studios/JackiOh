//! SPEC §8.16 VG #206 Crackle (R7758000): STUB (#7758), slice VG-K.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-206";

pub fn script() -> CardScripts {
    let base = Script::default();
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::{ID, script};

    #[test]
    fn r7758000_the_stub_holds_its_entry_and_runs_no_cry() {
        let scripts = script();
        assert!(scripts.base.cry.is_none() && scripts.radiant.cry.is_none());
        assert_eq!(crate::card_def(ID).id, ID);
    }
}
