//! C+ #7 The House (SPEC §8.7 row 7, R406, R1704002, R5380002).
//! The Cry is one placement of `tokens` on itself (§6.3 Plague Counter, R689; R471's multiplier applies).
//! The Activate is once per turn (§6.2, R384), its twin chosen by a mode declared in the `activate` action
//! (R81): fresh cards, yours, no Cry (R1), R64's placement. With no counter on it, or no unit zone free, it
//! cannot be activated (R1704002); an empty Locked zone is free, as the summon enters it (R688, R5380002).
//! R5966000: the room is a twin's whole fit, a GIGA's four zones under FvH #100's lasting GIGA.

use jackioh_engine::prelude::*;

pub const ID: &str = "classicplus-007";

/// R406: "Right-House Protector" is Core #3.
const RIGHT_HOUSE: &str = "core-003";
const WRONG_HOUSE: &str = "classicplus-006";
/// R406: "(2 in 3)", the kept v0.4.0f script's odds.
const RIGHT_HOUSE_ODDS: f64 = 2.0 / 3.0;
/// R1704002: the Activate's modes.
const DEFENDER: &str = "defender";
const ATTACKER: &str = "attacker";

/// R1704002: the twin named by the mode the action declares; `room` finds its zone.
fn house(radiant: bool, room: Room) -> ActivationDecl {
    ActivationDecl {
        id: "house".to_string(),
        label: "Spend a Plague Counter: summon a Right-house defender or a Wrong-House Attacker".to_string(),
        uses: ActivationUses::Count(1),
        cost: None,
        targets: Vec::new(),
        modes: vec![ModeDecl {
            kind: PromptKind::Mode,
            options: vec![DEFENDER.to_string(), ATTACKER.to_string()],
        }],
        can_activate: Some(condition_hook(move |c| {
            plague_on(c.self_) >= 1 && room(c.state, c.controller, radiant)
        })),
        has: None,
        run: hook(move |ctx| {
            let def_id = match ctx.modes.first().map(String::as_str) {
                Some(DEFENDER) => RIGHT_HOUSE,
                Some(ATTACKER) => WRONG_HOUSE,
                _ => return vec![],
            };
            let mut args = json!({ "defId": def_id });
            if radiant {
                args["radiant"] = json!(true);
            }
            vec![consume_plague(json_as(json!({ "amount": 1 }))), summon(json_as(args))]
        }),
    }
}

/// Whether a twin of the face (`radiant`) has room: its whole fit (R5966000), or the kept scripts' zone.
type Room = fn(&GameState, PlayerId, bool) -> bool;

/// R5966000: a twin's whole fit, a GIGA's four zones when it would enter GIGA (R3546002).
fn twin_fits(state: &GameState, player: PlayerId, radiant: bool) -> bool {
    [RIGHT_HOUSE, WRONG_HOUSE].into_iter().any(|twin| summon_lands_for(state, player, twin, radiant))
}

fn the_house(radiant: bool, room: Room) -> Script {
    Script {
        cry: Some(hook(|ctx| {
            vec![place_plague(json_as(json!({ "amount": param(&*ctx, "tokens") })))]
        })),
        activations: vec![house(radiant, room)],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: the_house(false, twin_fits),
        radiant: the_house(true, twin_fits),
    }
}

/// R767000: kept for replays: the Activate refused while only a Locked unit zone stood empty.
pub fn script_kept_5380() -> CardScripts {
    CardScripts {
        base: the_house(false, |state, player, _| first_free_zone(state, player, Row::Units).is_some()),
        radiant: the_house(true, |state, player, _| first_free_zone(state, player, Row::Units).is_some()),
    }
}

/// R767000: kept for replays before #5966: one entry zone was room even for a GIGA twin (R5966000).
pub fn script_kept_5966() -> CardScripts {
    CardScripts {
        base: the_house(false, |state, player, _| first_entry_zone(state, player, Row::Units).is_some()),
        radiant: the_house(true, |state, player, _| first_entry_zone(state, player, Row::Units).is_some()),
    }
}

