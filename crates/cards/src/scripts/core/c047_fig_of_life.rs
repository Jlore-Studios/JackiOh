//! #47 Fig of Life (SPEC §8.2; §8 Conventions: a number-only radiant cell makes the faces one effect).
//! R19: target any unit or hero (R81, R90). §6.3 Heal: units capped by max health, heroes uncapped (§3).

use jackioh_engine::effects::heal;
use jackioh_engine::prelude::*;

pub const ID: &str = "core-047";

/// The faces differ only in the declared number `heal` (R386), read off the running face.
fn fig_of_life() -> Script {
    Script {
        // R19: any unit or hero, either side.
        // R656: a heal helps, so a random cast that targets enemies aims this at friends.
        targets: vec![json_as(json!({
            "kind": "target",
            "min": 1,
            "max": 1,
            "filter": { "side": "any", "of": ["unit", "hero"] },
            "aim": "help",
        }))],
        cry: Some(hook(|ctx| {
            vec![heal(json_as(json!({ "target": { "of": "chosen" }, "amount": param(&*ctx, "heal") })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    let base = fig_of_life();
    let radiant = base.clone();
    CardScripts { base, radiant }
}

// #47 Fig of Life (R19). §8's "an empty target set fizzles" cannot arise: both heroes are always legal
// targets; what is asserted is §6.3's Heal split (§3).
#[cfg(test)]
mod tests {
    use super::{ID, script};
    use jackioh_engine::testkit::*;

    use crate::scenario;

    fn def() -> CardDef {
        crate::register_all();
        crate::card_def(ID)
    }

    const FIG: &str = "core-047";
    /// The radiant face in hand, so the radiant text is the one that resolves (§5.2).
    fn radiant_fig() -> Value {
        json!({ "def": FIG, "radiant": true })
    }
    const SEVEN_SEVEN: &str = "core-025";
    const BYSTANDER: &str = SEVEN_SEVEN;

    fn unit_id(s: &Scenario, player: PlayerId, lane: i32, setup: &str) -> String {
        match s.unit(player, lane) {
            Some(card) => card.id,
            None => panic!("{setup}"),
        }
    }

    mod fig_of_life {
        use super::*;

        #[test]
        fn r19_base_heals_an_ally_unit_and_never_past_its_max_health() {
            let mut g = scenario(json!({
                "p1": { "hand": [FIG], "field": [{ "def": SEVEN_SEVEN, "lane": 1, "damage": 5 }] },
            }));
            let ally = unit_id(&g, PlayerId::P1, 1, "setup: p1 should hold the 7/7");
            g.expect_stats(&ally, json!({ "health": 2, "maxHealth": 7 }));

            g.play(FIG, pick::targets(pick::id(&ally)));

            g.expect_stats(&ally, json!({ "health": 7, "maxHealth": 7 }));
            g.expect_events(json!(["cardPlayed", "healed", "enteredGraveyard"]));
            g.expect_in_zone(FIG, "graveyard");
            g.expect_mana(PlayerId::P1, 1);
        }

        #[test]
        fn r19_base_heals_your_own_hero_with_no_cap_30_becomes_50() {
            // Both sides keep a unit so a turn never auto-ends (R82).
            let mut g = scenario(json!({
                "p1": { "hand": [FIG], "field": [BYSTANDER] },
                "p2": { "field": [BYSTANDER] },
            }));
            g.expect_health(PlayerId::P1, 30);

            g.play(FIG, pick::targets(pick::hero("p1")));

            g.expect_health(PlayerId::P1, 50);
            g.expect_events(json!(["healed"]));
        }

        #[test]
        fn radiant_40_onto_a_unit_is_still_capped_by_its_max_health() {
            let mut g = scenario(json!({
                "p1": { "hand": [radiant_fig()], "field": [{ "def": SEVEN_SEVEN, "lane": 1, "damage": 6 }] },
            }));
            let ally = unit_id(&g, PlayerId::P1, 1, "setup: p1 should hold the 7/7");
            g.expect_stats(&ally, json!({ "health": 1 }));

            g.play(FIG, pick::targets(pick::id(&ally)));

            g.expect_stats(&ally, json!({ "health": 7, "maxHealth": 7 }));
        }

        #[test]
        fn radiant_40_onto_a_hero_has_no_cap_30_becomes_70() {
            let mut g = scenario(json!({
                "p1": { "hand": [radiant_fig()], "field": [BYSTANDER] },
                "p2": { "field": [BYSTANDER] },
            }));

            g.play(FIG, pick::targets(pick::hero("p1")));

            g.expect_health(PlayerId::P1, 70);
        }

        #[test]
        fn r19_r81_both_faces_declare_one_play_time_target_any_unit_or_hero_either_side() {
            let def = def();
            assert_eq!(def.id, FIG);
            assert_eq!(serde_json::to_value(def.type_).unwrap(), json!("Spell"));
            assert!(serde_json::to_value(&def.tags).unwrap().as_array().unwrap().contains(&json!("Fruit")));
            let scripts = script();
            for face in [&scripts.base, &scripts.radiant] {
                assert_eq!(
                    serde_json::to_value(&face.targets).unwrap(),
                    json!([{
                        "kind": "target",
                        "min": 1,
                        "max": 1,
                        "aim": "help",
                        "filter": { "side": "any", "of": ["unit", "hero"] },
                    }]),
                );
                assert!(face.modes.is_empty());
            }
        }

        #[test]
        fn r386_an_upgrade_heals_25_and_a_degrade_15() {
            for (upgrade, heal) in [(true, 25), (false, 15)] {
                let mut s = scenario(json!({
                    "p1": { "hand": [FIG], "health": 5, "field": [BYSTANDER] },
                    "p2": { "field": [BYSTANDER] },
                }));
                let moved = if upgrade {
                    crate::upgrade_number(&mut s, FIG, "heal")
                } else {
                    crate::degrade_number(&mut s, FIG, "heal")
                };
                assert_eq!(moved, heal);
                s.play(FIG, json!({ "targets": [{ "pick": "hero", "player": "p1" }] }));
                s.expect_health(PlayerId::P1, 5 + heal);
            }
        }
    }
}
