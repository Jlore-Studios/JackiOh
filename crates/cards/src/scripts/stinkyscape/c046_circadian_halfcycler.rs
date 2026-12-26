//! S #46 Circadian Halfcycler (SPEC §8.10 row 46; R60, R62, R64, R456, R767000, R1183002, R1844000, R3951002,
//! R1748003, R9180000). The autopilot as an aura (R1844000), `pilotsActions: 3`: each of its controller's
//! turns while it stands engages R1183002's autopilot as the turn begins, which plays its first 3 actions
//! (R456's plays and attacks, never an answer) and hands the turn back for good; one arriving mid-turn waits
//! for the next turn. End of turn (R62): one draw of the match rng (R60) picks 1 Interceptor two times in
//! three and 2 one time in three (R3951002), each into their leftmost open unit zone (R64), or, the unit row
//! full, the leftmost open backrow zone, since it flies (R2248000); with neither, nothing. R9180000: that
//! draw rolls at the card's net luck (`lucky_on` plus `luck_of`), 2 kept over 1. Through v0.6.4c it
//! summoned one (kept in `history.rs`, R767000).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-046";

/// The Drone Interceptor token.
const INTERCEPTOR: &str = "stinkyscape-t-drone-interceptor";

/// R1844000: the printed count the aura plays.
const PILOTED_ACTIONS: i32 = 3;

/// R3951002: one draw over `INTERCEPTOR_ODDS` outcomes, the first summoning `MOST_INTERCEPTORS`, the rest
/// `FEWEST_INTERCEPTORS`.
const INTERCEPTOR_ODDS: i32 = 3;
const FEWEST_INTERCEPTORS: i32 = 1;
const MOST_INTERCEPTORS: i32 = 2;