fn summon_one() -> Hook {
    hook(|ctx| {
        if first_free_zone(ctx.state, ctx.controller, Row::Units).is_none() {
            vec![]
        } else {
            let def_id = if ctx.rng.chance(RIGHT_HOUSE_ODDS) { RIGHT_HOUSE } else { WRONG_HOUSE };
            vec![summon(json_as(json!({ "defId": def_id })))]
        }
    })
}

fn summon_both() -> Hook {
    hook(|_ctx| {
        vec![summon(json_as(json!({ "defId": RIGHT_HOUSE }))), summon(json_as(json!({ "defId": WRONG_HOUSE })))]
    })
}

/// R767000: kept for v0.4.0f's replays: the Cry and start-of-turn summons (R406).
pub fn script_v0_4_0f() -> CardScripts {
    let one = summon_one();
    let both = summon_both();
    CardScripts {
        base: Script {
            cry: Some(one.clone()),
            start_of_turn: Some(one),
            ..Script::default()
        },
        radiant: Script {
            cry: Some(both.clone()),
            start_of_turn: Some(both),
            ..Script::default()
        },
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    const HOUSE: &str = "classicplus-007";
    const RIGHT: &str = "core-003";
    const WRONG: &str = "classicplus-006";
    const VANILLA: &str = "stand-in (1) 4/4 R12/12";
    const HIT_JOB: &str = "core-016";
    const FILLER: &str = "core-010";
    const STOCKPILE: &str = "core-005";

    use crate::merged;

    fn setup(p1: Value, radiant_face: bool, seed: Option<&str>) -> Scenario {
        crate::register_all();
        let mut options = json!({
            "p1": merged(
                json!({
                    "hand": [{ "def": HOUSE, "radiant": radiant_face }, FILLER],
                    "library": [STOCKPILE, STOCKPILE, STOCKPILE],
                    "mana": 8,
                }),
                p1,
            ),
            "p2": { "hand": [FILLER], "library": [STOCKPILE, STOCKPILE, STOCKPILE] },
        });
        if let Some(seed) = seed {
            options["seed"] = json!(seed);
        }
        scenario(options)
    }

    /// Not The House's own arrival in its backrow zone.
    fn summoned(s: &Scenario) -> Vec<String> {
        s.events()
            .iter()
            .filter_map(|event| match event {
                GameEvent::Summoned { def_id, .. } if def_id != HOUSE => Some(def_id.clone()),
                _ => None,
            })
            .collect()
    }

    fn counters(s: &Scenario) -> i32 {
        plague_on(s.card(HOUSE))
    }

    /// A turn each, so its controller may activate it again.
    fn next_turn(s: &mut Scenario) {
        s.end_turn();
        s.end_turn();
        assert_eq!(s.state().active, P1);
    }

    mod base {
        use super::*;

        #[test]
        fn costs_3_refused_with_2_mana() {
            let mut s = setup(json!({}), false, None);
            crate::expect_costs(&mut s, HOUSE, 3, json!({ "zone": 1 }));
        }

        #[test]
        fn r1704002_cry_places_2_counters() {
            let mut s = setup(json!({}), false, None);
            s.play(HOUSE, json!({ "zone": 1 }));
            assert_eq!(counters(&s), 2);
            assert_eq!(summoned(&s), Vec::<String>::new());
            // Nothing at the start of a turn.
            next_turn(&mut s);
            assert_eq!(summoned(&s), Vec::<String>::new());
            assert_eq!(counters(&s), 2);
        }

        #[test]
        fn r1704002_activate_spends_one_summons_the_named_twin_once_a_turn() {
            let mut s = setup(json!({}), false, None);
            s.play(HOUSE, json!({ "zone": 1 }));
            let cursor = s.state().rng_cursor;
            s.activate(HOUSE, json!({ "modes": ["defender"] }));
            assert_eq!(summoned(&s), vec![RIGHT]);
            assert_eq!(counters(&s), 1);
            // The controller's choice, no roll.
            assert_eq!(s.state().rng_cursor, cursor);
            let unit = s.unit(P1, 1).expect("a twin in lane 1");
            assert_eq!(
                (unit.def_id.clone(), unit.owner, unit.controller, unit.radiant),
                (RIGHT.to_string(), P1, P1, false)
            );
            s.expect_refused_with(
                |s| s.activate(HOUSE, json!({ "modes": ["attacker"] })),
                "already been used",
            );
            next_turn(&mut s);
            s.activate(HOUSE, json!({ "modes": ["attacker"] }));
            assert_eq!(summoned(&s), vec![RIGHT, WRONG]);
            assert_eq!(s.unit(P1, 2).map(|unit| unit.def_id), Some(WRONG.to_string()));
            assert_eq!(counters(&s), 0);
            s.expect_refused(|s| s.activate(HOUSE, json!({ "modes": [] })));
        }

        #[test]
        fn r1704002_refused_with_no_counter_or_full_board() {
            let mut s = setup(json!({}), false, None);
            s.play(HOUSE, json!({ "zone": 1 }));
            for mode in ["defender", "attacker"] {
                s.activate(HOUSE, json!({ "modes": [mode] }));
                next_turn(&mut s);
            }
            assert_eq!(counters(&s), 0);
            s.expect_refused_with(
                |s| s.activate(HOUSE, json!({ "modes": ["attacker"] })),
                "can't be activated now",
            );

            let mut full = setup(json!({ "field": [VANILLA, VANILLA, VANILLA, VANILLA, VANILLA] }), false, None);
            full.play(HOUSE, json!({ "zone": 1 }));
            assert_eq!(counters(&full), 2);
            full.expect_refused_with(
                |s| s.activate(HOUSE, json!({ "modes": ["defender"] })),
                "can't be activated now",
            );
            assert!(
                !legal_actions(full.state(), P1)
                    .iter()
                    .any(|action| matches!(action, ActionBody::Activate { .. }))
            );
        }

        #[test]
        fn r11_the_twins_are_cards_not_tokens_a_wrong_house_attacker_it_made_goes_to_your_graveyard_when_it_dies() {
            let mut s = setup(json!({ "hand": [{ "def": HOUSE }, HIT_JOB, FILLER] }), false, None);
            s.play(HOUSE, json!({ "zone": 1 }));
            s.activate(HOUSE, json!({ "modes": ["attacker"] }));
            let made = s.unit(P1, 1).expect("a twin in lane 1");
            assert_eq!(made.def_id, WRONG);

            s.play(HIT_JOB, json!({ "targets": [{ "pick": "instance", "instanceId": made.id }] }));

            s.expect_in_zone(&made, "graveyard");
            assert!(s.pile(P1, "graveyard").iter().any(|card| card.def_id == WRONG));
        }

        #[test]
        fn r5380002_its_activate_is_offered_with_only_a_locked_zone_empty_and_the_twin_stands_there() {
            let mut s = setup(json!({ "field": [VANILLA, VANILLA, VANILLA, VANILLA] }), false, None);
            s.play(HOUSE, json!({ "zone": 1 }));
            let locked = ZoneSlot { player: P1, row: Row::Units, lane: 5 };
            lock_zone(s.state_mut(), locked);
            s.activate(HOUSE, json!({ "modes": ["defender"] }));
            assert_eq!(s.unit(P1, 5).map(|unit| unit.def_id), Some(RIGHT.to_string()));
            assert!(is_locked(s.state(), locked), "the Lock outlasts the summon");
        }

        #[test]
        fn r64_lands_in_the_leftmost_open_unit_zone() {
            let mut s = setup(json!({ "field": [VANILLA, { "def": VANILLA, "lane": 3 }] }), false, None);
            s.play(HOUSE, json!({ "zone": 1 }));
            s.activate(HOUSE, json!({ "modes": ["defender"] }));
            assert_eq!(s.unit(P1, 2).map(|unit| unit.def_id), Some(RIGHT.to_string()));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn costs_3_refused_with_2_mana() {
            let mut s = setup(json!({}), true, None);
            crate::expect_costs(&mut s, HOUSE, 3, json!({ "zone": 1 }));
        }

        #[test]
        fn r1704002_cry_places_2_counters() {
            let mut s = setup(json!({}), true, None);
            s.play(HOUSE, json!({ "zone": 1 }));
            assert_eq!(counters(&s), 2);
            assert_eq!(summoned(&s), Vec::<String>::new());
        }

        #[test]
        fn r1704002_summons_a_radiant_twin() {
            let mut s = setup(json!({}), true, None);
            s.play(HOUSE, json!({ "zone": 1 }));
            s.activate(HOUSE, json!({ "modes": ["defender"] }));
            next_turn(&mut s);
            s.activate(HOUSE, json!({ "modes": ["attacker"] }));
            assert_eq!(summoned(&s), vec![RIGHT, WRONG]);
            assert_eq!(
                [1, 2]
                    .iter()
                    .map(|&lane| s.unit(P1, lane).map(|unit| (unit.def_id, unit.radiant, unit.owner)))
                    .collect::<Vec<_>>(),
                vec![
                    Some((RIGHT.to_string(), true, P1)),
                    Some((WRONG.to_string(), true, P1))
                ]
            );
            assert_eq!(counters(&s), 0);
        }
    }

    /// R767000: v0.4.0f's kept scripts.
    mod v0_4_0f {
        use super::*;

        fn kept(run: impl FnOnce()) {
            crate::under_kept(HOUSE, super::super::script_v0_4_0f(), run);
        }

        /// The defs its Cry summoned under `seed`.
        fn cry_roll(seed: &str) -> Vec<String> {
            let mut s = setup(json!({}), false, Some(seed));
            s.play(HOUSE, json!({ "zone": 1 }));
            summoned(&s)
        }

        #[test]
        fn r406_its_cry_summons_one_of_the_twins_yours_with_no_cry_a_seeded_roll_gives_a_fixed_unit() {
            kept(|| {
                let mut s = setup(json!({}), false, None);
                s.play(HOUSE, json!({ "zone": 1 }));

                let defs = summoned(&s);
                assert_eq!(defs.len(), 1);
                assert!([RIGHT, WRONG].contains(&defs[0].as_str()));
                let unit = s.unit(P1, 1).expect("a twin in lane 1");
                assert_eq!(
                    (unit.def_id.clone(), unit.owner, unit.controller, unit.radiant),
                    (defs[0].clone(), P1, P1, false)
                );
                assert_eq!(cry_roll("jackioh-harness"), defs);
            });
        }

        #[test]
        fn r406_2_in_3_is_the_right_house_defender_s_chance_both_come_up_the_defender_about_twice_as_often() {
            kept(|| {
                let mut right = 0;
                let mut wrong = 0;
                for seed in 1..=90 {
                    let made = cry_roll(&format!("house-{seed}"));
                    match made.first().map(String::as_str) {
                        Some(RIGHT) => right += 1,
                        Some(WRONG) => wrong += 1,
                        _ => {}
                    }
                }
                assert_eq!(right + wrong, 90);
                assert!(right > 45);
                assert!(right < 75);
            });
        }

        #[test]
        fn s2_2_summons_again_at_the_start_of_your_turn_and_nothing_at_the_opponent_s() {
            kept(|| {
                let mut s = setup(json!({}), false, None);
                s.play(HOUSE, json!({ "zone": 1 }));
                assert_eq!(summoned(&s).len(), 1);

                s.end_turn();
                assert_eq!(s.state().active, P2);
                assert_eq!(summoned(&s).len(), 1);

                s.end_turn();
                assert_eq!(s.state().active, P1);
                assert_eq!(summoned(&s).len(), 2);
            });
        }

        #[test]
        fn r129_a_full_board_summons_nothing_and_rolls_nothing() {
            kept(|| {
                let mut s = setup(json!({ "field": [VANILLA, VANILLA, VANILLA, VANILLA, VANILLA] }), false, None);
                let cursor = s.state().rng_cursor;
                s.play(HOUSE, json!({ "zone": 1 }));
                assert_eq!(summoned(&s), Vec::<String>::new());
                assert_eq!(s.state().rng_cursor, cursor);
            });
        }

        #[test]
        fn r406_radiant_its_cry_and_each_start_of_your_turn_summon_one_of_each_on_their_base_faces() {
            kept(|| {
                let mut s = setup(json!({}), true, None);
                s.play(HOUSE, json!({ "zone": 1 }));
                assert_eq!(summoned(&s), vec![RIGHT, WRONG]);
                assert_eq!(
                    [1, 2]
                        .iter()
                        .map(|&lane| s.unit(P1, lane).map(|unit| (unit.radiant, unit.owner)))
                        .collect::<Vec<_>>(),
                    vec![Some((false, P1)), Some((false, P1))]
                );
                s.end_turn();
                s.end_turn();
                assert_eq!(summoned(&s), vec![RIGHT, WRONG, RIGHT, WRONG]);
            });
        }
    }

    /// The House played into backrow zone 1 beside `bodies` Units in lanes 1 to `bodies`, then the lasting GIGA
    /// held (R5700060), so The House itself keeps one zone.
    fn housed_under_giga(radiant: bool, bodies: usize) -> Scenario {
        let field: Vec<Value> = (0..bodies).map(|_| json!(VANILLA)).collect();
        let mut s = setup(json!({ "field": field }), radiant, None);
        s.play(HOUSE, json!({ "zone": 1 }));
        crate::hold_lasting_giga(&mut s, P1);
        s
    }

    #[test]
    fn r5966000_under_the_lasting_giga_with_no_fit_it_is_not_offered_and_with_one_its_unit_lands_giga() {
        for radiant in [false, true] {
            let mut s = housed_under_giga(radiant, 4);
            assert_eq!(counters(&s), 2, "radiant {radiant}");
            assert!(
                !legal_actions(s.state(), P1)
                    .iter()
                    .any(|action| matches!(action, ActionBody::Activate { .. })),
                "radiant {radiant}"
            );
            s.expect_refused_with(
                |s| s.activate(HOUSE, json!({ "modes": ["defender"] })),
                "can't be activated now",
            );
            assert_eq!(counters(&s), 2, "radiant {radiant}");
            assert_eq!(summoned(&s), Vec::<String>::new(), "radiant {radiant}");

            let mut s = housed_under_giga(radiant, 3);
            s.activate(HOUSE, json!({ "modes": ["defender"] }));
            assert_eq!(counters(&s), 1, "radiant {radiant}");
            let twin = s.unit_at(P1, 4);
            assert_eq!(twin.def_id, RIGHT, "radiant {radiant}");
            assert_eq!(twin.giga, Some(true), "radiant {radiant}");
        }
    }

    #[test]
    fn r5966000_r767000_the_script_kept_before_5966_offers_it_with_one_open_zone() {
        let kept = crate::scripts::classic_plus::c007_the_house::script_kept_5966();
        crate::under_kept(HOUSE, kept, || {
            for radiant in [false, true] {
                let s = housed_under_giga(radiant, 4);
                assert!(
                    legal_actions(s.state(), P1)
                        .iter()
                        .any(|action| matches!(action, ActionBody::Activate { .. })),
                    "radiant {radiant}"
                );
            }
        });
    }
}
