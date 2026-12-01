//! M #14 Prime Time (SPEC §8.8 row 14, §2.4, R386, R801, R804, R1431).
//! "Prime indexed" (R804) is the card's catalog index as a whole number, in any set (Core #2 and
//! Meditative #2 both count), never a deck position, whose order is hidden. Each draw is
//! `draw_from_library`, topmost match first. The Radiant face takes every match as the deck stood when
//! the effect began (§2.4's "draw your whole library"); it ignores the declared number (`tunedOn: "base"`).

use jackioh_engine::effects::{ForEachCardArgs, draw_from_library, for_each_card};
use jackioh_engine::prelude::*;

pub const ID: &str = "meditative-014";

const SMALLEST_PRIME: u32 = 2;

fn is_prime(n: u32) -> bool {
    if n < SMALLEST_PRIME {
        return false;
    }
    let mut divisor = SMALLEST_PRIME;
    while divisor * divisor <= n {
        if n.is_multiple_of(divisor) {
            return false;
        }
        divisor += 1;
    }
    true
}

/// R804: the card's catalog index is a prime number. A token's "N.k" or T-name, and a transient
/// card's id, fail the parse and never match.
fn prime_indexed(state: &GameState, card: &CardInstance) -> bool {
    def_of(Some(state), &card.def_id).index.parse::<u32>().is_ok_and(is_prime)
}

fn prime_ids(ctx: &EffectContext<'_>, take: Option<i32>) -> Vec<String> {
    let mut ids: Vec<String> = zone_cards(&*ctx.state, ctx.controller, OffFieldZone::Library)
        .iter()
        .filter(|card| prime_indexed(ctx.state, card))
        .map(|card| card.id.clone())
        .collect();
    if let Some(take) = take {
        ids.truncate(take.max(0) as usize);
    }
    ids
}