/// `rolls`: whether the end of turn rolls 1 to 2 Interceptors or summons one. `net_luck` off is the plain
/// roll the kept scripts run.
pub(crate) fn face(radiant: bool, rolls: bool, net_luck: bool) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            pilots_actions: Some(PILOTED_ACTIONS),
            ..StaticFlags::default()
        }),
        end_of_turn: Some(hook(move |ctx| {
            let lucky = ctx.live_self().map_or(0, |me| lucky_on(&*ctx.state, me)) + luck_of(&*ctx.state, ctx.controller);
            let lucky = if net_luck { lucky } else { 0 };
            let most = param_or(&*ctx, "most", MOST_INTERCEPTORS);
            let drawn = |rng: &mut Rng| match rng.int(INTERCEPTOR_ODDS) {
                0 => most,
                _ => FEWEST_INTERCEPTORS,
            };
            let count = if rolls { ctx.rng.lucky(lucky, drawn, i32::max) } else { FEWEST_INTERCEPTORS };
            let told = rolls.then(|| {
                let weights = [(FEWEST_INTERCEPTORS, f64::from(INTERCEPTOR_ODDS - 1)), (most, 1.0)];
                report_chance(ChanceRoll::number(count, lucky, weights, |count| format!("Summon {count}")))
            });
            let summons = (0..count).map(|_| summon(json_as(json!({ "defId": INTERCEPTOR, "radiant": radiant }))));
            told.into_iter().chain(summons).collect()
        })),
        preview: Some(crate::live_counts::ai_actions(PILOTED_ACTIONS)),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false, true, true),
        radiant: face(true, true, true),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    const HALFCYCLER: &str = "stinkyscape-046";

    fn fielded(radiant: bool, active: &str, hand: Value, field: Value) -> Scenario {
        seeded("halfcycler", radiant, active, hand, field)
    }

    fn seeded(seed: &str, radiant: bool, active: &str, hand: Value, field: Value) -> Scenario {
        scenario(json!({
            "seed": seed,
            "active": active,
            "p1": {
                "hand": hand,
                "backrow": [{ "def": HALFCYCLER, "radiant": radiant, "faceUp": true }],
                "field": field,
                "library": filler(6),
            },
            "p2": { "hand": [FILLER], "library": filler(6) },
        }))
    }

    #[test]
    fn it_costs_1_on_both_faces() {
        for radiant in [false, true] {
            let s = scenario(json!({
                "p1": { "hand": [card_spec(HALFCYCLER, radiant)] },
                "p2": { "hand": [FILLER] },
            }));
            assert_eq!(effective_cost(s.state(), s.card(HALFCYCLER), Default::default()), 1, "radiant {radiant}");
        }
    }

    fn engaged(events: &[GameEvent], player: PlayerId) -> bool {
        events
            .iter()
            .any(|event| matches!(event, GameEvent::AutopilotEngaged { player: by, .. } if *by == player))
    }

    fn actions(events: &[GameEvent]) -> usize {
        events
            .iter()
            .filter(|event| {
                matches!(event, GameEvent::CardPlayed { player: P1, .. } | GameEvent::AttackDeclared { .. })
            })
            .count()
    }

    fn units(s: &Scenario, player: PlayerId) -> Vec<(String, bool)> {
        (1..=5)
            .filter_map(|lane| s.unit(player, lane).map(|unit| (unit.def_id, unit.radiant)))
            .collect()
    }

    #[test]
    fn r1844000_the_autopilot_plays_your_first_3_actions_then_hands_the_turn_back() {
        let mut s = fielded(false, "p2", json!(vec![VANILLA; 4]), json!([]));
        s.end_turn();
        let events = s.last_events();
        assert!(engaged(events, P1), "p1's turn began piloted");
        assert_eq!(actions(events), 3, "the aura's count, and no more");
        assert_eq!(s.state().active, P1, "then the turn is p1's again");
        assert_eq!(s.state().players[P1].autopilot, None, "handed back for good");
        assert!(
            legal_actions(s.state(), P1)
                .iter()
                .any(|action| action.action_type() == ActionType::Play),
            "with plays left to make"
        );
        assert!(
            !units(&s, P1).iter().any(|(def_id, _)| def_id == INTERCEPTOR),
            "no Interceptor until p1's own end of turn"
        );
    }

    #[test]
    fn r1844000_played_mid_turn_it_waits_for_your_next_turn() {
        let mut hand = vec![HALFCYCLER];
        hand.extend([VANILLA; 4]);
        let mut s = scenario(json!({
            "p1": { "hand": hand, "library": filler(6) },
            "p2": { "hand": [FILLER], "library": filler(6) },
        }));
        s.play(HALFCYCLER, json!({ "zone": 1 }));
        assert!(!engaged(s.last_events(), P1), "the turn it arrives is p1's own");
        assert_eq!(s.state().players[P1].autopilot, None);
        s.end_turn().end_turn();
        let events = s.last_events();
        assert!(engaged(events, P1), "p1's next turn began piloted");
        assert_eq!(actions(events), 3);
    }

    /// p1's end of turn on `seed`: the Interceptors summoned, each with its Radiant flag.
    fn summoned_on(seed: &str, radiant: bool) -> Vec<(String, bool)> {
        let mut s = seeded(seed, radiant, "p1", json!([FILLER]), json!([]));
        s.end_turn();
        assert!(units(&s, P2).is_empty());
        units(&s, P1)
    }

    /// "Summon 1 to 2 Drone Interceptors", two a third of the time.
    #[test]
    fn r62_r3951002_at_your_end_of_turn_it_summons_1_or_2_drone_interceptors() {
        let one = seed_where("halfcycler-one", |seed| summoned_on(seed, false).len() == 1);
        assert_eq!(summoned_on(&one, false), vec![(INTERCEPTOR.to_string(), false)]);
        let two = seed_where("halfcycler-two", |seed| summoned_on(seed, false).len() == 2);
        assert_eq!(summoned_on(&two, false), vec![(INTERCEPTOR.to_string(), false); 2]);
    }

    #[test]
    fn r3951002_two_come_about_a_third_of_the_time() {
        let seeds = 90;
        let twos = (0..seeds)
            .map(|n| summoned_on(&format!("halfcycler-odds-{n}"), false).len())
            .inspect(|count| assert!((1..=2).contains(count), "{count}"))
            .filter(|count| *count == 2)
            .count();
        assert!((15..=45).contains(&twos), "{twos} twos in {seeds}");
    }

    #[test]
    fn r767000_the_script_kept_for_v0_6_4c_summons_one() {
        crate::under_kept(HALFCYCLER, crate::history::circadian_halfcycler_v0_6_4c(), || {
            for n in 0..12 {
                assert_eq!(summoned_on(&format!("halfcycler-kept-{n}"), false).len(), 1, "seed {n}");
            }
        });
    }

    #[test]
    fn r64_r2248000_a_full_unit_row_puts_the_interceptors_in_the_backrow() {
        let mut s = fielded(false, "p1", json!([FILLER]), json!(vec![VANILLA; 5]));
        s.end_turn();
        assert_eq!(units(&s, P1), vec![(VANILLA.to_string(), false); 5]);
        let drone = s.backrow(P1, 2).expect("an Interceptor beside the Halfcycler");
        assert_eq!(drone.def_id, INTERCEPTOR);
    }

    #[test]
    fn radiant_radiant_interceptors_and_the_same_3_actions() {
        for n in 0..6 {
            let made = summoned_on(&format!("halfcycler-radiant-{n}"), true);
            assert!((1..=2).contains(&made.len()), "{made:?}");
            assert!(made.iter().all(|unit| *unit == (INTERCEPTOR.to_string(), true)), "{made:?}");
        }

        let mut s = fielded(true, "p2", json!(vec![VANILLA; 4]), json!([]));
        s.end_turn();
        let events = s.last_events();
        assert!(engaged(events, P1));
        assert_eq!(actions(events), 3);
        assert_eq!(s.state().players[P1].autopilot, None);
    }

    mod r9180000_net_luck {
        use super::*;

        const INITIATE: &str = "vainglorious-105";
        const MECHANIC_BREAK: &str = "vainglorious-080-5";
        const SEED: &str = "stinkyscape-046-net-luck";

        fn board(radiant: bool, hand: Value) -> Scenario {
            seeded(SEED, radiant, "p1", hand, json!([]))
        }

        /// The Interceptors summoned at p1's end of turn and the rng draws of the roll: all of them, less the
        /// draws each summon takes, one for a base Interceptor and two for a Radiant one.
        fn end_from(s: &mut Scenario, cursor: u32) -> (usize, u32) {
            s.state_mut().rng_cursor = cursor;
            s.end_turn();
            let made: Vec<u32> = units(s, P1)
                .iter()
                .filter(|(def_id, _)| def_id == INTERCEPTOR)
                .map(|(_, radiant)| if *radiant { 2 } else { 1 })
                .collect();
            (made.len(), s.state().rng_cursor - cursor - made.iter().sum::<u32>())
        }

        /// The first cursor whose one-in-three draws come up two as `twos` says.
        fn cursor_rolling(twos: &[bool]) -> u32 {
            cursor_where(SEED, |cursor| {
                let mut rng = Rng::new(SEED, cursor);
                twos.iter().all(|two| (rng.int(3) == 0) == *two)
            })
        }

        /// Three draws, only the last a two.
        fn check_last_kept(board: impl Fn(bool) -> Scenario) {
            let last = cursor_rolling(&[false, false, true]);
            for radiant in [false, true] {
                assert_eq!(end_from(&mut board(radiant), last), (2, 3), "radiant {radiant}");
            }
        }

        #[test]
        fn r9180000_given_lucky_keeps_the_better_roll() {
            check_last_kept(|radiant| {
                let mut s = board(radiant, json!([FILLER]));
                crate::give_lucky(&mut s, HALFCYCLER, 2);
                s
            });
        }

        #[test]
        fn r9180000_high_rolling_initiates_lucky_2_rolls_twice_more() {
            check_last_kept(|radiant| {
                let mut s = board(radiant, json!([INITIATE, FILLER]));
                s.play(INITIATE, json!({}));
                s
            });
        }

        #[test]
        fn r9180000_unlucky_1_keeps_the_worse_roll() {
            let cursor = cursor_rolling(&[true, false]);
            for radiant in [false, true] {
                let mut s = board(radiant, json!([FILLER]));
                s.card_mut(HALFCYCLER).granted_keywords.push(Keyword::Unlucky { n: 1 });
                assert_eq!(end_from(&mut s, cursor), (1, 2), "radiant {radiant}");
            }
        }

        #[test]
        fn r9180000_infinite_luck_rolls_120_more() {
            for radiant in [false, true] {
                let mut s = board(radiant, json!([card_spec(MECHANIC_BREAK, true), FILLER]));
                s.play(MECHANIC_BREAK, json!({ "modes": ["Infinite luck"] }));
                assert_eq!(end_from(&mut s, 0), (2, 121), "radiant {radiant}");
            }
        }

        #[test]
        fn r9180000_r767000_with_no_luck_it_plays_as_the_kept_script() {
            crate::register_all();
            let kept = crate::history::circadian_halfcycler_before_9180;
            for n in 0..24 {
                for radiant in [false, true] {
                    let run = |lucky: i32| {
                        let mut s = board(radiant, json!([FILLER]));
                        crate::give_lucky(&mut s, HALFCYCLER, lucky);
                        (end_from(&mut s, n * 7), s.state().rng_cursor)
                    };
                    let live = run(0);
                    assert_eq!(crate::under_kept(HALFCYCLER, kept(), || run(0)), live, "{n} {radiant}");
                    assert_eq!(crate::under_kept(HALFCYCLER, kept(), || run(2)), live, "{n} {radiant} Lucky");
                }
            }
        }
    }
}
