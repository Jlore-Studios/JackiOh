//! SPEC §8.15 S++ #21 Hydrax (R62, R65, §2.4): start of turn, `spices` Spices (S #89) at (0).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-021";

const SPICE: &str = "stinkyscape-089";
const SPICE_COST: i32 = 0;

fn spice(radiant: bool) -> Effect {
    add_to_hand(json_as(
        json!({ "defId": SPICE, "costOverride": SPICE_COST, "radiant": radiant }),
    ))
}

fn hydrax(radiant: bool) -> Script {
    Script {
        start_of_turn: Some(hook(move |ctx| {
            let spices = param(&*ctx, "spices");
            (0..spices).map(|_| spice(radiant)).collect()
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: hydrax(false),
        radiant: hydrax(true),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    use super::ID;
    use crate::{filler, merged, scenario};

    const FILLER: &str = "core-005";
    const SPICE: &str = "stinkyscape-089";
    const GROUND: &str = "stand-in (1) 3/3";
    const FLYER: &str = "stand-in (1) 3/3 Flying";
    const SPICES: usize = 3;

    fn p1_turn_coming(p1: Value) -> Scenario {
        scenario(json!({
            "seed": "hydrax",
            "active": "p2",
            "turn": 10,
            "p1": merged(json!({ "hand": [FILLER], "library": filler(4) }), p1),
            "p2": { "field": [GROUND, FLYER], "hand": [FILLER], "library": filler(4) },
        }))
    }

    fn p2_turn_coming(p1: Value) -> Scenario {
        scenario(json!({
            "seed": "hydrax-p1",
            "p1": merged(json!({ "hand": [FILLER], "library": filler(4) }), p1),
            "p2": { "field": [GROUND], "hand": [FILLER], "library": filler(4) },
        }))
    }

    fn fielded(radiant: bool) -> Value {
        json!({ "field": [{ "def": ID, "radiant": radiant }] })
    }

    fn spices(s: &Scenario, player: PlayerId) -> Vec<CardInstance> {
        s.hand(player)
            .into_iter()
            .filter(|card| card.def_id == SPICE)
            .collect()
    }

    #[test]
    fn b42_its_faces_are_3_17_and_6_34_flying_cant_attack() {
        for (radiant, attack, health) in [(false, 3, 17), (true, 6, 34)] {
            let mut s = p2_turn_coming(fielded(radiant));
            let hydrax = s.unit_at(P1, 1).id;
            s.expect_stats(hydrax.as_str(), json!({ "attack": attack, "health": health }));
            let keywords = s.stats(hydrax.as_str()).keywords;
            assert!(has_keyword(&keywords, KeywordKind::Flying), "radiant {radiant}");
            assert!(
                has_keyword(&keywords, KeywordKind::CantAttack),
                "radiant {radiant}"
            );
        }
    }

    #[test]
    fn b42_at_the_start_of_your_turn_it_adds_three_spices_each_costing_0() {
        let mut s = p1_turn_coming(fielded(false));
        s.end_turn();
        assert_eq!(s.state().active, P1);
        let added = spices(&s, P1);
        assert_eq!(added.len(), SPICES);
        for spice in &added {
            assert!(!spice.radiant, "the base face adds base Spices");
            assert_eq!(play_cost(s.state(), spice), 0);
        }
    }

    #[test]
    fn b42_radiant_at_the_start_of_your_turn_it_adds_three_radiant_spices_each_costing_0() {
        let mut s = p1_turn_coming(fielded(true));
        s.end_turn();
        let added = spices(&s, P1);
        assert_eq!(added.len(), SPICES);
        for spice in &added {
            assert!(spice.radiant);
            assert_eq!(play_cost(s.state(), spice), 0);
        }
    }

    #[test]
    fn b42_the_count_is_its_declared_spices() {
        let mut s = p1_turn_coming(fielded(false));
        set_param(s.card_mut(ID), "spices", 1);
        s.end_turn();
        assert_eq!(spices(&s, P1).len(), 1);
    }

    #[test]
    fn b42_nothing_at_the_start_of_the_opponents_turn() {
        let mut s = p2_turn_coming(fielded(false));
        s.end_turn();
        assert_eq!(s.state().active, P2);
        assert!(spices(&s, P1).is_empty());
        assert!(spices(&s, P2).is_empty());
    }

    #[test]
    fn b42_held_in_hand_it_adds_nothing() {
        let mut s = p1_turn_coming(json!({ "hand": [ID, FILLER] }));
        s.end_turn();
        assert_eq!(s.state().active, P1);
        assert!(spices(&s, P1).is_empty());
    }

    #[test]
    fn b42_it_cannot_attack() {
        for radiant in [false, true] {
            let mut s = p2_turn_coming(fielded(radiant));
            let hydrax = s.unit_at(P1, 1).id;
            let ground = s.unit_at(P2, 1).id;
            s.expect_refused(|s| s.attack(hydrax.as_str(), "hero"));
            s.expect_refused(|s| s.attack(hydrax.as_str(), ground.as_str()));
        }
    }

    #[test]
    fn b42_flying_a_unit_without_flying_or_ranged_cannot_attack_it() {
        let mut s = p1_turn_coming(fielded(false));
        let hydrax = s.unit_at(P1, 1).id;
        let ground = s.unit_at(P2, 1).id;
        let flyer = s.unit_at(P2, 2).id;
        s.expect_refused(|s| s.attack(ground.as_str(), hydrax.as_str()));
        s.attack(flyer.as_str(), hydrax.as_str());
        s.expect_stats(hydrax.as_str(), json!({ "health": 14 }));
    }
}
