//! SPEC §8.12 S+ #133.2 Macizon (R1420, R3535000, R3540002, R3565003, R4292000, R5382004, R767000,
//! R346). The fusion of Mace and Horizon (S+ #111, #116), with art and a name of its own (R3565003). Keywords
//! are catalog data; "Damage Burns" is Mace's rider (R9131007), before #9131 a number (R3540002, `script_before_9131`).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-133-2";

/// The printed Burns of each face, the catalog's `burns` (R386); the engine reads the flag via `declared_or`.
const BASE_BURNS: i32 = 1;
const RADIANT_BURNS: i32 = 2;

fn rides(burns: i32) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            burns_on_damage: Some(burns),
            ..StaticFlags::default()
        }),
        ..Script::default()
    }
}

/// R9131007: "Damage Burns."
pub fn script() -> CardScripts {
    let face = || Script {
        static_flags: Some(StaticFlags {
            damage_also_burns: Some(true),
            ..StaticFlags::default()
        }),
        ..Script::default()
    };
    CardScripts {
        base: face(),
        radiant: face(),
    }
}

/// R767000: before #9131, "Damage also Burns N" (R3540002).
pub fn script_before_9131() -> CardScripts {
    CardScripts {
        base: rides(BASE_BURNS),
        radiant: rides(RADIANT_BURNS),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const INGREDIENTS: [&str; 2] = ["stinkyscapeplus-111", "stinkyscapeplus-116"];
    const FODDER: &str = "stand-in (0) 1/1";
    const WALL: &str = "stand-in (0) 40/60"; // strikes back for 40: only Ranged saves an attacker
    const ARMORED: &str = "stand-in (0) 40/60 Armor 3";
    const ARMOR: i32 = 3;
    const ATTACK: [i32; 2] = [5, 10];
    const HEALTH: [i32; 2] = [3, 6];

    fn on_field(radiant: bool, enemies: Value) -> Scenario {
        crate::weapon_board("s133-2", json!({ "field": [card_spec(ID, radiant)] }), json!({ "field": enemies }))
    }

    /// In hand, with `fodder` units to pay its Tribute.
    fn in_hand(radiant: bool, fodder: usize) -> Scenario {
        crate::weapon_board(
            "s133-2",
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

    /// The base face's hit meets the Armor (Pierce is Radiant's alone); each face burns its own number.
    #[test]
    fn r3565003_r5382004_r9131007_only_the_radiant_face_pierces_and_each_face_burns_as_much_as_it_deals() {
        for radiant in [false, true] {
            let mut s = on_field(radiant, json!([ARMORED]));
            let wall = s.unit_at(P2, 1).id;
            s.attack(ID, wall.as_str());
            let hit = ATTACK[usize::from(radiant)];
            let dealt = if radiant { hit } else { hit - ARMOR };
            assert_eq!(s.stats(wall.as_str()).health, 60 - dealt, "radiant {radiant}");
            assert_eq!(burn_of(&s, wall.as_str()), dealt, "radiant {radiant}: what got past Armor");
        }
    }

    #[test]
    fn r3565003_r9131007_burns_the_hero_too() {
        for radiant in [false, true] {
            let mut s = on_field(radiant, json!([]));
            s.attack(ID, "hero");
            s.expect_health(P2, HERO_HEALTH - ATTACK[usize::from(radiant)]);
            assert_eq!(query::hero_burn_of(s.state(), P2), ATTACK[usize::from(radiant)], "radiant {radiant}");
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
    fn r3565003_carries_both_fused_cards_keywords() {
        crate::register_all();
        let fused = crate::card_def(ID);
        for ingredient in INGREDIENTS {
            let card = crate::card_def(ingredient);
            for (radiant, face, of) in [(false, &fused.base, &card.base), (true, &fused.radiant, &card.radiant)] {
                // R4292000: the Radiant face drops Horizon's Reborn, which the next test proves.
                let kept = of.keywords.iter().filter(|keyword| !(radiant && **keyword == Keyword::Reborn));
                for keyword in kept {
                    assert!(face.keywords.contains(keyword), "radiant {radiant}: {ID} lacks {keyword:?} of {ingredient}");
                }
            }
        }
    }

    /// R4292000 took Horizon's Reborn off this Radiant face; Horizon prints none either now, and both Radiant
    /// faces print Pierce: the face is the two cards' union again.
    #[test]
    fn r4292000_r5382004_the_radiant_face_is_the_union_again() {
        crate::register_all();
        let reborn = |id: &str| crate::card_def(id).radiant.keywords.contains(&Keyword::Reborn);
        assert!(!reborn(INGREDIENTS[1]) && !reborn(ID));
        let pierce = |id: &str| crate::card_def(id).radiant.keywords.contains(&Keyword::Pierce);
        assert!(pierce(INGREDIENTS[1]) && pierce(ID));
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

    #[test]
    fn rush_hits_a_unit_not_the_hero_on_both_faces() {
        for radiant in [false, true] {
            let mut s = in_hand(radiant, 0);
            play(&mut s, 0);
            s.expect_refused(|s| s.attack(ID, "hero"));
            let wall = s.unit_at(P2, 1).id;
            s.attack(ID, wall.as_str());
            assert_eq!(s.stats(wall.as_str()).health, 60 - ATTACK[usize::from(radiant)], "radiant {radiant}");
            assert_eq!(s.stats(ID).health, HEALTH[usize::from(radiant)], "radiant {radiant}: Ranged takes no strike back");
        }
    }
}
