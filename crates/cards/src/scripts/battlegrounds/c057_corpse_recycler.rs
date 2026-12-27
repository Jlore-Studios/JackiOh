//! SPEC §8.18 BG #57 Corpse Recycler (R9249052, R9249053, R9254001, R64).
//! TG #35 for its own side's deaths and the first `times` of them; the count is its own memory, a combat long.

use jackioh_engine::prelude::*;

use crate::battlegrounds_traps::my_card_died;
use crate::live_counts::{of_goal, on_field};

pub const ID: &str = "battlegrounds-057";

const RECYCLED: &str = "recycled";

fn spent(ctx: &EffectContext<'_>) -> i64 {
    recalled(ctx, RECYCLED).and_then(|n| n.as_i64()).unwrap_or(0)
}

fn recycler() -> TriggerDef {
    TriggerDef::new("corpse-recycler", &[GameEventType::Destroyed], |ctx, event| {
        let spent = spent(ctx);
        if my_card_died(ctx, event).is_none() || spent >= i64::from(param(&*ctx, "times")) {
            return Vec::new();
        }
        vec![
            remember(RememberArgs {
                key: RECYCLED.to_string(),
                value: json!(spent + 1),
            }),
            summon(json_as(json!({ "defId": "core-t-rush" }))),
        ]
    })
}

pub fn script() -> CardScripts {
    let base = Script {
        triggers: vec![recycler()],
        preview: Some(on_field(|ctx| {
            let spent = ctx
                .self_
                .memory
                .get(RECYCLED)
                .and_then(|n| n.as_i64())
                .unwrap_or(0);
            [of_goal(
                "a friendly non-Token Unit dies each combat",
                spent as i32,
                param(ctx, "times"),
            )]
        })),
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::battlegrounds_traps::stage::*;
    use crate::testing::*;

    /// The Rush Tokens p1 has after each of `n` cards of its own dies, and what the card then shows.
    fn tokens(radiant: bool, n: i32) -> (Vec<usize>, String) {
        let killer = "stand-in (1) 1/20";
        let mut s = staged(ID, radiant, &[PREY; 5], &[killer; 5]);
        let after = (1..=n)
            .map(|lane| {
                strike(&mut s, lane, lane);
                units_of(&s, P1)
                    .iter()
                    .filter(|unit| unit.def_id == RUSH_TOKEN && !unit.radiant)
                    .count()
            })
            .collect();
        let shown = braced(&s, P1, s.backrow(P1, 1).expect("the Recycler"));
        (after, shown)
    }

    #[test]
    fn base_the_first_2_of_them_are_replaced() {
        assert_eq!(
            tokens(false, 3),
            (
                vec![1, 2, 2],
                "a friendly non-Token Unit dies each combat {2/2}".to_string()
            )
        );
    }

    #[test]
    fn radiant_the_first_4_are() {
        assert_eq!(tokens(true, 5).0, [1, 2, 3, 4, 4]);
    }

    #[test]
    fn a_token_and_an_enemy_give_nothing() {
        let mut s = staged(
            ID,
            false,
            &[RUSH_TOKEN, "stand-in (1) 9/90"],
            &["stand-in (1) 9/9", "stand-in (1) 0/1"],
        );
        strike(&mut s, 1, 1);
        strike(&mut s, 2, 2);
        assert_eq!((units_of(&s, P1).len(), units_of(&s, P2).len()), (1, 1));
    }
}
