//! SPEC §8.16 VG #215.3 The Third Winter (R456, R1174000, R9686009, R767000).
//! `end_turn`: the turn ends once this and what it woke, the Quest's stage among it, have resolved. The
//! Radiant face Freezes every enemy Unit too (`freeze_all`). `script_before_9686` freezes the hero (R7767007,
//! R7781001).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-215-3";

fn face(radiant: bool, opens: fn() -> Effect) -> Script {
    Script {
        cry: Some(hook(move |_ctx| {
            let mut effects = vec![opens()];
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
        base: face(false, || end_turn(EndTurnArgs::default())),
        radiant: face(true, || end_turn(EndTurnArgs::default())),
    }
}

pub fn script_before_9686() -> CardScripts {
    CardScripts {
        base: face(false, || freeze_hero(FreezeHeroArgs::default())),
        radiant: face(true, || freeze_hero(FreezeHeroArgs::default())),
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
    fn r9686009_it_ends_its_casters_turn_and_leaves_them_the_next() {
        for radiant in [false, true] {
            let mut s = winter(radiant);
            assert_eq!(s.state().active, P2, "the turn ended");
            assert_eq!(s.unit(P2, 1).expect("p2's unit").frozen.is_some(), radiant);
            s.end_turn();
            assert_eq!(s.state().active, P1, "its caster plays the next one");
        }
    }

    /// R767000: before #9686 it Froze its caster's hero.
    #[test]
    fn r7767007_an_older_games_caster_passes_this_turn_and_the_next() {
        crate::under_kept(ID, script_before_9686(), || {
            let mut s = winter(false);
            assert_eq!(s.state().active, P2, "the rest of its caster's turn is passed");
            s.end_turn();
            assert_eq!(s.state().active, P2, "its caster's next turn is passed too");
            s.end_turn();
            assert_eq!(s.state().active, P1, "the turn after is its caster's own again");
        });
    }

    #[test]
    fn r7781001_radiant_every_enemy_unit_is_frozen_too() {
        let s = winter(true);
        assert!(s.unit(P2, 1).expect("p2's unit").frozen.is_some());
        assert!(s.unit(P1, 1).expect("p1's unit").frozen.is_none());
    }
}
