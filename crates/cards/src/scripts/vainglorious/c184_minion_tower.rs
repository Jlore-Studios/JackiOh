//! SPEC §8.16 VG #184 Minion Tower (R7776005, R7776000, R1842000, R13, R5865100).
//! One `summon_pile` of 1 + `stacked` random Minions, each its own roll (`roll_minion` at `minion_luck`), the
//! first at the bottom: a Stack pile in one unit zone, Radiant on the Radiant face.

use jackioh_engine::prelude::*;

use crate::minions::minion_luck;
use crate::query::roll_minion;

pub const ID: &str = "vainglorious-184";

fn face(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let lucky = minion_luck(ctx, 0);
            let count = 1 + param(&*ctx, "stacked").max(0);
            let def_ids: Vec<String> = (0..count)
                .map(|_| roll_minion(&mut ctx.rng, lucky))
                .filter(|def_id| !def_id.is_empty())
                .collect();
            vec![summon_pile(SummonPileArgs {
                def_ids,
                radiant: radiant.then_some(true),
                ..SummonPileArgs::default()
            })]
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
    use super::ID;
    use crate::testing::*;

    const MINIONS: [&str; 4] = ["vainglorious-180-1", "vainglorious-180-2", "vainglorious-180-3", "vainglorious-180-4"];
    const BODY: &str = "stand-in (1) 1/1";

    fn tower(radiant: bool, field: Value) -> Scenario {
        let mut s = scenario(json!({
            "seed": "tower",
            "p1": { "hand": [{ "def": ID, "radiant": radiant }], "field": field, "library": filler(4), "mana": 10 },
            "p2": idle(),
        }));
        s.play(ID, json!({}));
        s
    }

    /// The pile in `lane` of p1's unit row, bottom first.
    fn pile(s: &Scenario, lane: i32) -> Vec<CardInstance> {
        let mut cards: Vec<CardInstance> = s.state().players[P1].units[usize::try_from(lane - 1).unwrap_or(0)]
            .clone()
            .unwrap_or_default();
        cards.reverse();
        cards
    }

    #[test]
    fn r7776005_base_three_minions_stand_as_one_pile_the_last_on_top() {
        let s = tower(false, json!([]));
        let pile = pile(&s, 1);
        assert_eq!(pile.len(), 3, "one zone holds all three");
        assert!(pile.iter().all(|card| MINIONS.contains(&card.def_id.as_str()) && !card.radiant));
        let acting = active_units_of(s.state(), P1);
        assert_eq!(acting.len(), 1, "only the top acts (R13)");
        assert_eq!(acting[0].id, pile[2].id);
    }

    #[test]
    fn r7776005_radiant_every_minion_of_the_pile_is_radiant() {
        let s = tower(true, json!([]));
        let pile = pile(&s, 1);
        assert_eq!(pile.len(), 3);
        assert!(pile.iter().all(|card| card.radiant));
    }

    #[test]
    fn r7776005_the_pile_takes_the_leftmost_open_zone_and_with_none_nothing_lands() {
        let s = tower(false, json!([BODY, BODY]));
        assert_eq!(pile(&s, 3).len(), 3);
        let s = tower(false, json!([BODY, BODY, BODY, BODY, BODY]));
        assert!(active_units_of(s.state(), P1).iter().all(|unit| !MINIONS.contains(&unit.def_id.as_str())));
    }
}
