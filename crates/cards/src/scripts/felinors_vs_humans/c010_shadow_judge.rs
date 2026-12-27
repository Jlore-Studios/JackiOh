//! SPEC §8.14 FvH #10 Shadow Judge (R5235000).
//! The Cry (R1) takes one Unit of either side picked with the play, the list's "a permanent" read as a Unit
//! (R3557002, R81, R9511000); `dormant_target` sleeps it for `turns` of its controller's turns (R1839001),
//! summoning sick the turn it awakens (R2259000); one already Dormant is passed by. Radiant first sleeps the
//! Units beside it in its row and side, read while it is awake (`adjacent_to`, R2198003). `turns` is the
//! Cry's number (R1748000).

use jackioh_engine::effects::dormant_target;
use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-010";

fn targets() -> Vec<TargetDecl> {
    vec![TargetDecl::target(1, 1, json!({ "side": "any", "of": ["unit"] }))]
}

fn judge(radiant: bool) -> Script {
    Script {
        targets: targets(),
        cry: Some(hook(move |ctx| {
            let turns = param(ctx, "turns");
            let mut effects = Vec::new();
            if radiant {
                // Read as the clause begins, while the pick is awake (a Dormant Unit is no neighbour),
                // so the neighbours sleep first.
                effects.push(for_each_card(ForEachCardArgs {
                    cards: Arc::new(|ctx: &mut EffectContext<'_>| {
                        adjacent_to(ctx, &json_as(json!({ "of": "chosen" })), &BoardScope::default())
                            .into_iter()
                            .map(|card| card.id)
                            .collect()
                    }),
                    each: Arc::new(move |instance_id: &str| {
                        dormant_target(json_as(json!({
                            "target": { "of": "instance", "instanceId": instance_id },
                            "turns": turns,
                        })))
                    }),
                }));
            }
            effects.push(dormant_target(json_as(json!({ "target": { "of": "chosen" }, "turns": turns }))));
            effects
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: judge(false),
        radiant: judge(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const BODY: &str = "stand-in (1) 2/2";

    /// p1 holds the Judge; each side has a Unit in lanes 1 to 4.
    fn board(radiant: bool) -> Scenario {
        facing(radiant, json!([BODY, BODY, BODY, BODY]))
    }

    /// As `board`, p2's field `foes`.
    fn facing(radiant: bool, foes: Value) -> Scenario {
        scenario(json!({
            "seed": "shadow-judge",
            "p1": {
                "hand": [card_spec(ID, radiant), FILLER],
                "field": [{ "def": BODY, "lane": 1 }, { "def": BODY, "lane": 2 }],
                "library": filler(6),
                "mana": 10,
            },
            "p2": {
                "hand": [FILLER],
                "field": foes,
                "library": filler(6),
            },
        }))
    }

    /// p1's lane-1 Unit made Dormant with the Judge played into lane 3: sick the turn it awakens, the Judge
    /// not.
    fn sick_as_it_awakens(radiant: bool) {
        let mut s = facing(radiant, json!([]));
        let own = s.unit_at(P1, 1).id;
        s.play(ID, json!({ "zone": 3, "targets": pick::id(&own) }));
        let judge = s.unit_at(P1, 3).id;
        for _ in 0..4 {
            s.end_turn();
        }
        assert_eq!(s.state().active, P1);
        assert_eq!(slumber(&s, &own), None, "radiant {radiant}: awake");
        s.expect_refused(|s| s.attack(own.as_str(), "hero"));
        s.attack(judge.as_str(), "hero");
        s.end_turn().end_turn();
        s.attack(own.as_str(), "hero");
    }

    #[test]
    fn r2259000_the_pick_is_summoning_sick_the_turn_it_awakens_and_attacks_the_next_on_both_faces() {
        for radiant in [false, true] {
            sick_as_it_awakens(radiant);
        }
    }

    #[test]
    fn an_already_dormant_unit_is_no_pick_on_either_face() {
        for radiant in [false, true] {
            let s = facing(radiant, json!([BODY, { "def": BODY, "slumber": { "turns": 1 } }]));
            let picks = pick::instance_ids(&s.play_targets(ID));
            assert!(
                picks.contains(&s.unit_at(P2, 1).id),
                "radiant {radiant}: the awake one"
            );
            assert!(
                !picks.contains(&s.unit_at(P2, 2).id),
                "radiant {radiant}: the Dormant one is passed by"
            );
        }
    }

    fn slumber(s: &Scenario, id: &str) -> Option<i32> {
        jackioh_engine::slumber::slumber_turns_of(s.card(id))
    }

    #[test]
    fn r81_r3557002_a_unit_of_either_side_is_a_legal_pick() {
        for radiant in [false, true] {
            let s = board(radiant);
            let picks = pick::instance_ids(&s.play_targets(ID));
            assert!(picks.contains(&s.unit_at(P1, 1).id), "radiant {radiant}: a friendly Unit");
            assert!(picks.contains(&s.unit_at(P2, 3).id), "radiant {radiant}: an enemy Unit");
        }
    }

    mod base {
        use super::*;

        #[test]
        fn r1839001_the_pick_sleeps_two_of_its_controllers_turns_and_its_neighbours_stay_awake() {
            let mut s = board(false);
            let target = s.unit_at(P2, 3).id;
            let (left, right) = (s.unit_at(P2, 2).id, s.unit_at(P2, 4).id);
            s.play(ID, pick::targets(pick::id(&target)));
            assert_eq!(slumber(&s, &target), Some(2));
            assert_eq!(slumber(&s, &left), None);
            assert_eq!(slumber(&s, &right), None);
            s.end_turn();
            assert_eq!(slumber(&s, &target), Some(1), "its controller's first turn");
            s.end_turn();
            s.end_turn();
            assert_eq!(slumber(&s, &target), None, "awake at the start of its controller's second turn");
        }

        #[test]
        fn r3557002_a_friendly_unit_may_be_made_dormant_too() {
            let mut s = board(false);
            let own = s.unit_at(P1, 1).id;
            s.play(ID, pick::targets(pick::id(&own)));
            assert_eq!(slumber(&s, &own), Some(2));
            assert_eq!(slumber(&s, &s.unit_at(P1, 2).id), None);
        }

        #[test]
        fn r1748000_the_turns_read_through_param() {
            let mut s = board(false);
            let turns = crate::upgrade_number(&mut s, ID, "turns");
            assert_eq!(turns, 3);
            let target = s.unit_at(P2, 1).id;
            s.play(ID, pick::targets(pick::id(&target)));
            assert_eq!(slumber(&s, &target), Some(turns));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r2198003_the_pick_and_the_units_beside_it_on_its_side_sleep_two_turns() {
            let mut s = board(true);
            let target = s.unit_at(P2, 2).id;
            let (left, right, far) = (s.unit_at(P2, 1).id, s.unit_at(P2, 3).id, s.unit_at(P2, 4).id);
            s.play(ID, pick::targets(pick::id(&target)));
            for id in [&target, &left, &right] {
                assert_eq!(slumber(&s, id), Some(2), "{id}");
            }
            assert_eq!(slumber(&s, &far), None, "two lanes off is no neighbour");
            assert_eq!(slumber(&s, &s.unit_at(P1, 2).id), None, "the Unit across the lane is no neighbour");
        }

        #[test]
        fn an_already_dormant_neighbour_is_passed_by_and_keeps_its_count() {
            let mut s = facing(
                true,
                json!([{ "def": BODY, "slumber": { "turns": 1 } }, BODY, BODY]),
            );
            let (asleep, target, right) = (s.unit_at(P2, 1).id, s.unit_at(P2, 2).id, s.unit_at(P2, 3).id);
            s.play(ID, pick::targets(pick::id(&target)));
            assert_eq!(slumber(&s, &target), Some(2));
            assert_eq!(slumber(&s, &right), Some(2));
            assert_eq!(slumber(&s, &asleep), Some(1), "its countdown is not restarted");
        }

        #[test]
        fn r2198003_an_edge_pick_sleeps_its_one_neighbour() {
            let mut s = board(true);
            let own = s.unit_at(P1, 1).id;
            let beside = s.unit_at(P1, 2).id;
            s.play(ID, pick::targets(pick::id(&own)));
            assert_eq!(slumber(&s, &own), Some(2));
            assert_eq!(slumber(&s, &beside), Some(2));
            assert_eq!(slumber(&s, &s.unit_at(P2, 1).id), None);
        }
    }
}
