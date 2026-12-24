//! SPEC §8.12 S+ #133.5 Reignclipse (R101, R386, R1420, R3535000, R3540002, R3565003, R4293000, R5382004,
//! R767000, R4292000, R63, R102, R783010). The fusion of Reign and Eclipse (S+ #114, #119), with art and a
//! name of its own (R3565003). Tribute 2 is the one the two share (R101), through `crate::automa`; keywords
//! are their union, with one Armor, Reign's, as Eclipse prints none (R4293000); the Burns are one rider
//! (R3540002), `burns` per face (R386), Reign's 4 (8) and Eclipse's 7 (14) summed (R4293000, R7368000).
//! `script_before_5382` replays Tribute 3 and `script_before_7368` Burns 9 (18) (R767000).

use jackioh_engine::prelude::*;

use crate::automa::{automa, before_5382, burning};

pub const ID: &str = "stinkyscapeplus-133-5";

/// "Tribute 2" (R101; R3565003: the one the two fused cards share).
const TRIBUTE: i32 = 2;
const TRIBUTE_BEFORE_5382: i32 = 3;

/// R3565003, R7368000: each fused card's Burns, Reign's 4 (8) and Eclipse's 7 (14), which one rider sums as a Fuse does (R102).
const REIGN_BURNS: [i32; 2] = [4, 8];
const ECLIPSE_BURNS: [i32; 2] = [7, 14];
/// Through issue #7368, Eclipse's 5 (10) of before issue #4154 still in the sum.
const BURNS_BEFORE_7368: [i32; 2] = [9, 18];

/// R9131007: "Damage Burns."
pub fn script() -> CardScripts {
    burning(Some(TRIBUTE), false)
}

/// R767000: before #9131, "Damage also Burns N" (R3540002).
pub fn script_before_9131() -> CardScripts {
    CardScripts {
        base: automa(Some(TRIBUTE), Some(REIGN_BURNS[0] + ECLIPSE_BURNS[0]), false),
        radiant: automa(Some(TRIBUTE), Some(REIGN_BURNS[1] + ECLIPSE_BURNS[1]), false),
    }
}

/// R767000: the scripts through v0.7.0 (Tribute 3).
pub fn script_before_5382() -> CardScripts {
    before_5382(Some(TRIBUTE_BEFORE_5382), Some(BURNS_BEFORE_7368))
}

