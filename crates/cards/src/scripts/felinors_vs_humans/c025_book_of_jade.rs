//! SPEC §8.14 FvH #25 Book of Jade.
//! R5253001: one Rock (M #39.1), then one roll of `chance` (R386) for a second, drawn in the hook (nothing
//! pauses this list). A luck roll: the card's net Lucky (R1438, R5236020) plus its controller's Luck (R987)
//! rolls it again, a net above 0 keeping a success, below 0 a miss. A full hand burns the rest (R317).
//! No second Rock is an Unlucky outcome (R8907000).

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-025";

/// M #39.1 Auspicious Rock.
const ROCK: &str = "meditative-039-1";

fn rock(radiant: bool) -> Effect {
    add_to_hand(AddToHandArgs {
        def_id: Some(ROCK.to_string()),
        radiant: radiant.then_some(true),
        ..AddToHandArgs::default()
    })
}

fn net_luck(ctx: &EffectContext<'_>) -> i32 {
    ctx.live_self().map_or(0, |card| lucky_on(&*ctx.state, card)) + luck_of(&*ctx.state, ctx.controller)
}

fn jade(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let chance = param(&*ctx, "chance");
            let luck = net_luck(ctx);
            let another = ctx.rng.lucky(luck, |rng| rng.int(PERCENT) < chance, |a, b| a || b);
            let odds = f64::from(chance) / f64::from(PERCENT);
            let told = report_chance(ChanceRoll::of(another, odds, luck, "Another Jade Rock", "Just the one"));
            if another {
                vec![told, rock(radiant), rock(radiant)]
            } else {
                vec![told, note_failed_roll(), rock(radiant)]
            }
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: jade(false),
        radiant: jade(true),
    }
}

#[cfg(test)]
mod tests {
    use super::{ID, ROCK};
    use crate::testing::*;

    fn holding(radiant: bool, seed: &str, fillers: usize) -> Scenario {
        let mut hand = vec![json!(card_spec(ID, radiant))];
        hand.extend((0..fillers).map(|_| json!(FILLER)));
        scenario(json!({
            "seed": seed,
            "p1": { "hand": hand, "library": filler(4), "mana": 10 },
            "p2": idle(),
        }))
    }

    /// Whether each Rock in p1's hand is Radiant.
    fn rocks(s: &Scenario) -> Vec<bool> {
        s.hand(P1)
            .into_iter()
            .filter(|card| card.def_id == ROCK)
            .map(|card| card.radiant)
            .collect()
    }

    /// The Rocks added and the draws taken, `extra` keywords given to the Book first.
    fn cast(radiant: bool, seed: &str, extra: &[Keyword]) -> (usize, u32) {
        let mut s = holding(radiant, seed, 1);
        s.card_mut(ID).granted_keywords.extend(extra.iter().cloned());
        let before = s.state().rng_cursor;
        s.play(ID, json!({}));
        (rocks(&s).len(), s.state().rng_cursor - before)
    }

    /// R1438: a given Lucky 1 rolls once more and keeps a success.
    fn lucky_keeps_a_success(radiant: bool) {
        let mut more = 0;
        for n in 0..40 {
            let seed = format!("jade-lucky-{n}");
            let ((plain, plain_draws), (lucky, lucky_draws)) = (
                cast(radiant, &seed, &[]),
                cast(radiant, &seed, &[Keyword::Lucky { n: 1 }]),
            );
            assert!(lucky >= plain, "{seed}");
            if lucky == plain {
                assert_eq!(lucky_draws, plain_draws + 1, "{seed}: one more roll");
            } else {
                more += 1;
            }
        }
        assert!(more > 0);
    }

    /// R5236020: a given Unlucky 1 rolls once more and keeps a miss.
    fn unlucky_keeps_a_miss(radiant: bool) {
        let mut fewer = 0;
        for n in 0..40 {
            let seed = format!("jade-unlucky-{n}");
            let ((plain, plain_draws), (unlucky, unlucky_draws)) = (
                cast(radiant, &seed, &[]),
                cast(radiant, &seed, &[Keyword::Unlucky { n: 1 }]),
            );
            assert!(unlucky <= plain, "{seed}");
            if unlucky == plain {
                assert_eq!(unlucky_draws, plain_draws + 1, "{seed}: one more roll");
            } else {
                fewer += 1;
            }
        }
        assert!(fewer > 0);
    }

    mod base {
        use super::*;

        #[test]
        fn r5253001_one_rock_always_and_a_second_66_percent_of_the_time() {
            let mut twos = 0;
            for n in 0..200 {
                let (count, _) = cast(false, &format!("jade-odds-{n}"), &[]);
                assert!(count == 1 || count == 2, "{count}");
                if count == 2 {
                    twos += 1;
                }
            }
            // 132 expected of 200; the band is about four standard deviations wide.
            assert!((105..=159).contains(&twos), "{twos} of 200 added two");
        }

        #[test]
        fn r5253001_the_rocks_are_plain_auspicious_rocks() {
            let mut s = holding(false, "jade-plain", 1);
            s.play(ID, json!({}));
            let found = rocks(&s);
            assert!(!found.is_empty());
            assert!(found.iter().all(|radiant| !radiant), "{found:?}");
        }

        #[test]
        fn r386_chance_reads_through_param() {
            for n in 0..12 {
                let seed = format!("jade-sure-{n}");
                let mut s = holding(false, &seed, 1);
                set_param(s.card_mut(ID), "chance", PERCENT);
                s.play(ID, json!({}));
                assert_eq!(rocks(&s).len(), 2, "{seed}");
            }
        }

        #[test]
        fn r1438_a_given_lucky_rolls_once_more_and_keeps_a_success() {
            lucky_keeps_a_success(false);
        }

        #[test]
        fn r5236020_a_given_unlucky_rolls_once_more_and_keeps_a_miss() {
            unlucky_keeps_a_miss(false);
        }

        #[test]
        fn r317_a_full_hand_burns_the_rock_that_does_not_fit() {
            // Nine cards left once the Book is played, and a sure second Rock: one fits, one burns.
            let mut s = holding(false, "jade-full", 9);
            set_param(s.card_mut(ID), "chance", PERCENT);
            s.play(ID, json!({}));
            assert_eq!(rocks(&s).len(), 1);
            let burned = s
                .last_events()
                .iter()
                .filter(|event| matches!(event, GameEvent::Burned { def_id, .. } if def_id == ROCK))
                .count();
            assert_eq!(burned, 1);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r386_a_sure_chance_adds_a_second_radiant_rock() {
            for n in 0..12 {
                let seed = format!("jade-radiant-sure-{n}");
                let mut s = holding(true, &seed, 1);
                set_param(s.card_mut(ID), "chance", PERCENT);
                s.play(ID, json!({}));
                assert_eq!(rocks(&s), vec![true, true], "{seed}");
            }
        }

        #[test]
        fn r1438_a_given_lucky_rolls_once_more_and_keeps_a_success() {
            lucky_keeps_a_success(true);
        }

        #[test]
        fn r5236020_a_given_unlucky_rolls_once_more_and_keeps_a_miss() {
            unlucky_keeps_a_miss(true);
        }

        #[test]
        fn r5253001_the_rocks_are_radiant() {
            for n in 0..8 {
                let mut s = holding(true, &format!("jade-radiant-{n}"), 1);
                s.play(ID, json!({}));
                let found = rocks(&s);
                assert!(found.len() == 1 || found.len() == 2, "{found:?}");
                assert!(found.iter().all(|radiant| *radiant), "{found:?}");
            }
        }
    }
}
