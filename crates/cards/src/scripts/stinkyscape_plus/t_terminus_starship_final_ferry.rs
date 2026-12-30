//! S+ Final Ferry, a Terminus Starship (SPEC §8.12 row T-terminus-starship-final-ferry;
//! §6.1 Dormant, Starship; R3539001, R6216004, R3539000, R9994000, R10343002, R767000).
//! One of the ten #6216 added, (4) of pieces until #7203 added Energy Booster and Shield Booster for (8)
//! (R7203020): No Turning Back and The Far Vagabond summon it holding its loadout; its script is the shared
//! Terminus hull (`c080_the_last_voyage::terminus_hull`).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-t-terminus-starship-final-ferry";

const ASSEMBLER: &str = "stinkyscapeplusplus-001"; // Starpiece Assembler mk3 (2)
const SPACEMINE: &str = "stinkyscape-049"; // Spacemine (2)
const ENERGY: &str = "stinkyscapeplus-011"; // Energy Booster (3)
const SHIELD: &str = "stinkyscapeplus-012"; // Shield Booster (1)

/// R3539001, R10343002: the fixed loadout it comes holding, 8 mana of pieces.
pub const PIECES: &[&str] = &[ASSEMBLER, SPACEMINE, ENERGY, SHIELD];

/// R767000: its loadout until issue #9994, the one it has again.
pub const PIECES_BEFORE_9994: &[&str] = PIECES;

/// R767000: its (6) loadout until issue #10343.
pub const PIECES_BEFORE_10343: &[&str] = &[ASSEMBLER, ENERGY, SHIELD];

/// R767000: its (4) loadout until issue #7203.
pub const PIECES_BEFORE_7203: &[&str] = &[ASSEMBLER, SPACEMINE];

pub fn script() -> CardScripts {
    crate::scripts::stinkyscape_plus::c080_the_last_voyage::terminus_hull()
}

#[cfg(test)]
mod tests {
    use super::{ID, PIECES, PIECES_BEFORE_7203, PIECES_BEFORE_9994};
    use crate::scripts::stinkyscape_plus::c080_the_last_voyage::assert_terminus;

    fn mana(pieces: &[&str]) -> i32 {
        crate::register_all();
        pieces
            .iter()
            .map(|piece| jackioh_engine::prelude::query_cost(&crate::card_def(piece)))
            .sum()
    }

    #[test]
    fn r7203020_holds_8_mana_its_old_pieces_and_energy_and_shield_boosters() {
        assert_eq!(mana(PIECES_BEFORE_9994), 8);
        assert_eq!(mana(PIECES_BEFORE_7203), 4, "until #7203");
        assert!(PIECES_BEFORE_9994.starts_with(PIECES_BEFORE_7203), "it keeps its old pieces");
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
