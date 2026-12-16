//! SPEC §8.16 VG #129 5v5 ARAM (R5865100, R7758000, R7783002, R1563000, R5236020, R1438, R64, R129).
//! "Float reduces this cost" is the engine's `float_reduces_cost` hand trigger (R1563000), on both faces.
//! Summons `units` (R386) random Vainglorious Units (`query::vainglorious_units`) into its caster's leftmost
//! open unit zones in turn (R64), as many as fit (R129). Each pick is a luck-based roll (R7783002): the
//! Spell's net luck (`lucky_on`: its printed Unlucky 2 on the base face, R5236020, plus any Lucky, R1438)
//! rolls that many more picks and keeps the costlier by printed cost, the cheaper below 0.

use jackioh_engine::effects::summon;
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-129";

/// R7783002: the printed cost a pick is ranked by: an X as 0, an embiggen card's normal price.
pub(crate) fn printed_cost_of(def: &CardDef) -> i32 {
    match def.cost {
        CardCost::Fixed(cost) | CardCost::Embiggen { base: cost, .. } => cost,
        CardCost::X => 0,
    }
}

/// R7783002: `count` luck-rolled Vainglorious Units, summoned in turn; #130 3v3 ARAM's too.
pub(crate) fn summon_team(ctx: &mut EffectContext<'_>, count: i32) -> Vec<Effect> {
    let pool = crate::query::query(&crate::query::vainglorious_units());
    if pool.is_empty() {
        return Vec::new();
    }
    let luck = ctx.live_self().map_or(0, |me| lucky_on(&*ctx.state, me));
    (0..count)
        .filter_map(|_| {
            ctx.rng.lucky(
                luck,
                |rng| rng.pick(&pool).copied(),
                |kept, next| match (kept, next) {
                    (Some(kept), Some(next)) if printed_cost_of(next) > printed_cost_of(kept) => Some(next),
                    (kept, next) => kept.or(next),
                },
            )
        })
        .map(|def| summon(json_as(json!({ "defId": def.id }))))
        .collect()
}

fn face() -> Script {
    Script {
        hand_triggers: vec![float_reduces_cost("vg-129-float-hand")],
        cry: Some(hook(|ctx| {
            let count = param(&*ctx, "units");
            summon_team(ctx, count)
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(),
        radiant: face(),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const PRICE: i32 = 6;
    const FLOATED: i32 = 2;
    const UNITS: usize = 5;

    fn summoned(s: &Scenario) -> Vec<CardInstance> {
        active_units_of(s.state(), P1).into_iter().cloned().collect()
    }

    fn assert_vainglorious_units(units: &[CardInstance], count: usize) {
        assert_eq!(units.len(), count);
        for unit in units {
            let def = card_def(&unit.def_id);
            assert_eq!(def.set, SetName::Vainglorious, "{}", def.id);
            assert_eq!(def.type_, CardType::Unit, "{}", def.id);
            assert!(!def.token, "{}", def.id);
        }
    }

    /// The summed printed cost of what an ARAM summoned over `seeds`, at its face's luck.
    fn total_cost(id: &str, radiant: bool, mana: i32, seeds: u32) -> i32 {
        (0..seeds)
            .map(|n| {
                let mut s = scenario(json!({
                    "seed": format!("{id}-luck-{n}"),
                    "p1": { "hand": [card_spec(id, radiant), FILLER], "library": filler(4), "mana": mana },
                    "p2": idle(),
                }));
                s.play(id, json!({}));
                summoned(&s)
                    .iter()
                    .map(|unit| super::printed_cost_of(&card_def(&unit.def_id)))
                    .sum::<i32>()
            })
            .sum()
    }

    fn cast(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "seed": "vg-129",
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "library": filler(4), "mana": PRICE },
            "p2": idle(),
        }));
        s.play(ID, json!({}));
        s
    }

    fn float_lowers_it(radiant: bool) {
        let mut s = scenario(json!({
            "seed": "vg-129-float",
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "library": filler(4), "mana": FLOATED },
            "p2": idle(),
        }));
        let id = s.hand(P1)[0].id.clone();
        assert_eq!(effective_cost(s.state(), s.card(id.as_str()), CostOptions::default()), PRICE);
        s.end_turn();
        assert_eq!(
            effective_cost(s.state(), s.card(id.as_str()), CostOptions::default()),
            PRICE - FLOATED
        );
    }

    mod base {
        use super::*;

        #[test]
        fn r7783002_summons_five_random_vainglorious_units() {
            assert_vainglorious_units(&summoned(&cast(false)), UNITS);
        }

        #[test]
        fn r1563000_a_float_lowers_its_cost() {
            float_lowers_it(false);
        }

        #[test]
        fn r7783002_its_unlucky_2_keeps_cheaper_units_than_the_radiant_face() {
            let base = total_cost(ID, false, PRICE, 12);
            let radiant = total_cost(ID, true, PRICE, 12);
            assert!(base < radiant, "Unlucky 2 keeps the cheapest of three: {base} vs {radiant}");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r7783002_summons_five_random_vainglorious_units() {
            assert_vainglorious_units(&summoned(&cast(true)), UNITS);
        }

        #[test]
        fn r1563000_a_float_lowers_its_cost() {
            float_lowers_it(true);
        }
    }
}
