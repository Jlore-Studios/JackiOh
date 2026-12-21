//! S #22 Gatinsir (SPEC §8.10 row 22; R1849009, R1875002).
//! Set face-down, it answers an attack an enemy Unit declares (never a forced one, R121; R1875002) with a
//! chance to reveal (`revealChance`, R1849009): the match rng rolls once against `chance`, its controller's
//! Luck rolling again (R987); a miss leaves it set (R33). A hit fires it in §4.2 step 4's trap window:
//! {disruptors} S #23 into open backrow zones, then {phalanxes} S #82 and {halos} S #83 into open unit zones
//! (R64; #8566 traded the second Phalanx for two Halos). A summon that names its card fires its Cry (R411):
//! each Phalanx and Halo runs its Cry for Gatinsir's controller in arrival order (R2176000), their Discovers
//! drawn inside the attack (R5710000). The attack then goes on as declared (ST9's AMBUSH, R1875002).

use jackioh_engine::effects::summon;
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-022";

const WARP_DISRUPTOR: &str = "stinkyscape-023";
const PHALANX: &str = "stinkyscape-082";
const HALO: &str = "stinkyscape-083";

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

/// The Cry of every Unit in `crying` the ambush summoned, in arrival order (R2176000).
fn summoned_crys(crying: &'static [&'static str]) -> Effect {
    for_each_card(ForEachCardArgs {
        cards: Arc::new(move |ctx: &mut EffectContext<'_>| {
            summoned_so_far(ctx)
                .into_iter()
                .filter(|id| find_instance(&*ctx.state, id).is_some_and(|card| crying.contains(&card.def_id.as_str())))
                .collect()
        }),
        each: Arc::new(|instance_id: &str| trigger_cry(json_as(json!({ "instanceId": instance_id })))),
    })
}

