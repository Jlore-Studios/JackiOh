//! SPEC §8.12 S+ #3 High Evolutionary (R1420, R3535000, R1, R3536000, R3536004).
//! R3542001: the Cry declares one friendly permanent that can evolve now (`evolution::can_evolve`:
//! on the field, not face-down or Dormant, not evolved, printing an Evolve text); none offered, no-op.
//! The Aura (`Script.evolve_extra`, R3536003) gives 1 (twice) or 2 (thrice) extra runs while this
//! acts on the field: the highest multiplier holds, never the sum, and this Cry runs under its own Aura.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-003";

/// R3542001: so only a permanent that can evolve now is offered.
const CAN_EVOLVE: &str = "highEvolutionaryCanEvolve";

const TWICE_EXTRA_RUNS: i32 = 1;
const THRICE_EXTRA_RUNS: i32 = 2;

fn evolutionary(extra: i32) -> Script {
    Script {
        targets: vec![TargetDecl::target(
            1,
            1,
            json!({ "side": "ally", "of": ["unit", "backrow"], "check": CAN_EVOLVE }),
        )],
        target_checks: IndexMap::from([(
            CAN_EVOLVE,
            target_check(|args| {
                args.candidate.is_some_and(|card| {
                    acts_on_field(args.state, card)
                        && !jackioh_engine::preview::lasting_text_off(args.state, card)
                        && jackioh_engine::evolution::can_evolve(args.state, card)
                })
            }),
        )]),
        cry: Some(hook(|_ctx| {
            vec![evolve(json_as(json!({ "target": { "of": "chosen" } })))]
        })),
        evolve_extra: Some(read_hook(move |_args| extra)),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: evolutionary(TWICE_EXTRA_RUNS),
        radiant: evolutionary(THRICE_EXTRA_RUNS),
    }
}

