//! SPEC §8.12 S+ #113 Scepter, a card of the Stinkyscape+ set (R1420, R3535000). Built by S12 (#3545).
//!   Base:    "Tribute 1, Windfury, Ranged, Armor 4. Damage also Burns {burns}." (burns 3)
//!   Radiant: "Tribute 1, Rush, Windfury, Ranged, Armor 8. Damage also Burns {burns}." (burns 6)
//!
//! Since issue #5382 (R5382004): Tribute 1 is the script's `tribute` (R101, R366) and the Burns the rider
//! (R3540002), N declared as `burns` (R386), both through `crate::automa`; the keywords and the Armor are
//! catalog data. Through v0.7.0 it printed Tribute 2, Immutable, Immune to Spells, Pierce and Armor 3 on
//! both faces, with no Burns (`script_before_5382`, R767000).

use jackioh_engine::prelude::*;

use crate::automa::{automa, before_5382};

pub const ID: &str = "stinkyscapeplus-113";

/// "Tribute 1" (R101).
const TRIBUTE: i32 = 1;
/// "Tribute 2", through v0.7.0.
const TRIBUTE_BEFORE_5382: i32 = 2;
/// The printed Burns of each face, which the catalog declares as `burns` (R386).
const BASE_BURNS: i32 = 3;
const RADIANT_BURNS: i32 = 6;

pub fn script() -> CardScripts {
    CardScripts {
        base: automa(Some(TRIBUTE), Some(BASE_BURNS), false),
        radiant: automa(Some(TRIBUTE), Some(RADIANT_BURNS), false),
    }
}

/// R767000: the scripts through v0.7.0, Tribute 2 and no Burns (issue #5382). `KEPT_SCRIPTS` folds those
/// replays under it.
pub fn script_before_5382() -> CardScripts {
    before_5382(Some(TRIBUTE_BEFORE_5382), None)
}

// S+ #113 Scepter — SPEC §8.12 row 113.
#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_engine::play_choices::tribute_cost_of;
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    const FODDER: &str = "stand-in (0) 1/1";
    const WALL: &str = "stand-in (0) 40/60"; // strikes back for 40: only Ranged saves an attacker
    const ARMORED: &str = "stand-in (0) 40/60 Armor 5";
    const ATTACK: [i32; 2] = [8, 16];
    const HEALTH: [i32; 2] = [5, 10];

    /// The card on p1's field, p1 to move.
    fn on_field(radiant: bool, enemies: Value) -> Scenario {
        crate::weapon_board("s113", json!({ "field": [{ "def": ID, "radiant": radiant }] }), json!({ "field": enemies }))
    }

    /// The card in hand with `fodder` units to pay its Tribute.
    fn in_hand(radiant: bool, fodder: usize) -> Scenario {
        crate::weapon_board(
            "s113",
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
    fn r5382004_tribute_1_is_paid_in_units() {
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

    #[test]
    fn armor_is_printed() {
        assert_eq!(on_field(false, json!([])).stats(ID).armor, 4);
        assert_eq!(on_field(true, json!([])).stats(ID).armor, 8);
    }

    /// Issue #5382 took its Pierce and gave it Burns: Armor takes its hit, and its damage Burns.
    #[test]
    fn r5382004_armor_takes_its_hit_and_it_burns() {
        for radiant in [false, true] {
            let mut s = on_field(radiant, json!([ARMORED]));
            let wall = s.unit_at(P2, 1).id;
            s.attack(ID, wall.as_str());
            assert_eq!(s.stats(wall.as_str()).health, 60 - (ATTACK[usize::from(radiant)] - 5), "radiant {radiant}");
            let burns = if radiant { RADIANT_BURNS } else { BASE_BURNS };
            assert_eq!(query::burn_on(s.card(wall.as_str())), burns, "radiant {radiant}");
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

    #[test]
    fn r5382004_a_spell_reaches_it_since_issue_5382() {
        crate::automa::checks::r5382004_a_spell_reaches_it(ID);
    }

    /// R767000: the kept scripts ask Tribute 2 and give no Burns, as v0.7.0 did.
    #[test]
    fn r767000_the_kept_script_asks_tribute_2_and_burns_nothing() {
        let kept = script_before_5382();
        for face in [&kept.base, &kept.radiant] {
            assert_eq!(face.flags().tribute, Some(TRIBUTE_BEFORE_5382));
            assert_eq!(face.flags().burns_on_damage, None);
        }
    }

    mod base {
        use super::*;

        #[test]
        fn cannot_attack_on_its_summon_turn() {
            let mut s = in_hand(false, TRIBUTE as usize);
            play(&mut s, TRIBUTE);
            let wall = s.unit_at(P2, 1).id;
            s.expect_refused(|s| s.attack(ID, wall.as_str()));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn rush_hits_a_unit_not_the_hero() {
            let mut s = in_hand(true, TRIBUTE as usize);
            play(&mut s, TRIBUTE);
            s.expect_refused(|s| s.attack(ID, "hero"));
            let wall = s.unit_at(P2, 1).id;
            s.attack(ID, wall.as_str());
            assert_eq!(s.stats(wall.as_str()).health, 60 - ATTACK[1]);
            assert_eq!(query::burn_on(s.card(wall.as_str())), RADIANT_BURNS);
        }
    }
}
