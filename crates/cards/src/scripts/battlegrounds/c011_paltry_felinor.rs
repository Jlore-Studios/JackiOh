//! SPEC §8.18 BG #11 Paltry Felinor (R9249052, R9249053, R9964002).
//! As many of its Felinor Tokens as find an open lane, on its own face.

use jackioh_engine::prelude::*;

pub const ID: &str = "battlegrounds-011";

const FELINOR: &str = "core-t-felinor";

fn litter(radiant: bool) -> Script {
    Script {
        death: Some(hook(move |ctx| {
            (0..param(&*ctx, "tokens"))
                .map(|_| summon(json_as(json!({ "defId": FELINOR, "radiant": radiant }))))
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
    use super::{FELINOR, ID};
    use crate::testing::*;

    /// The Units p1 has once it has died: how many are Felinor Tokens, and the first one's stats.
    fn left(radiant: bool) -> (usize, (i32, i32)) {
        let mut s = scenario(json!({
            "p1": { "field": [card_spec(ID, radiant)], "hand": [HIT_JOB], "mana": 10, "library": crate::filler(4) },
            "p2": { "library": crate::filler(4) },
        }));
        let me = s.unit_at(P1, 1);
        s.play(HIT_JOB, pick::targets(pick::instance(&me)));
        s.expect_in_zone(&me, "graveyard");
        let units = units_of(&s, P1);
        assert!(units.iter().all(|unit| unit.def_id == FELINOR && unit.radiant == radiant));
        let first = s.stats(&units[0]);
        (units.len(), (first.attack, first.health))
    }

    #[test]
    fn r9964002_base_death_summons_3_felinor_tokens() {
        assert_eq!(left(false), (3, (1, 1)));
    }

    #[test]
    fn r9964002_radiant_death_summons_3_radiant_ones() {
        assert_eq!(left(true), (3, (2, 2)));
    }
}
