//! SPEC §8.12 S+ #133.3 Fortnith (R386, R1420, R3535000, R3540002, R3565003, R5382004, R101, R767000,
//! R4292000). The fusion of Fortress and Zenith (S+ #112, #117), with art and a name of its own (R3565003):
//! their keywords and Armor are catalog data, and their Cry is `crate::automa`'s Overload 1, paid once, not
//! stacked (R7368000), which a card added with no Overload does not pay (R5382004); the
//! Burns are the rider (R3540002), `burns` per face (R386), Fortress's and Zenith's summed (R7368000).
//! `script_before_5382` replays Tribute 1 (R101) and no Overload, `script_before_7368` Burns 3 (6),
//! and 11/6 (R767000).

use jackioh_engine::prelude::*;

use crate::automa::{automa, before_5382, burning};

pub const ID: &str = "stinkyscapeplus-133-3";

/// "Tribute 1" (R101; R3565003: the one the two fused cards shared), through v0.7.0.
const TRIBUTE_BEFORE_5382: i32 = 1;

/// R7368000: the sum of Fortress's Burns 2 (4) and Zenith's 2 (4).
const FORTRESS_BURNS: [i32; 2] = [2, 4];
const ZENITH_BURNS: [i32; 2] = [2, 4];
/// Through issue #7368, kept as they were before Fortress burned too (R5382004).
const BURNS_BEFORE_7368: [i32; 2] = [3, 6];

/// R9131007: "Damage Burns."
pub fn script() -> CardScripts {
    burning(None, true)
}

/// R767000: before #9131, "Damage also Burns N" (R3540002).
pub fn script_before_9131() -> CardScripts {
    CardScripts {
        base: automa(None, Some(FORTRESS_BURNS[0] + ZENITH_BURNS[0]), true),
        radiant: automa(None, Some(FORTRESS_BURNS[1] + ZENITH_BURNS[1]), true),
    }
}

/// R767000: the scripts through v0.7.0 (Tribute 1, no Overload).
pub fn script_before_5382() -> CardScripts {
    before_5382(Some(TRIBUTE_BEFORE_5382), Some(BURNS_BEFORE_7368))
}

/// R767000: from v0.7.1 until issue #7368, Burns 3 (6).
pub fn script_before_7368() -> CardScripts {
    CardScripts {
        base: automa(None, Some(BURNS_BEFORE_7368[0]), true),
        radiant: automa(None, Some(BURNS_BEFORE_7368[1]), true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const INGREDIENTS: [&str; 2] = ["stinkyscapeplus-112", "stinkyscapeplus-117"];
    const WALL: &str = "stand-in (0) 40/60"; // strikes back for 40: only Ranged saves an attacker
    const ARMORED: &str = "stand-in (0) 40/60 Armor 5";
    const ATTACK: [i32; 2] = [10, 20];
    const HEALTH: [i32; 2] = [5, 10];

    fn on_field(radiant: bool, enemies: Value) -> Scenario {
        crate::weapon_board("s133-3", json!({ "field": [card_spec(ID, radiant)] }), json!({ "field": enemies }))
    }

    /// The card in hand, p2 holding a wall.
    fn in_hand(radiant: bool) -> Scenario {
        crate::weapon_board("s133-3", json!({ "hand": [card_spec(ID, radiant)] }), json!({ "field": [WALL] }))
    }

    fn burn_of(s: &Scenario, id: &str) -> i32 {
        query::burn_on(s.card(id))
    }

    fn burns(radiant: bool) -> i32 {
        let at = usize::from(radiant);
        FORTRESS_BURNS[at] + ZENITH_BURNS[at]
    }

    /// Stats and Burns follow Fortress's and Zenith's as the catalog prints them now.
    #[test]
    fn r7368000_its_numbers_are_its_two_cards_numbers_summed() {
        crate::register_all();
        let numbers = |id: &str| -> Vec<i32> {
            let def = crate::card_def(id);
            let declared = |key: &str| -> [i32; 2] {
                let params = def.params.clone().unwrap_or_default();
                params.iter().find(|p| p.key == key).map_or([0, 0], |p| [p.base, p.radiant])
            };
            let mut numbers = vec![];
            for face in [&def.base, &def.radiant] {
                numbers.extend([face.attack.unwrap_or(0), face.health.unwrap_or(0)]);
            }
            numbers.extend(declared("burns"));
            numbers
        };
        let [first, second, fused] = ["stinkyscapeplus-112", "stinkyscapeplus-117", ID].map(numbers);
        let summed: Vec<i32> = first.iter().zip(&second).map(|(a, b)| a + b).collect();
        assert_eq!(fused, summed);
        assert_eq!(fused[4..6], [burns(false), burns(true)]);
        assert_eq!(fused[..4], [ATTACK[0], HEALTH[0], ATTACK[1], HEALTH[1]]);
        let overload = crate::card_def(ID).params.unwrap_or_default();
        let overload = overload.iter().find(|p| p.key == "mana").map(|p| [p.base, p.radiant]);
        assert_eq!(overload, Some([1, 1]), "its Overload is paid once, not stacked");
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
        crate::automa::checks::r5382004_it_asks_no_tribute(ID);
    }

    #[test]
    fn r5382004_its_cry_overloads_1() {
        crate::automa::checks::r5382004_its_cry_overloads_its_controller(ID, 1);
    }

    #[test]
    fn r5382004_added_with_no_overload_it_pays_none() {
        crate::automa::checks::r5382004_added_with_no_overload_its_cry_pays_none(ID);
    }

    #[test]
    fn armor_is_printed() {
        assert_eq!(on_field(false, json!([])).stats(ID).armor, 3);
        assert_eq!(on_field(true, json!([])).stats(ID).armor, 6);
    }

    /// The base face's hit meets the Armor (Pierce is Radiant's alone); both burn.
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
    fn r3565003_burns_the_hero_too() {
        for radiant in [false, true] {
            let mut s = on_field(radiant, json!([]));
            s.attack(ID, "hero");
            s.expect_health(P2, HERO_HEALTH - ATTACK[usize::from(radiant)]);
            assert_eq!(query::hero_burn_of(s.state(), P2), burns(radiant), "radiant {radiant}");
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
    fn r3565003_carries_both_fused_cards_keywords() {
        crate::register_all();
        let fused = crate::card_def(ID);
        for ingredient in INGREDIENTS {
            let card = crate::card_def(ingredient);
            for (radiant, face, of) in [(false, &fused.base, &card.base), (true, &fused.radiant, &card.radiant)] {
                for keyword in &of.keywords {
                    assert!(face.keywords.contains(keyword), "radiant {radiant}: {ID} lacks {keyword:?} of {ingredient}");
                }
            }
        }
    }

    #[test]
    fn r5382004_a_spell_reaches_it_since_issue_5382() {
        crate::automa::checks::r5382004_a_spell_reaches_it(ID);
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

    /// Both faces have Rush: it attacks a Unit, never the hero, the turn it is played.
    #[test]
    fn r5382004_both_faces_rush_a_unit_the_turn_it_is_played() {
        for radiant in [false, true] {
            let mut s = in_hand(radiant);
            s.play(ID, json!({ "zone": 1 }));
            s.expect_refused(|s| s.attack(ID, "hero"));
            let wall = s.unit_at(P2, 1).id;
            s.attack(ID, wall.as_str());
            assert_eq!(s.stats(wall.as_str()).health, 60 - ATTACK[usize::from(radiant)], "radiant {radiant}");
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
