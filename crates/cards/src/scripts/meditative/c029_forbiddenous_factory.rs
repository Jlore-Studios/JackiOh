//! M #29 Forbiddenous Factory (SPEC §8.8 row 29, §6.3, §7; R1, R471, R689).
//! - Cry (when it is played or cast, R1): one `place_plague` on itself (R689); R471's multiplier applies.
//! - End of turn: `consume_plague` 1, then the same `shuffle_into` as M #28; with no plague it does nothing
//!   ("Spend … to …" is a price).

use jackioh_engine::prelude::*;

pub const ID: &str = "meditative-029";

/// M #28.1 Ancient Curse.
const CURSE: &str = "meditative-028-1";

fn factory() -> Script {
    Script {
        cry: Some(hook(|ctx| {
            vec![place_plague(json_as(json!({ "amount": param(&*ctx, "counters") })))]
        })),
        end_of_turn: Some(hook(|ctx| {
            let stocked = ctx.live_self().is_some_and(|me| plague_on(me) >= 1);
            if !stocked {
                return vec![];
            }
            vec![
                consume_plague(json_as(json!({ "amount": 1 }))),
                shuffle_into(json_as(json!({
                    "defId": CURSE,
                    "count": param(&*ctx, "curses"),
                    "player": "enemy",
                }))),
            ]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    // Same script: `counters` and `curses` are declared.
    let base = factory();
    let radiant = factory();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::filler;
    use jackioh_engine::testkit::*;

    use crate::scenario;

    const P2: PlayerId = PlayerId::P2;

    const FACTORY: &str = "meditative-029";
    const FILLER: &str = "core-005";
    const FREE: &str = "core-010"; // Rapid Replenish: keeps the turn from ending with no mana left

    fn changes(s: &Scenario) -> Vec<Value> {
        s.events()
            .iter()
            .filter(|event| matches!(event, GameEvent::CounterChanged { .. }))
            .map(crate::js)
            .collect()
    }

    fn curses_in(s: &Scenario, player: PlayerId) -> Vec<CardInstance> {
        s.state().players[player]
            .library
            .iter()
            .filter(|card| card.def_id == CURSE)
            .cloned()
            .collect()
    }

    fn played(seed: &str, radiant_face: bool) -> Scenario {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": {
                "hand": [{ "def": FACTORY, "radiant": radiant_face }, FILLER],
                "library": filler(6),
                "mana": 4,
            },
            "p2": { "hand": [FILLER, FILLER], "library": filler(6) },
        }));
        s.play(FACTORY, json!({}));
        s
    }

    fn standing() -> Scenario {
        scenario(json!({
            "seed": "factory-standing",
            "p1": {
                "hand": [FILLER],
                "backrow": [{ "def": FACTORY, "lane": 1 }],
                "library": filler(6),
            },
            "p2": { "hand": [FILLER, FILLER], "library": filler(6) },
        }))
    }

    mod m29_forbiddenous_factory {
        use super::*;

        #[test]
        fn issue_3138_it_costs_2_on_both_faces() {
            for radiant in [false, true] {
                let mut s = scenario(json!({
                    "p1": { "hand": [{ "def": FACTORY, "radiant": radiant }, FREE], "library": filler(6) },
                    "p2": { "hand": [FILLER], "library": filler(6) },
                }));
                crate::expect_costs(&mut s, FACTORY, 2, json!({}));
                s.state_mut().players.p1.mana.current = 2;
                s.play(FACTORY, json!({}));
                s.expect_mana(PlayerId::P1, 0);
                assert_eq!(s.card(FACTORY).counters.plague, Some(3), "radiant {radiant}");
            }
        }

        mod base {
            use super::*;

            #[test]
            fn cry_places_one_placement_of_3_counters_on_itself() {
                let s = played("factory-cry", false);
                let me = s.card(FACTORY).clone();

                assert_eq!(me.counters.plague, Some(3));
                assert_eq!(
                    changes(&s),
                    vec![json!({
                        "type": "counterChanged",
                        "instanceId": me.id,
                        "counter": "plague",
                        "value": 3,
                        "placed": 3,
                    })]
                );
            }

            #[test]
            fn at_your_end_of_turn_a_counter_is_spent_for_one_curse() {
                let mut s = played("factory-spend", false);

                s.end_turn();

                assert_eq!(s.card(FACTORY).counters.plague, Some(2));
                assert_eq!(curses_in(&s, P2).len(), 1);
                let curse = curses_in(&s, P2).into_iter().next().expect("a curse");
                assert_eq!(curse.owner, P2);
                s.expect_events(json!(["counterChanged", "shuffledIn"]));
            }

            #[test]
            fn with_no_counter_nothing_is_shuffled() {
                let mut s = standing();
                let before = s.state().players[P2].library.len();

                s.end_turn();

                assert_eq!(s.card(FACTORY).counters.plague, None);
                // Only p2's turn-start draw moves: no curse went in.
                assert_eq!(s.state().players[P2].library.len(), before - 1);
                assert!(curses_in(&s, P2).is_empty());
                assert!(
                    !s.events()
                        .iter()
                        .any(|event| matches!(event, GameEvent::ShuffledIn { .. }))
                );
            }

            #[test]
            fn three_ends_of_turn_empty_it() {
                let mut s = played("factory-empty", false);

                s.end_turn();
                s.end_turn();
                s.end_turn();
                s.end_turn();
                s.end_turn();
                s.end_turn();

                assert_eq!(s.card(FACTORY).counters.plague, None);
                assert_eq!(curses_in(&s, P2).len(), 3);
            }

            #[test]
            fn does_nothing_at_the_opponent_s_end_of_turn() {
                let mut s = played("factory-foe-turn", false);

                s.end_turn();
                assert_eq!(s.card(FACTORY).counters.plague, Some(2));
                assert_eq!(curses_in(&s, P2).len(), 1);

                s.end_turn();
                assert_eq!(s.card(FACTORY).counters.plague, Some(2));
                assert_eq!(curses_in(&s, P2).len(), 1);
            }

            #[test]
            fn numbers_read_through_param() {
                let mut s = scenario(json!({
                    "seed": "factory-param",
                    "p1": { "hand": [FACTORY, FILLER], "library": filler(6), "mana": 4 },
                    "p2": { "hand": [FILLER, FILLER], "library": filler(6) },
                }));
                assert_eq!(crate::upgrade_number(&mut s, FACTORY, "counters"), 4);
                assert_eq!(crate::upgrade_number(&mut s, FACTORY, "curses"), 2);

                s.play(FACTORY, json!({}));
                assert_eq!(s.card(FACTORY).counters.plague, Some(4));

                s.end_turn();
                assert_eq!(s.card(FACTORY).counters.plague, Some(3));
                // Two Curses went in; p2's draw may cast one, so the total spans library and graveyards.
                let shuffled = s
                    .events()
                    .iter()
                    .filter(|event| {
                        matches!(event, GameEvent::ShuffledIn { def_id, .. } if def_id == CURSE)
                    })
                    .count();
                assert_eq!(shuffled, 2);
                let cast =
                    s.pile(P2, "graveyard").iter().filter(|card| card.def_id == CURSE).count();
                assert_eq!(curses_in(&s, P2).len() + cast, 2);
            }
        }

        mod radiant {
            use super::*;

            #[test]
            fn two_curses_per_counter() {
                let mut s = played("factory-radiant", true);

                assert_eq!(s.card(FACTORY).counters.plague, Some(3));

                s.end_turn();

                assert_eq!(s.card(FACTORY).counters.plague, Some(2));
                assert_eq!(curses_in(&s, P2).len(), 2);
            }
        }
    }
}
