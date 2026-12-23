//! The random Minion every Minion card summons (SPEC §8.16 VG #180 to #185; R7776000, R960, R987, R1438, R64).
//! Each Minion is one roll of `MINION_ODDS` ([`jackioh_engine::catalog::roll_minion`]) at the running card's Lucky plus its
//! controller's Luck, rolled as the text resolves and summoned in order (R64's leftmost free zone; Flexible, so
//! the backrow once the unit row is full, and none with both full). The cards share it so each script stays the
//! summons it prints.

use jackioh_engine::catalog::{past_card_of, roll_minion, self_def_ids};
use jackioh_engine::config::MINION_ODDS;
use jackioh_engine::prelude::*;

/// R7776000: the net luck a Minion roll is made at for `card` (live or as it died, R89): the card's Lucky,
/// its controller's Luck and `extra` (VG #180's Radiant "Lucky 1").
pub fn minion_luck_of(
    card: Option<&CardInstance>,
    state: &GameState,
    controller: PlayerId,
    extra: i32,
) -> i32 {
    let own = card.map_or(0, |card| lucky_on(state, card));
    own + luck_of(state, controller) + extra
}

/// R7776000: the net luck a Minion roll is made at: the running card's Lucky, its controller's Luck and `extra`
/// (VG #180's Radiant "Lucky 1").
pub fn minion_luck(ctx: &EffectContext<'_>, extra: i32) -> i32 {
    minion_luck_of(ctx.live_self(), &*ctx.state, ctx.controller, extra)
}

/// R7776000: `count` random Minion ids, each its own roll of `MINION_ODDS` at `lucky`, empties dropped, in
/// roll order.
pub fn roll_random_minion_ids(rng: &mut Rng, lucky: i32, count: i64) -> Vec<String> {
    (0..count.max(0))
        .map(|_| roll_minion(rng, lucky))
        .filter(|def_id| !def_id.is_empty())
        .collect()
}

/// R7776000: `count` random Minions summoned for the running card's controller, each its own roll, Radiant
/// when `radiant`.
pub fn summon_random_minions(
    ctx: &mut EffectContext<'_>,
    count: i32,
    radiant: bool,
    extra: i32,
) -> Vec<Effect> {
    let lucky = minion_luck(ctx, extra);
    roll_random_minion_ids(ctx.rng, lucky, i64::from(count))
        .into_iter()
        .map(|def_id| summon_minion(def_id, radiant))
        .collect()
}

/// One Minion of `def_id`, Radiant when `radiant`.
pub fn summon_minion(def_id: String, radiant: bool) -> Effect {
    summon(SummonArgs {
        def_id: Some(def_id),
        radiant: radiant.then_some(true),
        ..SummonArgs::default()
    })
}

/// R8851000: whether `unit` is one of the four Minions `MINION_ODDS` rolls, a fusion holding one (R77) or a
/// past version of one (R3538002) included.
fn is_minion(state: &GameState, unit: &CardInstance) -> bool {
    self_def_ids(Some(state), &unit.def_id).iter().any(|id| {
        let card = past_card_of(id);
        MINION_ODDS.iter().any(|odds| odds.def_id == card)
    })
}

/// "Your Minions have +N/+N" (VG #180) and "Your other Minions have +N/+N" (VG #180.4), N the face's
/// `buff`: its controller's Units that are Minions (`is_minion`) in their units row or standing in a
/// backrow, `other` leaving the aura's own card out. The aura's sources add (§10.4 layer 5).
pub fn minion_aura(other: bool) -> AuraHook {
    aura_hook(move |args| {
        let buff = param(&args, "buff");
        vec![AuraEntry {
            applies: Box::new(move |unit: &CardInstance| {
                unit.controller == args.self_.controller
                    && !(other && unit.id == args.self_.id)
                    && in_units_row_or_standing(args.state, unit)
                    && is_minion(args.state, unit)
            }),
            mod_: StatMod {
                attack: Some(buff),
                max_health: Some(buff),
                ..StatMod::default()
            },
        }]
    })
}

/// A Minion's "Death: Gain N Credits", N the face's `credits`, for the player who controlled it as it
/// died (R1840005).
pub fn credits_on_death() -> Hook {
    hook(|ctx| {
        vec![gain_market_credits(GainMarketCreditsArgs {
            amount: param(&*ctx, "credits"),
            player: None,
        })]
    })
}

#[cfg(test)]
mod tests {
    use jackioh_engine::catalog::roll_minion;
    use jackioh_engine::config::MINION_ODDS;
    use jackioh_engine::rng::Rng;

    use crate::testing::*;

    const ROLLS: usize = 2000;

    /// How many of `ROLLS` rolls at `lucky` land on each Minion, in `MINION_ODDS`' order.
    fn counts(lucky: i32) -> [usize; 4] {
        crate::register_all();
        let mut rng = Rng::new("minion-odds", 0);
        let mut counts = [0usize; 4];
        for _ in 0..ROLLS {
            let id = roll_minion(&mut rng, lucky);
            let at = MINION_ODDS
                .iter()
                .position(|odds| odds.def_id == id)
                .expect("a Minion");
            counts[at] += 1;
        }
        counts
    }

    #[test]
    fn r7776000_the_four_minions_add_to_100_worst_to_best() {
        let ids: Vec<&str> = MINION_ODDS.iter().map(|odds| odds.def_id).collect();
        assert_eq!(
            ids,
            [
                "vainglorious-180-1",
                "vainglorious-180-2",
                "vainglorious-180-3",
                "vainglorious-180-4"
            ]
        );
        assert_eq!(
            MINION_ODDS.iter().map(|odds| odds.percent).collect::<Vec<_>>(),
            [40, 40, 15, 5]
        );
    }

    #[test]
    fn r7776000_a_roll_lands_near_the_designers_odds() {
        let counts = counts(0);
        for (count, odds) in counts.iter().zip(MINION_ODDS) {
            let expected = ROLLS * usize::try_from(odds.percent).unwrap_or(0) / 100;
            assert!(count.abs_diff(expected) < ROLLS / 25, "{counts:?}");
        }
    }

    #[test]
    fn r7776000_luck_keeps_the_rarer_and_unluck_the_commoner() {
        let (even, lucky, unlucky) = (counts(0), counts(1), counts(-1));
        assert!(
            lucky[3] > even[3] && even[3] > unlucky[3],
            "{lucky:?} {even:?} {unlucky:?}"
        );
    }

    #[test]
    fn r8851000_the_aura_reads_the_four_minions_by_id_a_fusion_and_a_past_version_included() {
        const MINER: &str = "vainglorious-180";
        let s = scenario(json!({ "p1": { "field": [MINER] }, "p2": idle() }));
        let miner = s.unit(P1, 1).expect("the Miner");
        let is = |def_id: &str| {
            let unit = CardInstance {
                def_id: def_id.to_string(),
                ..miner.clone()
            };
            super::is_minion(s.state(), &unit)
        };
        for odds in MINION_ODDS {
            assert!(is(odds.def_id), "{}", odds.def_id);
            assert!(is(&format!("{}@0.7.0", odds.def_id)), "a past {}", odds.def_id);
            assert!(
                is(&format!("t-1:{}+core-001", odds.def_id)),
                "a fused {}",
                odds.def_id
            );
        }
        // Its name holds "Minion", and it never carried the tag.
        assert!(!is(MINER));
        assert!(!is("core-001"));
    }
}
