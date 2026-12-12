//! S+ Farthest Shore, a Terminus Starship (SPEC §8.12 row T-terminus-starship-farthest-shore;
//! §6.1 Dormant, Starship; R3539001, R3539000, R767000).
//! The Last Voyage and The Far Vagabond summon it holding its loadout; its script is the shared Terminus hull
//! (`c080_the_last_voyage::terminus_hull`).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-t-terminus-starship-farthest-shore";

const REPEATER: &str = "stinkyscape-059";
const CAPACITOR: &str = "stinkyscape-133";
const CAPSULE: &str = "stinkyscape-043";

/// R3539001: the fixed loadout it comes holding (through v0.6.4c: `c080_the_last_voyage::TERMINUS_STARSHIPS_V0_6_4C`'s).
pub const PIECES: &[&str] = &[REPEATER, CAPACITOR, CAPSULE];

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
