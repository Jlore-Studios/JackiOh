//! SPEC §8.16 VG #80.2 Yile, Mechanical Anomaly Prime Prime (R5865100, R4, R5865304, R11, R5865942).
//! A Unit token of #80.1 on #80's builder, with no Death: the Cry adds a Mechanic Break mk3 (#80.5), stamped
//! at random as made on the base face (R5865304), Radiant on the Radiant face.

use jackioh_engine::prelude::*;

use super::c080_5_mechanic_break_v3::MODES;
use super::c080_yile_mechanical_anomaly::yile;

pub const ID: &str = "vainglorious-080-2";

const BREAK: &str = "vainglorious-080-5";

pub fn script() -> CardScripts {
    CardScripts {
        base: yile(false, BREAK, MODES.len(), None),
        radiant: yile(true, BREAK, MODES.len(), None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::c080_yile_mechanical_anomaly::tests::play_and_kill;

    mod base {
        use super::*;

        #[test]
        fn r5865304_its_cry_adds_a_stamped_v3_and_it_has_no_death() {
            play_and_kill(ID, false, BREAK, MODES.len() as i32, None);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn its_cry_adds_a_radiant_v3() {
            play_and_kill(ID, true, BREAK, MODES.len() as i32, None);
        }
    }

    #[test]
    fn r5865942_as_an_animated_field_spell_it_is_still_a_unit_token_and_reaches_no_graveyard() {
        use crate::testing::*;
        let mut s = scenario(json!({
            "p1": { "hand": ["stand-in (1) Spell"], "field": [ID], "library": filler(4) },
            "p2": { "hand": ["stand-in (1) Spell"], "library": filler(4) },
        }));
        let me = s.unit(P1, 1).expect("the token").id.clone();
        let target = || -> TargetSpec { json_as(json!({ "of": "instance", "instanceId": me })) };
        for effect in [become_animated_field_spell(target()), destroy(json_as(json!({ "target": target() })))] {
            let mut rng = create_rng(&s.state().seed, s.state().rng_cursor);
            let mut events: Vec<GameEvent> = Vec::new();
            {
                let mut sink = EngineSink::new(s.state_mut(), &mut events, &mut rng);
                {
                    let mut ctx =
                        make_context(&mut sink, None, HookOptions { controller: Some(P1), ..HookOptions::default() });
                    apply_effects(&[effect], &mut ctx);
                }
                settle(&mut sink, SettleOptions::default());
            }
            s.state_mut().rng_cursor = rng.cursor();
        }
        assert!(s.pile(P1, "graveyard").iter().all(|card| card.id != me), "it ceased (R11)");
        assert!(find_instance(s.state(), &me).is_none_or(|card| !matches!(card.zone, Zone::Field { .. })));
    }
}