/// R767000: from v0.7.1 until issue #7368, Burns 9 (18).
pub fn script_before_7368() -> CardScripts {
    CardScripts {
        base: automa(Some(TRIBUTE), Some(BURNS_BEFORE_7368[0]), false),
        radiant: automa(Some(TRIBUTE), Some(BURNS_BEFORE_7368[1]), false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_engine::play_choices::tribute_cost_of;
    use crate::testing::*;

    const INGREDIENTS: [&str; 2] = ["stinkyscapeplus-114", "stinkyscapeplus-119"];
    const FODDER: &str = "stand-in (0) 1/1";
    const WALL: &str = "stand-in (0) 40/60"; // strikes back for 40: only Ranged saves an attacker
    const ARMORED: &str = "stand-in (0) 40/60 Armor 5";
    const ATTACK: [i32; 2] = [21, 42];
    const HEALTH: [i32; 2] = [25, 50];

    fn on_field(radiant: bool, enemies: Value) -> Scenario {
        crate::weapon_board("s133-5", json!({ "field": [card_spec(ID, radiant)] }), json!({ "field": enemies }))
    }

    /// In hand, with `fodder` units to pay its Tribute.
    fn in_hand(radiant: bool, fodder: usize) -> Scenario {
        crate::weapon_board(
            "s133-5",
            json!({ "hand": [card_spec(ID, radiant)], "field": vec![FODDER; fodder] }),
            json!({ "field": [WALL] }),
        )
    }

    fn play(s: &mut Scenario, tribute: i32) {
        let tributes: Vec<String> = (1..=tribute).map(|lane| s.unit_at(P1, lane).id).collect();
        let opts = if tributes.is_empty() { json!({ "zone": 1 }) } else { json!({ "zone": 1, "tributes": tributes }) };
        s.play(ID, opts);
    }

    fn burn_of(s: &Scenario, id: &str) -> i32 {
        query::burn_on(s.card(id))
    }

    fn burns(radiant: bool) -> i32 {
        let at = usize::from(radiant);
        REIGN_BURNS[at] + ECLIPSE_BURNS[at]
    }

    /// Stats, Burns follow Reign's and Eclipse's as the catalog prints them now.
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
        let [first, second, fused] = ["stinkyscapeplus-114", "stinkyscapeplus-119", ID].map(numbers);
        let summed: Vec<i32> = first.iter().zip(&second).map(|(a, b)| a + b).collect();
        assert_eq!(fused, summed);
        assert_eq!(fused[4..6], [burns(false), burns(true)]);
        assert_eq!(fused[..4], [ATTACK[0], HEALTH[0], ATTACK[1], HEALTH[1]]);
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
    fn r3565003_r5382004_tribute_2_is_required() {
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

    /// R4293000, R5382004: one Armor, Reign's 5 (Radiant 10), as Eclipse prints none.
    #[test]
    fn r4293000_r5382004_one_armor_reign_s() {
        for (radiant, armor) in [(false, 5), (true, 10)] {
            assert_eq!(on_field(radiant, json!([])).stats(ID).armor, armor, "radiant {radiant}");
        }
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
            if ATTACK[usize::from(radiant)] >= HERO_HEALTH {
                // The hit kills the hero, and a rider follows only a target that survived (R3540002).
                assert!(s.state().result.is_some(), "radiant {radiant}");
                continue;
            }
            s.expect_health(P2, HERO_HEALTH - ATTACK[usize::from(radiant)]);
            assert_eq!(query::hero_burn_of(s.state(), P2), burns(radiant), "radiant {radiant}");
        }
    }

    #[test]
    fn r4293000_the_declared_burns_is_the_sum_and_moves_it() {
        for radiant in [false, true] {
            let s = on_field(radiant, json!([]));
            let declared = param_value(s.state(), Some(s.card(ID)), "burns", ParamValueOptions::default());
            assert_eq!(declared, burns(radiant), "radiant {radiant}");
            let mut s = on_field(radiant, json!([WALL]));
            let moved = crate::upgrade_number(&mut s, ID, "burns");
            assert_eq!(moved, burns(radiant) + 1, "radiant {radiant}");
            let wall = s.unit_at(P2, 1).id;
            s.attack(ID, wall.as_str());
            assert_eq!(burn_of(&s, wall.as_str()), burns(radiant) + 1, "radiant {radiant}");
        }
    }

    #[test]
    fn r4293000_prints_one_armor_and_one_burns_line() {
        crate::register_all();
        let def = crate::card_def(ID);
        for (radiant, face, armor, text) in [
            (
                false,
                &def.base,
                5,
                "Tribute 2, Rush, Windfury, Flying, Ranged, Cleave, Armor 5\nDamage also Burns {burns}.",
            ),
            (
                true,
                &def.radiant,
                10,
                "Tribute 2, Rush, Windfury, Flying, Ranged, Pierce, Cleave, Armor 10\nDamage also Burns {burns}.",
            ),
        ] {
            let armors: Vec<_> = face
                .keywords
                .iter()
                .filter(|keyword| matches!(keyword, Keyword::Armor { .. }))
                .collect();
            assert_eq!(armors.len(), 1, "radiant {radiant}");
            assert_eq!(armors[0], &Keyword::Armor { n: armor }, "radiant {radiant}");
            assert_eq!(face.text, text, "radiant {radiant}");
        }
        let params = def.params.clone().unwrap_or_default();
        assert_eq!(params.len(), 1, "one declared number");
        assert_eq!(params[0].key, "burns");
        assert_eq!([params[0].base, params[0].radiant], [11, 22]);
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
    fn cleave_burns_both_neighbours() {
        for radiant in [false, true] {
            let mut s = on_field(radiant, json!([WALL, WALL, WALL]));
            let lanes = [1, 2, 3].map(|lane| s.unit_at(P2, lane).id);
            s.attack(ID, lanes[1].as_str());
            for id in &lanes {
                assert_eq!(s.stats(id.as_str()).health, 60 - ATTACK[usize::from(radiant)], "radiant {radiant}");
                assert_eq!(burn_of(&s, id.as_str()), burns(radiant), "radiant {radiant}");
            }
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
                    // The two Armors print as one Armor of their sum (R4293000); that test covers Armor.
                    if matches!(keyword, Keyword::Armor { .. }) {
                        continue;
                    }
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
            // 12 gets past either face's Armor (5, Radiant 10).
            let mut s = on_field(radiant, json!(["stand-in (0) 3/9", "stand-in (0) 12/9 Ranged"]));
            s.end_turn();
            let (grounded, ranged) = (s.unit_at(P2, 1).id, s.unit_at(P2, 2).id);
            s.expect_refused(|s| s.attack(grounded.as_str(), ID));
            s.attack(ranged.as_str(), ID);
            let left = s.unit(P1, 1).map_or(0, |unit| s.stats(&unit).health);
            assert!(left < HEALTH[usize::from(radiant)], "radiant {radiant}: the Ranged attacker reached it");
            // A Flying attacker reaches it too.
            let mut s = on_field(radiant, json!(["stand-in (0) 12/9 Flying"]));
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

    /// Its Crater is gone: its zone stays open.
    #[test]
    fn r5382004_it_locks_no_zone() {
        for radiant in [false, true] {
            let mut s = in_hand(radiant, TRIBUTE as usize);
            play(&mut s, TRIBUTE);
            assert!(!s.state().players[P1].locks.units[0], "radiant {radiant}");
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

    #[test]
    fn r767000_the_kept_script_asks_tribute_3() {
        let kept = script_before_5382();
        for face in [&kept.base, &kept.radiant] {
            assert_eq!(face.flags().tribute, Some(TRIBUTE_BEFORE_5382));
        }
    }
}
