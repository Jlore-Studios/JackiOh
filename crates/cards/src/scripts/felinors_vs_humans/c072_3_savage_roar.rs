//! FvH #72.3 Savage Roar (SPEC §8.14 row 72.3; §6.1 Deft, R4587000, R1837000).
//! IA #63's `buffThisTurn` (R4587000) on each Unit its caster controls as it resolves, `attack` and Deft,
//! gone at the next turn; a Unit arriving later gets none, and the hero nothing.

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-072-3";

fn savage_roar() -> Script {
    Script {
        cry: Some(hook(|ctx| {
            let amount = param(&*ctx, "attack");
            cards_in_scope(ctx, &json_as(json!({ "side": "self" })))
                .iter()
                .map(|unit| {
                    buff_this_turn(json_as(json!({
                        "target": { "of": "instance", "instanceId": unit.id },
                        "attack": amount,
                        "keywords": [{ "kind": "Deft" }],
                    })))
                })
                .collect()
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    let base = savage_roar();
    // Same script on both faces: Radiant's +4 is its `attack`.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

// FvH #72.3 Savage Roar — SPEC §8.14 row 72.3 (R4587000).
#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const UNIT: &str = "stand-in (1) 2/2";
    const LATE: &str = "stand-in (1) 3/3";
    const FILLER: &str = "stand-in (0) Spell";

    fn board(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": {
                "hand": [{ "def": ID, "radiant": radiant }, LATE, FILLER],
                "field": [UNIT, UNIT],
                "library": filler(2),
            },
            "p2": { "hand": [FILLER], "field": [UNIT], "library": filler(2) },
        }))
    }

    fn deft(s: &Scenario, unit: &CardInstance) -> bool {
        has_keyword(&s.stats(unit).keywords, KeywordKind::Deft)
    }

    fn roared(radiant: bool, attack: i32) {
        let mut s = board(radiant);
        let units = nonempty(vec![s.unit_at(P1, 1), s.unit_at(P1, 2)], "p1's units");
        let enemy = s.unit_at(P2, 1);

        s.play(ID, json!({}));

        for unit in &units {
            s.expect_stats(unit, json!({ "attack": 2 + attack, "health": 2 }));
            assert!(deft(&s, unit), "{} has Deft", unit.id);
        }
        s.expect_stats(&enemy, json!({ "attack": 2, "health": 2 }));
        assert!(!deft(&s, &enemy));
    }

    mod base {
        use super::*;

        #[test]
        fn r4587000_your_units_have_2_attack_and_deft_this_turn() {
            roared(false, 2);
        }

        #[test]
        fn r4587000_a_unit_played_after_it_gets_none() {
            let mut s = board(false);
            s.play(ID, json!({}));
            s.play(LATE, json!({ "zone": 3 }));
            let late = s.unit_at(P1, 3);
            s.expect_stats(&late, json!({ "attack": 3, "health": 3 }));
            assert!(!deft(&s, &late));
        }

        #[test]
        fn r4587000_it_is_gone_next_turn() {
            let mut s = board(false);
            s.play(ID, json!({}));
            s.end_turn();
            s.end_turn();
            let unit = s.unit_at(P1, 1);
            s.expect_stats(&unit, json!({ "attack": 2, "health": 2 }));
            assert!(!deft(&s, &unit));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r4587000_your_units_have_4_attack_and_deft_this_turn() {
            roared(true, 4);
        }

        #[test]
        fn r4587000_a_unit_played_after_it_gets_none() {
            let mut s = board(true);
            s.play(ID, json!({}));
            s.play(LATE, json!({ "zone": 3 }));
            let late = s.unit_at(P1, 3);
            s.expect_stats(&late, json!({ "attack": 3, "health": 3 }));
            assert!(!deft(&s, &late));
        }
    }
}
