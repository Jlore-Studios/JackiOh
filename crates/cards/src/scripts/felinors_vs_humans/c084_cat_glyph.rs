//! SPEC §8.14 FvH #84 𓃠 (R5235000, R961, R962, R64, R783012, R5482008, R767000, R172).
//! Its name is the Egyptian cat hieroglyph, U+130E0, so its slug is `cat_glyph` (FV1). Reborn and
//! Radiant's Flashback are catalog data. The Death is `add_jade` onto the Jade Counter of the player who
//! controlled it as it died (R961, R962), so the body its Reborn returns gains Jade again.

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-084";

pub fn script() -> CardScripts {
    let base = Script {
        death: Some(hook(|ctx| {
            vec![add_jade(json_as(json!({ "amount": param(ctx, "jade") })))]
        })),
        ..Script::default()
    };
    // Same script on both faces: Flashback is catalog data, Jade its `jade`.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

// FvH #84 𓃠 — SPEC §8.14 row 84.
#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    fn board(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": {
                "hand": [HIT_JOB, HIT_JOB, FILLER],
                "field": [{ "def": ID, "radiant": radiant }],
                "mana": 10,
                "library": crate::filler(4),
            },
            "p2": { "hand": [FILLER], "library": crate::filler(4) },
        }))
    }

    fn glyph(s: &Scenario) -> CardInstance {
        must(
            active_units_of(s.state(), P1)
                .into_iter()
                .find(|unit| unit.def_id == ID)
                .cloned(),
            "the 𓃠 on p1's field",
        )
    }

    fn kill(s: &mut Scenario) {
        let me = glyph(s);
        s.play(HIT_JOB, pick::targets(pick::instance(&me)));
    }

    fn jade(s: &Scenario, player: PlayerId) -> Option<i32> {
        s.state().players[player].jade
    }

    /// R172, R961: p1 controls a 𓃠 p2 owns; its Death gains p1, its controller as it died, the Jade.
    fn a_stolen_one_gains_its_controller_the_jade(radiant: bool) {
        let mut s = board(radiant);
        let me = glyph(&s);
        s.card_mut(&me).owner = PlayerId::P2;
        kill(&mut s);
        assert_eq!(jade(&s, P1), Some(1), "its controller as it died");
        assert_eq!(jade(&s, PlayerId::P2), None, "its owner gains none");
    }

    mod base {
        use super::*;

        #[test]
        fn its_death_gains_its_controller_1_jade_and_reborn_brings_it_back() {
            let mut s = board(false);
            kill(&mut s);
            assert_eq!(jade(&s, P1), Some(1));
            assert_eq!(jade(&s, PlayerId::P2), None, "the opponent gains none");
            // Reborn: the body it returns stands on the field (`glyph` finds it there).
            assert_eq!(glyph(&s).def_id, ID);
        }

        #[test]
        fn the_reborn_bodys_death_gains_jade_again() {
            let mut s = board(false);
            kill(&mut s);
            kill(&mut s);
            assert_eq!(jade(&s, P1), Some(2));
            assert!(active_units_of(s.state(), P1).iter().all(|unit| unit.def_id != ID), "it stays dead");
        }

        #[test]
        fn r172_a_stolen_one_gains_its_controller_the_jade() {
            a_stolen_one_gains_its_controller_the_jade(false);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn its_death_gains_1_jade_twice_through_reborn() {
            let mut s = board(true);
            kill(&mut s);
            assert_eq!(jade(&s, P1), Some(1));
            kill(&mut s);
            assert_eq!(jade(&s, P1), Some(2));
        }

        #[test]
        fn r172_a_stolen_one_gains_its_controller_the_jade() {
            a_stolen_one_gains_its_controller_the_jade(true);
        }

        #[test]
        fn flashback_lets_it_be_played_from_the_graveyard() {
            let s = scenario(json!({
                "p1": { "graveyard": [{ "def": ID, "radiant": true }], "hand": [FILLER], "library": crate::filler(4) },
                "p2": { "hand": [FILLER], "library": crate::filler(4) },
            }));
            let dead = must(s.pile(P1, "graveyard").into_iter().find(|card| card.def_id == ID), "the 𓃠 in the graveyard");
            assert!(s.can_play(&dead), "the Radiant face's Flashback plays it from the graveyard");
            let plain = scenario(json!({
                "p1": { "graveyard": [ID], "hand": [FILLER], "library": crate::filler(4) },
                "p2": { "hand": [FILLER], "library": crate::filler(4) },
            }));
            let dead = must(plain.pile(P1, "graveyard").into_iter().find(|card| card.def_id == ID), "the 𓃠");
            assert!(!plain.can_play(&dead), "the base face has no Flashback");
        }
    }
}
