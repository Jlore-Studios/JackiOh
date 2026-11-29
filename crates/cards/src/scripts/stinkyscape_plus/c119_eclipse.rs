//! SPEC §8.12 S+ #119 Eclipse, a card of the Stinkyscape+ set (R1420, R3535000). Built by S12 (#3545).
//!   Base:    "Tribute 2, Rush, Flying, Ranged. Damage also Burns {burns}." (burns 7)
//!   Radiant: "Tribute 2, Rush, Flying, Ranged, Pierce. Damage also Burns {burns}." (burns 14)
//!
//! Since issue #5382 (R5382004, the issue's second "Zenith" row, the Automa-β line's (4)): Tribute 2 is the
//! script's `tribute` (R101, R366) and the Burns the rider (R3540002), N declared as `burns` (R386), both
//! through `crate::automa`; the keywords are catalog data. Through v0.7.0 it printed Tribute 3, Can't Defend,
//! Crater, Pierce and Armor 3 (Radiant 6) and no Rush (`script_before_5382`, R767000); issue #4154 raised its
//! Burns from 5 (Radiant 10) (`script_v0_6_6h`).

use jackioh_engine::prelude::*;

use crate::automa::{automa, before_5382};

pub const ID: &str = "stinkyscapeplus-119";

/// "Tribute 2" (R101).
const TRIBUTE: i32 = 2;
/// "Tribute 3", through v0.7.0.
const TRIBUTE_BEFORE_5382: i32 = 3;
/// The printed Burns of each face, which the catalog declares as `burns` (R386).
const BASE_BURNS: i32 = 7;
const RADIANT_BURNS: i32 = 14;
/// Burns 5 (Radiant 10), through v0.6.6h (issue #4154).
const BASE_BURNS_V0_6_6H: i32 = 5;
const RADIANT_BURNS_V0_6_6H: i32 = 10;

pub fn script() -> CardScripts {
    CardScripts {
        base: automa(Some(TRIBUTE), Some(BASE_BURNS), false),
        radiant: automa(Some(TRIBUTE), Some(RADIANT_BURNS), false),
    }
}

/// R767000: the scripts through v0.7.0, Tribute 3 (issue #5382). `KEPT_SCRIPTS` folds those replays under it.
pub fn script_before_5382() -> CardScripts {
    before_5382(Some(TRIBUTE_BEFORE_5382), Some([BASE_BURNS, RADIANT_BURNS]))
}

/// R767000: Burns 5 (Radiant 10) and Tribute 3 through v0.6.6h (issue #4154): the flag's printed number,
/// which the declared `burns` only moves by a tune, so the replays of those versions fold under it
/// (`KEPT_SCRIPTS`).
pub fn script_v0_6_6h() -> CardScripts {
    before_5382(Some(TRIBUTE_BEFORE_5382), Some([BASE_BURNS_V0_6_6H, RADIANT_BURNS_V0_6_6H]))
}

// S+ #119 Eclipse — SPEC §8.12 row 119.
#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_engine::play_choices::tribute_cost_of;
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    const FODDER: &str = "stand-in (0) 1/1";
    const WALL: &str = "stand-in (0) 40/60"; // strikes back for 40: only Ranged saves an attacker
    const ARMORED: &str = "stand-in (0) 40/60 Armor 5";
    const ATTACK: [i32; 2] = [9, 18];
    const HEALTH: [i32; 2] = [17, 34];

    /// The card on p1's field, p1 to move.
    fn on_field(radiant: bool, enemies: Value) -> Scenario {
        crate::weapon_board("s119", json!({ "field": [{ "def": ID, "radiant": radiant }] }), json!({ "field": enemies }))
    }

    /// The card in hand with `fodder` units to pay its Tribute.
    fn in_hand(radiant: bool, fodder: usize) -> Scenario {
        crate::weapon_board(
            "s119",
            json!({ "hand": [{ "def": ID, "radiant": radiant }], "field": vec![FODDER; fodder] }),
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

    /// Issue #5382 took its Armor and its Crater.
    #[test]
    fn r5382004_it_prints_no_armor_and_no_crater() {
        for radiant in [false, true] {
            let s = on_field(radiant, json!([]));
            assert_eq!(s.stats(ID).armor, 0, "radiant {radiant}");
            assert!(!keywords_of(s.state(), s.card(ID)).contains(&Keyword::Crater), "radiant {radiant}");
        }
    }

    /// Issue #5382 left Pierce on the Radiant face alone: the base face's hit meets the Armor; both burn.
    #[test]
    fn r5382004_only_the_radiant_face_pierces_and_both_burn() {
        for radiant in [false, true] {
            let mut s = on_field(radiant, json!([ARMORED]));
            let wall = s.unit_at(P2, 1).id;
            s.attack(ID, wall.as_str());
            let hit = ATTACK[usize::from(radiant)];
            let dealt = if radiant { hit } else { hit - 5 };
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

    #[test]
    fn r5382004_it_may_defend_since_issue_5382() {
        crate::automa::checks::r5382004_it_may_defend(ID);
    }

    /// R767000: the kept scripts ask the Tribute v0.7.0 asked.
    #[test]
    fn r767000_the_kept_script_asks_the_old_tribute() {
        let kept = script_before_5382();
        for face in [&kept.base, &kept.radiant] {
            assert_eq!(face.flags().tribute, Some(TRIBUTE_BEFORE_5382));
        }
    }

    /// Issue #5382 gave both faces Rush: it attacks a Unit, never the hero, the turn it is played.
    #[test]
    fn r5382004_both_faces_rush_a_unit_the_turn_it_is_played() {
        for radiant in [false, true] {
            let mut s = in_hand(radiant, TRIBUTE as usize);
            play(&mut s, TRIBUTE);
            s.expect_refused(|s| s.attack(ID, "hero"));
            let wall = s.unit_at(P2, 1).id;
            s.attack(ID, wall.as_str());
            assert_eq!(s.stats(wall.as_str()).health, 60 - ATTACK[usize::from(radiant)], "radiant {radiant}");
        }
    }
}
