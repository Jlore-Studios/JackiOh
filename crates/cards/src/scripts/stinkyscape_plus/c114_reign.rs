//! SPEC §8.12 S+ #114 Reign (R1420, R3535000, R5382004, R101, R366, R3540002, R767000, R783000, R636,
//! R63, R386). Tribute 2 is the script's `tribute` (R101, R366) and the Burn the rider (R9131007), both through `crate::automa`. `script_before_5382` replays Tribute 3 (R767000).

use jackioh_engine::prelude::*;

use crate::automa::{automa, before_5382, burning};

pub const ID: &str = "stinkyscapeplus-114";

const TRIBUTE: i32 = 1;
const TRIBUTE_BEFORE_9280: i32 = 2;
const TRIBUTE_BEFORE_5382: i32 = 3;
const BASE_BURNS: i32 = 4;
const RADIANT_BURNS: i32 = 8;

pub fn script() -> CardScripts {
    burning(Some(TRIBUTE), false)
}

pub fn script_before_9280() -> CardScripts {
    burning(Some(TRIBUTE_BEFORE_9280), false)
}

pub fn script_before_9131() -> CardScripts {
    CardScripts {
        base: automa(Some(TRIBUTE_BEFORE_9280), Some(BASE_BURNS), false),
        radiant: automa(Some(TRIBUTE_BEFORE_9280), Some(RADIANT_BURNS), false),
    }
}

