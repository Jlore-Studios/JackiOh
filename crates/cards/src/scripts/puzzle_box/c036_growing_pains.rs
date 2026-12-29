//! SPEC §8.17 PB #36 Growing Pains (R9983008, R5359000, R5700061).
//! What it covers dies in a check of its own, then the Unit grows.

use jackioh_engine::effects::{after_state_check, grow_giga, growth_covers};
use jackioh_engine::prelude::*;

pub const ID: &str = "puzzlebox-036";

fn spurt(rush: bool) -> Script {
    Script {
        targets: vec![TargetDecl::target(1, 1, json!({ "side": "any", "of": ["unit"], "check": "grows" }))],
        target_checks: IndexMap::from([(
            "grows",
            target_check(|args| {
                args.candidate.is_some_and(|unit| {
                    growth_covers(args.state, Some(args.self_), &unit.id).is_some()
                })
            }),
        )]),
        cry: Some(hook(move |ctx| {
            let covers = instance_of(ctx, &TargetSpec::Chosen { index: None })
                .and_then(|unit| growth_covers(ctx.sink.state, ctx.self_.as_ref(), &unit.id));
            let Some(covers) = covers else {
                return vec![];
            };
            let grown = after_state_check(move |_ctx| {
                let target = json!({ "of": "chosen" });
                let mut effects = vec![grow_giga(json_as(json!({ "target": target })))];
                if rush {
                    effects.push(grant_keyword(json_as(json!({ "target": target, "keyword": { "kind": "Rush" } }))));
                }
                effects
            });
            covers
                .into_iter()
                .map(|id| destroy(json_as(json!({ "target": { "of": "instance", "instanceId": id } }))))
                .chain([grown])
                .collect()
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: spurt(false),
        radiant: spurt(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    fn grown(radiant: bool, field: Value, lane: i32) -> Scenario {
        let mut s = scenario(json!({
            "p1": {
                "field": field,
                "backrow": [{ "def": "puzzlebox-023", "faceUp": true }],
                "hand": [card_spec(ID, radiant), FILLER],
                "library": filler(2),
                "mana": 1,
            },
            "p2": { "library": filler(2) },
        }));
        s.state_mut().players[P1].auto_end_turn = Some(false);
        let unit = s.unit_at(P1, lane);
        s.play(ID, pick::targets(pick::instance(&unit)));
        s
    }

    #[test]
    fn r9983008_it_grows_over_the_lane_to_its_right_and_both_backrow_zones() {
        let s = grown(false, json!(["stand-in (1) 2/2", "stand-in (1) 1/1", "stand-in (1) 1/1"]), 1);
        let unit = s.unit_at(P1, 1);
        assert_eq!((is_giga(&unit), lanes_of(&unit)), (true, vec![1, 2]));
        assert!(s.unit(P1, 2).is_none() && s.unit(P1, 3).is_some());
        assert_eq!(s.state().players[P1].graveyard.len(), 3, "the Unit, the Field Spell and this");
        assert!(!has_keyword(&unit_view(s.state(), &unit).keywords, KeywordKind::Rush));
    }

    #[test]
    fn r9983008_in_the_last_lane_it_grows_to_the_left() {
        let s = grown(false, json!([{ "def": "stand-in (1) 2/2", "lane": 5 }]), 5);
        assert_eq!(lanes_of(&s.unit_at(P1, 4)), [4, 5]);
    }

    #[test]
    fn r9983008_what_a_death_puts_back_in_its_way_is_bounced() {
        let s = grown(false, json!(["stand-in (1) 2/2", "stand-in (1) 1/1 Reborn"]), 1);
        assert!(is_giga(&s.unit_at(P1, 1)));
        assert_eq!(s.state().players[P1].hand.len(), 2);
    }

    #[test]
    fn radiant_gives_it_rush() {
        let s = grown(true, json!(["stand-in (1) 2/2"]), 1);
        let unit = s.unit_at(P1, 1);
        assert!(is_giga(&unit) && has_keyword(&unit_view(s.state(), &unit).keywords, KeywordKind::Rush));
    }

    #[test]
    fn r9983008_a_dormant_unit_a_death_leaves_in_its_way_stops_it() {
        let s = grown(false, json!(["stand-in (1) 2/2", "felinorsvshumans-097"]), 1);
        assert!(!is_giga(&s.unit_at(P1, 1)) && s.unit_at(P1, 2).slumber.is_some());
    }

    #[test]
    fn r9983008_a_giga_an_immutable_or_a_dormant_neighbors_unit_is_no_target() {
        for field in [
            json!(["felinorsvshumans-089"]),
            json!(["meditative-097-7"]),
            json!(["stand-in (1) 2/2", { "def": "infiniteassault-213", "slumber": { "turns": 2 } }]),
        ] {
            let mut s = scenario(json!({
                "p1": { "field": field, "hand": [ID, FILLER], "library": filler(2), "mana": 1 },
                "p2": { "library": filler(2) },
            }));
            let unit = s.unit_at(P1, 1);
            s.expect_refused(|s| s.play(ID, pick::targets(pick::instance(&unit))));
        }
    }
}
