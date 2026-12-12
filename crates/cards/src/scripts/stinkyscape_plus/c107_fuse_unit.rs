//! SPEC §8.12 S+ #107 Fuse (R1420, R3554008, R4156000, R346, R386, R783000, R5888009).
//! Named `fuse_unit` to keep it apart from the Fuse verb (§6.3); catalog id `stinkyscapeplus-107`.
//! Ranged takes no damage back (R783000), Pierce ignores Armor (R346). Its attack hits every enemy Unit in
//! its lane for `sweepLane` times its attack and in the adjacent lanes for `sweepAdjacent` times, one damage
//! instance each (R3554008); a declared target outside the sweep takes a normal hit. Attacked, it strikes
//! back with its plain attack (R4156000). The weights read declared numbers first (R386), so an Upgrade lifts
//! the sweep and projections agree with combat.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-107";

/// The catalog's `sweepLane` and `sweepAdjacent` (R386).
const SWEEP_LANE: i32 = 5;
const SWEEP_ADJACENT: i32 = 3;
const RADIANT_SWEEP_LANE: i32 = 7;
const RADIANT_SWEEP_ADJACENT: i32 = 4;

fn sweep(lane: i32, adjacent: i32) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            sweep_lane: Some(lane),
            sweep_adjacent: Some(adjacent),
            ..StaticFlags::default()
        }),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: sweep(SWEEP_LANE, SWEEP_ADJACENT),
        radiant: sweep(RADIANT_SWEEP_LANE, RADIANT_SWEEP_ADJACENT),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    /// A target no sweep brings down, and one whose Armor would stop a lot of it.
    const TOUGH: &str = "stand-in (1) 0/60";
    const ARMORED: &str = "stand-in (1) 0/60 Armor 4";
    /// What attacks Fuse: its 6 gets past the base face's Armor 3, the Radiant face's Armor 6 takes all of it.
    const ATTACKER: &str = "stand-in (1) 6/60";

    /// #5888: Fuse has no Cleave on either face; its sweep is its own (R3554008).
    #[test]
    fn it_has_no_cleave() {
        let def = crate::card_def(ID);
        for face in [&def.base, &def.radiant] {
            assert!(!face.keywords.iter().any(|keyword| keyword.kind() == KeywordKind::Cleave));
            assert!(!face.text.contains("Cleave"));
        }
    }

    /// What each face hits for before its weight, and its health and Armor.
    const ATTACK: i32 = 2;
    const RADIANT_ATTACK: i32 = 4;
    const HEALTH: i32 = 5;
    const RADIANT_HEALTH: i32 = 10;

    /// Fuse in p1's lane 3, p2's Units in lanes 1 to 5 as given.
    fn board(radiant: bool, seed: &str, p2: Value) -> Scenario {
        weapon_board(
            seed,
            json!({ "field": [{ "def": ID, "radiant": radiant, "lane": 3 }] }),
            json!({ "field": p2 }),
        )
    }

    fn five(def: &str) -> Value {
        json!([def, def, def, def, def])
    }

    /// p2's damage in lanes 1 to 5.
    fn lanes(s: &Scenario) -> Vec<i32> {
        (1..=5).map(|lane| s.unit_at(P2, lane).damage).collect()
    }

    /// R4156000: p2's Unit across Fuse's lane 3 attacks it, toughs in the other lanes.
    fn attacked(radiant: bool, seed: &str) -> Scenario {
        let mut s = board(radiant, seed, json!([TOUGH, TOUGH, ATTACKER, TOUGH, TOUGH]));
        s.end_turn();
        let attacker = s.unit_at(P2, 3).id;
        s.attack(attacker.as_str(), ID);
        s
    }

    /// R3554008: the sweep hits enemy Units only; its own neighbours in lanes 2 and 4 take nothing.
    #[test]
    fn r3554008_its_own_neighbours_are_undamaged() {
        crate::register_all();
        for radiant in [false, true] {
            let mut s = weapon_board(
                &format!("s107-own-{radiant}"),
                json!({ "field": [
                    { "def": TOUGH, "lane": 2 },
                    { "def": ID, "radiant": radiant, "lane": 3 },
                    { "def": TOUGH, "lane": 4 },
                ] }),
                json!({ "field": five(TOUGH) }),
            );
            let target = s.unit_at(P2, 3).id;
            s.attack(ID, target.as_str());
            let (lane, beside) = if radiant {
                (RADIANT_SWEEP_LANE, RADIANT_SWEEP_ADJACENT)
            } else {
                (SWEEP_LANE, SWEEP_ADJACENT)
            };
            let attack = if radiant { RADIANT_ATTACK } else { ATTACK };
            assert_eq!(
                lanes(&s),
                vec![0, beside * attack, lane * attack, beside * attack, 0],
                "radiant {radiant}: the sweep lands"
            );
            assert_eq!(s.unit_at(P1, 2).damage, 0, "radiant {radiant}");
            assert_eq!(s.unit_at(P1, 4).damage, 0, "radiant {radiant}");
        }
    }

    mod base {
        use super::*;

        #[test]
        fn r3554008_it_sweeps_its_lane_five_times_and_beside_three_times() {
            let mut s = board(false, "s107-base", five(TOUGH));
            let target = s.unit_at(P2, 3).id;
            s.attack(ID, target.as_str());
            assert_eq!(
                lanes(&s),
                vec![
                    0,
                    SWEEP_ADJACENT * ATTACK,
                    SWEEP_LANE * ATTACK,
                    SWEEP_ADJACENT * ATTACK,
                    0
                ],
                "10 in its lane, 6 beside it, none two lanes off"
            );
            assert_eq!(s.card(ID).damage, 0, "Ranged: no strike back");
        }

        #[test]
        fn r3554008_the_sweep_pierces_armor() {
            let mut s = board(false, "s107-armor", json!([TOUGH, TOUGH, TOUGH, ARMORED, TOUGH]));
            let target = s.unit_at(P2, 3).id;
            s.attack(ID, target.as_str());
            assert_eq!(s.unit_at(P2, 4).damage, SWEEP_ADJACENT * ATTACK, "Armor 4 took nothing of it");
        }

        #[test]
        fn r3554008_a_declared_target_outside_the_sweep_takes_a_normal_hit() {
            // Lane 1 is two lanes from Fuse's lane 3: it takes the plain attack, and the sweep still lands.
            let mut s = board(false, "s107-outside", five(TOUGH));
            let target = s.unit_at(P2, 1).id;
            s.attack(ID, target.as_str());
            assert_eq!(
                lanes(&s),
                vec![ATTACK, SWEEP_ADJACENT * ATTACK, SWEEP_LANE * ATTACK, SWEEP_ADJACENT * ATTACK, 0],
                "a normal hit on the target, the sweep on lanes 2 to 4"
            );
        }

        #[test]
        fn r3554008_an_attack_on_the_hero_still_sweeps_and_the_hero_takes_a_normal_hit() {
            let mut s = board(false, "s107-hero", five(TOUGH));
            s.attack(ID, "hero");
            s.expect_health(P2, HERO_HEALTH - ATTACK);
            assert_eq!(
                lanes(&s),
                vec![0, SWEEP_ADJACENT * ATTACK, SWEEP_LANE * ATTACK, SWEEP_ADJACENT * ATTACK, 0]
            );
        }

        #[test]
        fn r386_an_upgrade_of_its_lane_weight_lifts_the_sweep() {
            let mut s = board(false, "s107-upgrade", five(TOUGH));
            let target = s.unit_at(P2, 3).id;
            let weight = upgrade_number(&mut s, ID, "sweepLane");
            assert_eq!(weight, SWEEP_LANE + 1);
            s.attack(ID, target.as_str());
            assert_eq!(s.unit_at(P2, 3).damage, weight * ATTACK);
            assert_eq!(s.unit_at(P2, 2).damage, SWEEP_ADJACENT * ATTACK, "the adjacent weight is as it was");
        }

        #[test]
        fn r4156000_attacked_it_strikes_back_with_its_plain_attack() {
            let s = attacked(false, "s107-attacked");
            assert_eq!(
                lanes(&s),
                vec![0, 0, ATTACK, 0, 0],
                "2 on its attacker, not 10, and the strike back sweeps nothing"
            );
            assert_eq!(s.card(ID).damage, 3, "the blow of 6 less its Armor 3");
        }

        #[test]
        fn its_armor_and_health_are_printed() {
            let s = board(false, "s107-stats", json!([]));
            let view = s.stats(ID);
            assert_eq!((view.attack, view.health), (ATTACK, HEALTH));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r3554008_it_sweeps_its_lane_seven_times_and_beside_four_times() {
            let mut s = board(true, "s107-radiant", five(TOUGH));
            let target = s.unit_at(P2, 3).id;
            s.attack(ID, target.as_str());
            assert_eq!(
                lanes(&s),
                vec![
                    0,
                    RADIANT_SWEEP_ADJACENT * RADIANT_ATTACK,
                    RADIANT_SWEEP_LANE * RADIANT_ATTACK,
                    RADIANT_SWEEP_ADJACENT * RADIANT_ATTACK,
                    0
                ],
                "28 in its lane, 16 beside it"
            );
        }

        #[test]
        fn r3554008_the_radiant_sweep_pierces_armor_too() {
            let mut s = board(true, "s107-radiant-armor", json!([ARMORED, ARMORED, ARMORED, ARMORED, ARMORED]));
            let target = s.unit_at(P2, 3).id;
            s.attack(ID, target.as_str());
            assert_eq!(s.unit_at(P2, 3).damage, RADIANT_SWEEP_LANE * RADIANT_ATTACK);
            assert_eq!(s.unit_at(P2, 2).damage, RADIANT_SWEEP_ADJACENT * RADIANT_ATTACK);
        }

        #[test]
        fn r4156000_attacked_the_radiant_strikes_back_with_its_plain_attack() {
            let s = attacked(true, "s107-radiant-attacked");
            assert_eq!(
                lanes(&s),
                vec![0, 0, RADIANT_ATTACK, 0, 0],
                "4 on its attacker, not 28, and the strike back sweeps nothing"
            );
            assert_eq!(s.card(ID).damage, 0, "its Armor 6 takes the whole blow of 6");
        }

        #[test]
        fn its_stats_are_doubled() {
            let s = board(true, "s107-radiant-stats", json!([]));
            let view = s.stats(ID);
            assert_eq!((view.attack, view.health), (RADIANT_ATTACK, RADIANT_HEALTH));
        }
    }
}
