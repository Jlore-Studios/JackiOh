//! SPEC §8.15 S++ #12 Psy Op (R1175000, R5684003, R385, R81).
//! Brittle to every Unit, or enemy ones.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-012";

fn psy_op() -> Script {
    Script {
        cry: Some(hook(|ctx| {
            let side = if ctx.embiggened { "enemy" } else { "any" };
            vec![give_brittle(json_as(json!({
                "scope": { "side": side, "zones": ["field"], "types": ["Unit"] },
                "n": param(&*ctx, "brittle"),
            })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: psy_op(),
        radiant: psy_op(),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    use super::ID;
    use crate::{filler, scenario};

    const UNIT: &str = "stand-in (1) 2/2";
    const HELD_UNIT: &str = "stand-in (2) 3/3";
    const FIELD_SPELL: &str = "stand-in (1) Field Spell";
    const BRITTLE: i32 = 3;
    const RADIANT_BRITTLE: i32 = 2;
    const COST: i32 = 1;
    const EMBIGGENED_COST: i32 = 2;

    fn board(radiant: bool, mana: i32) -> Scenario {
        let mut s = scenario(json!({
            "p1": {
                "hand": [{ "def": ID, "radiant": radiant }, HELD_UNIT],
                "field": [UNIT, UNIT],
                "backrow": [{ "def": FIELD_SPELL, "faceUp": true }],
                "library": filler(4),
                "mana": mana,
            },
            "p2": { "field": [UNIT, UNIT], "library": filler(4) },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s
    }

    fn cast(radiant: bool, embiggen: bool) -> Scenario {
        let mut s = board(radiant, EMBIGGENED_COST);
        let play = if embiggen {
            json!({ "embiggen": true })
        } else {
            json!({})
        };
        s.play(ID, play);
        s
    }

    fn brittle_of(s: &Scenario, card: &CardInstance) -> Option<i32> {
        s.stats(card).keywords.iter().find_map(|keyword| match keyword {
            Keyword::Brittle { n } => Some(*n),
            _ => None,
        })
    }

    fn units(s: &Scenario, player: PlayerId) -> Vec<CardInstance> {
        (1..=UNIT_ZONES).filter_map(|lane| s.unit(player, lane)).collect()
    }

    fn brittle_on(s: &Scenario, player: PlayerId) -> Vec<Option<i32>> {
        nonempty(units(s, player), "Units on the field")
            .iter()
            .map(|unit| brittle_of(s, unit))
            .collect()
    }

    mod base {
        use super::*;

        #[test]
        fn r385_gives_brittle_3_to_every_unit_on_the_field() {
            let s = cast(false, false);
            assert_eq!(brittle_on(&s, P1), [Some(BRITTLE); 2]);
            assert_eq!(brittle_on(&s, P2), [Some(BRITTLE); 2]);
        }

        #[test]
        fn r1175000_embiggened_it_gives_brittle_3_to_the_enemy_units() {
            let s = cast(false, true);
            assert_eq!(brittle_on(&s, P2), [Some(BRITTLE); 2]);
        }

        #[test]
        fn r1175000_embiggened_your_own_units_get_no_brittle() {
            let s = cast(false, true);
            assert_eq!(brittle_on(&s, P1), [None::<i32>; 2]);
        }

        #[test]
        fn r5684003_a_unit_in_a_hand_gets_no_brittle() {
            let s = cast(false, false);
            let held = must(
                s.hand(P1).into_iter().find(|card| card.def_id == HELD_UNIT),
                "the Unit in hand",
            );
            assert_eq!(brittle_of(&s, &held), None);
        }

        #[test]
        fn r5684003_a_backrow_card_that_is_no_unit_gets_no_brittle() {
            let s = cast(false, false);
            let spell = must(s.backrow(P1, 1), "the Field Spell");
            assert_eq!(brittle_of(&s, &spell), None);
        }

        #[test]
        fn r1175000_it_costs_1_and_2_embiggened() {
            let mut s = board(false, EMBIGGENED_COST);
            s.play(ID, json!({ "embiggen": true }));
            s.expect_mana(P1, 0);
            let mut s = board(false, COST);
            s.play(ID, json!({}));
            s.expect_mana(P1, 0);
        }

        #[test]
        fn r1175000_with_1_mana_it_cannot_be_embiggened() {
            let mut s = board(false, COST);
            s.expect_refused(|s| s.play(ID, json!({ "embiggen": true })));
            assert_eq!(brittle_on(&s, P2), [None::<i32>; 2], "nothing resolved");
            s.expect_in_zone(ID, "hand");
        }

        #[test]
        fn reads_its_brittle_param() {
            let mut s = board(false, EMBIGGENED_COST);
            set_param(s.card_mut(ID), "brittle", 5);
            s.play(ID, json!({}));
            assert_eq!(brittle_on(&s, P2), [Some(5); 2]);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r385_gives_brittle_2_to_every_unit_on_the_field() {
            let s = cast(true, false);
            assert_eq!(brittle_on(&s, P1), [Some(RADIANT_BRITTLE); 2]);
            assert_eq!(brittle_on(&s, P2), [Some(RADIANT_BRITTLE); 2]);
        }

        #[test]
        fn r1175000_embiggened_only_the_enemy_units_take_brittle_2() {
            let s = cast(true, true);
            assert_eq!(brittle_on(&s, P2), [Some(RADIANT_BRITTLE); 2]);
            assert_eq!(brittle_on(&s, P1), [None::<i32>; 2]);
        }
    }

    #[test]
    fn r5684003_an_animated_field_spell_takes_it_on_its_controllers_turn_alone() {
        const INFILTRATOR: &str = "stinkyscapeplusplus-026";
        let mut s = scenario(json!({
            "p1": { "hand": [ID, INFILTRATOR], "library": filler(4), "mana": 10 },
            "p2": { "backrow": [{ "def": INFILTRATOR, "faceUp": true }], "library": filler(4) },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s.play(INFILTRATOR, json!({ "zone": 1 }));
        s.play(ID, json!({}));
        let mine = must(s.unit(P1, 1), "p1's Infiltrator, Animated");
        assert_eq!(brittle_of(&s, &mine), Some(BRITTLE));
        let theirs = must(s.backrow(P2, 1), "p2's Infiltrator");
        assert_eq!(brittle_of(&s, &theirs), None);
    }
}