/// `halos`: #8566's face, a Phalanx and two Halos; without, the two Phalanxes it summoned before.
fn gatinsir(radiant: bool, halos: bool) -> Script {
    let ambush = TriggerDef::new(
        "gatinsir",
        &[GameEventType::AttackDeclared],
        move |ctx, _event| {
            let mut effects: Vec<Effect> = summons(WARP_DISRUPTOR, param(&*ctx, "disruptors"), radiant).collect();
            effects.extend(summons(PHALANX, param(&*ctx, "phalanxes"), radiant));
            if halos {
                effects.extend(summons(HALO, param(&*ctx, "halos"), radiant));
                effects.push(summoned_crys(&[PHALANX, HALO]));
            } else {
                effects.push(summoned_crys(&[PHALANX]));
            }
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
        base: gatinsir(false, true),
        radiant: gatinsir(true, true),
    }
}

/// Before Vainglorious Balance Changes II (#8566): two Phalanxes and no Halo, kept for replays.
pub fn script_before_balance_vg_ii() -> CardScripts {
    CardScripts {
        base: gatinsir(false, false),
        radiant: gatinsir(true, false),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::{HALO, ID, PHALANX, WARP_DISRUPTOR};

    /// The Weapons each Phalanx and each Halo Discovers (their `weapons`).
    const PHALANX_PICKS: usize = 2;
    /// A Halo's one Discover, its pick fused in twice (R4285003).
    const HALO_PICKS: usize = 1;
    /// A Phalanx and two Halos.
    const CRIERS: usize = 3;
    /// Their Discovers: the Phalanx's two and a Halo's one each.
    const DISCOVERS: usize = PHALANX_PICKS + 2 * HALO_PICKS;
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

    /// What the ambush summoned into `row`, by the summon's definition, and whether each is Radiant (R1862002).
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
        collect_events!(s.last_events(), GameEvent::Summoned { def_id, .. } => def_id.clone())
    }

    /// The Phalanxes the last step summoned, in arrival order.
    fn summoned_phalanxes(s: &Scenario) -> Vec<String> {
        collect_events!(s.last_events(), GameEvent::Summoned { instance_id, def_id, .. } if def_id == PHALANX => instance_id.clone())
    }

    /// The Phalanxes and Halos the last step summoned, in arrival order: each runs its Cry (R2176000).
    fn summoned_criers(s: &Scenario) -> Vec<String> {
        collect_events!(s.last_events(), GameEvent::Summoned { instance_id, def_id, .. } if def_id == PHALANX || def_id == HALO => instance_id.clone())
    }

    /// R5710000: the Phalanxes' Discovers, drawn inside p1's attack.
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

    /// Each Weapon a Phalanx or Halo fused in the last step (R1862002).
    fn phalanx_fusions(s: &Scenario) -> Vec<(String, Vec<String>)> {
        let phalanxes = summoned_criers(s);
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

    /// How many Weapons each Phalanx and Halo the last step summoned took, in arrival order.
    fn picks_per_phalanx(s: &Scenario) -> Vec<usize> {
        let fusions = phalanx_fusions(s);
        summoned_criers(s)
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
                [WARP_DISRUPTOR, WARP_DISRUPTOR, PHALANX, HALO, HALO].map(String::from)
            );
            assert_eq!(
                defs_in(&s, Row::Backrow),
                vec![(WARP_DISRUPTOR.to_string(), false), (WARP_DISRUPTOR.to_string(), false)]
            );
            assert_eq!(
                defs_in(&s, Row::Units),
                vec![(PHALANX.to_string(), false), (HALO.to_string(), false), (HALO.to_string(), false)]
            );
            assert_eq!(discovers_answered(&s), DISCOVERS);
            s.expect_in_zone(ID, "graveyard");
            // R1875002: the attack goes on; the two base Disruptors arrive Dormant, their +2 off (R6510002).
            s.expect_health(P2, HERO_HEALTH - 4);
        }

        #[test]
        fn r2176000_each_phalanx_and_halo_it_summons_runs_its_cry_for_its_controller_before_the_combat() {
            let mut s = trapped("gatinsir-cry", false, json!([]));
            roll_next(&mut s, CHANCE, true);
            let attacker = s.unit_at(P1, 1);
            s.attack(&attacker, "hero");
            assert_eq!(discovers_answered(&s), DISCOVERS);
            // Each took two Weapons (R1862002), then the combat went on.
            assert_eq!(picks_per_phalanx(&s), [PHALANX_PICKS; CRIERS]);
            // The two base Disruptors arrive Dormant, their +2 off (R6510002).
            s.expect_health(P2, HERO_HEALTH - 4);
        }

        /// R5710000: the six Discovers are drawn from the match rng: the same seed arms them alike.
        #[test]
        fn r5710000_its_phalanxes_discovers_are_answered_at_random_inside_the_attack_the_same_seed_drawing_the_same()
        {
            let armed = || {
                let mut s = trapped("gatinsir-random", false, json!([]));
                roll_next(&mut s, CHANCE, true);
                let attacker = s.unit_at(P1, 1);
                s.attack(&attacker, "hero");
                assert_eq!(s.state().active, P1, "still p1's turn");
                assert_eq!(discovers_answered(&s), DISCOVERS);
                assert_eq!(picks_per_phalanx(&s), [PHALANX_PICKS; CRIERS]);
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
        fn with_one_open_unit_zone_only_the_phalanx_arrives() {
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
        fn chance_disruptors_phalanxes_and_halos_read_through_param() {
            let mut s = trapped("gatinsir-param", false, json!([]));
            let trap = s.backrow(P2, 5).expect("set").id;
            assert_eq!(crate::upgrade_number(&mut s, &trap, "chance"), CHANCE + 10);
            assert_eq!(crate::upgrade_number(&mut s, &trap, "disruptors"), 3);
            assert_eq!(crate::upgrade_number(&mut s, &trap, "phalanxes"), 2);
            assert_eq!(crate::degrade_number(&mut s, &trap, "halos"), 1);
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
                [WARP_DISRUPTOR, WARP_DISRUPTOR, WARP_DISRUPTOR, PHALANX, PHALANX, HALO].map(String::from)
            );
            assert_eq!(discovers_answered(&s), 2 * PHALANX_PICKS + HALO_PICKS);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r1849009_all_five_arrive_radiant() {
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
                vec![(PHALANX.to_string(), true), (HALO.to_string(), true), (HALO.to_string(), true)]
            );
            assert_eq!(discovers_answered(&s), DISCOVERS);
            assert_eq!(picks_per_phalanx(&s), [PHALANX_PICKS; CRIERS]);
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

    mod before_balance_vg_ii {
        use super::*;

        #[test]
        fn the_kept_script_summons_two_phalanxes_and_no_halo() {
            crate::under_kept(ID, super::super::script_before_balance_vg_ii(), || {
                let mut s = trapped("gatinsir-kept", false, json!([]));
                let trap = s.backrow(P2, 5).expect("set").id;
                assert_eq!(crate::upgrade_number(&mut s, &trap, "phalanxes"), 2);
                roll_next(&mut s, CHANCE, true);
                let attacker = s.unit_at(P1, 1);
                s.attack(&attacker, "hero");
                assert_eq!(
                    summoned_defs(&s),
                    [WARP_DISRUPTOR, WARP_DISRUPTOR, PHALANX, PHALANX].map(String::from)
                );
                assert_eq!(picks_per_phalanx(&s), [PHALANX_PICKS, PHALANX_PICKS]);
            });
        }
    }
}
