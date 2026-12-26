//! SPEC §8.18 BG #25 Litter Runt (R9249052, R9249054). A card new to the mode.

use jackioh_engine::prelude::*;

pub const ID: &str = "battlegrounds-025";

const RUNT: &str = "battlegrounds-025-1";

fn litter(radiant: bool) -> Script {
    Script {
        death: Some(hook(move |ctx| {
            (0..param(&*ctx, "units"))
                .map(|_| summon(json_as(json!({ "defId": RUNT, "radiant": radiant }))))
                .collect()
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: litter(false),
        radiant: litter(true),
    }
}

#[cfg(test)]
mod tests {
    use super::{ID, RUNT};
    use crate::testing::*;

    fn left(radiant: bool) -> Vec<(i32, i32)> {
        let mut s = scenario(json!({
            "p1": { "field": [card_spec(ID, radiant)], "hand": [HIT_JOB], "mana": 10, "library": crate::filler(4) },
            "p2": { "library": crate::filler(4) },
        }));
        let me = s.unit_at(P1, 1);
        s.play(HIT_JOB, pick::targets(pick::instance(&me)));
        assert!(units_of(&s, P1).iter().all(|unit| unit.def_id == RUNT && unit.radiant == radiant));
        standing(&s, P1, RUNT)
    }

    #[test]
    fn base_death_summons_two_1_1_runts() {
        assert_eq!(left(false), [(1, 1); 2]);
    }

    #[test]
    fn radiant_death_summons_two_2_2_ones() {
        assert_eq!(left(true), [(2, 2); 2]);
    }
}
