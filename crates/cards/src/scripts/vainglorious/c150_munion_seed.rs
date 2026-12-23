//! SPEC §8.16 VG #150 Munion Seed (R7767009, R7778006, R8906000, R767000). Its silent growth in hand is its
//! own run's to the fuzz's I23 (R7767009).
//! Engine C's hand growth (E12): `handGrowth` grows it at its holder's turn start while in hand, for good; on
//! the field its own start-of-turn hook gives the same. The flag holds the printed `growth`, which the engine
//! moves with its tunes (R8906000).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-150";

/// The printed `growth` of each face, which its static flag holds.
const GROWTH: i32 = 2;
const RADIANT_GROWTH: i32 = 4;

fn seed(growth: i32) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            hand_growth: Some(AttackHealth {
                attack: growth,
                health: growth,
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
        base: seed(GROWTH),
        radiant: seed(RADIANT_GROWTH),
    }
}

/// R767000: before the Radiant pass (#8853) both faces grew by the base face's number.
pub fn script_before_8853() -> CardScripts {
    CardScripts {
        base: seed(GROWTH),
        radiant: seed(GROWTH),
    }
}

/// R767000: before #8906 no tune moved its growth in hand.
pub fn script_before_8906() -> CardScripts {
    let mut face = seed(GROWTH);
    if let Some(flags) = face.static_flags.as_mut() {
        flags.hand_growth_printed = Some(true);
    }
    CardScripts {
        base: face.clone(),
        radiant: face,
    }
}

#[cfg(test)]
mod tests {
    use super::{GROWTH, ID, script_before_8906};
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

    fn grows_by(in_hand: bool, tune: fn(&mut Scenario, &str, &str) -> i32, tuned: i32, gained: i32) {
        for (radiant, start) in [(false, 1), (true, 2)] {
            let mut s = seeded(radiant, in_hand);
            let seed = seed_of(&s, in_hand).id;
            assert_eq!(tune(&mut s, &seed, "growth"), tuned);
            s.end_turn().end_turn();
            let grown = start + gained;
            s.expect_stats(seed.as_str(), json!({ "attack": grown, "health": grown }));
        }
    }

    #[test]
    fn r8906000_a_buffed_seed_grows_3_3_in_hand_and_on_the_field() {
        for in_hand in [true, false] {
            grows_by(in_hand, crate::upgrade_number, 3, 3);
        }
    }

    #[test]
    fn r8906000_a_nerfed_seed_grows_1_1_in_hand_and_on_the_field() {
        for in_hand in [true, false] {
            grows_by(in_hand, crate::degrade_number, 1, 1);
        }
    }

    #[test]
    fn r8906000_r767000_the_kept_script_grows_a_buffed_seed_2_2_in_hand() {
        crate::under_kept(ID, script_before_8906(), || {
            grows_by(true, crate::upgrade_number, 3, GROWTH);
            grows_by(false, crate::upgrade_number, 3, 3);
        });
    }

    /// On the field each text runs.
    #[test]
    fn r8906000_a_buff_moves_two_fused_seeds_summed_growth_once() {
        for (in_hand, gained) in [(true, 2 * GROWTH + 1), (false, 2 * (GROWTH + 1))] {
            let mut s = seeded(false, in_hand);
            let seed = seed_of(&s, in_hand).id;
            let mut args = json!({ "defIds": [ID] });
            if in_hand {
                args["intoInstanceId"] = json!(seed);
            } else {
                args["instanceIds"] = json!([seed]);
                args["targetInstanceId"] = json!(seed);
            }
            crate::run_as(&mut s, jackioh_engine::effects::fuse_cards(json_as(args)), P1);
            assert_ne!(s.card(seed.as_str()).def_id, ID, "fused");
            assert_eq!(crate::upgrade_number(&mut s, &seed, "growth"), GROWTH + 1);
            s.end_turn().end_turn();
            let buffs = &s.card(seed.as_str()).buffs;
            assert_eq!((buffs.attack, buffs.health), (gained, gained), "in hand {in_hand}");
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

