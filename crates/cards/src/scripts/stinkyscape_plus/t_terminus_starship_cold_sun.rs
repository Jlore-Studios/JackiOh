//! S+ Cold Sun, a Terminus Starship (SPEC §8.12 row T-terminus-starship-cold-sun;
//! §6.1 Dormant, Starship; R3539001, R6216004, R3539000, R9994000, R10343002, R767000).
//! One of the ten #6216 added; #7368 gave it Beam mk5 (4) by Chancemaker (3, R6510000;
//! R7368001): No Turning Back and The Far Vagabond summon it holding its loadout; its script is the shared
//! Terminus hull (`c080_the_last_voyage::terminus_hull`). #9994 put Beam mk4 (3) back, until #10343.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-t-terminus-starship-cold-sun";

const CHANCEMAKER: &str = "stinkyscapeplusplus-038"; // Chancemaker (3)
const BEAM: &str = "stinkyscape-058"; // Beam mk5 (4)
const BEAM_MK4: &str = "stinkyscape-054"; // Beam mk4 (3)

/// R3539001, R10343002: the fixed loadout it comes holding, 7 mana of pieces.
pub const PIECES: &[&str] = &[CHANCEMAKER, BEAM];

/// R767000: its loadout until issue #9994, the one it has again.
pub const PIECES_BEFORE_9994: &[&str] = PIECES;

/// R767000: its (6) loadout until issue #10343.
pub const PIECES_BEFORE_10343: &[&str] = &[CHANCEMAKER, BEAM_MK4];

/// R767000: its loadout until issue #7368, (6) since Chancemaker's (3) (R6510000).
pub const PIECES_BEFORE_7368: &[&str] = &[CHANCEMAKER, BEAM_MK4];

pub fn script() -> CardScripts {
    crate::scripts::stinkyscape_plus::c080_the_last_voyage::terminus_hull()
}

#[cfg(test)]
mod tests {
    use super::{ID, PIECES, PIECES_BEFORE_7368, PIECES_BEFORE_9994};
    use crate::scripts::stinkyscape_plus::c080_the_last_voyage::assert_terminus;

    fn mana(pieces: &[&str]) -> i32 {
        crate::register_all();
        pieces.iter().map(|piece| jackioh_engine::prelude::query_cost(&crate::card_def(piece))).sum()
    }

    /// The other (7) termini's shape: one Stinkyscape++ piece beside a Stinkyscape mk piece.
    #[test]
    fn r7368001_holds_7_mana_chancemaker_and_beam_mk5() {
        assert_eq!(mana(PIECES_BEFORE_9994), 7);
        assert_eq!(mana(PIECES_BEFORE_7368), 6, "Chancemaker (3) and Beam mk4 (3) until #7368");
        assert_eq!(PIECES_BEFORE_9994[0], PIECES_BEFORE_7368[0], "it keeps Chancemaker");
    }

    #[test]
    fn r3539001_comes_holding_its_pieces_dormant_with_no_launch_by_hand() {
        assert_terminus(ID, PIECES, false);
    }

    #[test]
    fn radiant_comes_holding_them_radiant() {
        assert_terminus(ID, PIECES, true);
    }
}
