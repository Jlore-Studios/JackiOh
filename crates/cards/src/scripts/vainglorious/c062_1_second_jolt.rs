//! VG #62.1 Second Jolt: STUB (#5865), slice VG-G.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-062-1";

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
