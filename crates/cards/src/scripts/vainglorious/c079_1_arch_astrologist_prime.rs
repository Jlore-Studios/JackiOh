//! VG #79.1 Arch Astrologist Prime: STUB (#5865), slice VG-D.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-079-1";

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
