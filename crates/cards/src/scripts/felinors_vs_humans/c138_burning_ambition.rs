//! SPEC §8.14 FvH #138 Plagiarized: Burning Ambition (R2195003, R4577000, R68, §2.2, §2.3, §6.2, §8.13,
//! R5235001, R346).
//! A copy of IA #67 as of the set's founding (FV4), not a re-export. Core #6 Mana Well's shape with a price: at
//! its controller's start of turn (§2.2, §6.2, R68) `damage` to its hero, then `mana` gained this turn
//! (`gain_mana`, §2.3), in the text's order. Since issue #8341 (Stinkyscape++ Balance Changes VI) the damage is
//! Pierce, so its hero's Armor takes none of it (R346); kept for replays (R767000):
//! `script_before_balance_vi`.

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-138";

fn ambition(pierce: bool) -> Script {
    Script {
        start_of_turn: Some(hook(move |ctx| {
            let mut hit = json!({ "to": { "of": "selfHero" }, "amount": param(&*ctx, "damage") });
            if pierce {
                hit["ignoreArmor"] = json!(true);
            }
            vec![
                damage(json_as(hit)),
                gain_mana(json_as(json!({ "amount": param(&*ctx, "mana") }))),
            ]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    // Same script: the Radiant face's 2 is its declared `mana`.
    CardScripts {
        base: ambition(true),
        radiant: ambition(true),
    }
}

/// R767000: before Stinkyscape++ Balance Changes VI, damage that Armor took.
pub fn script_before_balance_vi() -> CardScripts {
    CardScripts {
        base: ambition(false),
        radiant: ambition(false),
    }
}

// FvH #138 — SPEC §8.14 row 138; IA #67's tests (SPEC §8.13 row 67), on this card.
#[cfg(test)]
mod tests {
    use super::{ID, script_before_balance_vi};
    use crate::testing::*;

    /// The declared damage, 4 on both faces since issue #8341.
    const DAMAGE: i32 = 4;

    fn turn_starts(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "p1": {
                "backrow": [card_spec(ID, radiant)],
                "library": crate::filler(2),
            },
            "p2": { "library": crate::filler(2) },
        }));
        s.start_turn();
        s
    }

    mod base {
        use super::*;

        #[test]
        fn at_your_start_of_turn_4_to_your_hero_and_1_mana() {
            let mut s = turn_starts(false);
            s.expect_health(P1, HERO_HEALTH - DAMAGE);
            s.expect_health(P2, HERO_HEALTH);
            s.expect_mana(P1, 5);
        }

        #[test]
        fn r68_nothing_at_the_opponents_start_of_turn() {
            let mut s = scenario(json!({
                "active": "p2",
                "p1": { "backrow": [ID], "library": crate::filler(2) },
                "p2": { "library": crate::filler(2) },
            }));
            s.start_turn();
            s.expect_health(P1, HERO_HEALTH);
            s.expect_mana(P1, 4);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn at_your_start_of_turn_4_to_your_hero_and_2_mana() {
            let mut s = turn_starts(true);
            s.expect_health(P1, HERO_HEALTH - DAMAGE);
            s.expect_mana(P1, 6);
        }
    }

    fn armored(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "p1": {
                "backrow": [card_spec(ID, radiant)],
                "armor": 5,
                "library": crate::filler(2),
            },
            "p2": { "library": crate::filler(2) },
        }));
        s.start_turn();
        s
    }

    #[test]
    fn r346_the_damage_pierces_its_heros_armor_on_both_faces() {
        for radiant in [false, true] {
            let mut s = armored(radiant);
            s.expect_health(P1, HERO_HEALTH - DAMAGE);
            assert_eq!(s.state().players[P1].hero.armor, 5, "radiant {radiant}");
        }
    }

    #[test]
    fn r767000_kept_before_balance_vi_armor_takes_it() {
        crate::under_kept(ID, script_before_balance_vi(), || {
            let mut s = armored(false);
            // Armor 5 takes all 4 off the hit (§4.4 step 2) and wears 1 (R2922000).
            s.expect_health(P1, HERO_HEALTH);
            assert_eq!(s.state().players[P1].hero.armor, 4);
        });
    }
}
