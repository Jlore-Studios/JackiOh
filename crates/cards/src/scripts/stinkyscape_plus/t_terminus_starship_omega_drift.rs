//! S+ Omega Drift, a Terminus Starship (SPEC §8.12 row T-terminus-starship-omega-drift;
//! §6.1 Dormant, Starship; R3539001, R3539000, R9994000, R767000).
//! No Turning Back and The Far Vagabond summon it holding its loadout; its script is the shared Terminus hull
//! (`c080_the_last_voyage::terminus_hull`).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-t-terminus-starship-omega-drift";

const BEAM: &str = "stinkyscape-058";
const WARPFIELD: &str = "stinkyscape-106";
const ULTRALIGHT_CHASSIS: &str = "stinkyscape-048"; // Ultralight Chassis (1)

/// R3539001, R9994000: the fixed loadout it comes holding, 6 mana of pieces.
pub const PIECES: &[&str] = &[BEAM, WARPFIELD, ULTRALIGHT_CHASSIS];

/// R767000: its (5) loadout until issue #9994.
pub const PIECES_BEFORE_9994: &[&str] = &[BEAM, WARPFIELD];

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
