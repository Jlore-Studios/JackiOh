//! SPEC §8.16 VG #25 Tornado Trigger (R5865100, R53, R384, R4587000, R5865000, R5865603, R767000).
//! Aura: Crit 25 on its controller's Units (§10.4 layer 5, R12), summing with any other. Activate, once a
//! turn, at one of its Units: `times` forced attacks, each at a random enemy Unit drawn as it begins, never
//! the hero (R9686006; any target before #9686, `script_before_9686`); Radiant first gives it First Strike
//! this turn.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-025";

/// "Crit +25", printed on both faces and tuned by neither (`tests/cross/params.rs`, KEYWORD).
const CRIT: i32 = 25;
const USES: i32 = 1;

fn aura() -> AuraHook {
    aura_hook(|a| {
        vec![AuraEntry {
            applies: your_units(&a),
            mod_: StatMod {
                keywords: Some(vec![Keyword::Crit { n: param_or(&a, "crit", CRIT) }]),
                ..StatMod::default()
            },
        }]
    })
}

fn face(radiant: bool, units_only: bool) -> Script {
    let mut target = TargetDecl::target(1, 1, json!({ "side": "ally", "of": ["unit"] }));
    target.required = Some(true);
    let tornado = ActivationDecl {
        id: "tornado-trigger".to_string(),
        label: match (radiant, units_only) {
            (true, true) => "Give a Unit of yours First Strike this turn. It attacks {attacks|time|times}, at random enemy Units",
            (false, true) => "A Unit of yours attacks {attacks|time|times}, at random enemy Units",
            (true, false) => "Give a Unit of yours First Strike this turn. It attacks {attacks|time|times}, at random targets",
            (false, false) => "A Unit of yours attacks {attacks|time|times}, at random targets",
        }
        .to_string(),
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
            let mut attack = json!({ "attacker": { "of": "chosen" }, "times": param(&*ctx, "attacks") });
            if units_only {
                attack["among"] = json!("enemyUnits");
            }
            effects.push(forced_attack_random(json_as(attack)));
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
        base: face(false, true),
        radiant: face(true, true),
    }
}

/// R767000: at any random target.
pub fn script_before_9686() -> CardScripts {
    CardScripts {
        base: face(false, false),
        radiant: face(true, false),
    }
}

#[cfg(test)]
mod tests {
    use super::{CRIT, ID, script_before_9686};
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
    fn r5865603_base_a_unit_of_yours_attacks_2_times() {
        check(false, 2);
    }

    #[test]
    fn r5865603_radiant_first_strike_then_3_attacks() {
        check(true, 3);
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

    /// The targets of one Radiant use against two Units and a hero, `seeds` games over.
    fn drawn_targets(seeds: usize, attacks: usize) -> Vec<&'static str> {
        let mut seen: Vec<&'static str> = Vec::new();
        for seed in 0..seeds {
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
            let enemies = [
                (s.unit_at(P2, 1).id, "lane 1"),
                (s.unit_at(P2, 2).id, "lane 2"),
                ("hero-p2".to_string(), "hero"),
            ];
            tornado(&mut s, &mine);
            let targets = forced_targets(&s, &mine);
            assert_eq!(targets.len(), attacks);
            for target in nonempty(targets, "forced attacks") {
                let (_, name) = enemies.iter().find(|(id, _)| *id == target).expect("an enemy");
                if !seen.contains(name) {
                    seen.push(name);
                }
            }
        }
        seen.sort_unstable();
        seen
    }

    const SEEDS: usize = 8;

    #[test]
    fn r9686006_each_attack_draws_an_enemy_unit_and_never_the_hero() {
        assert_eq!(drawn_targets(SEEDS, 3), ["lane 1", "lane 2"]);
    }

    #[test]
    fn r9686006_with_no_enemy_unit_it_attacks_nothing() {
        let mut s = scenario(json!({
            "p1": { "backrow": [{ "def": ID, "faceUp": true, "lane": 1 }], "field": [{ "def": BODY, "lane": 1 }], "hand": [FILLER] },
            "p2": { "hand": [FILLER], "health": START },
        }));
        let mine = s.unit_at(P1, 1).id;
        tornado(&mut s, &mine);
        assert_eq!(forced_targets(&s, &mine), Vec::<String>::new());
        assert_eq!(s.state().players[P2].hero.health, START);
    }

    /// R767000: before #9686 the hero was among them.
    #[test]
    fn r9686006_r767000_an_older_games_attacks_can_draw_the_hero() {
        let seen = crate::under_kept(ID, script_before_9686(), || drawn_targets(SEEDS, 3));
        assert!(seen.contains(&"hero"), "{seen:?}");
    }

    #[test]
    fn r5865603_it_cannot_aim_at_an_enemy_unit() {
        let mut s = board(false);
        let theirs = s.unit_at(P2, 1).id;
        s.expect_refused(|s| tornado(s, &theirs));
    }
}
