//! S #175 Frost Module (SPEC §8.10 row 175; §6.3; R1860009, R1174000, R1086, R77, R102, R1852001, R1852000, R384, R1751000).
//! It prints no Equip (R4285001): an Equip pick, a lent Equip (S #16) or a granted one (R1086) fuses it
//! into a Unit (host keeps its zone, takes its stats, keywords and text, R77,
//! R102), Starship Piece only into a piece (R1852001); played alone its death fuses a copy into its owner's
//! Dormant Starship (R1852000); an equipped host takes the Activate (R384, Radiant 2, R1751000): `freeze`
//! on a declared enemy Unit, never a hero.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-175";

const BASE_USES: i32 = 1;
const RADIANT_USES: i32 = 2;

fn targets() -> Vec<TargetDecl> {
    vec![TargetDecl::target(1, 1, json!({ "side": "enemy", "of": ["unit"] }))]
}

fn frost(uses: i32) -> Script {
    Script {
        activations: vec![ActivationDecl {
            id: "freeze".to_string(),
            label: "Freeze an enemy Unit".to_string(),
            uses: ActivationUses::Count(uses),
            cost: None,
            targets: targets(),
            modes: vec![],
            can_activate: None,
            has: None,
            run: hook(|_ctx| {
                vec![freeze(json_as(json!({
                    "target": { "of": "chosen" },
                })))]
            }),
        }],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: frost(BASE_USES),
        radiant: frost(RADIANT_USES),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::*;

    use crate::scenario;
    use crate::filler;

    const FROST: &str = "stinkyscape-175";
    const VANILLA: &str = "stand-in (1) 4/4 R12/12";
    const FILLER: &str = "core-005"; // Stockpile: a Spell

    mod base {
        use super::*;

        #[test]
        fn r1860009_activate_freezes_a_chosen_enemy_unit() {
            let mut s = scenario(json!({
                "p1": { "hand": [FILLER], "field": [FROST], "library": filler(4) },
                "p2": { "hand": [FILLER], "field": [VANILLA], "library": filler(4) },
            }));
            let enemy = s.unit(PlayerId::P2, 1).expect("enemy").clone();
            assert!(s.card(&enemy).frozen.is_none());

            s.activate(FROST, json!({ "targets": pick::instance(&enemy) }));

            assert!(s.card(&enemy).frozen.is_some(), "the enemy Unit is Frozen");
        }

        #[test]
        fn r1860009_no_hero_may_be_chosen_once_a_turn() {
            let mut s = scenario(json!({
                "p1": { "hand": [FILLER], "field": [FROST], "library": filler(4) },
                "p2": { "hand": [FILLER], "field": [VANILLA], "library": filler(4) },
            }));
            s.expect_refused(|s| {
                s.activate(FROST, json!({ "targets": json!([{ "pick": "hero", "player": "p2" }]) }))
            });
            let enemy = s.unit(PlayerId::P2, 1).expect("enemy").clone();
            s.activate(FROST, json!({ "targets": pick::instance(&enemy) }));
            s.expect_refused(|s| s.activate(FROST, json!({ "targets": pick::instance(&enemy) })));
        }

        #[test]
        fn r1086_equipped_onto_a_unit_the_host_takes_the_activate() {
            let mut s = scenario(json!({
                "p1": { "hand": [VANILLA, FROST, FILLER], "library": filler(4) },
                "p2": { "hand": [FILLER], "field": [VANILLA], "library": filler(4) },
            }));
            s.play(VANILLA, json!({ "zone": 1 }));
            crate::give_equip(&mut s, FROST);
            s.play(FROST, json!({ "zone": 1, "equip": true }));

            let host = s.unit(PlayerId::P1, 1).expect("the fused host").clone();
            let enemy = s.unit(PlayerId::P2, 1).expect("enemy").clone();
            s.activate(&host, json!({ "targets": pick::instance(&enemy) }));

            assert!(s.card(&enemy).frozen.is_some(), "the host Froze the enemy Unit");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r1860009_radiant_activate_twice_a_turn() {
            let mut s = scenario(json!({
                "p1": { "hand": [FILLER], "field": [{ "def": FROST, "radiant": true }], "library": filler(4) },
                "p2": {
                    "hand": [FILLER],
                    "field": [{ "def": VANILLA, "lane": 1 }, { "def": VANILLA, "lane": 2 }],
                    "library": filler(4),
                },
            }));
            let first = s.unit(PlayerId::P2, 1).expect("first").clone();
            let second = s.unit(PlayerId::P2, 2).expect("second").clone();
            s.activate(FROST, json!({ "targets": pick::instance(&first) }));
            s.activate(FROST, json!({ "targets": pick::instance(&second) }));

            assert!(s.card(&first).frozen.is_some());
            assert!(s.card(&second).frozen.is_some());
            s.expect_refused(|s| s.activate(FROST, json!({ "targets": pick::instance(&first) })));
        }
    }
}
