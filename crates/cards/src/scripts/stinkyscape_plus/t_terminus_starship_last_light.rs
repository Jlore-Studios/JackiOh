//! S+ Last Light, a Terminus Starship (SPEC §8.12 row T-terminus-starship-last-light;
//! §6.1 Dormant, Starship; R3539001, R6216004, R3539000, R9994000, R10343002, R767000).
//! One of the ten #6216 added, (4) of pieces until #7203 added Scourge Mortar mk4 for (7) (R7203020): The
//! Last Voyage and The Far Vagabond summon it holding its loadout; its script is the shared Terminus hull
//! (`c080_the_last_voyage::terminus_hull`).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-t-terminus-starship-last-light";

const NAVIGATION: &str = "stinkyscapeplusplus-033"; // Navigation Unit (3)
const BOOSTER: &str = "stinkyscape-098"; // Hull Booster (1)
const MORTAR: &str = "stinkyscapeplus-147"; // Scourge Mortar mk4 (3)

/// R3539001, R10343002: the fixed loadout it comes holding, 7 mana of pieces.
pub const PIECES: &[&str] = &[NAVIGATION, BOOSTER, MORTAR];

/// R767000: its loadout until issue #9994, the one it has again.
pub const PIECES_BEFORE_9994: &[&str] = PIECES;

/// R767000: its (6) loadout until issue #10343.
pub const PIECES_BEFORE_10343: &[&str] = &[NAVIGATION, MORTAR];

/// R767000: its (4) loadout until issue #7203.
pub const PIECES_BEFORE_7203: &[&str] = &[NAVIGATION, BOOSTER];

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
    fn r7203020_holds_7_mana_its_old_pieces_and_scourge_mortar_mk4() {
        assert_eq!(mana(PIECES_BEFORE_9994), 7);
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
