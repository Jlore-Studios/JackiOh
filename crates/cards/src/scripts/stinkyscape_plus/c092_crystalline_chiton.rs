//! SPEC §8.12 S+ #92 Crystalline Chiton (R1420, R3535000, R961, R962, R7619000).
//! Its own `damage` trigger on itself: the hit landed and left it standing, so a lethal or Poisonous hit
//! gains nothing. The first time a stay (`first_time`, R7619000): `add_jade` of the declared `jade` onto its
//! controller's Jade Counter (ME-JADE, MD-C2), whose crossings of 5 and 10 run inside the add (MD-C3).

use jackioh_engine::prelude::*;

use crate::first_time::first_time;

pub const ID: &str = "stinkyscapeplus-092";

fn first_time_it_survives_damage() -> TriggerDef {
    TriggerDef::new("jadeOnSurviving", &[GameEventType::Damage], |ctx, event| {
        let GameEvent::Damage { target_id, .. } = event else {
            return vec![];
        };
        if !ctx.self_.as_ref().is_some_and(|me| me.id == *target_id) {
            return vec![];
        }
        // "Survives": a hit that leaves no health or marks it destroyed sends it to the graveyard.
        let standing = ctx.live_self().is_some_and(|card| {
            acts_on_field(ctx.state, card)
                && card.marked_destroyed != Some(true)
                && unit_view(ctx.state, card).health > 0
        });
        if !standing {
            return vec![];
        }
        first_time(
            ctx,
            vec![add_jade(json_as(json!({ "amount": param(ctx, "jade") })))],
        )
    })
}

pub fn script() -> CardScripts {
    let base = Script {
        triggers: vec![first_time_it_survives_damage()],
        ..Script::default()
    };
    // One script: the face's Jade is its declared `jade`.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

/// R767000: replays before issue #7619, whose script ran an Evolve text.
pub fn script_before_7619() -> CardScripts {
    before_7619::script()
}

mod before_7619 {
    use jackioh_engine::prelude::*;


    fn evolves_when_it_survives_damage() -> TriggerDef {
        TriggerDef::new("evolveOnSurviving", &[GameEventType::Damage], |ctx, event| {
            let GameEvent::Damage { target_id, .. } = event else {
                return vec![];
            };
            if !ctx.self_.as_ref().is_some_and(|me| me.id == *target_id) {
                return vec![];
            }
            // "Survives": a hit that leaves no health or marks it destroyed sends it to the graveyard.
            let standing = ctx.live_self().is_some_and(|card| {
                acts_on_field(ctx.state, card)
                    && card.marked_destroyed != Some(true)
                    && unit_view(ctx.state, card).health > 0
            });
            if standing {
                vec![evolve(json_as(json!({ "target": { "of": "self" } })))]
            } else {
                vec![]
            }
        })
    }

    pub fn script() -> CardScripts {
        let base = Script {
            evolve: Some(hook(|ctx| {
                vec![add_jade(json_as(json!({ "amount": param(ctx, "jade") })))]
            })),
            triggers: vec![evolves_when_it_survives_damage()],
            ..Script::default()
        };
        // One script: the face's Jade is its declared `jade`.
        let radiant = base.clone();
        CardScripts { base, radiant }
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    fn board(radiant: bool, foe: &str) -> Scenario {
        scenario(json!({
            "p1": {
                "hand": [VANILLA],
                "field": [card_spec(ID, radiant)],
                "library": crate::filler(4),
            },
            "p2": { "hand": [VANILLA], "field": [foe], "library": crate::filler(4) },
        }))
    }

    fn jade(s: &Scenario) -> Option<i32> {
        s.state().players.p1.jade
    }

    mod base {
        use super::*;

        #[test]
        fn surviving_damage_gains_2_jade() {
            let mut s = board(false, "stand-in (4) 3/3");
            let chiton = s.unit_at(P1, 1);
            s.attack(&chiton, s.unit_at(P2, 1));
            assert_eq!(s.card(&chiton).damage, 3);
            s.expect_in_zone(&chiton, "field");
            assert_eq!(jade(&s), Some(2));
            assert!(s.state().pending.is_none(), "it opens no prompt");
        }

        #[test]
        fn lethal_damage_sends_it_to_the_graveyard_with_no_jade() {
            let mut s = board(false, "stand-in (4) 4/4");
            let chiton = s.unit_at(P1, 1);
            s.attack(&chiton, s.unit_at(P2, 1));
            s.expect_in_zone(&chiton, "graveyard");
            assert_eq!(jade(&s), None);
        }

        #[test]
        fn a_poisonous_hit_it_would_survive_on_health_still_gains_nothing() {
            let mut s = board(false, "stand-in (4) 1/1 Poisonous");
            let chiton = s.unit_at(P1, 1);
            s.attack(&chiton, s.unit_at(P2, 1));
            s.expect_in_zone(&chiton, "graveyard");
            assert_eq!(jade(&s), None);
        }

        #[test]
        fn it_gains_jade_the_first_time_only() {
            let mut s = board(false, "stand-in (4) 1/9");
            let chiton = s.unit_at(P1, 1);
            s.attack(&chiton, s.unit_at(P2, 1));
            assert_eq!(jade(&s), Some(2));
            s.end_turn();
            s.end_turn();
            s.attack(&chiton, s.unit_at(P2, 1));
            assert_eq!(jade(&s), Some(2));
        }

        #[test]
        fn damage_to_another_unit_gains_nothing() {
            let mut s = scenario(json!({
                "p1": {
                    "hand": [VANILLA],
                    "field": [ID, "stand-in (1) 4/4"],
                    "library": crate::filler(4),
                },
                "p2": { "hand": [VANILLA], "field": ["stand-in (1) 1/9"], "library": crate::filler(4) },
            }));
            let chiton = s.unit_at(P1, 1);
            let other = s.unit_at(P1, 2);
            s.attack(&other, s.unit_at(P2, 1));
            assert_eq!(jade(&s), None);
            assert!(!first_time_spent(&s, &chiton), "another Unit's hit spends nothing of its");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn surviving_damage_gains_4_jade() {
            let mut s = board(true, "stand-in (4) 7/7");
            let chiton = s.unit_at(P1, 1);
            s.expect_stats(&chiton, json!({ "attack": 4, "health": 8 }));
            s.attack(&chiton, s.unit_at(P2, 1));
            assert_eq!(s.card(&chiton).damage, 7);
            assert_eq!(jade(&s), Some(4));
        }

        #[test]
        fn lethal_damage_gains_nothing() {
            let mut s = board(true, "stand-in (4) 8/8");
            let chiton = s.unit_at(P1, 1);
            s.attack(&chiton, s.unit_at(P2, 1));
            s.expect_in_zone(&chiton, "graveyard");
            assert_eq!(jade(&s), None);
        }
    }
}
