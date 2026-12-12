//! SPEC §8.15 S++ #21 Hydrax (R62, R65, §2.4, R783002, R767000, R6510000): start of turn, `spices` Spices
//! (S #89) at (0). R6510000: since issue #6510 it costs Tribute 1 to play (§6.3, the tributes in the play
//! action, R81, R90), a 2/14 and 4/28; `script_before_6510` keeps it with no Tribute (R767000).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-021";

const SPICE: &str = "stinkyscape-089";
const SPICE_COST: i32 = 0;
/// R6510000: the Units it Tributes to be played.
const TRIBUTE: i32 = 1;

fn spice(radiant: bool) -> Effect {
    add_to_hand(json_as(
        json!({ "defId": SPICE, "costOverride": SPICE_COST, "radiant": radiant }),
    ))
}

fn hydrax(radiant: bool, tribute: Option<i32>) -> Script {
    Script {
        static_flags: tribute.map(|count| StaticFlags {
            tribute: Some(count),
            ..StaticFlags::default()
        }),
        start_of_turn: Some(hook(move |ctx| {
            let spices = param(&*ctx, "spices");
            (0..spices).map(|_| spice(radiant)).collect()
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: hydrax(false, Some(TRIBUTE)),
        radiant: hydrax(true, Some(TRIBUTE)),
    }
}

/// R767000: before #6510 it was played with no Tribute; `KEPT_SCRIPTS` folds those replays under it.
pub fn script_before_6510() -> CardScripts {
    CardScripts {
        base: hydrax(false, None),
        radiant: hydrax(true, None),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::{ID, script_before_6510};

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

    /// p1's main phase with Hydrax in hand, `field` its side's Units.
    fn in_hand(radiant: bool, field: Value) -> Scenario {
        scenario(json!({
            "seed": "hydrax-play",
            "p1": { "hand": [{ "def": ID, "radiant": radiant }], "field": field, "mana": 10, "library": filler(4) },
            "p2": { "hand": [FILLER], "library": filler(4) },
        }))
    }

    #[test]
    fn r6510000_it_is_played_by_tributing_one_of_your_units() {
        for radiant in [false, true] {
            let mut s = in_hand(radiant, json!([GROUND]));
            let ground = s.unit_at(P1, 1).id;
            s.play(ID, json!({ "tributes": [GROUND] }));
            s.expect_in_zone(ground.as_str(), "graveyard");
            s.expect_in_zone(ID, "field");
        }
    }

    #[test]
    fn r6510000_with_no_unit_to_tribute_it_cannot_be_played() {
        let mut s = in_hand(false, json!([]));
        assert!(!s.can_play(ID));
        s.expect_refused(|s| s.play(ID, json!({})));
    }

    #[test]
    fn r767000_r6510000_the_script_kept_before_6510_is_played_with_no_tribute() {
        crate::under_kept(ID, script_before_6510(), || {
            let mut s = in_hand(false, json!([]));
            s.play(ID, json!({}));
            s.expect_in_zone(ID, "field");
        });
    }

    #[test]
    fn r6510000_its_faces_are_2_14_and_4_28_flying_cant_attack() {
        for (radiant, attack, health) in [(false, 2, 14), (true, 4, 28)] {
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
    fn r62_at_the_start_of_your_turn_it_adds_three_spices_each_costing_0() {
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
    fn r62_radiant_at_the_start_of_your_turn_it_adds_three_radiant_spices_each_costing_0() {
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
    fn the_count_is_its_declared_spices() {
        let mut s = p1_turn_coming(fielded(false));
        set_param(s.card_mut(ID), "spices", 1);
        s.end_turn();
        assert_eq!(spices(&s, P1).len(), 1);
    }

    #[test]
    fn r62_nothing_at_the_start_of_the_opponents_turn() {
        let mut s = p2_turn_coming(fielded(false));
        s.end_turn();
        assert_eq!(s.state().active, P2);
        assert!(spices(&s, P1).is_empty());
        assert!(spices(&s, P2).is_empty());
    }

    #[test]
    fn held_in_hand_it_adds_nothing() {
        let mut s = p1_turn_coming(json!({ "hand": [ID, FILLER] }));
        s.end_turn();
        assert_eq!(s.state().active, P1);
        assert!(spices(&s, P1).is_empty());
    }

    #[test]
    fn it_cannot_attack() {
        for radiant in [false, true] {
            let mut s = p2_turn_coming(fielded(radiant));
            let hydrax = s.unit_at(P1, 1).id;
            let ground = s.unit_at(P2, 1).id;
            s.expect_refused(|s| s.attack(hydrax.as_str(), "hero"));
            s.expect_refused(|s| s.attack(hydrax.as_str(), ground.as_str()));
        }
    }

    #[test]
    fn r783002_flying_a_unit_without_flying_or_ranged_cannot_attack_it() {
        let mut s = p1_turn_coming(fielded(false));
        let hydrax = s.unit_at(P1, 1).id;
        let ground = s.unit_at(P2, 1).id;
        let flyer = s.unit_at(P2, 2).id;
        s.expect_refused(|s| s.attack(ground.as_str(), hydrax.as_str()));
        s.attack(flyer.as_str(), hydrax.as_str());
        s.expect_stats(hydrax.as_str(), json!({ "health": 14 - 3 }));
    }
}
