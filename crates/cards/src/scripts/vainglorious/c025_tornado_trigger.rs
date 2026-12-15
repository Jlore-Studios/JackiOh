//! SPEC §8.16 VG #25 Tornado Trigger (R5865100, R53, R384, R4587000, R5865000, R5865603).
//! The aura is §10.4 layer 5: Crit 25 on its controller's Units (R12), summing with any other Crit
//! (R5865000). Activate once a turn (R384) at one of its controller's Units: `times` forced attacks (R53),
//! each its own combat at a random target it may attack, drawn as it begins (R5865603); the Radiant face
//! first gives it First Strike for this turn (`buffThisTurn`, R4587000). Both faces keep the aura (VG2 #25).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-025";

/// "Crit +25", printed on both faces and tuned by neither (`tests/cross/params.rs`, KEYWORD).
const CRIT: i32 = 25;
const USES: i32 = 1;

fn aura() -> AuraHook {
    aura_hook(|a| {
        let controller = a.self_.controller;
        vec![AuraEntry {
            applies: Box::new(move |unit: &CardInstance| unit.controller == controller),
            mod_: StatMod {
                keywords: Some(vec![Keyword::Crit { n: CRIT }]),
                ..StatMod::default()
            },
        }]
    })
}

fn face(radiant: bool) -> Script {
    let mut target = TargetDecl::target(1, 1, json!({ "side": "ally", "of": ["unit"] }));
    target.required = Some(true);
    let tornado = ActivationDecl {
        id: "tornado-trigger".to_string(),
        label: if radiant {
            "Give a Unit of yours First Strike until end of turn. It attacks 4 times, at random targets".to_string()
        } else {
            "A Unit of yours attacks 3 times, at random targets".to_string()
        },
        uses: ActivationUses::Count(USES),
        cost: None,
        targets: vec![target],
        modes: Vec::new(),
        can_activate: None,
        has: None,
        run: hook(move |ctx| {
            let mut effects = Vec::new();
            if radiant {
                effects.push(buff_this_turn(json_as(json!({
                    "target": { "of": "chosen" },
                    "keywords": [{ "kind": "First Strike" }],
                }))));
            }
            effects.push(forced_attack_random(json_as(json!({
                "attacker": { "of": "chosen" },
                "times": param(&*ctx, "attacks"),
            }))));
            effects
        }),
    };
    Script {
        aura: Some(aura()),
        activations: vec![tornado],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false),
        radiant: face(true),
    }
}

#[cfg(test)]
mod tests {
    use super::{CRIT, ID};
    use crate::testing::*;

    const BODY: &str = "stand-in (0) 1/30";
    const START: i32 = 30;

    fn board(radiant: bool) -> Scenario {
        scenario(json!({
            "seed": "tornado-trigger",
            "p1": {
                "backrow": [{ "def": ID, "radiant": radiant, "faceUp": true, "lane": 1 }],
                "field": [{ "def": BODY, "lane": 1 }],
                "hand": [FILLER],
                "library": filler(4),
            },
            "p2": { "field": [{ "def": BODY, "lane": 1 }], "hand": [FILLER], "library": filler(4), "health": START },
        }))
    }

    fn forced_attacks_by(s: &Scenario, attacker: &str) -> usize {
        s.events_of(GameEventType::AttackDeclared)
            .into_iter()
            .filter(|event| {
                matches!(event, GameEvent::AttackDeclared { attacker_id, forced: true, .. } if attacker_id == attacker)
            })
            .count()
    }

    fn crit_of(s: &Scenario, id: &str) -> i32 {
        s.stats(id)
            .keywords
            .iter()
            .map(|keyword| match keyword {
                Keyword::Crit { n } => *n,
                _ => 0,
            })
            .sum()
    }

    fn tornado<'a>(s: &'a mut Scenario, unit: &str) -> &'a mut Scenario {
        s.activate(ID, json!({ "targets": [{ "pick": "instance", "instanceId": unit }] }))
    }

    fn check(radiant: bool, times: usize) {
        let mut s = board(radiant);
        let mine = s.unit_at(P1, 1).id;
        let theirs = s.unit_at(P2, 1).id;
        assert_eq!(crit_of(&s, &mine), CRIT, "its controller's Units");
        assert_eq!(crit_of(&s, &theirs), 0, "not the enemy's");
        tornado(&mut s, &mine);
        assert_eq!(forced_attacks_by(&s, &mine), times);
        assert_eq!(
            has_keyword(&s.stats(&mine).keywords, KeywordKind::FirstStrike),
            radiant,
            "the Radiant face's First Strike"
        );
        s.expect_refused(|s| tornado(s, &mine));
    }

    #[test]
    fn r5865603_base_a_unit_of_yours_attacks_3_times_at_random_targets() {
        check(false, 3);
    }

    #[test]
    fn r5865603_radiant_first_strike_then_4_attacks_at_random_targets() {
        check(true, 4);
    }

    fn forced_targets(s: &Scenario, attacker: &str) -> Vec<String> {
        s.events_of(GameEventType::AttackDeclared)
            .into_iter()
            .filter_map(|event| match event {
                GameEvent::AttackDeclared { attacker_id, target_id, forced: true, .. } if attacker_id == attacker => {
                    Some(target_id)
                }
                _ => None,
            })
            .collect()
    }

    #[test]
    fn r5865603_radiant_first_strike_is_gone_at_end_of_turn() {
        let mut s = board(true);
        let mine = s.unit_at(P1, 1).id;
        tornado(&mut s, &mine);
        assert!(has_keyword(&s.stats(&mine).keywords, KeywordKind::FirstStrike));
        s.end_turn();
        assert!(!has_keyword(&s.stats(&mine).keywords, KeywordKind::FirstStrike));
    }

    #[test]
    fn r5865603_each_attack_draws_its_target_at_random_among_the_enemies() {
        let mut seen: Vec<String> = Vec::new();
        for seed in 0..8 {
            let mut s = scenario(json!({
                "seed": format!("tornado-targets-{seed}"),
                "p1": {
                    "backrow": [{ "def": ID, "radiant": true, "faceUp": true, "lane": 1 }],
                    "field": [{ "def": BODY, "lane": 1 }, { "def": BODY, "lane": 2 }],
                    "hand": [FILLER],
                    "library": filler(4),
                },
                "p2": {
                    "field": [{ "def": BODY, "lane": 1 }, { "def": BODY, "lane": 2 }],
                    "hand": [FILLER],
                    "library": filler(4),
                    "health": START,
                },
            }));
            let mine = s.unit_at(P1, 1).id;
            let ally = s.unit_at(P1, 2).id;
            let enemies = [s.unit_at(P2, 1).id, s.unit_at(P2, 2).id, "hero-p2".to_string()];
            tornado(&mut s, &mine);
            let targets = forced_targets(&s, &mine);
            assert_eq!(targets.len(), 4);
            for target in nonempty(targets, "forced attacks") {
                assert!(enemies.contains(&target), "{target} is no enemy");
                assert_ne!(target, ally);
                if !seen.contains(&target) {
                    seen.push(target);
                }
            }
        }
        assert!(seen.len() >= 2, "the targets vary: {seen:?}");
    }

    #[test]
    fn r5865603_it_cannot_aim_at_an_enemy_unit() {
        let mut s = board(false);
        let theirs = s.unit_at(P2, 1).id;
        s.expect_refused(|s| tornado(s, &theirs));
    }
}
