//! SPEC §8.16 VG #91.4 Mousetrap (R5865453, R1174000; §3.1).
//! Coronation's assistant for #69 Yates, whose Mighty opens once a card whose name holds M, O, U, S and E is
//! played: its own name does. One declared enemy Unit is Frozen (R1174000); Radiant also the Units beside it
//! (§3.1, lanes N−1 and N+1, read before the first Freeze). Then a draw.

use jackioh_engine::effects::targets::{BoardScope, adjacent_to_aimed};
use jackioh_engine::effects::{draw, freeze};
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-091-4";

fn face(radiant: bool) -> Script {
    Script {
        targets: vec![TargetDecl::target(1, 1, json!({ "side": "enemy", "of": ["unit"] }))],
        cry: Some(hook(move |ctx| {
            let beside: Vec<CardInstance> = if radiant {
                adjacent_to_aimed(ctx, &TargetSpec::Chosen { index: None }, &BoardScope::default(), TargetAim::Harm)
            } else {
                Vec::new()
            };
            let mut effects = vec![freeze(json_as(json!({ "target": { "of": "chosen" } })))];
            effects.extend(beside.iter().map(|card| {
                freeze(json_as(json!({ "target": { "of": "instance", "instanceId": card.id } })))
            }));
            effects.push(draw(json_as(json!({ "count": 1 }))));
            effects
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false),
        radiant: face(true),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    const BODY: &str = "stand-in (1) 4/4";

    fn trap(radiant: bool) -> (Scenario, Vec<String>) {
        let mut s = scenario(json!({
            "p1": { "hand": [{ "def": super::ID, "radiant": radiant }, FILLER], "library": filler(4) },
            "p2": { "hand": [FILLER], "field": [BODY, BODY, BODY, BODY], "library": filler(4) },
        }));
        let ids: Vec<String> = (1..=4).map(|lane| s.unit_at(P2, lane).id).collect();
        s.play(super::ID, json!({ "targets": [{ "pick": "instance", "instanceId": ids[1] }] }));
        (s, ids)
    }

    fn frozen(s: &Scenario, ids: &[String]) -> Vec<bool> {
        ids.iter().map(|id| s.card(id).frozen.is_some()).collect()
    }

    #[test]
    fn r5865453_its_name_holds_m_o_u_s_and_e() {
        let name = crate::card_def(super::ID).name.to_lowercase();
        assert!("mouse".chars().all(|letter| name.contains(letter)), "{name}");
    }

    mod base {
        use super::*;

        #[test]
        fn r5865453_freezes_the_enemy_unit_and_draws_a_card() {
            let (s, ids) = trap(false);
            assert_eq!(frozen(&s, &ids), [false, true, false, false]);
            assert_eq!(s.hand(P1).len(), 2);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r5865453_also_freezes_the_units_beside_it() {
            let (s, ids) = trap(true);
            assert_eq!(frozen(&s, &ids), [true, true, true, false]);
            assert_eq!(s.hand(P1).len(), 2);
        }
    }
}