// S+ #3 High Evolutionary — SPEC §8.12 row 3 (R3542001; R3536000, R3536003, R3542000).
#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const EXPLORER: &str = "stinkyscapeplus-075";
    const PACK: &str = "stinkyscapeplus-075-1";
    const FLORA: &str = "stinkyscapeplus-087";

    fn board(seed: &str, radiant: bool, field: Value, backrow: Value) -> Scenario {
        scenario(json!({
            "seed": seed,
            "p1": {
                "mana": 10,
                "hand": [{ "def": ID, "radiant": radiant }],
                "field": field,
                "backrow": backrow,
                "library": crate::filler(6),
            },
            "p2": { "hand": crate::filler(1), "field": [VANILLA], "library": crate::filler(4) },
        }))
    }

    fn packs_on_top(s: &Scenario, n: usize) -> usize {
        s.pile(P1, "library").iter().take(n).filter(|card| card.def_id == PACK).count()
    }

    fn evolved(s: &Scenario) -> usize {
        s.events().iter().filter(|event| matches!(event, GameEvent::Evolved { .. })).count()
    }

    mod base {
        use super::*;

        #[test]
        fn its_cry_evolves_the_chosen_card_and_its_aura_runs_the_evolve_text_twice() {
            let mut s = board("s003-base", false, json!([EXPLORER]), json!([]));
            let target = s.unit_at(P1, 1);
            s.play(ID, json!({ "zone": 2, "targets": pick::instance(&target) }));
            assert_eq!(s.card(&target).evolved, Some(true));
            assert_eq!(evolutions_of(s.state(), P1), 1, "R3536000: one evolving, two runs");
            assert_eq!(packs_on_top(&s, 2), 2, "the Evolve text ran twice");
            assert_eq!(s.pile(P1, "library").iter().filter(|card| card.def_id == PACK).count(), 2);
            assert_eq!(evolved(&s), 1);
        }

        #[test]
        fn its_aura_doubles_an_evolution_it_did_not_cause() {
            let (mut s, ship) = built_starship(
                "s003-launch",
                json!([{ "def": AP_ROUNDS, "lane": 1 }]),
                json!({ "field": [EXPLORER, ID] }),
                json!({}),
            );
            launch_starship(&mut s, &ship);
            let explorer = s.unit_at(P1, 2);
            assert_eq!(explorer.def_id, EXPLORER);
            assert_eq!(s.card(&explorer).evolved, Some(true));
            assert_eq!(packs_on_top(&s, 2), 2, "a launch put 2 Packs on the deck");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn its_aura_runs_it_thrice() {
            let mut s = board("s003-radiant", true, json!([EXPLORER]), json!([]));
            let target = s.unit_at(P1, 1);
            s.play(ID, json!({ "zone": 2, "targets": pick::instance(&target) }));
            assert_eq!(s.card(&target).evolved, Some(true));
            assert_eq!(evolutions_of(s.state(), P1), 1);
            assert_eq!(packs_on_top(&s, 3), 3, "the Evolve text ran three times");
            assert_eq!(
                s.pile(P1, "library").iter().filter(|card| card.def_id == PACK).count(),
                3,
                "exactly 3 Packs, not 2 + 3"
            );
            assert_eq!(s.pile(P2, "library").iter().filter(|card| card.def_id == PACK).count(), 0);
        }
    }

    #[test]
    fn r3542001_an_enemy_explorer_is_refused_on_both_faces() {
        crate::register_all();
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "seed": "s003-enemy-explorer",
                "p1": {
                    "mana": 10,
                    "hand": [{ "def": ID, "radiant": radiant }],
                    "field": [EXPLORER],
                    "library": crate::filler(6),
                },
                "p2": { "hand": crate::filler(1), "field": [EXPLORER], "library": crate::filler(4) },
            }));
            let own = s.unit_at(P1, 1);
            let enemy = s.unit_at(P2, 1);
            assert_eq!(enemy.def_id, EXPLORER);
            let offered = pick::instance_ids(&s.play_targets(ID));
            assert!(offered.contains(&own.id), "radiant {radiant}: the own Explorer is offered");
            assert!(!offered.contains(&enemy.id), "radiant {radiant}: p2's Explorer is not offered");
            s.expect_refused_with(
                |s| s.play(ID, json!({ "zone": 2, "targets": pick::instance(&enemy) })),
                "not a legal target",
            );
            assert_ne!(s.card(&enemy).evolved, Some(true), "radiant {radiant}");
            assert_eq!(evolutions_of(s.state(), P2), 0, "radiant {radiant}");
            assert_eq!(evolutions_of(s.state(), P1), 0, "radiant {radiant}");
        }
    }

    #[test]
    fn r3542001_an_evolved_card_a_textless_unit_and_an_enemy_card_are_not_targets() {
        let mut s = board("s003-refused", false, json!([EXPLORER, EXPLORER, VANILLA]), json!([]));
        let spent = s.unit_at(P1, 2);
        s.card_mut(&spent).evolved = Some(true);
        let textless = s.unit_at(P1, 3);
        let enemy = s.unit_at(P2, 1);
        for card in [&spent, &textless, &enemy] {
            s.expect_refused_with(
                |s| s.play(ID, json!({ "zone": 4, "targets": pick::instance(card) })),
                "not a legal target",
            );
        }
        assert_eq!(evolutions_of(s.state(), P1), 0);
    }

    #[test]
    fn r3542001_with_no_target_the_cry_does_nothing() {
        let mut s = board("s003-none", false, json!([VANILLA]), json!([]));
        s.play(ID, json!({}));
        s.expect_in_zone(ID, "field");
        assert_eq!(evolutions_of(s.state(), P1), 0);
        assert_eq!(evolved(&s), 0);
    }

    #[test]
    fn r3542001_it_evolves_a_field_spell_in_the_backrow() {
        let mut s = board("s003-flora", false, json!([]), json!([{ "def": FLORA, "lane": 4 }]));
        let flora = s.backrow(P1, 4).expect("the Flora");
        s.play(ID, json!({ "targets": pick::instance(&flora) }));
        // Flora's Evolve places 2 Plague Counters per run, and the Aura runs it twice: 4 counters, 12/12.
        let card = s.card(&flora).clone();
        assert!(matches!(card.zone, Zone::Field { row: Row::Units, .. }), "{:?}", card.zone);
        let stats = s.stats(&card);
        assert_eq!((stats.attack, stats.health), (12, 12));
    }
}
