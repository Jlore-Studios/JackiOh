//! SPEC §8.13 IA #72 Overclock to Infinity (R4577000).
//! Classic #2's price rule set to (0) for this turn (`addCostRule` with `setTo`), reaching every card its
//! controller plays. Like IA #65, a `delay` to its controller's end of turn (R62) carries `damage` in its
//! data (§10.6), and the resume deals it to its controller's hero.

use jackioh_engine::prelude::*;

pub const ID: &str = "infiniteassault-072";

/// A structure of the text, never a declared number (R1748003).
const SET_COST: i32 = 0;

const BLOWBACK_STEP: &str = "overclocked";

/// The data carried, or the printed value when it is missing.
fn carried(ctx: &EffectContext<'_>, key: &str) -> i32 {
    match ctx.data.get(key).and_then(Value::as_i64) {
        Some(value) => value as i32,
        None => param(ctx, key),
    }
}

fn blowback(ctx: &mut EffectContext<'_>) -> Vec<Effect> {
    vec![damage(json_as(
        json!({ "to": { "of": "selfHero" }, "amount": carried(ctx, "damage") }),
    ))]
}

pub fn script() -> CardScripts {
    let base = Script {
        cry: Some(hook(|ctx| {
            vec![
                add_cost_rule(json_as(json!({
                    "rule": { "setTo": SET_COST },
                    "lasts": "thisTurn",
                }))),
                delay(json_as(json!({
                    "at": { "phase": "end", "player": "self" },
                    "step": BLOWBACK_STEP,
                    "hook": RESUME_HOOK,
                    "data": { "damage": param(&*ctx, "damage") },
                }))),
            ]
        })),
        resume: IndexMap::from([(BLOWBACK_STEP, hook(blowback))]),
        ..Script::default()
    };
    // The same script: the Radiant face's 5 is its declared `damage`.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    use crate::scenario;

    const TWO: &str = "stand-in (2) 2/2";
    const FILLER: &str = "core-005"; // Stockpile: a card in hand, so no turn ends by itself

    fn board(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, TWO], "library": crate::filler(4) },
            "p2": { "hand": [FILLER], "library": crate::filler(4) },
        }))
    }

    mod base {
        use super::*;

        #[test]
        fn your_cards_cost_0_and_your_end_of_turn_deals_10_to_your_hero() {
            let mut s = board(false);
            s.play(ID, json!({}));
            s.expect_mana(P1, 0);
            // The (2) Unit pays (0).
            s.play(TWO, json!({ "zone": 1 }));
            s.expect_mana(P1, 0);
            s.end_turn();
            s.expect_health(P1, HERO_HEALTH - 10);
            s.expect_health(P2, HERO_HEALTH);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn your_cards_cost_0_and_your_end_of_turn_deals_5_to_your_hero() {
            let mut s = board(true);
            s.play(ID, json!({}));
            s.play(TWO, json!({ "zone": 1 }));
            s.expect_mana(P1, 0);
            s.end_turn();
            s.expect_health(P1, HERO_HEALTH - 5);
        }
    }
}
