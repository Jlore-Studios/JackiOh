//! SPEC §8.16 VG #91.1 Black Cat Charm (R5865453, R1440, R2652001, R5865402, R5236020).
//! Coronation's assistant for #38 Miho. Its own {coins} coins, each at its Lucky (R1440: its own Lucky and its
//! controller's Luck), reported as they land (`report_rolls`, R2652001), then a draw for each heads. Each tails
//! is an Unlucky outcome (R5865402), which Miho's Mighty counts; the Radiant face's printed Unlucky 1 keeps the
//! worse face of each coin (R5236020), so more of them land tails.

use jackioh_engine::effects::draw;
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-091-1";

pub fn script() -> CardScripts {
    let base = Script {
        cry: Some(hook(|ctx| {
            let lucky = ctx.live_self().map_or(0, |me| lucky_on(&*ctx.state, me)) + luck_of(&*ctx.state, ctx.controller);
            let coins: Vec<RollResult> = (0..param(&*ctx, "coins")).map(|_| flip_coin(ctx, lucky)).collect();
            let heads = coins.iter().filter(|coin| coin.heads()).count() as i32;
            let mut effects = vec![report_rolls(RollKind::Coin, ROLL_COIN_SIDES, coins)];
            if heads > 0 {
                effects.push(draw(json_as(json!({ "count": heads }))));
            }
            effects
        })),
        ..Script::default()
    };
    // Same script: the Radiant face's Unlucky 1 is catalog data the coins read.
    CardScripts {
        radiant: base.clone(),
        base,
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    fn charm(radiant: bool, seed: &str) -> Scenario {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": [{ "def": super::ID, "radiant": radiant }], "library": filler(6) },
            "p2": { "hand": [FILLER], "library": filler(6) },
        }));
        s.play(super::ID, json!({}));
        s
    }

    fn coins(s: &Scenario) -> Vec<bool> {
        s.events()
            .iter()
            .filter_map(|event| match event {
                GameEvent::Rolled { kind: RollKind::Coin, rolls, .. } => Some(rolls.iter().map(|roll| roll.heads()).collect::<Vec<_>>()),
                _ => None,
            })
            .flatten()
            .collect()
    }

    /// R5865453: three coins, a draw for each heads, over seeds that land both faces.
    fn draws_per_heads(radiant: bool) -> (usize, usize) {
        let (mut heads, mut tails) = (0, 0);
        for n in 0..12 {
            let s = charm(radiant, &format!("black-cat-{radiant}-{n}"));
            let flips = coins(&s);
            assert_eq!(flips.len(), 3, "seed {n}");
            let up = flips.iter().filter(|heads| **heads).count();
            assert_eq!(s.hand(P1).len(), up, "seed {n}: a card for each heads");
            heads += up;
            tails += 3 - up;
        }
        (heads, tails)
    }

    mod base {
        use super::*;

        #[test]
        fn r5865453_flips_three_coins_and_draws_a_card_for_each_heads() {
            let (heads, tails) = draws_per_heads(false);
            assert!(heads > 0 && tails > 0, "both faces land across the seeds");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r5865453_r5236020_unlucky_1_lands_more_tails_and_still_draws_for_each_heads() {
            let (base_heads, _) = draws_per_heads(false);
            let (heads, tails) = draws_per_heads(true);
            assert!(heads < base_heads, "Unlucky keeps the worse face: {heads} vs {base_heads}");
            assert!(tails > 0);
        }
    }
}
