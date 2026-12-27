//! SPEC §8.17 PB #23 Death Toll (R9689002).
//! A trigger on `destroyed`, one for each Unit its controller loses (R172): `gain_mana` (§6.3), past the max if
//! it must, for this turn alone (§2.3).

use jackioh_engine::prelude::*;
use jackioh_engine::query::is_unit_death;

pub const ID: &str = "puzzlebox-023";

fn your_unit(ctx: &EffectContext<'_>, event: &GameEvent) -> bool {
    matches!(event, GameEvent::Destroyed { controller, .. } if *controller == ctx.controller)
        && is_unit_death(&*ctx.state, event)
}

pub fn script() -> CardScripts {
    let base = Script {
        triggers: vec![
            TriggerDef::new("death-toll", &[GameEventType::Destroyed], |ctx, event| {
                if !your_unit(ctx, event) {
                    return vec![];
                }
                vec![gain_mana(json_as(json!({ "amount": param(&*ctx, "mana") })))]
            })
            .with_when(|ctx, event| your_unit(ctx, event)),
        ],
        ..Script::default()
    };
    // The same script: the numbers are catalog data.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    fn tolled(radiant: bool, mine: &str, theirs: &str) -> i32 {
        let mut s = scenario(json!({
            "p1": {
                "field": [mine],
                "backrow": [{ "def": ID, "radiant": radiant, "faceUp": true }],
                "hand": [FILLER],
                "library": filler(2),
                "mana": 1,
            },
            "p2": { "field": [theirs], "library": filler(2) },
        }));
        let first = s.unit_at(P1, 1);
        s.attack(&first, s.unit_at(P2, 1));
        s.state().players[P1].mana.current
    }

    #[test]
    fn r9689002_base_pays_1_mana_for_your_dead() {
        assert_eq!(tolled(false, "stand-in (1) 1/1", "stand-in (1) 1/9"), 2);
    }

    #[test]
    fn r9689002_an_enemy_death_pays_nothing() {
        assert_eq!(tolled(false, "stand-in (1) 9/9", "stand-in (1) 1/1"), 1);
    }

    #[test]
    fn radiant_pays_2_mana() {
        assert_eq!(tolled(true, "stand-in (1) 1/1", "stand-in (1) 1/9"), 3);
    }
}
