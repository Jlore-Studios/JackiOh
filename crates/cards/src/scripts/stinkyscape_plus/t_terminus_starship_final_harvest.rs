//! S+ Final Harvest, a Terminus Starship (SPEC §8.12 row T-terminus-starship-final-harvest;
//! §6.1 Dormant, Starship; R3539001, R6216004, R3539000, R9994000, R767000).
//! One of the ten #6216 added, 7 mana of pieces: No Turning Back and The Far Vagabond summon it holding
//! its loadout; its script is the shared Terminus hull (`c080_the_last_voyage::terminus_hull`).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-t-terminus-starship-final-harvest";

const ICE_MINER: &str = "stinkyscapeplusplus-017"; // Ice Miner mk4 (3)
const CANNON: &str = "stinkyscape-060"; // Cannon mk5 (4)
const CANNON_MK4: &str = "stinkyscape-056"; // Cannon mk4 (3)

/// R3539001, R9994000: the fixed loadout it comes holding, 6 mana of pieces.
pub const PIECES: &[&str] = &[ICE_MINER, CANNON_MK4];

/// R767000: its (7) loadout until issue #9994.
pub const PIECES_BEFORE_9994: &[&str] = &[ICE_MINER, CANNON];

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
