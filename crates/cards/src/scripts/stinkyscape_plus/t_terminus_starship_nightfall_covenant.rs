//! S+ Nightfall Covenant, a Terminus Starship (SPEC §8.12 row T-terminus-starship-nightfall-covenant;
//! §6.1 Dormant, Starship; R3539001, R3539000, R767000).
//! (5) of pieces until #7203 added Venomous Rounds for (7) (R7203020). The Last Voyage and The Far Vagabond
//! summon it holding its loadout; its script is the shared Terminus hull
//! (`c080_the_last_voyage::terminus_hull`).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-t-terminus-starship-nightfall-covenant";

const FLAK: &str = "stinkyscape-061";
const VAMP: &str = "stinkyscape-122";
const VENOMOUS: &str = "stinkyscapeplus-152"; // Venomous Rounds (2)

/// R3539001, R7203020: the fixed loadout it comes holding, its old pieces with Venomous Rounds (through
/// v0.6.4c: `c080_the_last_voyage::TERMINUS_STARSHIPS_V0_6_4C`'s).
pub const PIECES: &[&str] = &[FLAK, VAMP, VENOMOUS];

/// R767000: its (5) loadout until issue #7203.
pub const PIECES_BEFORE_7203: &[&str] = &[FLAK, VAMP];

pub fn script() -> CardScripts {
    crate::scripts::stinkyscape_plus::c080_the_last_voyage::terminus_hull()
}

#[cfg(test)]
mod tests {
    use super::{ID, PIECES, PIECES_BEFORE_7203};
    use crate::scripts::stinkyscape_plus::c080_the_last_voyage::assert_terminus;

    fn mana(pieces: &[&str]) -> i32 {
        crate::register_all();
        pieces
            .iter()
            .map(|piece| jackioh_engine::prelude::query_cost(&crate::card_def(piece)))
            .sum()
    }

    #[test]
    fn r7203020_holds_7_mana_its_old_pieces_and_venomous_rounds() {
        assert_eq!(mana(PIECES), 7);
        assert_eq!(mana(PIECES_BEFORE_7203), 5, "until #7203");
        assert!(PIECES.starts_with(PIECES_BEFORE_7203), "it keeps its old pieces");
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
