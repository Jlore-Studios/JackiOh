//! Stinkyscape #58 Beam mk5 (SPEC §8.10 row 58, R4285001, R1086, R1751000, R1852001, R1852000, R78, R4334000,
//! R6510009, R77, R102, R1841001, R1862000, R81, R384, R1841000, R386, R346, R767000).

use crate::scripts::series::beam;
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-058";

pub fn script() -> CardScripts {
    beam::script()
}

pub fn script_before_6510() -> CardScripts {
    beam::script_before_6510()
}

pub fn script_v0_5_11() -> CardScripts {
    beam::script_v0_5_11()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stinkyscape_family as fam;

    const DAMAGE: i32 = 5;
    const RADIANT_DAMAGE: i32 = 10;
    mod base {
        use super::*;

        #[test]
        fn r767000_r6510009_the_script_kept_before_6510_pierces_armor() {
            fam::beam_kept_pierces(ID, "s058", false, DAMAGE, script_before_6510);
        }

        #[test]
        fn r767000_the_script_kept_for_v0_5_11_halves_its_hit_on_the_enemy_hero() {
            fam::beam_kept_halves_hero(ID, "s058", DAMAGE, script_v0_5_11);
        }

        #[test]
        fn r1862000_r6510009_hits_the_chosen_unit_and_each_unit_beside_it_armor_taking_its_share() {
            fam::beam_cleaves(ID, "s058", false, DAMAGE);
        }

        #[test]
        fn r1862000_its_target_is_an_enemy_never_a_unit_of_yours() {
            fam::beam_own_unit_refused(ID, "s058");
        }

        #[test]
        fn r1862000_the_enemy_hero_is_never_offered_and_is_refused() {
            fam::beam_never_hero(ID, "s058", false);
        }

        #[test]
        fn r1841000_once_a_turn_then_cooling_down_then_back() {
            fam::beam_cooldown_cycle(ID, "s058", DAMAGE);
        }

        #[test]
        fn r1841000_r78_a_bounce_clears_the_cooldown() {
            fam::beam_bounce_clears(ID, "s058", DAMAGE);
        }

        #[test]
        fn r1086_r1852001_an_equipped_host_takes_the_activate_and_is_no_starship_piece() {
            fam::beam_equip_takes_activate(ID, "s058", DAMAGE);
        }

        #[test]
        fn damage_reads_through_param() {
            fam::beam_param_reads(ID, "s058");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r767000_r6510009_radiant_the_script_kept_before_6510_pierces_armor() {
            fam::beam_kept_pierces(ID, "s058", true, RADIANT_DAMAGE, script_before_6510);
        }

        #[test]
        fn r1862000_r6510009_hits_the_chosen_unit_and_each_unit_beside_it_twice_as_hard() {
            fam::beam_cleaves(ID, "s058", true, RADIANT_DAMAGE);
        }

        #[test]
        fn r1862000_the_enemy_hero_is_never_offered_and_is_refused() {
            fam::beam_never_hero(ID, "s058", true);
        }

        /// R4334000: a launched Starship hits for its fused copy's face: Radiant or base `damage`.
        #[test]
        fn r4334000_a_starship_holding_a_radiant_copy_uses_its_radiant_number() {
            fam::beam_ship_cleaves(ID, "s058", true, RADIANT_DAMAGE);
            fam::beam_ship_cleaves(ID, "s058", false, DAMAGE);
        }
    }
}
