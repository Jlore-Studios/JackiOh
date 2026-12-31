//! S #160 Faction: Golden Accord (SPEC §8.10 row S 160; R10343011, R2521004, R5355001, R1880000, R767000, R1420,
//! R1748003, R4).
//! `series::faction` over its four cards. It and they are the faction S #163 keeps or exiles (R2521004).

use crate::scripts::series::faction;
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-160";

/// The four cards it Discovers from, in the order printed.
const ADDS: [&str; 4] = [
    "stinkyscape-072", // Paragon mk1 (S #72)
    "stinkyscape-073", // Paragon mk2 (S #73)
    "stinkyscape-074", // Paragon-X (S #74)
    "stinkyscape-069", // Falcon (S #69)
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
    fn r10343011_base_it_discovers_two_different_cards_of_its_four() {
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
    fn r767000_r1880000_the_kept_script_adds_all_four_in_order() {
        proof::the_kept_script_adds_them_all(ID, &ADDS, super::script_before_10343);
    }
}
