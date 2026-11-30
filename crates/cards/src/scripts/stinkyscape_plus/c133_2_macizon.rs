//! SPEC §8.12 S+ #133.2 Macizon (R386, R1420, R3535000, R3540002, R3565003): (1) Unit, Mindustrial, Token, Automa-ζ, a card of the held
//! Stinkyscape+ set.
//! 5/3  
//! **Immutable**  
//! **Immune to spells**  
//! **Ranged**  
//! **Pierce**  
//! **Flying**  
//! **Rush**  
//! **Can’t Defend**  
//! Damage also **Burns 1**  
//! \~\~\~  
//! 10/6  
//! **Immutable**  
//! **Immune to spells**  
//! **Ranged**  
//! **Rush**  
//! **Pierce**  
//! **Flying**  
//! **Can’t Defend**  
//! Damage also **Burns 2**
//!
//! The fusion of Mace and Horizon (S+ #111, #116), with art and a name of its own (R3565003). Its
//! keywords are catalog data; "Damage also Burns N" is the rider (R3540002), N declared as `burns` per face
//! (R386), as Mace's is. Issue #4292 took the Radiant face's Reborn, catalog data (R767000): it was
//! Horizon's, which keeps it, so this face is the two cards' union less Reborn (R4292000).
//! Since issue #5382 (R5382004) it prints Rush, Flying and Ranged and, on the Radiant face, Pierce, the two cards'
//! union again (R4292000's cut gone): no Immutable, Immune to Spells or Can't Defend, card data (R767000).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-133-2";

/// The printed Burns of each face, which the catalog declares as `burns` (R386); the engine reads the flag
/// through `declared_or`, which moves it only by what a tune moved the declared number.
const BASE_BURNS: i32 = 1;
const RADIANT_BURNS: i32 = 2;

/// R3540002: "Damage also Burns N" as the `burnsOnDamage` flag.
fn rides(burns: i32) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            burns_on_damage: Some(burns),
            ..StaticFlags::default()
        }),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: rides(BASE_BURNS),
        radiant: rides(RADIANT_BURNS),
    }
}

// S+ #133.2 Macizon — SPEC §8.12 row 133.2.
#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    /// The two cards it is the fusion of (S+ #111 and #116).
    const INGREDIENTS: [&str; 2] = ["stinkyscapeplus-111", "stinkyscapeplus-116"];
    const FODDER: &str = "stand-in (0) 1/1";
    const WALL: &str = "stand-in (0) 40/60"; // strikes back for 40: only Ranged saves an attacker
    const ARMORED: &str = "stand-in (0) 40/60 Armor 5";
    const ATTACK: [i32; 2] = [5, 10];
    const HEALTH: [i32; 2] = [3, 6];

    /// The card on p1's field, p1 to move.
    fn on_field(radiant: bool, enemies: Value) -> Scenario {
        crate::weapon_board("s133-2", json!({ "field": [{ "def": ID, "radiant": radiant }] }), json!({ "field": enemies }))
    }

    /// The card in hand with `fodder` units to pay its Tribute.
    fn in_hand(radiant: bool, fodder: usize) -> Scenario {
        crate::weapon_board(
            "s133-2",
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

    /// Issue #5382 left Pierce on the Radiant face alone: the base face's hit meets the Armor; both burn.
    #[test]
    fn r3565003_r5382004_only_the_radiant_face_pierces_and_both_burn_1_per_hit() {
        for radiant in [false, true] {
            let mut s = on_field(radiant, json!([ARMORED]));
            let wall = s.unit_at(P2, 1).id;
            s.attack(ID, wall.as_str());
            let hit = ATTACK[usize::from(radiant)];
            let dealt = if radiant { hit } else { (hit - 5).max(0) };
            assert_eq!(s.stats(wall.as_str()).health, 60 - dealt, "radiant {radiant}");
            if dealt > 0 {
                assert_eq!(burn_of(&s, wall.as_str()), burns(radiant), "radiant {radiant}");
            }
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
                // R4292000: the Radiant face drops Horizon's Reborn, which the next test proves.
                let kept = of.keywords.iter().filter(|keyword| !(radiant && **keyword == Keyword::Reborn));
                for keyword in kept {
                    assert!(face.keywords.contains(keyword), "radiant {radiant}: {ID} lacks {keyword:?} of {ingredient}");
                }
            }
        }
    }

    /// R4292000 took Horizon's Reborn off this Radiant face; since issue #5382 (R5382004) Horizon prints none
    /// either, and both Radiant faces print Pierce: the face is the two cards' union again.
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
