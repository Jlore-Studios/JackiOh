//! S+ Heat Death Pilgrim, a Terminus Starship (SPEC §8.12 row T-terminus-starship-heat-death-pilgrim;
//! §6.1 Dormant, Starship; R3539001, R3539000, R767000).
//! The Last Voyage and The Far Vagabond summon it holding its loadout; its script is the shared Terminus hull
//! (`c080_the_last_voyage::terminus_hull`).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-t-terminus-starship-heat-death-pilgrim";

const TRILA: &str = "stinkyscape-108";
const RR_5000: &str = "stinkyscape-107";
const VAMP: &str = "stinkyscape-122";

/// R3539001: the fixed loadout it comes holding (through v0.6.4c: `c080_the_last_voyage::TERMINUS_STARSHIPS_V0_6_4C`'s).
pub const PIECES: &[&str] = &[TRILA, RR_5000, VAMP];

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
