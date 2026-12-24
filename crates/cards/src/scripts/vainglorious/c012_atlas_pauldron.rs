//! SPEC §8.16 VG #12 Atlas Pauldron (R5865653, R384, R3557002).
//! Its hero (`hero_armor`, R124) and Units (an aura) have Armor {armor}. Activate: Freeze a declared Unit,
//! either side; once a turn, Radiant twice, its "permanent" a Unit (R3557002), then an extra turn cooldown
//! (R1841000); `script_before_9131` has none (R767000).

use jackioh_engine::effects::freeze;
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-012";

fn armor_aura() -> AuraHook {
    aura_hook(|args: HookArgs<'_>| {
        let state = args.state;
        let n = param_value(state, Some(args.self_), "armor", ParamValueOptions::default());
        if n <= 0 {
            return vec![];
        }
        let controller = args.self_.controller;
        vec![AuraEntry {
            applies: Box::new(move |unit: &CardInstance| {
                unit.controller == controller && in_units_row_or_standing(state, unit)
            }),
            mod_: StatMod {
                keywords: Some(vec![Keyword::Armor { n }]),
                ..StatMod::default()
            },
        }]
    })
}

fn face(uses: i32, cools: bool) -> Script {
    let chill = ActivationDecl {
        id: "freeze".to_string(),
        label: "Freeze a Unit".to_string(),
        uses: ActivationUses::Count(uses),
        cost: cools.then(|| ActivationCost {
            extra_turn_cooldown: Some(true),
            ..ActivationCost::default()
        }),
        targets: vec![TargetDecl::target(1, 1, json!({ "side": "any", "of": ["unit"] }))],
        modes: Vec::new(),
        can_activate: None,
        has: None,
        run: hook(|_ctx| vec![freeze(json_as(json!({ "target": { "of": "chosen" } })))]),
    };
    Script {
        static_flags: Some(StaticFlags {
            hero_armor: Some(FlagOrCount::Flag(true)),
            ..StaticFlags::default()
        }),
        aura: Some(armor_aura()),
        activations: vec![chill],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(1, true),
        radiant: face(2, true),
    }
}

/// R767000: before #9131, no extra turn cooldown.
pub fn script_before_9131() -> CardScripts {
    CardScripts {
        base: face(1, false),
        radiant: face(2, false),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    const BODY: &str = "stand-in (1) 4/4";

    fn pauldron(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": {
                "hand": [FILLER],
                "backrow": [{ "def": super::ID, "radiant": radiant, "faceUp": true }],
                "field": [BODY],
                "library": filler(4),
            },
            "p2": { "hand": [FILLER], "field": [BODY, BODY, BODY], "library": filler(4) },
        }))
    }

    fn armor_of(s: &Scenario, card: &CardInstance) -> i32 {
        s.stats(&card.id)
            .keywords
            .iter()
            .find_map(|keyword| match keyword {
                Keyword::Armor { n } => Some(*n),
                _ => None,
            })
            .unwrap_or(0)
    }

    fn frozen(s: &Scenario, card: &CardInstance) -> bool {
        s.card(&card.id).frozen.is_some()
    }

    /// R1841000: used on one turn it rests the next, and is back the turn after; before #9131 it never rested (R767000).
    #[test]
    fn r1841000_r767000_a_used_activate_rests_its_controllers_next_turn_and_the_kept_script_never() {
        let freezes = |radiant: bool, rests: bool| {
            let mut s = pauldron(radiant);
            let target = json!({ "ability": "freeze", "targets": pick::instance(&s.unit_at(P2, 1)) });
            for (turn, used) in [(0, true), (1, !rests), (2, true)] {
                if used {
                    s.activate(super::ID, target.clone());
                } else {
                    s.expect_refused(|s| s.activate(super::ID, target.clone()));
                }
                s.end_turn().end_turn();
                assert_eq!(s.state().active, P1, "turn {turn}");
            }
        };
        for radiant in [false, true] {
            freezes(radiant, true);
            crate::under_kept(super::ID, super::script_before_9131(), || freezes(radiant, false));
        }
    }

    /// R5865653: "a Unit" is either side's, its controller's own included, on both faces.
    #[test]
    fn r5865653_its_activate_freezes_its_controllers_own_unit() {
        for radiant in [false, true] {
            let mut s = pauldron(radiant);
            let mine = s.unit_at(P1, 1);
            s.activate(super::ID, json!({ "ability": "freeze", "targets": [{ "pick": "instance", "instanceId": mine.id }] }));
            assert!(frozen(&s, &mine), "radiant {radiant}");
        }
    }

    mod base {
        use super::*;

        #[test]
        fn r5865653_its_hero_and_units_have_armor_1_and_the_enemys_none() {
            let s = pauldron(false);
            assert_eq!(hero_armor_of(s.state(), P1), 1);
            assert_eq!(hero_armor_of(s.state(), P2), 0);
            assert_eq!(armor_of(&s, &s.unit_at(P1, 1)), 1);
            assert_eq!(armor_of(&s, &s.unit_at(P2, 1)), 0);
        }

        #[test]
        fn r5865653_r384_its_activate_freezes_a_unit_of_either_side_once_a_turn() {
            let mut s = pauldron(false);
            let theirs = s.unit_at(P2, 1);
            let mine = s.unit_at(P1, 1);
            s.activate(super::super::ID, json!({ "ability": "freeze", "targets": [{ "pick": "instance", "instanceId": theirs.id }] }));
            assert!(frozen(&s, &theirs));
            s.expect_refused(|s| {
                s.activate(super::super::ID, json!({ "ability": "freeze", "targets": [{ "pick": "instance", "instanceId": mine.id }] }))
            });
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r5865653_its_hero_and_units_have_armor_2() {
            let s = pauldron(true);
            assert_eq!(hero_armor_of(s.state(), P1), 2);
            assert_eq!(armor_of(&s, &s.unit_at(P1, 1)), 2);
        }

        #[test]
        fn r5865653_r3557002_its_activate_freezes_twice_a_turn() {
            let mut s = pauldron(true);
            let first = s.unit_at(P2, 1);
            let second = s.unit_at(P2, 2);
            let third = s.unit_at(P2, 3);
            for unit in [&first, &second] {
                s.activate(super::super::ID, json!({ "ability": "freeze", "targets": [{ "pick": "instance", "instanceId": unit.id }] }));
                assert!(frozen(&s, unit));
            }
            s.expect_refused(|s| {
                s.activate(super::super::ID, json!({ "ability": "freeze", "targets": [{ "pick": "instance", "instanceId": third.id }] }))
            });
        }
    }
}
