//! S+ Omega Drift, a Terminus Starship (SPEC §8.12 row T-terminus-starship-omega-drift;
//! §6.1 Dormant, Starship; R3539001, R3539000, R767000).
//! The Last Voyage and The Far Vagabond summon it holding its loadout; its script is the shared Terminus hull
//! (`c080_the_last_voyage::terminus_hull`).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-t-terminus-starship-omega-drift";

const BEAM: &str = "stinkyscape-058";
const WARPFIELD: &str = "stinkyscape-106";

/// R3539001: the fixed loadout it comes holding (through v0.6.4c: `c080_the_last_voyage::TERMINUS_STARSHIPS_V0_6_4C`'s).
pub const PIECES: &[&str] = &[BEAM, WARPFIELD];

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
