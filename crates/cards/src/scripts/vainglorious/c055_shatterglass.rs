//! SPEC §8.16 VG #55 Shatterglass (R5865900, R9131018, R767000). A Field Spell Crystal-Item; Spell Damage +3
//! (Radiant +6), no Durability. Activate, once a turn and Radiant twice (R384): `damage` to a declared Unit,
//! either side, Improved by Spell Damage (R5865219). `script_before_9131` could hit a hero, once on both faces.

use jackioh_engine::prelude::*;

use crate::scripts::series::crystal;

pub const ID: &str = "vainglorious-055";

const USES: i32 = 1;
const RADIANT_USES: i32 = 2;

fn at_units(uses: i32) -> Script {
    let mut face = crystal::script().base;
    for zap in &mut face.activations {
        zap.uses = ActivationUses::Count(uses);
        zap.targets = vec![TargetDecl::target(1, 1, json!({ "of": ["unit"] }))];
        zap.can_activate = Some(condition_hook(|c| {
            [PlayerId::P1, PlayerId::P2]
                .into_iter()
                .any(|player| !active_units_of(c.state, player).is_empty())
        }));
    }
    face
}

pub fn script() -> CardScripts {
    CardScripts {
        base: at_units(USES),
        radiant: at_units(RADIANT_USES),
    }
}

pub fn script_before_9131() -> CardScripts {
    crystal::script()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const SPELL: &str = "stand-in (1) Spell";
    const FRIEND: &str = "stand-in (1) 9/40";
    const HEALTH: i32 = 40;
    const HERO: i32 = 30;
    const DAMAGE: i32 = 1;
    const SPELL_DAMAGE: i32 = 3;
    const RADIANT_SPELL_DAMAGE: i32 = 6;

    fn lit(radiant: bool, field: Value) -> Scenario {
        scenario(json!({
            "p1": {
                "hand": [SPELL],
                "field": field,
                "backrow": [{ "def": ID, "radiant": radiant, "faceUp": true }],
                "library": filler(6),
            },
            "p2": { "hand": [SPELL], "field": [FRIEND], "library": filler(6) },
        }))
    }

    fn at_hero(s: &mut Scenario) -> &mut Scenario {
        s.activate(ID, json!({ "targets": pick::hero(P2) }))
    }

    fn at_unit(s: &mut Scenario, player: PlayerId) -> CardInstance {
        let unit = s.unit_at(player, 1);
        s.activate(ID, json!({ "targets": pick::instance(&unit) }));
        unit
    }

    #[test]
    fn r9131018_no_hero_is_its_target_and_with_no_unit_it_has_none() {
        for radiant in [false, true] {
            let mut s = lit(radiant, json!([]));
            s.expect_refused(at_hero);
            let mut s = scenario(json!({
                "p1": { "hand": [SPELL], "backrow": [{ "def": ID, "radiant": radiant, "faceUp": true }], "library": filler(6) },
                "p2": { "hand": [SPELL], "library": filler(6) },
            }));
            assert!(s.activations_of(ID).is_empty(), "radiant {radiant}");
            s.expect_refused(at_hero);
        }
    }

    #[test]
    fn r767000_the_kept_script_hits_a_hero_once_a_turn_on_both_faces() {
        crate::under_kept(ID, script_before_9131(), || {
            for (radiant, raised) in [(false, SPELL_DAMAGE), (true, RADIANT_SPELL_DAMAGE)] {
                let mut s = lit(radiant, json!([]));
                at_hero(&mut s);
                s.expect_health(P2, HERO - DAMAGE - raised);
                s.expect_refused(at_hero);
            }
        });
    }

    mod base {
        use super::*;

        #[test]
        fn r5865900_its_activate_is_raised_by_its_own_spell_damage() {
            let mut s = lit(false, json!([]));
            let theirs = at_unit(&mut s, P2);
            s.expect_stats(&theirs, json!({ "health": HEALTH - DAMAGE - SPELL_DAMAGE }));
        }

        #[test]
        fn r5865900_a_friendly_unit_may_be_its_target() {
            let mut s = lit(false, json!([FRIEND]));
            let mine = at_unit(&mut s, P1);
            s.expect_stats(&mine, json!({ "health": HEALTH - DAMAGE - SPELL_DAMAGE }));
        }

        #[test]
        fn r384_it_activates_once_a_turn_and_stays() {
            let mut s = lit(false, json!([]));
            let card = s.card(ID).clone();
            let theirs = at_unit(&mut s, P2);
            s.expect_refused(|s| s.activate(ID, json!({ "targets": pick::instance(&theirs) })));
            s.expect_in_zone(&card, "field");
            s.expect_stats(&theirs, json!({ "health": HEALTH - DAMAGE - SPELL_DAMAGE }));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r9131018_r5865900_its_doubled_spell_damage_raises_each_of_its_two_hits_a_turn() {
            let mut s = lit(true, json!([]));
            let theirs = at_unit(&mut s, P2);
            at_unit(&mut s, P2);
            s.expect_stats(&theirs, json!({ "health": HEALTH - 2 * (DAMAGE + RADIANT_SPELL_DAMAGE) }));
            s.expect_refused(|s| s.activate(ID, json!({ "targets": pick::instance(&theirs) })));
        }
    }
}
