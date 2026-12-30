//! S #162 Faction: Star-Jumper Core (SPEC §8.10 row S 162; R10343011, R2521004, R5355001, R1880000, R767000, R1420,
//! R4).
//! `series::faction` over its five cards. It and they are the faction S #163 keeps or exiles (R2521004).

use crate::scripts::series::faction;
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-162";

/// The five cards it Discovers from, in the order printed.
const ADDS: [&str; 5] = [
    "stinkyscape-075", // Badger (S #75)
    "stinkyscape-076", // Honey Badger (S #76)
    "stinkyscape-078", // Ozark (S #78)
    "stinkyscape-079", // Orca (S #79)
    "stinkyscape-080", // Galaxy (S #80)
];

pub fn script() -> CardScripts {
    faction::script(&ADDS)
}

pub fn script_before_10343() -> CardScripts {
    faction::script_before_10343(&ADDS)
}

#[cfg(test)]
mod tests {
    use super::{ADDS, ID};
    use crate::scripts::series::faction::proof;

    #[test]
    fn r10343011_base_it_discovers_two_different_cards_of_its_five() {
        proof::discovers_two_different(ID, &ADDS, false);
    }

    #[test]
    fn r10343011_radiant_both_are_radiant() {
        proof::discovers_two_different(ID, &ADDS, true);
    }

    #[test]
    fn r4_r10343011_a_hand_with_room_for_one_burns_the_second() {
        proof::a_full_hand_burns_the_second(ID, &ADDS);
    }

    #[test]
    fn r767000_r1880000_the_kept_script_adds_all_five_in_order() {
        proof::the_kept_script_adds_them_all(ID, &ADDS, super::script_before_10343);
    }
}
