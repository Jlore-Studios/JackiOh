//! SPEC §8.16 VG #215.3 The Third Winter (R7767007, R1174000, R7781001).
//! E11's `freeze_hero` on its caster: the rest of this turn and their next are passed (R7767007). The Radiant
//! face then freezes every enemy Unit, the permanents a Freeze reaches (R7781001).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-215-3";

fn face(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |_ctx| {
            let mut effects = vec![freeze_hero(FreezeHeroArgs::default())];
            if radiant {
                effects.push(freeze_all(json_as(
                    json!({ "side": "enemy", "rows": ["units", "backrow"] }),
                )));
            }
            effects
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
    use super::*;
    use crate::testing::*;

    const BODY: &str = "stand-in (1) 3/3";

    fn winter(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER], "field": [BODY], "library": filler(6) },
            "p2": { "hand": [FILLER], "field": [BODY], "library": filler(6) },
        }));
        s.play(ID, json!({}));
        s
    }

    #[test]
    fn r7767007_its_caster_passes_this_turn_and_the_next() {
        let mut s = winter(false);
        assert_eq!(s.state().active, P2, "the rest of its caster's turn is passed");
        s.end_turn();
        assert_eq!(s.state().active, P2, "its caster's next turn is passed too");
        s.end_turn();
        assert_eq!(s.state().active, P1, "the turn after is its caster's own again");
        assert!(
            s.unit(P2, 1).expect("p2's unit").frozen.is_none(),
            "the base face freezes no Unit"
        );
    }

    #[test]
    fn r7781001_radiant_every_enemy_unit_is_frozen_too() {
        let s = winter(true);
        assert!(s.unit(P2, 1).expect("p2's unit").frozen.is_some());
        assert!(s.unit(P1, 1).expect("p1's unit").frozen.is_none());
    }
}
