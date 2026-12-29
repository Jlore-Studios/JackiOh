//! SPEC §8.17 PB #28 Double or Nothing (R9983003, R1440, R2652001, R4588005).

use jackioh_engine::effects::double_stats;
use jackioh_engine::prelude::*;

pub const ID: &str = "puzzlebox-028";

fn bet(rush: bool) -> Script {
    Script {
        targets: vec![TargetDecl::target(1, 1, json!({ "side": "any", "of": ["unit"] }))],
        cry: Some(hook(move |ctx| {
            // Resolved before the coin, so a fizzle draws nothing.
            let Some(unit) = instance_of(ctx, &TargetSpec::Chosen { index: None }) else {
                return vec![];
            };
            let lucky =
                ctx.live_self().map_or(0, |me| lucky_on(&*ctx.state, me)) + luck_of(&*ctx.state, ctx.controller);
            let coin = flip_coin(ctx, lucky);
            let heads = coin.heads();
            let target = json!({ "of": "instance", "instanceId": unit.id });
            let mut effects = vec![report_rolls(RollKind::Coin, ROLL_COIN_SIDES, vec![coin])];
            if !heads {
                effects.push(destroy(json_as(json!({ "target": target }))));
                return effects;
            }
            effects.push(double_stats(json_as(json!({ "target": target }))));
            if rush {
                effects.push(grant_keyword(json_as(json!({ "target": target, "keyword": { "kind": "Rush" } }))));
            }
            effects
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: bet(false),
        radiant: bet(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    /// The bet on a 2/3 already hit for 1, with a coin that lands heads, then tails.
    fn bet_on(radiant: bool, flips: usize) -> Scenario {
        let mut s = scenario(json!({
            "p1": {
                "hand": [card_spec(ID, radiant), card_spec(ID, radiant), FILLER],
                "backrow": [{ "def": "puzzlebox-027", "faceUp": true }],
                "library": filler(2),
                "mana": 9,
            },
            "p2": { "field": [{ "def": "stand-in (1) 2/3", "damage": 1 }], "library": filler(2) },
        }));
        for _ in 0..flips {
            let unit = s.unit_at(P2, 1);
            s.play(ID, pick::targets(pick::instance(&unit)));
        }
        s
    }

    #[test]
    fn r9983003_heads_doubles_what_it_shows() {
        let s = bet_on(false, 1);
        let view = unit_view(s.state(), &s.unit_at(P2, 1));
        assert_eq!((view.attack, view.health), (4, 4));
        assert!(!has_keyword(&view.keywords, KeywordKind::Rush));
    }

    #[test]
    fn r9983003_tails_destroys_it() {
        assert!(bet_on(false, 2).unit(P2, 1).is_none());
    }

    #[test]
    fn radiant_heads_gives_rush() {
        let s = bet_on(true, 1);
        let view = unit_view(s.state(), &s.unit_at(P2, 1));
        assert_eq!((view.attack, view.health), (4, 4));
        assert!(has_keyword(&view.keywords, KeywordKind::Rush));
    }
}
