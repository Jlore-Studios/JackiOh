//! VG #87.1 Reforger: STUB (#5865), slice VG-H.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-087-1";

pub fn script() -> CardScripts {
    CardScripts { base: Script::default(), radiant: Script::default() }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_stub_is_a_held_vainglorious_entry() {
        assert_eq!(crate::card_def(super::ID).set, jackioh_engine::SetName::Vainglorious);
    }
}
