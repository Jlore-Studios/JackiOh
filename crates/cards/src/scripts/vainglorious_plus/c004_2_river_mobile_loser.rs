//! SPEC §8.19 VG+ #4.2 River Mobile Loser (R9663000, R9663014, R9663015, R1440, R987, R2652001, R7776000). `coins`
//! luck-based coins, shown first as one batch; its heads pick what it summons on its face: a random Minion, Crystal
//! Miner, Gold Miner or, at three or more, Minion Miner.

use jackioh_engine::prelude::*;

use crate::minions::summon_random_minions;

pub const ID: &str = "vaingloriousplus-004-2";

/// What 1, 2 and 3 heads summon.
const MINERS: [&str; 3] = [
    "vainglorious-172", // Crystal Miner
    "vainglorious-148", // Gold Miner
    "vainglorious-180", // Minion Miner
];

fn face(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let own = ctx.live_self().map_or(0, |me| lucky_on(ctx.state, me));
            let lucky = own + luck_of(ctx.state, ctx.controller);
            let coins: Vec<RollResult> = (0..param(&*ctx, "coins")).map(|_| flip_coin(ctx, lucky)).collect();
            let heads = coins.iter().filter(|coin| coin.heads()).count();
            let mut effects = vec![report_rolls(RollKind::Coin, ROLL_COIN_SIDES, coins)];
            match MINERS.get(heads.min(MINERS.len()).wrapping_sub(1)) {
                Some(miner) => effects.push(summon(json_as(json!({ "defId": miner, "radiant": radiant })))),
                None => effects.extend(summon_random_minions(ctx, 1, radiant, 0)),
            }
            effects
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false),
        radiant: face(true),
    }
}

#[cfg(test)]
mod tests {
    use super::{ID, MINERS};
    use crate::testing::*;

    const TRIES: usize = 400;
    const COINS: usize = 3;

    fn holding(radiant: bool, n: usize, field: Value) -> Scenario {
        scenario(json!({
            "seed": format!("river-mobile-{n}"),
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "field": field, "library": filler(4), "mana": 10 },
            "p2": idle(),
        }))
    }

    /// Played on a seed whose three coins, each of `flips` tosses, come up `heads` times.
    fn played(radiant: bool, flips: usize, heads: usize) -> Scenario {
        for n in 0..TRIES {
            let mut s = holding(radiant, n, json!([]));
            let mut rng = Rng::new(&s.state().seed, s.state().rng_cursor);
            let mut lands = || (0..flips).filter(|_| rng.coin()).count() > 0;
            if (0..COINS).filter(|_| lands()).count() == heads {
                s.play(ID, json!({ "zone": 1 }));
                return s;
            }
        }
        panic!("no seed lands {heads} heads");
    }

    fn summons_by_its_heads(radiant: bool, flips: usize) {
        for heads in 0..=COINS {
            let s = played(radiant, flips, heads);
            let summoned = s.unit_at(P1, 2);
            match heads.checked_sub(1) {
                Some(at) => assert_eq!(summoned.def_id, MINERS[at], "{heads} heads"),
                None => assert!(
                    MINION_ODDS.iter().any(|odds| odds.def_id == summoned.def_id),
                    "0 heads: {}",
                    summoned.def_id
                ),
            }
            assert_eq!(summoned.radiant, radiant);
            assert!(s.unit(P1, 3).is_none(), "one Unit alone");
        }
    }

    #[test]
    fn r9663015_base_its_heads_pick_what_it_summons() {
        summons_by_its_heads(false, 1);
    }

    #[test]
    fn r9663015_radiant_its_heads_of_two_flips_each_pick_a_radiant_one() {
        summons_by_its_heads(true, 2);
    }

    #[test]
    fn r9663015_no_heads_with_the_unit_row_full_puts_a_flexible_minion_in_the_backrow() {
        let field = json!([
            { "def": VANILLA, "lane": 2 },
            { "def": VANILLA, "lane": 3 },
            { "def": VANILLA, "lane": 4 },
            { "def": VANILLA, "lane": 5 },
        ]);
        for n in 0..TRIES {
            let mut s = holding(false, n, field.clone());
            let mut rng = Rng::new(&s.state().seed, s.state().rng_cursor);
            if (0..COINS).any(|_| rng.coin()) {
                continue;
            }
            s.play(ID, json!({ "zone": 1 }));
            assert_eq!(s.unit_at(P1, 1).def_id, ID);
            let behind = s.backrow(P1, 1).expect("the Minion, standing");
            assert!(MINION_ODDS.iter().any(|odds| odds.def_id == behind.def_id));
            return;
        }
        panic!("no seed lands 0 heads");
    }
}
