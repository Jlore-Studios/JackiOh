//! SPEC §8.16 VG #150 Munion Seed (R7767009, R7778006). Its silent growth in hand is its own run's to the
//! fuzz's I23 (R7767009).
//! Engine C's hand growth (E12): `handGrowth` grows it at its holder's turn start while in hand, for good; on
//! the field its own start-of-turn hook gives the same +{growth}/+{growth}. The flag holds the printed `growth`
//! (R7778006); the Animated Field Spell's stats are catalog data.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-150";

/// The printed `growth` of both faces, which the static flag holds.
const GROWTH: i32 = 2;

fn seed() -> Script {
    Script {
        static_flags: Some(StaticFlags {
            hand_growth: Some(AttackHealth {
                attack: GROWTH,
                health: GROWTH,
            }),
            ..StaticFlags::default()
        }),
        start_of_turn: Some(hook(|ctx| {
            let growth = param(&*ctx, "growth");
            vec![buff(json_as(json!({ "target": { "of": "self" }, "attack": growth, "health": growth })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: seed(),
        radiant: seed(),
    }
}

#[cfg(test)]
mod tests {
    use super::{GROWTH, ID};
    use crate::testing::*;

    fn seeded(radiant: bool, in_hand: bool) -> Scenario {
        let seed = card_spec(ID, radiant);
        let (hand, backrow) = if in_hand {
            (json!([seed, FILLER]), json!([]))
        } else {
            (json!([FILLER]), json!([seed]))
        };
        scenario(json!({
            "p1": { "hand": hand, "backrow": backrow, "library": filler(6) },
            "p2": idle(),
        }))
    }

    fn seed_of(s: &Scenario, in_hand: bool) -> CardInstance {
        if in_hand {
            s.hand(P1).into_iter().find(|card| card.def_id == ID).expect("the Seed in hand")
        } else {
            s.backrow(P1, 1).expect("the Seed in the backrow")
        }
    }

    #[test]
    fn r7778006_the_flag_holds_the_printed_growth_on_both_faces() {
        for radiant in [false, true] {
            let s = seeded(radiant, true);
            let seed = seed_of(&s, true);
            assert_eq!(param_value(s.state(), Some(&seed), "growth", Default::default()), GROWTH);
        }
    }

    #[test]
    fn r7767009_it_grows_2_2_at_each_of_its_holders_turn_starts_in_hand_and_on_the_field() {
        for (radiant, start) in [(false, 1), (true, 2)] {
            for in_hand in [true, false] {
                let mut s = seeded(radiant, in_hand);
                let seed = seed_of(&s, in_hand).id;
                s.end_turn();
                s.expect_stats(seed.as_str(), json!({ "attack": start, "health": start }));
                s.end_turn();
                let grown = start + GROWTH;
                s.expect_stats(seed.as_str(), json!({ "attack": grown, "health": grown }));
            }
        }
    }

    /// R7767009: an Immutable Seed's own growth in hand is silent (R440), and the fuzz's I23 reads it as its own.
    #[test]
    fn r7767009_an_immutable_seeds_own_silent_growth_in_hand_breaks_no_invariant() {
        let mut s = scenario(json!({
            "p1": { "hand": [FILLER], "library": filler(6) },
            "p2": { "hand": [ID, FILLER], "library": filler(6) },
        }));
        let seed = must(s.hand(P2).into_iter().find(|card| card.def_id == ID), "the Seed in hand").id;
        s.card_mut(seed.as_str()).tuning = Some(Tuning {
            add_keywords: Some(vec![Keyword::Immutable]),
            ..Tuning::default()
        });
        let mut monitor = create_invariant_monitor(s.state());
        let body = ActionBody::EndTurn;
        monitor.before(s.state(), P1, &body);
        let action = Action {
            body,
            player_id: P1,
            nonce: "i23".to_string(),
        };
        let result = jackioh_engine::reduce::reduce(s.state(), &action);
        assert_eq!(result.error, None);
        let grown = must(find_instance(&result.state, &seed).cloned(), "the Seed");
        assert_eq!((grown.buffs.attack, grown.buffs.health), (GROWTH, GROWTH), "it grew in hand");
        let found = monitor.after(&result.events, &result.state);
        assert!(found.iter().all(|problem| !problem.contains("I23")), "{found:?}");
    }
}

