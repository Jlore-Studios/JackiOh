//! Stinkyscape #60 Cannon mk5 (SPEC §8.10 row 60, R4285001, R1086, R1751000, R1852001, R1852000, R77, R102,
//! R4334000, R1862000, R81, R384, R386, R1841001, R767000).

use crate::scripts::series::cannon;
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-060";

pub fn script() -> CardScripts {
    cannon::script()
}

pub fn script_v0_5_11() -> CardScripts {
    cannon::script_v0_5_11()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stinkyscape_family as fam;

    const DAMAGE: i32 = 8;
    const RADIANT_DAMAGE: i32 = 16;

    mod base {
        use super::*;

        #[test]
        fn r767000_the_script_kept_for_v0_5_11_halves_its_hit_on_the_enemy_hero() {
            fam::can_kept_halves_hero(ID, "s060", DAMAGE, script_v0_5_11);
        }

        #[test]
        fn r1862000_hits_the_chosen_enemy_unit() {
            fam::can_hits(ID, "s060", false, DAMAGE);
        }

        #[test]
        fn r1862000_the_enemy_hero_is_never_offered_and_is_refused() {
            fam::can_never_hero(ID, "s060", false);
        }

        #[test]
        fn r384_once_a_turn_a_second_use_refused() {
            fam::can_once_a_turn(ID, "s060", DAMAGE);
        }

        #[test]
        fn r1086_r1852001_an_equipped_host_takes_the_activate_and_is_no_starship_piece() {
            fam::can_equip_takes_activate(ID, "s060", DAMAGE);
        }

        #[test]
        fn damage_reads_through_param() {
            fam::can_param_reads(ID, "s060");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r1862000_hits_the_chosen_enemy_unit_twice_as_hard() {
            fam::can_hits(ID, "s060", true, RADIANT_DAMAGE);
        }

        #[test]
        fn r1862000_the_enemy_hero_is_never_offered_and_is_refused() {
            fam::can_never_hero(ID, "s060", true);
        }

        /// R4334000: a launched Starship hits for its fused copy's face: Radiant or base `damage`.
        #[test]
        fn r4334000_a_starship_holding_a_radiant_copy_uses_its_radiant_number() {
            fam::shot_ship_hits(ID, "s060", "cannon", true, RADIANT_DAMAGE);
            fam::shot_ship_hits(ID, "s060", "cannon", false, DAMAGE);
        }
    }
}
