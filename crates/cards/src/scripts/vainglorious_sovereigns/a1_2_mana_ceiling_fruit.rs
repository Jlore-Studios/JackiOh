//! SPEC §8.16 VS #A1.2 Mana Ceiling: Fruit, an Artifact (R6063402, R6063203, R65, R70).
//! A cost aura laid from its zone (`Script.cost_aura`, R6063203): its seat's cards carrying the Fruit tag as
//! they stand (`CostRule.tags`, granted tags included) can't cost more than (`cap`), the ladder's last rung,
//! which only lowers a price and leaves a cheaper Fruit as it is; a card's own floor still lifts it after
//! (R6063402). Base (2), Radiant (1); the opponent's Fruits are untouched.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorioussovereigns-a1-2";

fn ceiling() -> Script {
    Script {
        cost_aura: Some(read_hook(|args: CostAuraArgs<'_>| -> Vec<CostAura> {
            vec![CostAura {
                rule: CostRule {
                    tags: Some(vec![Tag::Fruit]),
                    cap: Some(param(&args, "cap")),
                    ..CostRule::default()
                },
                whose: CostAuraWhose::Yours,
                ban: None,
            }]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: ceiling(),
        radiant: ceiling(),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    use super::ID;
    use crate::scenario;

    /// Fig of Life: a (3) Fruit.
    const FIG: &str = "core-047";
    /// Large Smoothie: a (4) Fruit.
    const LARGE_SMOOTHIE: &str = "stinkyscapeplus-018";
    /// Fruit Basket: a (1) Fruit.
    const FRUIT_BASKET: &str = "classicplus-058";
    /// Snom Bunny Mind Control: a (6) card with no Fruit.
    const MIND_CONTROL: &str = "core-049";

    fn held(radiant: bool) -> Scenario {
        scenario(json!({
            "seed": "mana-ceiling-fruit",
            "p1": {
                "hand": [FIG, LARGE_SMOOTHIE, FRUIT_BASKET, MIND_CONTROL],
                "library": crate::filler(4),
                "artifacts": [{ "def": ID, "radiant": radiant }],
            },
            "p2": { "hand": [FIG], "library": crate::filler(4) },
        }))
    }

    /// What each card in `player`'s hand costs now, in hand order.
    fn prices(s: &Scenario, player: PlayerId) -> Vec<(String, i32)> {
        s.hand(player)
            .iter()
            .map(|card| (card.def_id.clone(), effective_cost(s.state(), card, CostOptions::default())))
            .collect()
    }

    fn priced(pairs: &[(&str, i32)]) -> Vec<(String, i32)> {
        pairs.iter().map(|(id, cost)| ((*id).to_string(), *cost)).collect()
    }

    mod base {
        use super::*;

        #[test]
        fn r6063402_your_fruits_cost_at_most_2() {
            let s = held(false);
            assert_eq!(
                prices(&s, P1),
                priced(&[(FIG, 2), (LARGE_SMOOTHIE, 2), (FRUIT_BASKET, 1), (MIND_CONTROL, 6)])
            );
            assert_eq!(prices(&s, P2), priced(&[(FIG, 3)]), "the opponent's Fruit is untouched");
        }

        #[test]
        fn r6063402_a_fig_is_played_for_2() {
            let mut s = held(false);
            s.state_mut().players.p1.mana.current = 2;
            s.play(FIG, pick::targets(pick::hero(P1)));
            assert_eq!(s.state().players.p1.mana.current, 0);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r6063402_your_fruits_cost_at_most_1() {
            let s = held(true);
            assert_eq!(
                prices(&s, P1),
                priced(&[(FIG, 1), (LARGE_SMOOTHIE, 1), (FRUIT_BASKET, 1), (MIND_CONTROL, 6)])
            );
            assert_eq!(prices(&s, P2), priced(&[(FIG, 3)]));
        }
    }
}
