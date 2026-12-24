//! Stinkyscape #142 Jade Launcher (R8853001; SPEC §8.10 row 142, R77, R102, R60, R4285001, R767000).
//! Fuses into a Unit (R1086), which takes the Activate (R1751000) and is a piece only if it was one
//! (R1852001); played alone, its death fuses a copy into its owner's Dormant Starship (R1852000). The
//! target is a declared enemy Unit (R81, R7867006; an enemy Unit or hero through Stinkyscape++ Balance Changes
//! V, `script_before_balance_v`), once a turn, twice on Radiant (R384, R1857003).
//! R1862005: the target takes the face's `damage` (R386, read through `param`; R7867006: 1, Radiant 2), then
//! one roll on the Rock's table (`add_rolled`, R960) adds a Dud, a Jade or a Red Jade to
//! the hand, a full hand burning it (§2.4). The roll keeps a best, so the controller's Luck rolls it again
//! (§6.1 Luck X, R987). No Rock is made or cast (R1862000), and no health is lost.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-142";

/// The Auspicious Rock's roll table (R960), M #39.1's.
const ROCK_TABLE: &str = "auspiciousRock";

/// "Activate" is once a turn, the Radiant face's "Activate 2" twice (R1857003).
const BASE_USES: i32 = 1;
const RADIANT_USES: i32 = 2;

/// `heroes`: whether the enemy hero is a target too (through Stinkyscape++ Balance Changes V, R7867006).
fn launch(uses: i32, heroes: bool) -> ActivationDecl {
    let (label, of) = if heroes {
        ("Deal damage to an enemy, then gain an Auspicious Rock's reward", json!(["unit", "hero"]))
    } else {
        ("Deal damage to an enemy Unit, then gain an Auspicious Rock's reward", json!(["unit"]))
    };
    ActivationDecl {
        id: "jade".into(),
        label: label.into(),
        uses: ActivationUses::Count(uses),
        cost: None,
        targets: vec![TargetDecl::target(1, 1, json!({ "side": "enemy", "of": of }))],
        modes: vec![],
        can_activate: None,
        has: None,
        run: hook(|ctx| {
            vec![
                damage(json_as(
                    json!({ "to": { "of": "chosen" }, "amount": param(&*ctx, "damage") }),
                )),
                add_rolled(json_as(json!({ "table": ROCK_TABLE }))),
            ]
        }),
    }
}

fn faces(heroes: bool) -> CardScripts {
    CardScripts {
        base: Script {
            activations: vec![launch(BASE_USES, heroes)],
            ..Script::default()
        },
        radiant: Script {
            activations: vec![launch(RADIANT_USES, heroes)],
            ..Script::default()
        },
    }
}

pub fn script() -> CardScripts {
    faces(false)
}

