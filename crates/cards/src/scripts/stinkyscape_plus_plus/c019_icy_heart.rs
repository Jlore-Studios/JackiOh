//! SPEC §8.15 S++ #19 Icy Heart (R384, R1751000, R81, R963, R3557002, R5685000).
//! Activate, choose one: Freeze a Unit, or Allure a Frozen enemy Unit.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-019";

const FREEZE_MODE: &str = "Freeze a Unit";
const ALLURE_MODE: &str = "Allure a Frozen enemy Unit";
const FROZEN: &str = "frozen";
const USES: i32 = 1;
const RADIANT_USES: i32 = 2;

fn chill(ctx: &EffectContext<'_>) -> Vec<Effect> {
    match ctx.modes.first().map(String::as_str) {
        Some(FREEZE_MODE) => vec![freeze(json_as(json!({ "target": { "of": "chosen" } })))],
        Some(ALLURE_MODE) => match instance_of(ctx, &json_as(json!({ "of": "chosen" }))) {
            Some(unit) => vec![allure_unit(AllureUnitArgs {
                instance_id: Some(unit.id),
                random_enemy: None,
            })],
            None => vec![],
        },
        _ => vec![],
    }
}

fn for_mode(mode: &str, filter: Value) -> TargetDecl {
    TargetDecl {
        for_modes: Some(vec![mode.to_string()]),
        ..TargetDecl::target(1, 1, filter)
    }
}

