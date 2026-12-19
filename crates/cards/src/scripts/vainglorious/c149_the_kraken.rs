//! SPEC §8.16 VG #149 The Kraken (R5865100, R7770000, R7770001, §10.5).
//! Tribute 2 (`StaticFlags.tribute`, §10.5). Its End of turn runs at both players' turn ends (R7770001): one
//! `attack_down_lane` (R7770000), past its own Can't attack and Taunt.

use jackioh_engine::effects::{AttackDownLaneArgs, attack_down_lane};
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-149";

/// "Tribute 2".
const TRIBUTES: i32 = 2;

pub fn script() -> CardScripts {
    let base = Script {
        static_flags: Some(StaticFlags {
            tribute: Some(TRIBUTES),
            end_of_each_turn: Some(true),
            ..StaticFlags::default()
        }),
        end_of_turn: Some(hook(|_ctx| {
            vec![attack_down_lane(AttackDownLaneArgs {
                attacker: TargetSpec::SelfCard,
            })]
        })),
        ..Script::default()
    };
    // The Radiant face differs in stats alone.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const TAUNT: &str = "stand-in (1) 1/9 Taunt";
    const WALL: &str = "stand-in (1) 0/40";

    fn deep(radiant: bool, theirs: Value) -> Scenario {
        scenario(json!({
            "seed": "kraken",
            "p1": {
                "hand": [FILLER],
                "field": [{ "def": ID, "radiant": radiant, "lane": 2 }],
                "library": crate::filler(4),
            },
            "p2": { "hand": [FILLER], "field": theirs, "library": crate::filler(4), "health": 30 },
        }))
    }

    fn hits_the_unit_across_at_each_turn_end(radiant: bool, attack: i32) {
        let mut s = deep(radiant, json!([{ "def": WALL, "lane": 2 }, { "def": TAUNT, "lane": 1 }]));
        s.end_turn();
        assert_eq!(s.unit_at(P2, 2).damage, attack, "the Unit across, not the Taunt");
        s.end_turn();
        assert_eq!(s.unit_at(P2, 2).damage, attack * 2, "and again at the opponent's turn end");
        s.expect_health(P2, 30);
    }

    #[test]
    fn r7770001_base_attacks_down_its_lane_at_both_turn_ends() {
        hits_the_unit_across_at_each_turn_end(false, 6);
    }

    #[test]
    fn r7770001_radiant_attacks_down_its_lane_at_both_turn_ends() {
        hits_the_unit_across_at_each_turn_end(true, 12);
    }

    #[test]
    fn r7770000_with_its_lane_empty_it_hits_the_hero_past_a_taunt() {
        let mut s = deep(false, json!([{ "def": TAUNT, "lane": 1 }]));
        s.end_turn();
        s.expect_health(P2, 24);
    }

    const FIELD_SPELL: &str = "stand-in (2) Field Spell";

    /// No Unit in its lane but a Field Spell behind it: the hit goes to the backrow card, not the hero.
    fn an_empty_unit_zone_sends_its_hit_to_the_backrow(radiant: bool) {
        let mut s = scenario(json!({
            "seed": "kraken",
            "p1": {
                "hand": [FILLER],
                "field": [{ "def": ID, "radiant": radiant, "lane": 2 }],
                "library": crate::filler(4),
            },
            "p2": {
                "hand": [FILLER],
                "field": [{ "def": TAUNT, "lane": 1 }],
                "backrow": [{ "def": FIELD_SPELL, "lane": 2, "faceUp": true }],
                "library": crate::filler(4),
                "health": 30,
            },
        }));
        let spell = s.backrow(P2, 2).expect("setup: a Field Spell in lane 2");
        s.end_turn();
        s.expect_in_zone(spell.id.as_str(), "graveyard");
        assert!(s.backrow(P2, 2).is_none(), "the backrow card took the hit");
        assert_eq!(s.unit_at(P2, 1).damage, 0, "the Taunt is passed over");
        s.expect_health(P2, 30);
    }

    #[test]
    fn r7770000_base_an_empty_unit_zone_sends_its_hit_to_the_backrow() {
        an_empty_unit_zone_sends_its_hit_to_the_backrow(false);
    }

    #[test]
    fn r7770000_radiant_an_empty_unit_zone_sends_its_hit_to_the_backrow() {
        an_empty_unit_zone_sends_its_hit_to_the_backrow(true);
    }

    #[test]
    fn r7770000_radiant_with_its_lane_empty_it_hits_the_hero_past_a_taunt() {
        let mut s = deep(true, json!([{ "def": TAUNT, "lane": 1 }]));
        s.end_turn();
        s.expect_health(P2, 18);
    }

    #[test]
    fn radiant_cannot_attack_and_costs_two_tributes() {
        let s = deep(true, json!([]));
        assert!(s.attacks_of(ID).is_empty());
        let s = scenario(json!({
            "p1": {
                "hand": [{ "def": ID, "radiant": true }, FILLER],
                "field": [VANILLA],
                "library": crate::filler(3),
                "mana": 10,
            },
            "p2": { "hand": [FILLER], "library": crate::filler(3) },
        }));
        assert!(!s.can_play(ID), "one Unit is too few to Tribute");
        let s = scenario(json!({
            "p1": {
                "hand": [{ "def": ID, "radiant": true }, FILLER],
                "field": [VANILLA, VANILLA],
                "library": crate::filler(3),
                "mana": 10,
            },
            "p2": { "hand": [FILLER], "library": crate::filler(3) },
        }));
        assert!(s.can_play(ID), "two Units pay the Tribute");
    }

    #[test]
    fn it_cannot_attack_and_costs_two_tributes() {
        let s = deep(false, json!([]));
        assert!(s.attacks_of(ID).is_empty());
        let s = scenario(json!({
            "p1": { "hand": [ID, FILLER], "field": [VANILLA], "library": crate::filler(3), "mana": 10 },
            "p2": { "hand": [FILLER], "library": crate::filler(3) },
        }));
        assert!(!s.can_play(ID), "one Unit is too few to Tribute");
    }
}
