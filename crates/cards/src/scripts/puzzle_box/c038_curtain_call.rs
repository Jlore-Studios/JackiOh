//! SPEC §8.17 PB #38 Curtain Call (R9983012, R4154205, R68).

use jackioh_engine::effects::{TriggerDeathArgs, trigger_death};
use jackioh_engine::grants::has_death_ability;
use jackioh_engine::prelude::*;

pub const ID: &str = "puzzlebox-038";

pub fn script() -> CardScripts {
    let base = Script {
        cry: Some(hook(|ctx| {
            let times = param(&*ctx, "repeats").max(0) as usize;
            let state = &*ctx.state;
            active_first(state)
                .into_iter()
                .flat_map(|player| active_units_of(state, player))
                .filter(|unit| has_death_ability(state, unit))
                .flat_map(|unit| std::iter::repeat_n(unit.id.clone(), times))
                .map(|instance_id| trigger_death(TriggerDeathArgs { instance_id }))
                .collect()
        })),
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    fn heroes_hurt(radiant: bool) -> [i32; 2] {
        let mut s = scenario(json!({
            "p1": {
                "field": ["puzzlebox-005", "stand-in (1) 1/1", "puzzlebox-019"],
                "hand": [card_spec(ID, radiant), FILLER],
                "library": filler(2),
                "mana": 5,
            },
            "p2": { "field": ["puzzlebox-005"], "library": filler(2) },
        }));
        s.play(ID, json!({}));
        assert!((1..=3).all(|lane| s.unit(P1, lane).is_some()), "none dies of it");
        [P1, P2].map(|player| HERO_HEALTH - s.state().players[player].hero.health)
    }

    #[test]
    fn r9983012_every_death_runs_on_both_sides() {
        assert_eq!(heroes_hurt(false), [3 + 2, 2]);
    }

    #[test]
    fn radiant_runs_each_twice() {
        assert_eq!(heroes_hurt(true), [2 * (3 + 2), 2 * 2]);
    }
}
