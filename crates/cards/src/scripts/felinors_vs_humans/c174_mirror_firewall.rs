//! SPEC §8.14 FvH #174 Plagiarized: Mirror Firewall, a frozen copy of IA #156 (R2195003, R4577000, FV4;
//! §8.13, R5235001, R5237013, R6216000).
//! A copy, not a re-export, so later IA patches do not move it.
//! `afterAttacked` (MD-C26, R1026) deals the damage this took in that combat (R4591003) to the attacker, once
//! per combat, when the attacker still stands after the closing check and something landed; 1x, 2x Radiant.
//! It runs even when this Unit died, on the snapshot it fought with (R89).

use jackioh_engine::effects::damage;
use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-174";

/// Radiant returns twice the damage (R275: doubled stats are no Radiant line for a Unit with text).
const BASE_MULTIPLE: i32 = 1;
const RADIANT_MULTIPLE: i32 = 2;

fn mirror(multiple: i32) -> Script {
    Script {
        after_attacked: Some(hook(move |ctx| {
            let multiple = param_or(&*ctx, "multiple", multiple);
            let Some(facts) = after_attacked_of(&*ctx) else {
                return vec![];
            };
            if !facts.attacker_survived || facts.damage_taken <= 0 {
                return vec![];
            }
            vec![damage(json_as(json!({
                "to": { "of": "instance", "instanceId": facts.attacker_id },
                "amount": facts.damage_taken * multiple,
            })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: mirror(BASE_MULTIPLE),
        radiant: mirror(RADIANT_MULTIPLE),
    }
}

// IA #156's tests (MD-C26, R89, R1026, R4591003), on this card.
#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const ATTACKER: &str = "stand-in (3) 3/10";
    const KILLER: &str = "stand-in (3) 10/3";

    fn board(radiant: bool, attacker: &str) -> Scenario {
        scenario(json!({
            "seed": "mirror-firewall",
            "p1": { "hand": [card_spec(ID, radiant)], "library": crate::filler(3), "mana": 8 },
            "p2": { "field": [attacker], "library": crate::filler(3) },
        }))
    }

    mod base {
        use super::*;

        #[test]
        fn r4591003_it_returns_the_damage_it_took() {
            let mut s = board(false, ATTACKER);
            s.play(ID, json!({ "zone": 1 }));
            s.expect_stats(s.unit_at(P1, 1), json!({ "attack": 2, "health": 6 }));
            s.end_turn();
            let attacker = s.unit_at(P2, 1);
            let mirror = s.unit_at(P1, 1);
            s.attack(&attacker, &mirror);
            // 3 lands on the 2/6 (R6216000); the strike-back 2 and the returned 3: 10 - 2 - 3.
            s.expect_stats(s.unit_at(P2, 1), json!({ "attack": 3, "health": 5 }));
            s.expect_stats(s.unit_at(P1, 1), json!({ "attack": 2, "health": 3 }));
        }

        #[test]
        fn r4591003_it_strikes_back_even_as_it_dies() {
            let mut s = board(false, KILLER);
            s.play(ID, json!({ "zone": 1 }));
            s.end_turn();
            let attacker = s.unit_at(P2, 1);
            let mirror = s.unit_at(P1, 1);
            s.attack(&attacker, &mirror);
            // 10 lands, killing the 2/6; the strike-back 2 and the returned 10 kill the 10/3 too.
            s.expect_in_zone(&mirror, "graveyard");
            s.expect_in_zone(&attacker, "graveyard");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn it_returns_twice_the_damage_it_took() {
            let mut s = board(true, ATTACKER);
            s.play(ID, json!({ "zone": 1 }));
            s.expect_stats(s.unit_at(P1, 1), json!({ "attack": 4, "health": 12 }));
            s.end_turn();
            let attacker = s.unit_at(P2, 1);
            let mirror = s.unit_at(P1, 1);
            s.attack(&attacker, &mirror);
            // 3 lands on the 4/12; the strike-back 4 and twice 3: 10 - 4 - 6.
            s.expect_in_zone(&attacker, "graveyard");
            s.expect_stats(s.unit_at(P1, 1), json!({ "attack": 4, "health": 9 }));
        }
    }
}