/// One memoized `for_each_card` over the prime-indexed ids: read once as the list reaches it, so a
/// cast-on-draw pause resumes over the same set (R113).
fn prime_time(take: Option<i32>) -> Vec<Effect> {
    vec![for_each_card(ForEachCardArgs {
        cards: Arc::new(move |now: &mut EffectContext<'_>| prime_ids(now, take)),
        each: Arc::new(|instance_id: &str| {
            draw_from_library(json_as(json!({ "instanceId": instance_id })))
        }),
    })]
}

pub fn script() -> CardScripts {
    CardScripts {
        base: Script {
            cry: Some(hook(|ctx| {
                let draws = param(&*ctx, "draws");
                prime_time(Some(draws))
            })),
            ..Script::default()
        },
        radiant: Script {
            cry: Some(hook(|_ctx| prime_time(None))),
            ..Script::default()
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::def_ids;
    use jackioh_engine::testkit::*;

    use crate::scenario;

    const P1: PlayerId = PlayerId::P1;

    const PRIME: &str = "meditative-014";
    const FIVE: &str = "core-005"; // Stockpile
    const THREE: &str = "core-003"; // Right-house defender
    const ELEVEN: &str = "core-011"; // Tempo Timmy
    const NINETEEN: &str = "core-019"; // Midrange Menace
    const MED_FIVE: &str = "meditative-005"; // Death by 1000 cuts
    const ONE: &str = "core-001"; // Big D-fender
    const TWO: &str = "core-002"; // Speciesist
    const FOUR: &str = "core-004"; // Gary the Gambler
    const EIGHT: &str = "core-008"; // Mr. Vanilla
    const TEN: &str = "core-010"; // Rapid Replenish
    const FIFTEEN: &str = "core-015"; // Me and Mr Token
    const TWENTY_FIVE: &str = "core-025"; // 4-mana 7/7
    const RUSH_TOKEN: &str = "core-t-rush"; // Rush Token
    const FILLER: &str = "core-005"; // Stockpile

    fn drawn_defs(s: &Scenario) -> Vec<String> {
        s.events()
            .iter()
            .filter_map(|event| match event {
                GameEvent::Drawn { def_id, .. } => Some(def_id.clone()),
                _ => None,
            })
            .collect()
    }

    mod meditative_014 {
        use super::*;

        #[test]
        fn r804_draws_the_3_topmost_prime_indexed_cards_of_any_set() {
            let mut s = scenario(json!({
                "p1": {
                    "hand": [PRIME, FILLER],
                    "mana": 9,
                    "library": [FIVE, EIGHT, ELEVEN, FIFTEEN, MED_FIVE, TWENTY_FIVE, NINETEEN],
                },
                "p2": { "hand": [FILLER] },
            }));

            s.play(PRIME, json!({}));

            assert_eq!(drawn_defs(&s), vec![FIVE, ELEVEN, MED_FIVE]);
            let library = def_ids(&s.pile(P1, "library"));
            assert_eq!(library, vec![EIGHT, FIFTEEN, TWENTY_FIVE, NINETEEN]);
        }

        #[test]
        fn r804_a_token_index_never_matches() {
            let mut s = scenario(json!({
                "p1": {
                    "hand": [PRIME, FILLER],
                    "mana": 9,
                    "library": [RUSH_TOKEN, FIVE, EIGHT],
                },
                "p2": { "hand": [FILLER] },
            }));

            s.play(PRIME, json!({}));

            assert_eq!(drawn_defs(&s), vec![FIVE]);
            let library = def_ids(&s.pile(P1, "library"));
            assert_eq!(library, vec![RUSH_TOKEN, EIGHT]);
        }

        #[test]
        fn r804_index_2_is_prime_and_index_1_is_not() {
            let mut s = scenario(json!({
                "p1": { "hand": [PRIME, FILLER], "mana": 9, "library": [ONE, TWO, FOUR] },
                "p2": { "hand": [FILLER] },
            }));

            s.play(PRIME, json!({}));

            assert_eq!(drawn_defs(&s), vec![TWO]);
            let library = def_ids(&s.pile(P1, "library"));
            assert_eq!(library, vec![ONE, FOUR]);
        }

        #[test]
        fn r801_fewer_matches_draw_fewer_without_fatigue() {
            let mut s = scenario(json!({
                "p1": { "hand": [PRIME, FILLER], "mana": 9, "library": [EIGHT, FIVE] },
                "p2": { "hand": [FILLER] },
            }));

            s.play(PRIME, json!({}));

            assert_eq!(drawn_defs(&s), vec![FIVE]);
            assert_eq!(s.pile(P1, "library").len(), 1);
            s.expect_health(P1, HERO_HEALTH);
            assert_eq!(s.state().players.p1.fatigue_count, 0);
        }

        #[test]
        fn r386_draws_reads_through_param() {
            let mut s = scenario(json!({
                "p1": {
                    "hand": [PRIME, FILLER],
                    "mana": 9,
                    "library": [FIVE, ELEVEN, MED_FIVE, NINETEEN],
                },
                "p2": { "hand": [FILLER] },
            }));
            step_param(s.card_mut(PRIME), "draws", 1);

            s.play(PRIME, json!({}));

            assert_eq!(drawn_defs(&s), vec![FIVE, ELEVEN, MED_FIVE, NINETEEN]);
        }

        #[test]
        fn radiant_draws_every_prime_indexed_card_and_burns_the_overflow() {
            crate::register_all();
            let mut hand: Vec<Value> = vec![json!({ "def": PRIME, "radiant": true })];
            hand.extend(vec![json!(TEN); 9]);
            let mut s = scenario(json!({
                "p1": {
                    "hand": hand,
                    "mana": 9,
                    "library": [FIVE, THREE, ELEVEN, MED_FIVE, NINETEEN, EIGHT],
                },
                "p2": { "hand": [FILLER] },
            }));

            s.play(PRIME, json!({}));

            // Nine cards plus the first draw: the other four burn into the graveyard (R4).
            assert_eq!(s.hand(P1).len(), 10);
            let library = def_ids(&s.pile(P1, "library"));
            assert_eq!(library, vec![EIGHT]);
            let burned: Vec<String> = s
                .pile(P1, "graveyard")
                .iter()
                .map(|card| card.def_id.clone())
                .filter(|def| def != PRIME)
                .collect();
            assert_eq!(burned.len(), 4);
            for def in [THREE, ELEVEN, MED_FIVE, NINETEEN] {
                assert!(burned.contains(&def.to_string()), "{def} burns");
            }
        }
    }
}