fn face(uses: i32) -> Script {
    let ability = ActivationDecl {
        id: "chill".to_string(),
        label: "Choose one: Freeze a Unit, or Allure a Frozen enemy Unit".to_string(),
        uses: ActivationUses::Count(uses),
        cost: None,
        targets: vec![
            for_mode(FREEZE_MODE, json!({ "side": "any", "of": ["unit"] })),
            for_mode(
                ALLURE_MODE,
                json!({ "side": "enemy", "of": ["unit"], "check": FROZEN }),
            ),
        ],
        modes: vec![ModeDecl {
            kind: PromptKind::Mode,
            options: vec![FREEZE_MODE.to_string(), ALLURE_MODE.to_string()],
        }],
        can_activate: None,
        has: None,
        run: hook(|ctx| chill(&*ctx)),
    };
    Script {
        activations: vec![ability],
        target_checks: IndexMap::from([(
            FROZEN,
            target_check(|args| args.candidate.is_some_and(|unit| unit.frozen.is_some())),
        )]),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(USES),
        radiant: face(RADIANT_USES),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    use super::ID;
    use crate::{filler, scenario};

    const UNIT: &str = "stand-in (1) 2/2";
    const FIELD_SPELL: &str = "stand-in (1) Field Spell";
    const FREEZE: &str = "freeze";
    const ALLURE: &str = "allure";

    /// p1: Icy Heart and a Unit; p2: an unfrozen Unit in lane 1, a Frozen one in lane 2, a Field Spell.
    fn heart(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "p1": {
                "backrow": [{ "def": ID, "radiant": radiant, "faceUp": true }],
                "field": [UNIT],
                "library": filler(6),
            },
            "p2": {
                "field": [UNIT, UNIT],
                "backrow": [{ "def": FIELD_SPELL, "faceUp": true }],
                "library": filler(6),
            },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        let frozen = s.unit_at(P2, 2).id;
        let thaw = s.state().turn + 1;
        s.card_mut(frozen.as_str()).frozen = Some(thaw);
        s
    }

    fn offered_modes(s: &Scenario) -> Vec<String> {
        let mut modes: Vec<String> = Vec::new();
        for action in s.activations_of(ID) {
            if let ActionBody::Activate {
                modes: Some(chosen), ..
            } = action
            {
                for mode in chosen {
                    if !modes.contains(&mode) {
                        modes.push(mode);
                    }
                }
            }
        }
        modes
    }

    fn mode_naming(s: &Scenario, word: &str) -> String {
        must(
            offered_modes(s)
                .into_iter()
                .find(|mode| mode.to_lowercase().contains(word)),
            "an offered Choose-one mode naming it",
        )
    }

    fn targets_for(s: &Scenario, mode: &str) -> Vec<String> {
        let mut found: Vec<String> = Vec::new();
        for action in s.activations_of(ID) {
            if let ActionBody::Activate {
                modes: Some(chosen),
                targets: Some(picked),
                ..
            } = action
                && chosen.iter().any(|offered| offered == mode)
            {
                found.extend(pick::instance_ids(&picked));
            }
        }
        found
    }

    fn use_mode<'a>(s: &'a mut Scenario, mode: &str, target: &str) -> &'a mut Scenario {
        s.activate(ID, json!({ "modes": [mode], "targets": pick::id(target) }))
    }

    mod base {
        use super::*;

        #[test]
        fn r5685000_freeze_mode_freezes_a_declared_enemy_unit() {
            let mut s = heart(false);
            let freeze = mode_naming(&s, FREEZE);
            let enemy = s.unit_at(P2, 1).id;
            assert!(s.card(enemy.as_str()).frozen.is_none());
            use_mode(&mut s, &freeze, &enemy);
            assert!(s.card(enemy.as_str()).frozen.is_some());
        }

        #[test]
        fn r5685000_freeze_mode_reaches_your_own_unit_too() {
            let mut s = heart(false);
            let freeze = mode_naming(&s, FREEZE);
            let own = s.unit_at(P1, 1).id;
            use_mode(&mut s, &freeze, &own);
            assert!(s.card(own.as_str()).frozen.is_some());
        }

        #[test]
        fn r5685000_allure_mode_allures_a_declared_frozen_enemy_unit() {
            let mut s = heart(false);
            let allure = mode_naming(&s, ALLURE);
            let frozen = s.unit_at(P2, 2).id;
            assert!(targets_for(&s, &allure).contains(&frozen));
            use_mode(&mut s, &allure, &frozen);
            crate::next_turn_of(&mut s, P1);
            assert_eq!(
                s.card(frozen.as_str()).controller,
                P1,
                "the Allurer takes it at their next turn"
            );
        }

        #[test]
        fn r5685000_allure_mode_refuses_an_unfrozen_enemy_unit() {
            let mut s = heart(false);
            let allure = mode_naming(&s, ALLURE);
            let unfrozen = s.unit_at(P2, 1).id;
            assert!(!targets_for(&s, &allure).contains(&unfrozen));
            s.expect_refused(|s| use_mode(s, &allure, &unfrozen));
            crate::next_turn_of(&mut s, P1);
            assert_eq!(s.card(unfrozen.as_str()).controller, P2);
        }

        #[test]
        fn r5685000_allure_mode_refuses_your_own_frozen_unit() {
            let mut s = heart(false);
            let allure = mode_naming(&s, ALLURE);
            let own = s.unit_at(P1, 1).id;
            let thaw = s.state().turn + 1;
            s.card_mut(own.as_str()).frozen = Some(thaw);
            assert!(!targets_for(&s, &allure).contains(&own));
            s.expect_refused(|s| use_mode(s, &allure, &own));
        }

        #[test]
        fn r5685000_freeze_mode_refuses_a_hero() {
            let mut s = heart(false);
            let freeze = mode_naming(&s, FREEZE);
            let at_hero = json!({ "modes": [freeze.as_str()], "targets": pick::hero(P2) });
            s.expect_refused(|s| s.activate(ID, at_hero));
            assert!(!s.activations_of(ID).is_empty(), "the use is not spent");
        }

        #[test]
        fn r5685000_freeze_mode_refuses_a_backrow_card_that_is_no_unit() {
            let mut s = heart(false);
            let freeze = mode_naming(&s, FREEZE);
            let spell = must(s.backrow(P2, 1), "p2's Field Spell").id;
            assert!(!targets_for(&s, &freeze).contains(&spell));
            s.expect_refused(|s| use_mode(s, &freeze, &spell));
        }

        #[test]
        fn r81_an_activate_with_no_target_is_refused() {
            let mut s = heart(false);
            let freeze = mode_naming(&s, FREEZE);
            s.expect_refused(|s| s.activate(ID, json!({ "modes": [freeze.as_str()] })));
        }

        #[test]
        fn r384_activate_1_a_second_use_the_same_turn_is_refused() {
            let mut s = heart(false);
            let freeze = mode_naming(&s, FREEZE);
            let enemy = s.unit_at(P2, 1).id;
            let own = s.unit_at(P1, 1).id;
            use_mode(&mut s, &freeze, &enemy);
            assert!(s.activations_of(ID).is_empty());
            s.expect_refused(|s| use_mode(s, &freeze, &own));
            assert!(s.card(own.as_str()).frozen.is_none());
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r1751000_activate_2_serves_twice_a_turn() {
            let mut s = heart(true);
            let freeze = mode_naming(&s, FREEZE);
            let allure = mode_naming(&s, ALLURE);
            let enemy = s.unit_at(P2, 1).id;
            let frozen = s.unit_at(P2, 2).id;
            use_mode(&mut s, &freeze, &enemy);
            use_mode(&mut s, &allure, &frozen);
            assert!(s.card(enemy.as_str()).frozen.is_some());
            crate::next_turn_of(&mut s, P1);
            assert_eq!(s.card(frozen.as_str()).controller, P1);
        }

        #[test]
        fn r1751000_a_third_use_the_same_turn_is_refused() {
            let mut s = heart(true);
            let freeze = mode_naming(&s, FREEZE);
            let enemy = s.unit_at(P2, 1).id;
            let own = s.unit_at(P1, 1).id;
            use_mode(&mut s, &freeze, &enemy);
            use_mode(&mut s, &freeze, &own);
            s.expect_refused(|s| use_mode(s, &freeze, &enemy));
        }
    }

    #[test]
    fn r5685000_radiant_a_unit_the_first_use_froze_may_be_allured_by_the_second() {
        let mut s = heart(true);
        let freeze = mode_naming(&s, FREEZE);
        let allure = mode_naming(&s, ALLURE);
        let enemy = s.unit_at(P2, 1).id;
        assert!(!targets_for(&s, &allure).contains(&enemy));
        use_mode(&mut s, &freeze, &enemy);
        assert!(targets_for(&s, &allure).contains(&enemy));
        use_mode(&mut s, &allure, &enemy);
        crate::next_turn_of(&mut s, P1);
        assert_eq!(s.card(enemy.as_str()).controller, P1);
    }
}
