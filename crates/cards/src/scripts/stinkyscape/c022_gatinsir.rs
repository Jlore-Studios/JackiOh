//! S #22 Gatinsir (SPEC §8.10 row 22; R1849009, R1875002).
//! Set face-down, it answers an attack an enemy Unit declares (never a forced one, R121; R1875002) with a
//! chance to reveal (`revealChance`, R1849009): the match rng rolls once against `chance`, its controller's
//! Luck rolling again (R987); a miss leaves it set (R33). A hit fires it in §4.2 step 4's trap window:
//! {disruptors} S #23 into open backrow zones, then {phalanxes} S #82 into open unit zones (R64). A summon
//! that names its card fires its Cry (R411): each Phalanx runs its Cry for Gatinsir's controller in
//! arrival order (R2176000), their Discovers answered at random inside the attack, since its controller is not
//! on turn (R5710000). The attack then goes on as declared (ST9's AMBUSH, R1875002).

use jackioh_engine::effects::summon;
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-022";

const WARP_DISRUPTOR: &str = "stinkyscape-023";
const PHALANX: &str = "stinkyscape-082";

/// The declared chance on the face that is up; the engine reads the card's own `chance` over it (R386).
fn declared_chance(radiant: bool) -> i32 {
    match crate::card_def(ID)
        .params
        .as_ref()
        .and_then(|params| params.iter().find(|entry| entry.key == "chance"))
    {
        Some(param) if radiant => param.radiant,
        Some(param) => param.base,
        None => panic!("{ID} declares chance (catalog params)"),
    }
}

/// R1875002: declared by a Unit its controller's opponent controls; a forced one has no declarer (R121).
fn enemy_attacks(ctx: &EffectContext<'_>, event: &GameEvent) -> bool {
    match event {
        GameEvent::AttackDeclared {
            attacker_id,
            forced: false,
            ..
        } => find_instance(&*ctx.state, attacker_id).is_some_and(|attacker| attacker.controller != ctx.controller),
        _ => false,
    }
}

fn summons(def_id: &str, count: i32, radiant: bool) -> impl Iterator<Item = Effect> + '_ {
    (0..count).map(move |_| summon(json_as(json!({ "defId": def_id, "radiant": radiant }))))
}

fn phalanx_crys() -> Effect {
    for_each_card(ForEachCardArgs {
        cards: Arc::new(|ctx: &mut EffectContext<'_>| {
            summoned_so_far(ctx)
                .into_iter()
                .filter(|id| find_instance(&*ctx.state, id).is_some_and(|card| card.def_id == PHALANX))
                .collect()
        }),
        each: Arc::new(|instance_id: &str| trigger_cry(json_as(json!({ "instanceId": instance_id })))),
    })
}

