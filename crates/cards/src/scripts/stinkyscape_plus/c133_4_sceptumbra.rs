//! SPEC §8.12 S+ #133.4 Sceptumbra (R101, R386, R1420, R3535000, R3540002, R3565003, R5382004, R4292000,
//! R767000, R636, R5888009). The fusion of Scepter and Antumbra (S+ #113, #118), with art and a name of its
//! own (R3565003). Tribute 1 is the one the two share (R101), through `crate::automa`; the Burns are the
//! rider (R3540002), `burns` per face (R386), Scepter's and Antumbra's summed (R7368000).
//! `script_before_5382` replays Tribute 2 and `script_before_7368` Burns 4 (8) (R767000).

use jackioh_engine::prelude::*;

use crate::automa::{automa, before_5382, burning};

pub const ID: &str = "stinkyscapeplus-133-4";

/// "Tribute 1" (R101; R3565003: the one the two fused cards share).
const TRIBUTE: i32 = 1;
const TRIBUTE_BEFORE_5382: i32 = 2;

/// R7368000: the sum of Scepter's Burns 3 (6) and Antumbra's 4 (8).
const SCEPTER_BURNS: [i32; 2] = [3, 6];
const ANTUMBRA_BURNS: [i32; 2] = [4, 8];
/// Through issue #7368, kept as they were before Scepter burned too (R5382004).
const BURNS_BEFORE_7368: [i32; 2] = [4, 8];

/// R9131007: "Damage Burns."
pub fn script() -> CardScripts {
    burning(Some(TRIBUTE), false)
}

/// R767000: before #9131, "Damage also Burns N" (R3540002).
pub fn script_before_9131() -> CardScripts {
    CardScripts {
        base: automa(Some(TRIBUTE), Some(SCEPTER_BURNS[0] + ANTUMBRA_BURNS[0]), false),
        radiant: automa(Some(TRIBUTE), Some(SCEPTER_BURNS[1] + ANTUMBRA_BURNS[1]), false),
    }
}

/// R767000: the scripts through v0.7.0 (Tribute 2).
pub fn script_before_5382() -> CardScripts {
    before_5382(Some(TRIBUTE_BEFORE_5382), Some(BURNS_BEFORE_7368))
}

/// R767000: from v0.7.1 until issue #7368, Burns 4 (8).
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

    const INGREDIENTS: [&str; 2] = ["stinkyscapeplus-113", "stinkyscapeplus-118"];
    const FODDER: &str = "stand-in (0) 1/1";
    const WALL: &str = "stand-in (0) 40/60"; // strikes back for 40: only Ranged saves an attacker
    const ARMORED: &str = "stand-in (0) 40/60 Armor 5";
    const ATTACK: [i32; 2] = [13, 26];
    const HEALTH: [i32; 2] = [16, 32];

    fn on_field(radiant: bool, enemies: Value) -> Scenario {
        crate::weapon_board("s133-4", json!({ "field": [card_spec(ID, radiant)] }), json!({ "field": enemies }))
    }

    /// In hand, with `fodder` units to pay its Tribute.
    fn in_hand(radiant: bool, fodder: usize) -> Scenario {
        crate::weapon_board(
            "s133-4",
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
        SCEPTER_BURNS[at] + ANTUMBRA_BURNS[at]
    }

    /// Stats, Burns follow Scepter's and Antumbra's as the catalog prints them now.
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
        let [first, second, fused] = ["stinkyscapeplus-113", "stinkyscapeplus-118", ID].map(numbers);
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
    fn r3565003_r5382004_tribute_1_is_required() {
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

    /// R3565003: Scepter's Armor, 3 and 6 since #5888.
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
    fn windfury_attacks_twice_and_no_third() {
        let mut s = on_field(false, json!([WALL]));
        let wall = s.unit_at(P2, 1).id;
        s.attack(ID, wall.as_str());
        s.attack(ID, wall.as_str());
        assert_eq!(s.stats(wall.as_str()).health, 60 - 2 * ATTACK[0]);
        s.expect_refused(|s| s.attack(ID, wall.as_str()));
    }

    /// R3565003, R5382004: each face is the two cards' union.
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

    /// R4292000 took Scepter's Rush off this Radiant face; it prints Rush on both faces now, as Scepter's
    /// Radiant face and both of Antumbra's do.
    #[test]
    fn r4292000_r5382004_the_radiant_face_takes_scepter_s_rush_back() {
        crate::register_all();
        let rush = |id: &str| crate::card_def(id).radiant.keywords.contains(&Keyword::Rush);
        assert!(rush(INGREDIENTS[0]), "{} keeps Rush", INGREDIENTS[0]);
        assert!(rush(ID), "{ID} prints Rush again");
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
            let mut s = in_hand(radiant, TRIBUTE as usize);
            play(&mut s, TRIBUTE);
            s.expect_refused(|s| s.attack(ID, "hero"));
            let wall = s.unit_at(P2, 1).id;
            s.attack(ID, wall.as_str());
            assert_eq!(s.stats(wall.as_str()).health, 60 - ATTACK[usize::from(radiant)], "radiant {radiant}");
        }
    }

    #[test]
    fn r767000_the_kept_script_asks_the_old_tribute() {
        let kept = script_before_5382();
        for face in [&kept.base, &kept.radiant] {
            assert_eq!(face.flags().tribute, Some(TRIBUTE_BEFORE_5382));
        }
    }
}
