//! SPEC §8.18 BG #53 Doom Shroom (R9249052, R9249053, R9254001, R783011).
//! Its Crater Locks its own zone first, for a combat a mark alone. An exiled Unit did not die.

use jackioh_engine::prelude::*;

use crate::battlegrounds_traps::my_last_unit_died;

pub const ID: &str = "battlegrounds-053";

fn doom_shroom(side: &'static str) -> TriggerDef {
    TriggerDef::new("doom-shroom", &[GameEventType::Destroyed], move |_ctx, _event| {
        vec![exile_all(json_as(json!({ "side": side })))]
    })
    .with_when(my_last_unit_died)
}

pub fn script() -> CardScripts {
    let face = |side| Script {
        triggers: vec![doom_shroom(side)],
        ..Script::default()
    };
    CardScripts {
        base: face("any"),
        radiant: face("enemy"),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::battlegrounds_traps::stage::*;
    use crate::testing::*;

    fn left(radiant: bool, mine: &[&str]) -> (usize, usize) {
        let mut s = staged(ID, radiant, mine, &["stand-in (1) 1/9", WALL]);
        strike(&mut s, 1, 1);
        assert_eq!(s.pile(P2, "exile").len() + units_of(&s, P2).len(), 2);
        (springs(&s), units_of(&s, P2).len())
    }

    #[test]
    fn base_the_last_death_exiles_every_unit() {
        assert_eq!(left(false, &[PREY]), (1, 0));
    }

    #[test]
    fn radiant_exiles_every_enemy() {
        assert_eq!(left(true, &[PREY]), (1, 0));
    }

    #[test]
    fn a_death_that_leaves_one_standing_leaves_it_set() {
        assert_eq!(left(false, &[PREY, WALL]), (0, 2));
    }
}