fn gatinsir(radiant: bool) -> Script {
    let ambush = TriggerDef::new(
        "gatinsir",
        &[GameEventType::AttackDeclared],
        move |ctx, _event| {
            let mut effects: Vec<Effect> = summons(WARP_DISRUPTOR, param(&*ctx, "disruptors"), radiant).collect();
            effects.extend(summons(PHALANX, param(&*ctx, "phalanxes"), radiant));
            effects.push(phalanx_crys());
            effects
        },
    )
    .with_when(|ctx, event| enemy_attacks(ctx, event));
    Script {
        static_flags: Some(StaticFlags {
            reveal_chance: Some(declared_chance(radiant)),
            ..StaticFlags::default()
        }),
        triggers: vec![ambush],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: gatinsir(false),
        radiant: gatinsir(true),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    use super::{ID, PHALANX, WARP_DISRUPTOR};

    const VANILLA: &str = "stand-in (1) 4/4 R12/12";
    const MOTHS: &str = "core-009";
    const PHALANX_PICKS: usize = 2;
    const CHANCE: i32 = 30;

    fn trapped(seed: &str, radiant: bool, p2_field: Value) -> Scenario {
        let mut s = crate::scenario(json!({
            "seed": seed,
            "p1": { "field": [{ "def": VANILLA, "lane": 1 }], "library": crate::filler(4) },
            "p2": {
                "field": p2_field,
                "backrow": [{ "def": ID, "radiant": radiant, "lane": 5 }],
                "library": crate::filler(4),
            },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s
    }

    fn roll_next(s: &mut Scenario, percent: i32, hit: bool) {
        let seed = s.state().seed.clone();
        let chance = f64::from(percent) / f64::from(PERCENT);
        let cursor = cursor_where(&seed, |cursor| (Rng::new(&seed, cursor).next() < chance) == hit);
        s.state_mut().rng_cursor = cursor;
    }

    // Whether any trap fired in the last step (not Scenario::last_count).
    fn fired(s: &Scenario) -> bool {
        s.last_events().iter().any(|event| event.event_type() == GameEventType::TrapFired)
    }

    /// What the ambush summoned into `row`, by the summon's own definition, and whether each arrived Radiant: a
    /// Phalanx has fused its Weapons by the time the attack returns (R1862002, R5710000).
    fn defs_in(s: &Scenario, row: Row) -> Vec<(String, bool)> {
        s.last_events()
            .iter()
            .filter_map(|event| match event {
                GameEvent::Summoned {
                    instance_id,
                    def_id,
                    row: arrived,
                    ..
                } if *arrived == row => Some((def_id.clone(), s.card(instance_id.as_str()).radiant)),
                _ => None,
            })
            .collect()
    }

    fn summoned_defs(s: &Scenario) -> Vec<String> {
        s.last_events()
            .iter()
            .filter_map(|event| match event {
                GameEvent::Summoned { def_id, .. } => Some(def_id.clone()),
                _ => None,
            })
            .collect()
    }

    /// The Phalanxes the last step summoned, in arrival order.
    fn summoned_phalanxes(s: &Scenario) -> Vec<String> {
        s.last_events()
            .iter()
            .filter_map(|event| match event {
                GameEvent::Summoned { instance_id, def_id, .. } if def_id == PHALANX => Some(instance_id.clone()),
                _ => None,
            })
            .collect()
    }

    /// R5710000: the Phalanxes' Discovers asked of p2 on p1's turn, each answered at random inside p1's attack,
    /// none left open.
    fn discovers_answered(s: &Scenario) -> usize {
        assert!(s.state().pending.is_none(), "R5710000: nothing is left asking p2 on p1's turn");
        let opened = s
            .last_events()
            .iter()
            .filter(|event| {
                matches!(
                    event,
                    GameEvent::PromptOpened {
                        player: P2,
                        kind: Some(PromptKind::Discover),
                        ..
                    }
                )
            })
            .count();
        let answered = s
            .last_events()
            .iter()
            .filter(|event| matches!(event, GameEvent::PromptAnswered { player: P2, .. }))
            .count();
        assert_eq!(opened, answered, "each Discover p2 was offered was answered");
        answered
    }

    /// Each Weapon fused into one of the Phalanxes in the last step (R1862002): the Phalanx, then what fused.
    fn phalanx_fusions(s: &Scenario) -> Vec<(String, Vec<String>)> {
        let phalanxes = summoned_phalanxes(s);
        s.last_events()
            .iter()
            .filter_map(|event| match event {
                GameEvent::Fused {
                    instance_ids,
                    result_instance_id,
                    ..
                } if phalanxes.contains(result_instance_id) => Some((result_instance_id.clone(), instance_ids.clone())),
                _ => None,
            })
            .collect()
    }

    /// How many Weapons each Phalanx the last step summoned took, in arrival order.
    fn picks_per_phalanx(s: &Scenario) -> Vec<usize> {
        let fusions = phalanx_fusions(s);
        summoned_phalanxes(s)
            .iter()
            .map(|phalanx| fusions.iter().filter(|(host, _)| host == phalanx).count())
            .collect()
    }

    mod base {
        use super::*;

        #[test]
        fn r1849009_a_roll_under_30_reveals_it_and_the_ambush_lands_before_the_combat() {
            let mut s = trapped("gatinsir-hit", false, json!([]));
            roll_next(&mut s, CHANCE, true);
            let attacker = s.unit_at(P1, 1);
            s.attack(&attacker, "hero");
            assert!(fired(&s));
            assert_eq!(
                summoned_defs(&s),
                [WARP_DISRUPTOR, WARP_DISRUPTOR, PHALANX, PHALANX].map(String::from)
            );
            assert_eq!(
                defs_in(&s, Row::Backrow),
                vec![(WARP_DISRUPTOR.to_string(), false), (WARP_DISRUPTOR.to_string(), false)]
            );
            assert_eq!(
                defs_in(&s, Row::Units),
                vec![(PHALANX.to_string(), false), (PHALANX.to_string(), false)]
            );
            assert_eq!(discovers_answered(&s), 2 * PHALANX_PICKS);
            s.expect_in_zone(ID, "graveyard");
            // R1875002: the attack goes on, with the two Disruptors' +2 each.
            s.expect_health(P2, HERO_HEALTH - (4 + 2 + 2));
        }

        #[test]
        fn r2176000_each_phalanx_it_summons_runs_its_cry_for_its_controller_before_the_combat() {
            let mut s = trapped("gatinsir-cry", false, json!([]));
            roll_next(&mut s, CHANCE, true);
            let attacker = s.unit_at(P1, 1);
            s.attack(&attacker, "hero");
            assert_eq!(discovers_answered(&s), 2 * PHALANX_PICKS);
            // Each took two Weapons (R1862002), then the combat went on.
            assert_eq!(picks_per_phalanx(&s), [PHALANX_PICKS, PHALANX_PICKS]);
            s.expect_health(P2, HERO_HEALTH - (4 + 2 + 2));
        }

        /// R5710000: p2 is never asked on p1's turn. Its four Discovers are drawn from the match rng inside p1's
        /// attack, so the same board on the same seed arms the Phalanxes with the same Weapons.
        #[test]
        fn r5710000_its_phalanxes_discovers_are_answered_at_random_inside_the_attack_the_same_seed_drawing_the_same()
        {
            let armed = || {
                let mut s = trapped("gatinsir-random", false, json!([]));
                roll_next(&mut s, CHANCE, true);
                let attacker = s.unit_at(P1, 1);
                s.attack(&attacker, "hero");
                assert_eq!(s.state().active, P1, "still p1's turn");
                assert_eq!(discovers_answered(&s), 2 * PHALANX_PICKS);
                assert_eq!(picks_per_phalanx(&s), [PHALANX_PICKS, PHALANX_PICKS]);
                phalanx_fusions(&s)
            };
            assert_eq!(armed(), armed());
        }

        #[test]
        fn r1875002_a_forced_attack_rolls_nothing() {
            // Moths makes p1's Vanilla attack Gatinsir at p2's turn start: an attack no one declared (R121).
            let mut s = trapped("gatinsir-forced", false, json!([{ "def": MOTHS, "lane": 2 }]));
            let cursor = s.state().rng_cursor;
            s.end_turn();
            assert!(s.events().iter().any(|event| matches!(
                event,
                GameEvent::AttackDeclared { forced: true, .. }
            )));
            assert!(!s.events().iter().any(|event| event.event_type() == GameEventType::TrapFired));
            assert_eq!(s.backrow(P2, 5).map(|card| card.def_id), Some(ID.to_string()));
            assert_eq!(s.state().rng_cursor, cursor);
        }

        #[test]
        fn r1849009_a_roll_over_30_leaves_it_set_and_nothing_is_seen() {
            let mut s = trapped("gatinsir-miss", false, json!([]));
            roll_next(&mut s, CHANCE, false);
            let attacker = s.unit_at(P1, 1);
            s.attack(&attacker, "hero");
            assert!(!fired(&s));
            let set = s.backrow(P2, 5).expect("still set");
            assert_eq!(set.def_id, ID);
            assert_ne!(set.face_up, Some(true));
            assert!(summoned_defs(&s).is_empty());
            s.expect_health(P2, HERO_HEALTH - 4);
        }

        #[test]
        fn r1875002_its_own_sides_attack_does_not_roll() {
            let mut s = trapped("gatinsir-own", false, json!([{ "def": VANILLA, "lane": 2 }]));
            let cursor = s.state().rng_cursor;
            s.end_turn();
            let own = s.unit_at(P2, 2);
            s.attack(&own, "hero");
            assert!(!fired(&s));
            assert_eq!(s.state().rng_cursor, cursor);
        }

        #[test]
        fn with_one_open_unit_zone_one_phalanx_arrives() {
            let field: Vec<Value> = (1..=4).map(|lane| json!({ "def": VANILLA, "lane": lane })).collect();
            let mut s = trapped("gatinsir-full", false, json!(field));
            roll_next(&mut s, CHANCE, true);
            let attacker = s.unit_at(P1, 1);
            s.attack(&attacker, "hero");
            assert!(fired(&s));
            assert_eq!(summoned_phalanxes(&s), [s.unit_at(P2, 5).id]);
            assert_eq!(
                summoned_defs(&s),
                [WARP_DISRUPTOR, WARP_DISRUPTOR, PHALANX].map(String::from)
            );
            assert_eq!(discovers_answered(&s), PHALANX_PICKS);
        }

        #[test]
        fn chance_disruptors_and_phalanxes_read_through_param() {
            let mut s = trapped("gatinsir-param", false, json!([]));
            let trap = s.backrow(P2, 5).expect("set").id;
            assert_eq!(crate::upgrade_number(&mut s, &trap, "chance"), CHANCE + 10);
            assert_eq!(crate::upgrade_number(&mut s, &trap, "disruptors"), 3);
            assert_eq!(crate::degrade_number(&mut s, &trap, "phalanxes"), 1);
            let seed = s.state().seed.clone();
            let cursor = cursor_where(&seed, |cursor| {
                let roll = Rng::new(&seed, cursor).next();
                roll >= f64::from(CHANCE) / f64::from(PERCENT) && roll < f64::from(CHANCE + 10) / f64::from(PERCENT)
            });
            s.state_mut().rng_cursor = cursor;
            let attacker = s.unit_at(P1, 1);
            s.attack(&attacker, "hero");
            assert!(fired(&s));
            assert_eq!(
                summoned_defs(&s),
                [WARP_DISRUPTOR, WARP_DISRUPTOR, WARP_DISRUPTOR, PHALANX].map(String::from)
            );
            assert_eq!(discovers_answered(&s), PHALANX_PICKS);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r1849009_all_four_arrive_radiant() {
            let mut s = trapped("gatinsir-radiant", true, json!([]));
            roll_next(&mut s, CHANCE, true);
            let attacker = s.unit_at(P1, 1);
            s.attack(&attacker, "hero");
            assert!(fired(&s));
            assert_eq!(
                defs_in(&s, Row::Backrow),
                vec![(WARP_DISRUPTOR.to_string(), true), (WARP_DISRUPTOR.to_string(), true)]
            );
            assert_eq!(
                defs_in(&s, Row::Units),
                vec![(PHALANX.to_string(), true), (PHALANX.to_string(), true)]
            );
            assert_eq!(discovers_answered(&s), 2 * PHALANX_PICKS);
            assert_eq!(picks_per_phalanx(&s), [PHALANX_PICKS, PHALANX_PICKS]);
        }

        #[test]
        fn r1849009_a_miss_leaves_it_set() {
            let mut s = trapped("gatinsir-radiant-miss", true, json!([]));
            roll_next(&mut s, CHANCE, false);
            let attacker = s.unit_at(P1, 1);
            s.attack(&attacker, "hero");
            assert!(!fired(&s));
            assert_eq!(s.backrow(P2, 5).map(|card| card.def_id), Some(ID.to_string()));
        }
    }
}
