//! SPEC §8.12 S+ #66 Plastanium Wall (R1420, R3535000, R3555001).
//! The Walls' shared embiggened text plus S+ #13's end of turn (R62): `grant_keyword` Divine Shield on
//! itself, which restores a spent shield and does nothing to a standing one (§6.1).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-066";

fn plastanium_wall(text: Script) -> Script {
    Script {
        end_of_turn: Some(hook(|_ctx| {
            vec![grant_keyword(json_as(json!({
                "target": { "of": "self" },
                "keyword": { "kind": "Divine Shield" },
            })))]
        })),
        ..text
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: plastanium_wall(super::c065_thorium_wall::embiggened_wall()),
        radiant: plastanium_wall(super::c065_thorium_wall::embiggened_wall()),
    }
}

/// R767000: replays through v0.6.5c, whose Walls' bonus a set or a Buff multiplied (#3935).
pub fn script_v0_6_5c() -> CardScripts {
    CardScripts {
        base: plastanium_wall(super::c065_thorium_wall::embiggened_wall_v0_6_5c()),
        radiant: plastanium_wall(super::c065_thorium_wall::embiggened_wall_v0_6_5c()),
    }
}

// S+ #66 Plastanium Wall — SPEC §8.12 row S+ 66 (R62, R3555001, R3935000).
#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_engine::testkit::*;

    use crate::{next_turn_of, weapon_board};

    const P1: PlayerId = PlayerId::P1;
    const P2: PlayerId = PlayerId::P2;

    const TOUGH: &str = "stand-in (1) 2/30";

    fn shielded(s: &Scenario, id: &str) -> bool {
        s.stats(id).keywords.iter().any(|keyword| keyword.kind() == KeywordKind::DivineShield)
    }

    fn standing(radiant: bool, seed: &str) -> Scenario {
        weapon_board(
            seed,
            json!({ "field": [{ "def": ID, "radiant": radiant }] }),
            json!({ "field": [TOUGH] }),
        )
    }

    #[test]
    fn r3935000_a_set_stands_at_the_stats_it_sets() {
        super::super::c065_thorium_wall::fixture::assert_a_set_stands_at_its_stats(ID);
    }

    #[test]
    fn r3935000_a_buff_counts_once() {
        super::super::c065_thorium_wall::fixture::assert_a_buff_counts_once(ID, [4, 8]);
    }

    mod base {
        use super::*;

        #[test]
        fn r62_it_gains_divine_shield_at_its_end_of_turn() {
            let mut s = standing(false, "s66-base");
            assert!(!shielded(&s, ID));
            s.end_turn();
            assert!(shielded(&s, ID));
        }

        #[test]
        fn r62_it_regains_a_spent_shield() {
            let mut s = standing(false, "s66-regain");
            s.end_turn();
            assert!(shielded(&s, ID));
            // P2's turn: their unit hits the wall and spends the shield.
            let attacker = s.unit_at(P2, 1).id;
            s.attack(attacker.as_str(), ID);
            assert!(!shielded(&s, ID), "the hit spent the shield");
            next_turn_of(&mut s, P1);
            s.end_turn();
            assert!(shielded(&s, ID), "the end of turn gave it back");
        }

        #[test]
        fn r3555001_embiggened_it_is_giga_at_0_16() {
            let mut s = weapon_board(
                "s66-embiggened",
                json!({ "hand": [ID], "mana": 10 }),
                json!({}),
            );
            s.play(ID, json!({ "zone": 1, "embiggen": true }));
            assert_eq!(s.card(ID).giga, Some(true));
            s.expect_stats(ID, json!({ "attack": 0, "maxHealth": 16 }));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r62_it_gains_divine_shield_at_its_end_of_turn() {
            let mut s = standing(true, "s66-radiant");
            assert!(!shielded(&s, ID));
            s.end_turn();
            assert!(shielded(&s, ID));
        }

        #[test]
        fn r3555001_embiggened_it_is_giga_at_0_32() {
            let mut s = weapon_board(
                "s66-radiant-embiggened",
                json!({ "hand": [{ "def": ID, "radiant": true }], "mana": 10 }),
                json!({}),
            );
            s.play(ID, json!({ "zone": 1, "embiggen": true }));
            assert_eq!(s.card(ID).giga, Some(true));
            s.expect_stats(ID, json!({ "attack": 0, "maxHealth": 32 }));
            assert_eq!(s.stats(ID).armor, 2);
        }
    }
}
