//! SPEC §8.12 S+ #117 Zenith (R7203003, R1420, R3535000, R5382004, R3540002, R386, R767000, R101, R783002,
//! R783000, R346). The Burns are the rider (R3540002, `burns` per R386), 2 (Radiant 4) since #7203; the Cry
//! is `crate::automa`'s Overload, which a card with no Overload (S+ #129) does not pay. `script_before_5382`
//! replays Tribute 1 (R101) with no Overload (R767000).

use jackioh_engine::prelude::*;

use crate::automa::{automa, before_5382};

pub const ID: &str = "stinkyscapeplus-117";

/// R7203003: Burn 2 (Radiant 4) since #7203; the declared `burns` is what the rider reads (R386).
const BASE_BURNS: i32 = 2;
const RADIANT_BURNS: i32 = 4;
/// R767000: the Burns through v0.7.0, which the kept scripts carry.
const BURNS_BEFORE_7203: [i32; 2] = [3, 6];
const TRIBUTE_BEFORE_5382: i32 = 1;

pub fn script() -> CardScripts {
    CardScripts {
        base: automa(None, Some(BASE_BURNS), true),
        radiant: automa(None, Some(RADIANT_BURNS), true),
    }
}

/// R767000: the scripts through v0.7.0 (Tribute 1, no Overload).
pub fn script_before_5382() -> CardScripts {
    before_5382(Some(TRIBUTE_BEFORE_5382), Some(BURNS_BEFORE_7203))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    use crate::automa::checks;

    const WALL: &str = "stand-in (0) 40/60"; // strikes back for 40: only Ranged saves an attacker
    const ARMORED: &str = "stand-in (0) 40/60 Armor 2";
    /// R7203003: 4/2 (Radiant 8/4) since #7203.
    const ATTACK: [i32; 2] = [4, 8];
    const HEALTH: [i32; 2] = [2, 4];

    fn on_field(radiant: bool, enemies: Value) -> Scenario {
        crate::weapon_board("s117", json!({ "field": [{ "def": ID, "radiant": radiant }] }), json!({ "field": enemies }))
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
    fn r5382004_it_asks_no_tribute_since_issue_5382() {
        checks::r5382004_it_asks_no_tribute(ID);
    }

    #[test]
    fn r5382004_its_cry_overloads_1() {
        checks::r5382004_its_cry_overloads_its_controller(ID, 1);
    }

    #[test]
    fn r5382004_added_with_no_overload_it_pays_none() {
        checks::r5382004_added_with_no_overload_its_cry_pays_none(ID);
    }

    #[test]
    fn r5382004_both_faces_have_rush() {
        checks::r5382004_only_the_radiant_face_attacks_the_turn_it_is_played(ID, true);
    }

    #[test]
    fn r5382004_it_may_defend_since_issue_5382() {
        checks::r5382004_it_may_defend(ID);
    }

    /// The base face's hit meets the Armor (Pierce is Radiant's alone).
    #[test]
    fn r5382004_only_the_radiant_face_pierces_and_both_burn() {
        for radiant in [false, true] {
            let mut s = on_field(radiant, json!([ARMORED]));
            let wall = s.unit_at(P2, 1).id;
            s.attack(ID, wall.as_str());
            let hit = ATTACK[usize::from(radiant)];
            let dealt = if radiant { hit } else { hit - 2 };
            assert_eq!(s.stats(wall.as_str()).health, 60 - dealt, "radiant {radiant}");
            assert_eq!(burn_of(&s, wall.as_str()), burns(radiant), "radiant {radiant}");
        }
    }

    #[test]
    fn declared_burns_match_the_script() {
        for radiant in [false, true] {
            let s = on_field(radiant, json!([]));
            let declared = param_value(s.state(), Some(s.card(ID)), "burns", ParamValueOptions::default());
            assert_eq!(declared, burns(radiant), "radiant {radiant}");
        }
    }

    #[test]
    fn r386_an_upgrade_adds_more_burn() {
        for radiant in [false, true] {
            let mut s = on_field(radiant, json!([WALL]));
            let moved = crate::upgrade_number(&mut s, ID, "burns");
            assert!(moved > burns(radiant), "radiant {radiant}");
            let wall = s.unit_at(P2, 1).id;
            s.attack(ID, wall.as_str());
            assert_eq!(burn_of(&s, wall.as_str()), moved, "radiant {radiant}");
        }
    }

    #[test]
    fn flying_only_ranged_or_flying_attackers() {
        for radiant in [false, true] {
            let mut s = on_field(radiant, json!(["stand-in (0) 3/9", "stand-in (0) 9/9 Ranged"]));
            s.end_turn();
            let (grounded, ranged) = (s.unit_at(P2, 1).id, s.unit_at(P2, 2).id);
            s.expect_refused(|s| s.attack(grounded.as_str(), ID));
            s.attack(ranged.as_str(), ID);
            let left = s.unit(P1, 1).map_or(0, |unit| s.stats(&unit).health);
            assert!(left < HEALTH[usize::from(radiant)], "radiant {radiant}: the Ranged attacker reached it");
            // A Flying attacker reaches it too.
            let mut s = on_field(radiant, json!(["stand-in (0) 9/9 Flying"]));
            s.end_turn();
            let flier = s.unit_at(P2, 1).id;
            s.attack(flier.as_str(), ID);
            let left = s.unit(P1, 1).map_or(0, |unit| s.stats(&unit).health);
            assert!(left < HEALTH[usize::from(radiant)], "radiant {radiant}: the Flying attacker reached it");
        }
    }

    #[test]
    fn r767000_the_kept_script_asks_tribute_1_and_no_overload() {
        let kept = script_before_5382();
        for face in [&kept.base, &kept.radiant] {
            assert_eq!(face.flags().tribute, Some(TRIBUTE_BEFORE_5382));
            assert!(face.cry.is_none());
        }
    }
}
