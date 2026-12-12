//! S+ Final Ferry, a Terminus Starship (SPEC §8.12 row T-terminus-starship-final-ferry;
//! §6.1 Dormant, Starship; R3539001, R6216004, R3539000).
//! One of the ten #6216 added, 4 mana of pieces: The Last Voyage and The Far Vagabond summon it holding
//! its loadout; its script is the shared Terminus hull (`c080_the_last_voyage::terminus_hull`).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-t-terminus-starship-final-ferry";

const ASSEMBLER: &str = "stinkyscapeplusplus-001"; // Starpiece Assembler mk3 (2)
const SPACEMINE: &str = "stinkyscape-049"; // Spacemine (2)

/// R3539001: the fixed loadout it comes holding.
pub const PIECES: &[&str] = &[ASSEMBLER, SPACEMINE];

pub fn script() -> CardScripts {
    crate::scripts::stinkyscape_plus::c080_the_last_voyage::terminus_hull()
}

#[cfg(test)]
mod tests {
    use super::{ID, PIECES};
    use crate::scripts::stinkyscape_plus::c080_the_last_voyage::assert_terminus;

    #[test]
    fn r3539001_comes_holding_its_pieces_dormant_with_no_launch_by_hand() {
        assert_terminus(ID, PIECES, false);
    }

    #[test]
    fn radiant_comes_holding_them_radiant() {
        assert_terminus(ID, PIECES, true);
    }
}
