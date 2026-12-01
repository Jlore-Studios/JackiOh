//! SPEC §8.13 IA #62 Burnout (R4577000).
//! Core #18's end-of-turn trap window (§4.2 step 4, R62, R68): the Float off the `turnEnded` event
//! (`float_of`), only at the end of the opponent's turn, times the face's multiplier to their hero. Any
//! other event, nothing unspent, or its controller's own turn leaves it set (R61).

use jackioh_engine::prelude::*;

pub const ID: &str = "infiniteassault-062";

const BASE_MULTIPLIER: i32 = 2;

const RADIANT_MULTIPLIER: i32 = 4;

fn opponents_float(ctx: &EffectContext<'_>, event: &GameEvent) -> i32 {
    float_of(event).map_or(0, |(player, float)| {
        if player == opponent_of(ctx.controller) {
            float
        } else {
            0
        }
    })
}

fn burnout(multiplier: i32) -> Script {
    Script {
        triggers: vec![
            TriggerDef::new("burnout", &[GameEventType::TurnEnded], move |ctx, event| {
                let amount = opponents_float(ctx, event) * multiplier;
                if amount <= 0 {
                    return vec![];
                }
                vec![damage(json_as(
                    json!({ "to": { "of": "enemyHero" }, "amount": amount }),
                ))]
            })
            .with_when(|ctx, event| opponents_float(ctx, event) > 0),
        ],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: burnout(BASE_MULTIPLIER),
        radiant: burnout(RADIANT_MULTIPLIER),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    use crate::scenario;

    const FILLER: &str = "core-005"; // Stockpile: a card in hand, so no turn ends by itself

    fn armed(radiant: bool, active: &str, mana: i32) -> Scenario {
        scenario(json!({
            "active": active,
            "p1": { "backrow": [{ "def": ID, "radiant": radiant }], "library": crate::filler(2) },
            "p2": { "hand": [FILLER], "mana": mana, "library": crate::filler(2) },
        }))
    }

    fn trap(s: &Scenario) -> CardInstance {
        match s.backrow(P1, 1) {
            Some(found) => found,
            None => panic!("no trap in p1 backrow lane 1"),
        }
    }

    mod base {
        use super::*;

        #[test]
        fn a_float_of_3_deals_6_to_their_hero() {
            let mut s = armed(false, "p2", 3);
            s.end_turn();
            s.expect_health(P2, HERO_HEALTH - 6);
            s.expect_health(P1, HERO_HEALTH);
        }

        #[test]
        fn a_turn_that_spends_everything_leaves_it_set() {
            let mut s = armed(false, "p2", 0);
            let before = trap(&s);
            s.end_turn();
            s.expect_health(P2, HERO_HEALTH);
            s.expect_in_zone(&before, "field");
        }

        #[test]
        fn your_own_float_does_not_reveal_it() {
            let mut s = scenario(json!({
                "p1": { "backrow": [ID], "mana": 3, "library": crate::filler(2) },
                "p2": { "hand": [FILLER], "library": crate::filler(2) },
            }));
            let before = trap(&s);
            s.end_turn();
            s.expect_health(P1, HERO_HEALTH);
            s.expect_in_zone(&before, "field");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn a_float_of_3_deals_12_to_their_hero() {
            let mut s = armed(true, "p2", 3);
            s.end_turn();
            s.expect_health(P2, HERO_HEALTH - 12);
        }
    }
}