/// R767000: before Stinkyscape++ Balance Changes V, an enemy Unit or hero.
pub fn script_before_balance_v() -> CardScripts {
    faces(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const REWARDS: [&str; 3] = ["meditative-039-2", "meditative-039-3", "meditative-039-4"];
    /// R7867006: 1 on the base face, 2 on the Radiant one.
    const DAMAGE: i32 = 1;
    const RADIANT_DAMAGE: i32 = 2;
    /// An enemy that outlives every hit here.
    const TOUGH: &str = "stand-in (1) 9/9";

    fn at(target: &str) -> Value {
        json!({ "ability": "jade", "targets": pick::id(target) })
    }

    fn at_hero() -> Value {
        json!({ "ability": "jade", "targets": [{ "pick": "hero", "player": "p2" }] })
    }

    fn launcher_on(radiant: bool, p1: Value) -> Scenario {
        let mut p1 = p1;
        p1["field"] = json!([card_spec(ID, radiant)]);
        weapon_board("s142", p1, json!({ "field": [TOUGH] }))
    }

    /// The enemy Unit `launcher_on` deals.
    fn enemy(s: &Scenario) -> Value {
        at(&s.unit_at(P2, 1).id)
    }

    fn rewards(cards: &[CardInstance]) -> Vec<String> {
        def_ids(cards)
            .into_iter()
            .filter(|def| REWARDS.contains(&def.as_str()))
            .collect()
    }

    mod base {
        use super::*;

        #[test]
        fn r1086_an_equipped_host_takes_the_activate() {
            let mut s = weapon_board(
                "s142-equip",
                json!({ "hand": [ID], "field": [VANILLA] }),
                json!({ "field": [VANILLA] }),
            );
            let host = s.unit_at(P1, 1).id;
            let target = s.unit_at(P2, 1).id;
            crate::give_equip(&mut s, ID);
            s.play(ID, json!({ "zone": 1, "equip": true }));
            s.activate(host.as_str(), at(&target));
            assert_eq!(s.card(target.as_str()).damage, DAMAGE);
        }

        #[test]
        fn r7867006_deals_1_to_the_chosen_enemy_unit_and_adds_the_rocks_reward() {
            let mut s = launcher_on(false, json!({}));
            let target = s.unit_at(P2, 1).id;
            s.activate(ID, at(&target));
            assert_eq!(hits(s.last_events()), vec![(target, DAMAGE)]);
            assert_eq!(rewards(&s.hand(P1)).len(), 1, "{:?}", def_ids(&s.hand(P1)));
            assert_no_prompt(&s);
            s.expect_health(P1, HERO_HEALTH);
        }

        #[test]
        fn r7867006_the_enemy_hero_is_no_target() {
            for radiant in [false, true] {
                let mut s = launcher_on(radiant, json!({}));
                s.expect_refused(|s| s.activate(ID, at_hero()));
                s.expect_health(P2, HERO_HEALTH);
            }
        }

        #[test]
        fn r767000_kept_before_balance_v_the_enemy_hero_takes_the_hit_whole() {
            crate::under_kept(ID, super::super::script_before_balance_v(), || {
                let mut s = launcher_on(false, json!({}));
                s.activate(ID, at_hero());
                s.expect_health(P2, HERO_HEALTH - DAMAGE);
                assert_eq!(rewards(&s.hand(P1)).len(), 1);
            });
        }

        #[test]
        fn r1862005_a_full_hand_burns_the_reward() {
            let mut s = launcher_on(false, json!({ "hand": filler(HAND_CAP as usize) }));
            let target = enemy(&s);
            s.activate(ID, target);
            assert!(rewards(&s.hand(P1)).is_empty());
            let burned: Vec<String> = collect_events!(s.last_events(), GameEvent::Burned { def_id, .. } => def_id.clone());
            assert_eq!(burned.len(), 1);
            assert!(REWARDS.contains(&burned[0].as_str()), "{burned:?}");
        }

        #[test]
        fn r384_once_a_turn_a_second_use_refused() {
            let mut s = launcher_on(false, json!({}));
            let target = enemy(&s);
            s.activate(ID, target.clone());
            s.expect_refused_with(|s| s.activate(ID, target.clone()), "already been used");
        }

        #[test]
        fn r987_a_lucky_1_given_to_it_rolls_the_reward_again_keeping_the_best() {
            // Lucky 1 given to the Launcher (R1438) gives the roll a second try, keeping the better (R3140000:
            // no card gives Luck now). Worst to best (R960): Dud < Jade < Red Jade.
            const RANKED: [&str; 3] = ["meditative-039-3", "meditative-039-2", "meditative-039-4"];
            const SEEDS: u32 = 30;
            let rank = |s: &Scenario| {
                let got = rewards(&s.hand(P1));
                assert_eq!(got.len(), 1, "{got:?}");
                RANKED.iter().position(|id| *id == got[0]).expect("a reward")
            };
            let (mut worse_never, mut better_once) = (true, false);
            for n in 0..SEEDS {
                let seed = format!("jade-luck-{n}");
                let field = json!([{ "def": ID }]);
                let mut plain = weapon_board(&seed, json!({ "field": field }), json!({ "field": [TOUGH] }));
                let target = enemy(&plain);
                plain.activate(ID, target);
                let mut lucky = weapon_board(&seed, json!({ "field": field }), json!({ "field": [TOUGH] }));
                crate::give_lucky(&mut lucky, ID, 1);
                let target = enemy(&lucky);
                lucky.activate(ID, target);
                let (without, with) = (rank(&plain), rank(&lucky));
                worse_never &= with >= without;
                better_once |= with > without;
            }
            assert!(worse_never, "Lucky keeps the best of the rolls");
            assert!(better_once, "over {SEEDS} seeds some roll improves");
        }

        #[test]
        fn damage_reads_through_param() {
            let mut s = launcher_on(false, json!({}));
            let amount = crate::upgrade_number(&mut s, ID, "damage");
            let target = s.unit_at(P2, 1).id;
            s.activate(ID, at(&target));
            assert_eq!(hits(s.last_events()), vec![(target, amount)]);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r1857003_r7867006_two_uses_a_turn_of_2_each_and_the_third_refused() {
            let mut s = launcher_on(true, json!({}));
            let tough = s.unit_at(P2, 1).id;
            let target = enemy(&s);
            for _ in 0..RADIANT_USES {
                s.activate(ID, target.clone());
            }
            assert_eq!(s.card(tough.as_str()).damage, RADIANT_USES * RADIANT_DAMAGE);
            s.expect_health(P2, HERO_HEALTH);
            assert_eq!(rewards(&s.hand(P1)).len(), RADIANT_USES as usize);
            s.expect_refused_with(
                |s| s.activate(ID, target.clone()),
                &format!("that ability has been used {RADIANT_USES} times this turn"),
            );
        }

        #[test]
        fn its_health_is_doubled() {
            let s = launcher_on(true, json!({}));
            let view = s.stats(ID);
            assert_eq!((view.attack, view.health), (0, 6));
        }
    }
}
