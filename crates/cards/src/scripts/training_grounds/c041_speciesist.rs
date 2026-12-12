//! SPEC §8.11 TG #41 Legacy: Speciesist, the Legacy card of Core #2 Speciesist (`core-002`) (§8, §8.1,
//! R1420, R2194000).
//! A copy of the Core card's code at the foundation's commit, not a re-export, so a later Core patch does not
//! move it (R2195003); named `Legacy: <the Core card's name>`, tagged Legacy (R2511000), its own card beside
//! the Core card in a deck (R2511001). Its cost and stats are its own, set apart from Core #2's (R2195003).
//! Targeted Cry with a tag filter: the pick travels in the `play` action and never pauses resolution (R81);
//! the engine checks it against this declaration and the board (R90), and a board with no legal enemy
//! non-Human still allows the play, the Cry fizzling (§8 Conventions). The radiant face declares no target:
//! its clause replaces the base one (§8 Conventions) as `destroy_all` over the enemy's non-Human units,
//! marking every match as `destroy` does, collected in one state check (R59).
//! This copy keeps Core #2's Cry as it was, without the Overload Core #2 gained in issue #4353 (R4353021).

use jackioh_engine::effects::{destroy, destroy_all};
use jackioh_engine::prelude::*;

pub const ID: &str = "traininggrounds-041";

pub fn script() -> CardScripts {
    let base = Script {
        targets: vec![TargetDecl::target(
            1,
            1,
            json!({ "side": "enemy", "of": ["unit"], "notTags": ["Human"] }),
        )],
        cry: Some(hook(|_ctx| vec![destroy(json_as(json!({ "target": { "of": "chosen" } })))])),
        ..Script::default()
    };
    let radiant = Script {
        cry: Some(hook(|_ctx| {
            vec![destroy_all(json_as(json!({
                "side": "enemy",
                "rows": ["units"],
                "notTags": ["Human"]
            })))]
        })),
        ..Script::default()
    };
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    mod n2_speciesist {
        use super::*;

        #[test]
        fn destroys_the_chosen_enemy_non_human_unit() {
            let mut s = scenario(json!({
                "p1": { "hand": ["traininggrounds-041"] },
                "p2": { "field": ["core-025", "core-008"] }
            }));
            let target = s.card("core-025").id.clone();
            s.play("traininggrounds-041", json!({ "targets": [{ "pick": "instance", "instanceId": target }] }));
            s.expect_in_zone("core-025", "graveyard");
            s.expect_in_zone("core-008", "field");
            s.expect_in_zone("traininggrounds-041", "field");
        }

        #[test]
        fn r90_a_human_is_not_targetable_the_play_is_refused() {
            let mut s = scenario(json!({
                "p1": { "hand": ["traininggrounds-041"] },
                "p2": { "field": ["core-008"] }
            }));
            let human = s.card("core-008").id.clone();
            s.expect_refused(|s| {
                s.play("traininggrounds-041", json!({ "targets": [{ "pick": "instance", "instanceId": human }] }))
            });
            s.expect_in_zone("core-008", "field");
            s.expect_in_zone("traininggrounds-041", "hand");
        }

        #[test]
        fn medina_enforcer_is_human_so_speciesist_cannot_target_it() {
            let mut s = scenario(json!({
                "p1": { "hand": ["traininggrounds-041"] },
                "p2": { "field": ["meditative-083"] }
            }));
            let human = s.card("meditative-083").id.clone();
            s.expect_refused(|s| {
                s.play("traininggrounds-041", json!({ "targets": [{ "pick": "instance", "instanceId": human }] }))
            });
            s.expect_in_zone("meditative-083", "field");
            s.expect_in_zone("traininggrounds-041", "hand");
        }

        #[test]
        fn r90_no_legal_target_the_play_is_still_legal_the_unit_enters_and_the_cry_fizzles() {
            let mut s = scenario(json!({
                "p1": { "hand": ["traininggrounds-041"] },
                "p2": { "field": ["core-008"] }
            }));
            s.play("traininggrounds-041", json!({}));
            s.expect_in_zone("traininggrounds-041", "field");
            s.expect_in_zone("core-008", "field");
        }

        #[test]
        fn radiant_clears_every_enemy_non_human_while_the_humans_survive() {
            let mut s = scenario(json!({
                "p1": { "hand": [{ "def": "traininggrounds-041", "radiant": true }] },
                "p2": { "field": ["core-025", "core-008", "core-012", "core-020"] }
            }));
            s.play("traininggrounds-041", json!({}));
            s.expect_in_zone("core-025", "graveyard");
            s.expect_in_zone("core-012", "graveyard");
            s.expect_in_zone("core-008", "field");
            s.expect_in_zone("core-020", "field");
            s.expect_in_zone("traininggrounds-041", "field");
        }

        #[test]
        fn radiant_needs_no_target_and_destroys_nothing_when_every_enemy_unit_is_human() {
            let mut s = scenario(json!({
                "p1": { "hand": [{ "def": "traininggrounds-041", "radiant": true }] },
                "p2": { "field": ["core-008", "core-020"] }
            }));
            s.play("traininggrounds-041", json!({}));
            s.expect_in_zone("core-008", "field");
            s.expect_in_zone("core-020", "field");
            s.expect_stats("traininggrounds-041", json!({ "attack": 14, "maxHealth": 2 }));
        }
    }

    /// R2195003: the snapshot plays exactly as core-002 did, on both faces. Each costs (0) here, as their own
    /// costs differ; Core #2's Cry also loses mana next turn (R4353021), so the Core card plays under its
    /// script through v0.6.8b, the one the snapshot copies.
    #[test]
    fn r2195003_plays_exactly_as_core_002() {
        use crate::scripts::core::c002_speciesist;
        crate::under_kept(c002_speciesist::ID, c002_speciesist::script_v0_6_8b(), || {
            for radiant in [false, true] {
                crate::expect_plays_as(
                    "core-002",
                    super::ID,
                    |id| json!({ "p1": { "hand": [{ "def": id, "radiant": radiant, "costOverride": 0 }] }, "p2": { "field": ["core-025", "core-008", "core-012"] } }),
                    |s, id| {
                        let t = s.card("core-025").id.clone();
                        let pick = if radiant { json!({}) } else { json!({ "targets": [{ "pick": "instance", "instanceId": t }] }) };
                        s.play(id, pick);
                    },
                );
            }
        });
    }
}
