//! SPEC §8.12 S+ #133.3 Fortnith (R386, R1420, R3535000, R3540002, R3565003, R5382004): (2) Unit, Mindustrial,
//! Token, Automa-ζ, a card of the Stinkyscape+ set.
//!   Base:    "Rush, Flying, Ranged, Armor 3. Damage also Burns {burns}. Cry: Overload ({mana})." (burns 3)
//!   Radiant: "Rush, Flying, Ranged, Pierce, Armor 6. Damage also Burns {burns}. Cry: Overload ({mana})."
//!
//! The fusion of Fortress and Zenith (S+ #112, #117), with art and a name of its own (R3565003): since issue
//! #5382 it carries their keywords and Armor, catalog data, and their shared Cry, `crate::automa`'s Overload 1,
//! which a card added with no Overload does not pay (R5382004); "Damage also Burns N" is the rider (R3540002),
//! N declared as `burns` per face (R386). Through v0.7.0 it printed Tribute 1, Immutable, Immune to Spells,
//! Can't Defend, Pierce on both faces and Armor 2 (Radiant 4), with no Rush and no Overload
//! (`script_before_5382`, R767000).

use jackioh_engine::prelude::*;

use crate::automa::{automa, before_5382};

pub const ID: &str = "stinkyscapeplus-133-3";

/// "Tribute 1" (R101; R3565003: the one Tribute the two fused cards shared), through v0.7.0.
const TRIBUTE_BEFORE_5382: i32 = 1;

/// The printed Burns of each face, which the catalog declares as `burns` (R386).
const BASE_BURNS: i32 = 3;
const RADIANT_BURNS: i32 = 6;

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

// S+ #133.3 Fortnith — SPEC §8.12 row 133.3.
#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    /// The two cards it is the fusion of (S+ #112 and #117).
    const INGREDIENTS: [&str; 2] = ["stinkyscapeplus-112", "stinkyscapeplus-117"];
    const WALL: &str = "stand-in (0) 40/60"; // strikes back for 40: only Ranged saves an attacker
    const ARMORED: &str = "stand-in (0) 40/60 Armor 5";
    const ATTACK: [i32; 2] = [11, 22];
    const HEALTH: [i32; 2] = [6, 12];

    /// The card on p1's field, p1 to move.
    fn on_field(radiant: bool, enemies: Value) -> Scenario {
        crate::weapon_board("s133-3", json!({ "field": [{ "def": ID, "radiant": radiant }] }), json!({ "field": enemies }))
    }

    /// The card in hand, p2 holding a wall.
    fn in_hand(radiant: bool) -> Scenario {
        crate::weapon_board("s133-3", json!({ "hand": [{ "def": ID, "radiant": radiant }] }), json!({ "field": [WALL] }))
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
        }
    }

    #[test]
    fn r5382004_it_may_defend_since_issue_5382() {
        crate::automa::checks::r5382004_it_may_defend(ID);
    }

    /// Issue #5382 gave both faces Rush: it attacks a Unit, never the hero, the turn it is played.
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
