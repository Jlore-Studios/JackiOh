//! SPEC §8.12 S+ #117 Zenith, a card of the Stinkyscape+ set (R1420, R3535000). Built by S12 (#3545).
//!   Base:    "Rush, Flying, Ranged. Damage also Burns {burns}. Cry: Overload ({mana})." (burns 3, mana 1)
//!   Radiant: "Rush, Flying, Ranged, Pierce. Damage also Burns {burns}. Cry: Overload ({mana})." (burns 6)
//!
//! Since issue #5382 (R5382004): the Burns are the rider (R3540002), N declared as `burns` (R386), and the Cry
//! is `crate::automa`'s Overload, which a card added with no Overload (S+ #129) does not pay; the keywords are
//! catalog data. Through v0.7.0 it printed Tribute 1, Can't Defend and Pierce on both faces and no Rush, with
//! no Overload (`script_before_5382`, R767000); issue #4292 took the Radiant face's Rush, which issue #5382
//! gave back to both faces.

use jackioh_engine::prelude::*;

use crate::automa::{automa, before_5382};

pub const ID: &str = "stinkyscapeplus-117";

/// The printed Burns of each face, which the catalog declares as `burns` (R386).
const BASE_BURNS: i32 = 3;
const RADIANT_BURNS: i32 = 6;
/// "Tribute 1" (R101), through v0.7.0.
const TRIBUTE_BEFORE_5382: i32 = 1;

pub fn script() -> CardScripts {
    CardScripts {
        base: automa(None, Some(BASE_BURNS), true),
        radiant: automa(None, Some(RADIANT_BURNS), true),
    }
}

/// R767000: the scripts through v0.7.0, Tribute 1 and no Overload (issue #5382). `KEPT_SCRIPTS` folds those
/// replays under it.
pub fn script_before_5382() -> CardScripts {
    before_5382(Some(TRIBUTE_BEFORE_5382), Some([BASE_BURNS, RADIANT_BURNS]))
}

// S+ #117 Zenith — SPEC §8.12 row 117.
#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    use crate::automa::checks;

    const WALL: &str = "stand-in (0) 40/60"; // strikes back for 40: only Ranged saves an attacker
    const ARMORED: &str = "stand-in (0) 40/60 Armor 5";
    const ATTACK: [i32; 2] = [5, 10];
    const HEALTH: [i32; 2] = [3, 6];

    /// The card on p1's field, p1 to move.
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

    /// Issue #5382 left Pierce on the Radiant face alone: the base face's hit meets the Armor.
    #[test]
    fn r5382004_only_the_radiant_face_pierces_and_both_burn() {
        for radiant in [false, true] {
            let mut s = on_field(radiant, json!([ARMORED]));
            let wall = s.unit_at(P2, 1).id;
            s.attack(ID, wall.as_str());
            let hit = ATTACK[usize::from(radiant)];
            let dealt = if radiant { hit } else { (hit - 5).max(0) };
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
        }
    }

    /// R767000: the kept scripts ask Tribute 1 and pay no Overload, as v0.7.0 did.
    #[test]
    fn r767000_the_kept_script_asks_tribute_1_and_no_overload() {
        let kept = script_before_5382();
        for face in [&kept.base, &kept.radiant] {
            assert_eq!(face.flags().tribute, Some(TRIBUTE_BEFORE_5382));
            assert!(face.cry.is_none());
        }
    }
}
