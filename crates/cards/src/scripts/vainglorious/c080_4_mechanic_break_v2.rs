//! VG #80.4 Mechanic Break v2: STUB (#5865), slice VG-I.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-080-4";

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