/// R767000: the scripts through v0.7.0 (Tribute 3).
pub fn script_before_5382() -> CardScripts {
    before_5382(Some(TRIBUTE_BEFORE_5382), Some([BASE_BURNS, RADIANT_BURNS]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_engine::play_choices::tribute_cost_of;
    use crate::testing::*;

    const FODDER: &str = "stand-in (0) 1/1";
    const WALL: &str = "stand-in (0) 40/60"; // strikes back for 40: only Ranged saves an attacker
    const ARMORED: &str = "stand-in (0) 40/60 Armor 5";
    const ATTACK: [i32; 2] = [12, 24];
    const HEALTH: [i32; 2] = [8, 16];

    fn on_field(radiant: bool, enemies: Value) -> Scenario {
        crate::weapon_board("s114", json!({ "field": [card_spec(ID, radiant)] }), json!({ "field": enemies }))
    }

    /// In hand, with `fodder` units to pay its Tribute.
    fn in_hand(radiant: bool, fodder: usize) -> Scenario {
        crate::weapon_board(
            "s114",
            json!({ "hand": [card_spec(ID, radiant)], "field": vec![FODDER; fodder] }),
            json!({ "field": [WALL] }),
        )
    }

    /// Plays it into lane 1, paying the units in lanes 1..=`tribute`.
    fn play(s: &mut Scenario, tribute: i32) {
        let tributes: Vec<String> = (1..=tribute).map(|lane| s.unit_at(P1, lane).id).collect();
        let opts = if tributes.is_empty() { json!({ "zone": 1 }) } else { json!({ "zone": 1, "tributes": tributes }) };
        s.play(ID, opts);
    }

    fn burn_of(s: &Scenario, id: &str) -> i32 {
        query::burn_on(s.card(id))
    }

    fn burns(radiant: bool) -> i32 {
        if radiant { RADIANT_BURNS } else { BASE_BURNS }
    }

    #[test]
    fn ranged_takes_no_strike_back() {
        for radiant in [false, true] {
            let mut s = on_field(radiant, json!([WALL]));
            let wall = s.unit_at(P2, 1).id;
            s.attack(ID, wall.as_str());
            assert_eq!(s.stats(ID).health, HEALTH[usize::from(radiant)], "radiant {radiant}");
            assert_eq!(s.stats(wall.as_str()).health, 60 - ATTACK[usize::from(radiant)], "radiant {radiant}");
        }
    }

    #[test]
    fn r5382004_tribute_2_is_paid_in_units() {
        for radiant in [false, true] {
            let mut s = in_hand(radiant, TRIBUTE as usize);
            assert_eq!(tribute_cost_of(s.state(), s.card(ID)), TRIBUTE, "radiant {radiant}");
            s.expect_refused(|s| s.play(ID, json!({ "zone": 5 })));
            if TRIBUTE > 1 {
                let one_short: Vec<String> = (1..TRIBUTE).map(|lane| s.unit_at(P1, lane).id).collect();
                s.expect_refused(|s| s.play(ID, json!({ "zone": 5, "tributes": one_short })));
            }
            let fodder: Vec<String> = (1..=TRIBUTE).map(|lane| s.unit_at(P1, lane).id).collect();
            play(&mut s, TRIBUTE);
            for id in &fodder {
                s.expect_in_zone(id.as_str(), "graveyard");
            }
            assert_eq!(s.unit_at(P1, 1).def_id, ID, "radiant {radiant}");
        }
    }

    #[test]
    fn armor_is_printed() {
        assert_eq!(on_field(false, json!([])).stats(ID).armor, 5);
        assert_eq!(on_field(true, json!([])).stats(ID).armor, 10);
    }

    #[test]
    fn r5382004_r9131007_armor_takes_its_hit_and_it_burns_the_rest() {
        for radiant in [false, true] {
            let mut s = on_field(radiant, json!([ARMORED]));
            let wall = s.unit_at(P2, 1).id;
            s.attack(ID, wall.as_str());
            assert_eq!(s.stats(wall.as_str()).health, 60 - (ATTACK[usize::from(radiant)] - 5), "radiant {radiant}");
            assert_eq!(burn_of(&s, wall.as_str()), ATTACK[usize::from(radiant)] - 5, "radiant {radiant}");
        }
    }

    #[test]
    fn r767000_r3540002_the_kept_script_burns_its_printed_number() {
        crate::under_kept(ID, script_before_9131(), || {
            for radiant in [false, true] {
                let mut s = on_field(radiant, json!([WALL]));
                let wall = s.unit_at(P2, 1).id;
                s.attack(ID, wall.as_str());
                assert_eq!(query::burn_on(s.card(wall.as_str())), burns(radiant), "radiant {radiant}");
            }
        });
    }

    #[test]
    fn windfury_attacks_twice_and_no_third() {
        let mut s = on_field(false, json!([WALL]));
        let wall = s.unit_at(P2, 1).id;
        s.attack(ID, wall.as_str());
        s.attack(ID, wall.as_str());
        assert_eq!(s.stats(wall.as_str()).health, 60 - 2 * ATTACK[0]);
        s.expect_refused(|s| s.attack(ID, wall.as_str()));
    }

    #[test]
    fn r9131007_cleave_burns_both_neighbours() {
        for radiant in [false, true] {
            let mut s = on_field(radiant, json!([WALL, WALL, WALL]));
            let lanes = [1, 2, 3].map(|lane| s.unit_at(P2, lane).id);
            s.attack(ID, lanes[1].as_str());
            for id in &lanes {
                assert_eq!(s.stats(id.as_str()).health, 60 - ATTACK[usize::from(radiant)], "radiant {radiant}");
                assert_eq!(burn_of(&s, id.as_str()), ATTACK[usize::from(radiant)], "radiant {radiant}");
            }
        }
    }

    /// R63: Cleave is the target and the Units beside it; over five walls aimed at lane 3, lanes 1 and 5 are
    /// neither hit nor Burned.
    #[test]
    fn cleave_over_five_walls_hits_lanes_2_to_4_only() {
        crate::register_all();
        for radiant in [false, true] {
            let mut s = on_field(radiant, json!([WALL, WALL, WALL, WALL, WALL]));
            let lanes = [1, 2, 3, 4, 5].map(|lane| s.unit_at(P2, lane).id);
            s.attack(ID, lanes[2].as_str());
            for (index, id) in lanes.iter().enumerate() {
                let lane = index + 1;
                let (lost, burned) = if (2..=4).contains(&lane) {
                    (ATTACK[usize::from(radiant)], ATTACK[usize::from(radiant)])
                } else {
                    (0, 0)
                };
                let health = s.stats(id.as_str()).health;
                assert_eq!(health, 60 - lost, "radiant {radiant}, lane {lane}");
                assert_eq!(burn_of(&s, id.as_str()), burned, "radiant {radiant}, lane {lane}");
            }
        }
    }

    #[test]
    fn r5382004_a_spell_reaches_it_since_issue_5382() {
        crate::automa::checks::r5382004_a_spell_reaches_it(ID);
    }

    #[test]
    fn r767000_the_kept_script_asks_tribute_3() {
        let kept = script_before_5382();
        for face in [&kept.base, &kept.radiant] {
            assert_eq!(face.flags().tribute, Some(TRIBUTE_BEFORE_5382));
        }
    }

    mod base {
        use super::*;

        #[test]
        fn cannot_attack_on_its_summon_turn() {
            let mut s = in_hand(false, TRIBUTE as usize);
            play(&mut s, TRIBUTE);
            let wall = s.unit_at(P2, 1).id;
            s.expect_refused(|s| s.attack(ID, wall.as_str()));
        }
    }

    mod radiant {
        use super::*;

        /// The Radiant face has Rush.
        #[test]
        fn r5382004_rush_attacks_a_unit_the_turn_it_is_played() {
            let mut s = in_hand(true, TRIBUTE as usize);
            play(&mut s, TRIBUTE);
            s.expect_refused(|s| s.attack(ID, "hero"));
            let wall = s.unit_at(P2, 1).id;
            s.attack(ID, wall.as_str());
            assert_eq!(s.stats(wall.as_str()).health, 60 - ATTACK[1]);
        }
    }
}
