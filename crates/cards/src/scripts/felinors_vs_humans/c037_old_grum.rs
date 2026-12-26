//! SPEC §8.14 FvH #37 Old Grum (R5235000, R5382015, R2657000, R767000, R5691021, R5888009, R5888008, R1220,
//! R7867003, R7403000).
//! GIGA (four zones, two lanes wide, taken as it enters, R3546000, R3546002), Untributable, Brittle 4 (both
//! faces since Stinkyscape++ Balance Changes V, R7867003), Tradable (off from then until #9131) and Reborn are catalog data.
//! The Aura is `Script.stays_sick` (R5237004) with the read `returned_by_reborn`: OR-ed into
//! `combat::is_sick`, it cannot attack while the read holds, whatever turn it entered; Rush or Charge lift
//! it as any sickness. Its Reborn body (R83) is marked returned, so it is sick only on the turn it returns,
//! a new arrival (R174).

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-037";

fn old_grum() -> Script {
    Script {
        stays_sick: Some(read_hook(|args| !returned_by_reborn(args.self_))),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: old_grum(),
        radiant: old_grum(),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::ID;

    const VANILLA: &str = "stand-in (1) 4/4";

    /// Standing since before this turn, never Reborn: sick now and on its controller's later turns.
    fn sick_until_reborn(radiant: bool) {
        let mut s = scenario(json!({
            "p1": { "hand": [FILLER], "field": [{ "def": ID, "lane": 1, "radiant": radiant }], "library": filler(6) },
            "p2": { "hand": [FILLER], "library": filler(6) },
        }));
        let grum = s.unit_at(P1, 1);
        assert!(is_sick(s.state(), s.card(&grum)));
        assert!(s.attacks_of(&grum).is_empty(), "no attack is offered");
        s.expect_refused(|s| s.attack(&grum, "hero"));
        for turn in 1..=2 {
            next_turn_of(&mut s, P1);
            assert!(s.attacks_of(&grum).is_empty(), "still sick on its controller's next turn {turn}");
        }
        s.expect_health(P2, HERO_HEALTH);
    }

    fn reborn_body_attacks_a_turn_later(radiant: bool) {
        let mut s = scenario(json!({
            "p1": {
                "hand": [card_spec(ID, radiant), HIT_JOB, FILLER],
                "library": filler(6),
                "mana": 10,
            },
            "p2": { "hand": [FILLER], "library": filler(6) },
        }));
        s.play(ID, json!({ "zone": 1 }));
        let grum = s.unit_at(P1, 1);
        assert!(is_giga(&grum), "it entered GIGA");
        s.play(HIT_JOB, pick::targets(pick::instance(&grum)));
        let back = s.unit_at(P1, 1);
        assert_eq!(back.def_id, ID);
        assert!(jackioh_engine::prelude::returned_by_reborn(&back), "it came back by Reborn");
        assert!(s.attacks_of(&back).is_empty(), "sick the turn it returns");
        next_turn_of(&mut s, P1);
        assert!(!is_sick(s.state(), s.card(&back)));
        assert!(!s.attacks_of(&back).is_empty(), "the Reborn body may attack");
    }

    /// Old Grum in lanes 1 and 2 and a Vanilla in lane 3 on p1's side; p1 holds The Rock (Tribute 1).
    fn beside_a_tribute(radiant: bool) -> (Scenario, CardInstance, CardInstance) {
        let s = scenario(json!({
            "p1": {
                "hand": [ROCK, FILLER],
                "field": [{ "def": ID, "lane": 1, "radiant": radiant }, { "def": VANILLA, "lane": 3 }],
                "library": filler(4),
                "mana": 10,
            },
            "p2": idle(),
        }));
        let grum = s.unit_at(P1, 1);
        let other = s.unit_at(P1, 3);
        (s, grum, other)
    }

    fn tributable(s: &Scenario) -> Vec<String> {
        legal_tribute_units(s.state(), P1, s.card(ROCK))
            .into_iter()
            .map(|unit| unit.id.clone())
            .collect()
    }

    #[test]
    fn declares_no_tuned_numbers() {
        crate::register_all();
        assert!(crate::card_def(ID).params.is_none());
    }

    mod base {
        use super::*;

        #[test]
        fn r5237004_it_stays_summoning_sick_until_it_is_reborn() {
            sick_until_reborn(false);
        }

        #[test]
        fn r5237004_r83_its_reborn_body_attacks_from_the_turn_after_it_returns() {
            reborn_body_attacks_a_turn_later(false);
        }

        #[test]
        fn r1220_the_base_face_is_untributable() {
            let (s, grum, other) = beside_a_tribute(false);
            let units = tributable(&s);
            assert!(units.contains(&other.id), "the other Unit may be tributed");
            assert!(!units.contains(&grum.id), "Untributable: never offered");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r5237004_it_stays_summoning_sick_until_it_is_reborn() {
            sick_until_reborn(true);
        }

        #[test]
        fn r5237004_r83_its_reborn_body_attacks_from_the_turn_after_it_returns() {
            reborn_body_attacks_a_turn_later(true);
        }

        #[test]
        fn r1220_the_radiant_face_prints_no_untributable() {
            let (s, grum, other) = beside_a_tribute(true);
            let units = tributable(&s);
            assert!(units.contains(&other.id));
            assert!(units.contains(&grum.id), "the Radiant face may be tributed");
        }
    }

    /// R7867003: both faces print Brittle 4, held from the turn it enters, and neither is Tradable.
    #[test]
    fn r7867003_both_faces_enter_with_brittle_4_and_are_tradable() {
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "p1": { "hand": [card_spec(ID, radiant), FILLER], "library": filler(6), "mana": 10 },
                "p2": { "hand": [FILLER], "library": filler(6) },
            }));
            let held = must(s.hand(P1).into_iter().find(|card| card.def_id == ID), "Old Grum in hand");
            assert!(is_tradable(s.state(), &held), "radiant {radiant}: Tradable again since issue #9131");
            s.play(ID, json!({ "zone": 1 }));
            let grum = s.unit_at(P1, 1);
            assert_eq!(grum.brittle.map(|counter| counter.count), Some(4), "radiant {radiant}");
        }
    }
}
