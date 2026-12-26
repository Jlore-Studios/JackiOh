//! SPEC §8.12 S+ #119 Eclipse (R1420, R3535000, R5382004, R101, R366, R3540002, R767000, R783002,
//! R783000, R346, R783010, R386). Tribute 2 is the script's `tribute` (R101, R366) and the Burn the rider (R9131007), both through `crate::automa`. `script_before_5382` replays Tribute 3;
//! `script_v0_6_6h` the older Burns 5 (Radiant 10).

use jackioh_engine::prelude::*;

use crate::automa::{automa, before_5382, burning};

pub const ID: &str = "stinkyscapeplus-119";

const TRIBUTE: i32 = 1;
const TRIBUTE_BEFORE_9280: i32 = 2;
const TRIBUTE_BEFORE_5382: i32 = 3;
const BASE_BURNS: i32 = 7;
const RADIANT_BURNS: i32 = 14;
/// Burns 5 (Radiant 10), through v0.6.6h.
const BASE_BURNS_V0_6_6H: i32 = 5;
const RADIANT_BURNS_V0_6_6H: i32 = 10;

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

/// R767000: Burns 5 (Radiant 10) and Tribute 3 through v0.6.6h: the flag's printed number, which `burns` only
/// moves by a tune.
pub fn script_v0_6_6h() -> CardScripts {
    before_5382(Some(TRIBUTE_BEFORE_5382), Some([BASE_BURNS_V0_6_6H, RADIANT_BURNS_V0_6_6H]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_engine::play_choices::tribute_cost_of;
    use crate::testing::*;

    const FODDER: &str = "stand-in (0) 1/1";
    const WALL: &str = "stand-in (0) 40/60"; // strikes back for 40: only Ranged saves an attacker
    const ARMORED: &str = "stand-in (0) 40/60 Armor 5";
    const ATTACK: [i32; 2] = [9, 18];
    const HEALTH: [i32; 2] = [17, 34];

    fn on_field(radiant: bool, enemies: Value) -> Scenario {
        crate::weapon_board("s119", json!({ "field": [card_spec(ID, radiant)] }), json!({ "field": enemies }))
    }

    /// In hand, with `fodder` units to pay its Tribute.
    fn in_hand(radiant: bool, fodder: usize) -> Scenario {
        crate::weapon_board(
            "s119",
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

    /// Its Armor and Crater are gone.
    #[test]
    fn r5382004_it_prints_no_armor_and_no_crater() {
        for radiant in [false, true] {
            let s = on_field(radiant, json!([]));
            assert_eq!(s.stats(ID).armor, 0, "radiant {radiant}");
            assert!(!keywords_of(s.state(), s.card(ID)).contains(&Keyword::Crater), "radiant {radiant}");
        }
    }

    /// The base face's hit meets the Armor (Pierce is Radiant's alone); both burn.
    #[test]
    fn r5382004_r9131007_only_the_radiant_face_pierces_and_both_burn_as_much_as_they_deal() {
        for radiant in [false, true] {
            let mut s = on_field(radiant, json!([ARMORED]));
            let wall = s.unit_at(P2, 1).id;
            s.attack(ID, wall.as_str());
            let hit = ATTACK[usize::from(radiant)];
            let dealt = if radiant { hit } else { hit - 5 };
            assert_eq!(s.stats(wall.as_str()).health, 60 - dealt, "radiant {radiant}");
            assert_eq!(burn_of(&s, wall.as_str()), dealt, "radiant {radiant}: what got past Armor");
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
    fn r9131007_a_buffed_attack_burns_as_much_more() {
        for radiant in [false, true] {
            let mut s = on_field(radiant, json!([WALL]));
            s.card_mut(ID).buffs.attack = 3;
            let wall = s.unit_at(P2, 1).id;
            s.attack(ID, wall.as_str());
            assert_eq!(query::burn_on(s.card(wall.as_str())), ATTACK[usize::from(radiant)] + 3, "radiant {radiant}");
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
    fn r5382004_it_may_defend_since_issue_5382() {
        crate::automa::checks::r5382004_it_may_defend(ID);
    }

    #[test]
    fn r767000_the_kept_script_asks_the_old_tribute() {
        let kept = script_before_5382();
        for face in [&kept.base, &kept.radiant] {
            assert_eq!(face.flags().tribute, Some(TRIBUTE_BEFORE_5382));
        }
    }

    /// Both faces have Rush: it attacks a Unit, never the hero, the turn it is played.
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
