//! S #95 Faction: Vanguard Coalition (SPEC §8.10 row S 95; R10343011, R2521004, R5355001, R1880000, R767000, R1420,
//! R1748003, R4).
//! `series::faction` over its six cards. It and they are the faction S #163 keeps or exiles (R2521004).

use crate::scripts::series::faction;
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-095";

/// The six cards it Discovers from, in the order printed.
const ADDS: [&str; 6] = [
    "stinkyscape-115", // Scornboi (S #115)
    "stinkyscape-096", // Ocean Tsunami (S #96)
    "stinkyscape-006", // Tylannt (S #6)
    "stinkyscape-103", // Vxyl (S #103)
    "stinkyscape-087", // Siva 1 (S #87)
    "stinkyscape-088", // Siva 2 (S #88)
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
    fn r10343011_base_it_discovers_two_different_cards_of_its_six() {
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
    fn r767000_r1880000_the_kept_script_adds_all_six_in_order() {
        proof::the_kept_script_adds_them_all(ID, &ADDS, super::script_before_10343);
    }
}
