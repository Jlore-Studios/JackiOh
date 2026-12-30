//! S+ Starless Hymn, a Terminus Starship (SPEC §8.12 row T-terminus-starship-starless-hymn;
//! §6.1 Dormant, Starship; R3539001, R6216004, R3539000, R9994000, R10343002, R767000).
//! One of the ten #6216 added: No Turning Back and The Far Vagabond summon it holding
//! its loadout; its script is the shared Terminus hull (`c080_the_last_voyage::terminus_hull`).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-t-terminus-starship-starless-hymn";

const TRILA: &str = "stinkyscape-108"; // Trila 3 (3)
const REPEATER: &str = "stinkyscape-059"; // Repeater mk5 (4)
const REPEATER_MK4: &str = "stinkyscape-055"; // Repeater mk4 (3)

/// R3539001, R10343002: the fixed loadout it comes holding, 7 mana of pieces.
pub const PIECES: &[&str] = &[TRILA, REPEATER];

/// R767000: its loadout until issue #9994, the one it has again.
pub const PIECES_BEFORE_9994: &[&str] = PIECES;

/// R767000: its (6) loadout until issue #10343.
pub const PIECES_BEFORE_10343: &[&str] = &[TRILA, REPEATER_MK4];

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
