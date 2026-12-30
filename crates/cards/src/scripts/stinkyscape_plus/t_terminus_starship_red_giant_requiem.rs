//! S+ Red Giant Requiem, a Terminus Starship (SPEC §8.12 row T-terminus-starship-red-giant-requiem;
//! §6.1 Dormant, Starship; R3539001, R3539000, R9994000, R10343002, R767000).
//! (5) of pieces until #7203 added Scorching Rounds for (7) (R7203020). No Turning Back and The Far Vagabond
//! summon it holding its loadout; its script is the shared Terminus hull
//! (`c080_the_last_voyage::terminus_hull`).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-t-terminus-starship-red-giant-requiem";

const CANNON: &str = "stinkyscape-060";
const CAPACITOR: &str = "stinkyscape-133";
const SCORCHING: &str = "stinkyscapeplus-150"; // Scorching Rounds (2)

/// R3539001, R10343002: the fixed loadout it comes holding, 7 mana of pieces.
pub const PIECES: &[&str] = &[CANNON, CAPACITOR, SCORCHING];

/// R767000: its loadout until issue #9994, the one it has again.
pub const PIECES_BEFORE_9994: &[&str] = PIECES;

/// R767000: its (6) loadout until issue #10343.
pub const PIECES_BEFORE_10343: &[&str] = &[CANNON, SCORCHING];

/// R767000: its (5) loadout until issue #7203.
pub const PIECES_BEFORE_7203: &[&str] = &[CANNON, CAPACITOR];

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
    fn r7203020_holds_7_mana_its_old_pieces_and_scorching_rounds() {
        assert_eq!(mana(PIECES_BEFORE_9994), 7);
        assert_eq!(mana(PIECES_BEFORE_7203), 5, "until #7203");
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
