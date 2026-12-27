//! SPEC §8.18 BG #49 Final Gambit (R9249052, R9249053, R9254001, R46).
//! It waits for a killer that still stands: one that fell in the same blow leaves it set.

use jackioh_engine::prelude::*;

use crate::battlegrounds_traps::{instance, my_last_unit_died};

pub const ID: &str = "battlegrounds-049";

fn standing_killer(ctx: &EffectContext<'_>, event: &GameEvent) -> Option<String> {
    let GameEvent::Destroyed {
        killer_id: Some(killer),
        ..
    } = event
    else {
        return None;
    };
    active_units_of(&*ctx.state, opponent_of(ctx.controller))
        .into_iter()
        .find(|unit| unit.id == *killer)
        .map(|unit| unit.id.clone())
}

fn final_gambit() -> TriggerDef {
    TriggerDef::new("final-gambit", &[GameEventType::Destroyed], |ctx, event| {
        let killer = standing_killer(ctx, event).into_iter();
        killer
            .map(|id| destroy(json_as(json!({ "target": instance(&id) }))))
            .collect()
    })
    .with_when(|ctx, event| my_last_unit_died(ctx, event) && standing_killer(ctx, event).is_some())
}

pub fn script() -> CardScripts {
    let base = Script {
        triggers: vec![final_gambit()],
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

    fn left(radiant: bool, mine: &[&str]) -> (usize, Vec<(i32, i32)>) {
        let mut s = staged(ID, radiant, mine, &["stand-in (1) 1/9", WALL]);
        strike(&mut s, 1, 1);
        (springs(&s), stats(&s, P2))
    }

    #[test]
    fn base_the_killer_of_the_last_unit_dies() {
        assert_eq!(left(false, &[PREY]), (1, vec![(0, 40)]));
    }

    #[test]
    fn radiant_does_the_same() {
        assert_eq!(left(true, &[PREY]), (1, vec![(0, 40)]));
    }

    #[test]
    fn it_stays_set_while_another_stands_or_when_the_killer_fell_too() {
        assert_eq!(left(false, &[PREY, WALL]).0, 0);
        assert_eq!(left(false, &["stand-in (1) 9/1"]), (0, vec![(0, 40)]));
    }
}
