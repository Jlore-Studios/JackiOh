//! Meditative #43 CN Jade Market (SPEC §8.8 row 43, §2.4, §6.3; R65, R348).
//! X is chosen with the play, 1 to the caster's current mana (R348); cost modifiers never apply (R65). Then
//! `add_to_hand` the Rock (M #39.1) X times, Radiant on the Radiant face; the hand cap burns extras (§2.4). A
//! Nerf or Buff moves X by 1 at resolution (§6.3's X row). Since issue #8341 (Stinkyscape++ Balance Changes VI)
//! it then draws `draw`, after the Rocks, so a hand they fill burns the draw (§2.4); kept for replays (R767000):
//! `script_before_balance_vi`.

use jackioh_engine::prelude::*;

pub const ID: &str = "meditative-043";

pub const ROCK: &str = "meditative-039-1";

fn market(radiant: bool, draws: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            // R348: X is at least 1 (the validator refused 0); `ctx.x` is X as Nerf and Buff tuned it (§6.3's X
            // row, `tuning::x_of`); `max(0)` keeps a tuned-down X from underflowing.
            let x = ctx.x.max(0);
            let mut effects: Vec<Effect> = (0..x)
                .map(|_| add_to_hand(json_as(json!({ "defId": ROCK, "radiant": radiant }))))
                .collect();
            if draws {
                effects.push(draw(json_as(json!({ "count": param(&*ctx, "draw") }))));
            }
            effects
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: market(false, true),
        radiant: market(true, true),
    }
}

/// R767000: before Stinkyscape++ Balance Changes VI, no draw.
pub fn script_before_balance_vi() -> CardScripts {
    CardScripts {
        base: market(false, false),
        radiant: market(true, false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;
    use super::ROCK;

    const FILLER: &str = "core-008";
    /// The card the draw finds.
    const DRAWN: &str = "stand-in (2) 2/2";

    #[test]
    fn x_3_adds_three_base_rocks_then_draws_a_card() {
        let mut s = scenario(json!({
            "p1": { "hand": [ID, FILLER], "library": [DRAWN] },
            "p2": { "hand": [FILLER] },
        }));

        s.play(ID, json!({ "x": 3 }));

        assert_eq!(def_ids(&s.hand(P1)), vec![FILLER, ROCK, ROCK, ROCK, DRAWN]);
        assert!(s.hand(P1).iter().skip(1).all(|card| !card.radiant));
    }

    #[test]
    fn r348_x_0_and_x_above_mana_are_refused() {
        let mut s = scenario(json!({ "p1": { "hand": [ID, FILLER] }, "p2": { "hand": [FILLER] } }));
        let mana = s.view(P1).you.mana.current;

        s.expect_refused(|s| s.play(ID, json!({ "x": 0 })));
        s.expect_refused(|s| s.play(ID, json!({ "x": mana + 1 })));
        assert_eq!(def_ids(&s.hand(P1)), vec![ID, FILLER]);
    }

    #[test]
    fn the_hand_cap_burns_the_rest_and_the_draw() {
        let mut s = scenario(json!({
            "p1": {
                "hand": [ID, FILLER, FILLER, FILLER, FILLER, FILLER, FILLER, FILLER, FILLER, FILLER],
                "library": [DRAWN],
            },
            "p2": { "hand": [FILLER] },
        }));

        // Nine after the play: the first Rock makes ten (§2.4), the other two burn.
        s.play(ID, json!({ "x": 3 }));

        assert_eq!(s.hand(P1).len(), 10);
        assert_eq!(def_ids(&s.hand(P1)).iter().filter(|def| *def == ROCK).count(), 1);
        let burned = def_ids(&s.pile(P1, "graveyard"));
        assert_eq!(burned.iter().filter(|def| *def == ROCK).count(), 2);
        assert!(burned.contains(&DRAWN.to_string()), "the draw burns too");
    }

    #[test]
    fn radiant_rocks_are_radiant_and_it_draws_a_card() {
        let mut s = scenario(json!({
            "p1": { "hand": [card_spec(ID, true), FILLER], "library": [DRAWN] },
            "p2": { "hand": [FILLER] },
        }));

        s.play(ID, json!({ "x": 2 }));

        let hand = s.hand(P1);
        let rocks: Vec<&CardInstance> =
            hand.iter().filter(|card| card.def_id == ROCK).collect();
        assert_eq!(rocks.len(), 2);
        assert!(rocks.iter().all(|card| card.radiant));
        assert!(hand.iter().any(|card| card.def_id == DRAWN));
    }

    #[test]
    fn r767000_kept_before_balance_vi_it_draws_nothing() {
        crate::under_kept(ID, script_before_balance_vi(), || {
            let mut s = scenario(json!({
                "p1": { "hand": [ID, FILLER], "library": [DRAWN] },
                "p2": { "hand": [FILLER] },
            }));
            s.play(ID, json!({ "x": 2 }));
            assert_eq!(def_ids(&s.hand(P1)), vec![FILLER, ROCK, ROCK]);
        });
    }
}
