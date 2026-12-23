//! Stinkyscape #50 Beam mk3 (SPEC §8.10 row 50, R4285001, R1086, R1751000, R1852001, R1852000, R78, R3291000,
//! R4334000, R6510009, R77, R102, R1862000, R81, R384, R1841000, R386, R346, R767000, R1841001).

use crate::scripts::series::beam;
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-050";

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
    use crate::testing::*;

    const DAMAGE: i32 = 2;
    const RADIANT_DAMAGE: i32 = 4;

    /// R3291000: an ability's id, and its `printed_on` card and face.
    type Sourced = (String, Option<(String, Option<bool>)>);

    /// R3291000: each ability p1's view lists on `id`, with its `printed_on`.
    fn sources(s: &Scenario, id: &str) -> Vec<Sourced> {
        jackioh_engine::subsystems::activate::activation_views_for(s.state(), P1, s.card(id))
            .expect("the card lists its abilities")
            .into_iter()
            .map(|view| {
                (
                    view.ability,
                    view.printed_on.map(|card| (card.def_id, card.radiant)),
                )
            })
            .collect()
    }

    /// A Vanilla of p1's with this card Equipped (R1086).
    fn equipped_sources() -> Vec<Sourced> {
        let mut s = weapon_board(
            "s050-r3291000-equip",
            json!({ "hand": [ID], "field": [VANILLA] }),
            json!({ "field": [VANILLA] }),
        );
        let host = s.unit_at(P1, 1).id;
        crate::give_equip(&mut s, ID);
        s.play(ID, json!({ "zone": 1, "equip": true }));
        sources(&s, &host)
    }

    mod base {
        use super::*;

        #[test]
        fn r767000_r6510009_the_script_kept_before_6510_pierces_armor() {
            fam::beam_kept_pierces(ID, "s050", false, DAMAGE, script_before_6510);
        }

        #[test]
        fn r767000_the_script_kept_for_v0_5_11_halves_its_hit_on_the_enemy_hero() {
            fam::beam_kept_halves_hero(ID, "s050", DAMAGE, script_v0_5_11);
        }

        #[test]
        fn r1862000_r6510009_hits_the_chosen_unit_and_each_unit_beside_it_armor_taking_its_share() {
            fam::beam_cleaves(ID, "s050", false, DAMAGE);
        }

        #[test]
        fn r1862000_its_target_is_an_enemy_never_a_unit_of_yours() {
            fam::beam_own_unit_refused(ID, "s050");
        }

        #[test]
        fn r1862000_the_enemy_hero_is_never_offered_and_is_refused() {
            fam::beam_never_hero(ID, "s050", false);
        }

        #[test]
        fn r1841000_once_a_turn_then_cooling_down_then_back() {
            fam::beam_cooldown_cycle(ID, "s050", DAMAGE);
        }

        #[test]
        fn r1841000_r78_a_bounce_clears_the_cooldown() {
            fam::beam_bounce_clears(ID, "s050", DAMAGE);
        }

        #[test]
        fn r1086_r1852001_an_equipped_host_takes_the_activate_and_is_no_starship_piece() {
            fam::beam_equip_takes_activate(ID, "s050", DAMAGE);
        }

        /// R3291000: the Activate picker wears the art of the card that prints the ability: a launched
        /// Starship's beam names this card.
        #[test]
        fn r3291000_a_launched_starship_names_beam_v3_on_its_beam() {
            let (mut s, ship) = built_starship(
                "s050-r3291000-ship",
                json!([{ "def": ID, "lane": 2 }]),
                json!({}),
                json!({ "field": [VANILLA] }),
            );
            launch_starship(&mut s, &ship);
            assert_eq!(
                sources(&s, &ship),
                vec![("beam".to_string(), Some((ID.to_string(), None)))]
            );
        }

        /// R3291000: so does a Unit it is Equipped to.
        #[test]
        fn r3291000_an_equipped_host_names_beam_v3_on_its_beam() {
            assert_eq!(
                equipped_sources(),
                vec![("beam".to_string(), Some((ID.to_string(), None)))]
            );
        }

        #[test]
        fn damage_reads_through_param() {
            fam::beam_param_reads(ID, "s050");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r767000_r6510009_radiant_the_script_kept_before_6510_pierces_armor() {
            fam::beam_kept_pierces(ID, "s050", true, RADIANT_DAMAGE, script_before_6510);
        }

        #[test]
        fn r1862000_r6510009_hits_the_chosen_unit_and_each_unit_beside_it_twice_as_hard() {
            fam::beam_cleaves(ID, "s050", true, RADIANT_DAMAGE);
        }

        #[test]
        fn r1862000_the_enemy_hero_is_never_offered_and_is_refused() {
            fam::beam_never_hero(ID, "s050", true);
        }

        /// R4334000: a launched Starship hits for its fused copy's face: Radiant or base `damage`.
        #[test]
        fn r4334000_a_starship_holding_a_radiant_copy_uses_its_radiant_number() {
            fam::beam_ship_cleaves(ID, "s050", true, RADIANT_DAMAGE);
            fam::beam_ship_cleaves(ID, "s050", false, DAMAGE);
        }
    }
}
