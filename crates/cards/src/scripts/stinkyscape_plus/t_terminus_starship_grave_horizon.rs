//! S+ Grave Horizon, a Terminus Starship (SPEC §8.12 row T-terminus-starship-grave-horizon;
//! §6.1 Dormant, Starship; R3539001, R6216004, R3539000, R9994000, R10343002, R767000).
//! One of the ten #6216 added: No Turning Back and The Far Vagabond summon it holding
//! its loadout; its script is the shared Terminus hull (`c080_the_last_voyage::terminus_hull`).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-t-terminus-starship-grave-horizon";

const MINE_LAUNCHER: &str = "stinkyscapeplusplus-006"; // Spacemine Launcher (4)
const FLAK: &str = "stinkyscape-057"; // Flak mk4 (3)
const FLAK_MK3: &str = "stinkyscape-053"; // Flak mk3 (2)

/// R3539001, R10343002: the fixed loadout it comes holding, 7 mana of pieces.
pub const PIECES: &[&str] = &[MINE_LAUNCHER, FLAK];

/// R767000: its loadout until issue #9994, the one it has again.
pub const PIECES_BEFORE_9994: &[&str] = PIECES;

/// R767000: its (6) loadout until issue #10343.
pub const PIECES_BEFORE_10343: &[&str] = &[MINE_LAUNCHER, FLAK_MK3];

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
