//! SPEC §8.13 IA #157 Containment Field (R4577000).
//! Each chosen enemy Unit (R81, aimed to harm) is Contained (R4591001): neither attack nor be
//! attacked, declared and forced alike, until the caster's next turn begins or it leaves the field.
//! R7785000: the Radiant face takes exactly two picks, the one Unit standing when only one is (R90), as IA #122's.

use jackioh_engine::effects::contain_until_next_turn;
use jackioh_engine::prelude::*;

pub const ID: &str = "infiniteassault-157";

fn containment(targets: i32) -> Script {
    Script {
        targets: vec![TargetDecl {
            aim: Some(TargetAim::Harm),
            ..TargetDecl::target(targets, targets, json!({ "side": "enemy", "of": ["unit"] }))
        }],
        cry: Some(hook(move |_ctx| {
            (0..targets)
                .map(|index| {
                    contain_until_next_turn(json_as(json!({
                        "target": { "of": "chosen", "index": index },
                    })))
                })
                .collect()
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: containment(1),
        radiant: containment(2),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const UNIT: &str = "stand-in (1) 2/2";

    fn board(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": {
                "hand": [card_spec(ID, radiant)],
                "field": [UNIT, UNIT],
                "library": crate::filler(3),
                "mana": 8,
            },
            "p2": { "field": [UNIT, UNIT], "library": crate::filler(3) },
        }))
    }

    /// Whether p1, whose turn it is, may attack the Unit `id`.
    fn attackable(s: &Scenario, id: &str) -> bool {
        legal_actions(s.state(), P1).iter().any(|action| {
            matches!(action, ActionBody::Attack { target_id, .. } if target_id == id)
        })
    }

    fn offers_attack(s: &Scenario, id: &str) -> bool {
        let unit = s.card(id).clone();
        legal_actions(s.state(), unit.controller).iter().any(|action| {
            matches!(action, ActionBody::Attack { attacker_id, .. } if *attacker_id == unit.id)
        })
    }

    mod base {
        use super::*;

        #[test]
        fn r4591001_a_contained_unit_neither_attacks_nor_is_attacked_until_your_next_turn() {
            let mut s = board(false);
            let target = s.unit_at(P2, 1);
            s.play(ID, pick::targets(pick::instance(&target)));
            let held = s.unit_at(P2, 1).id.clone();
            assert!(!offers_attack(&s, &held));
            let mine = s.unit_at(P1, 1);
            let theirs = s.unit_at(P2, 1);
            s.expect_refused(|s| s.attack(&mine, &theirs));
            s.end_turn();
            assert!(!offers_attack(&s, &held), "still contained on the intervening turn");
            s.end_turn();
            assert!(attackable(&s, &held), "containment ends as your next turn begins");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r7785000_two_enemy_units_standing_take_two_picks_not_one() {
            let mut s = board(true);
            let first = s.unit_at(P2, 1);
            s.expect_refused(|s| s.play(ID, pick::targets(pick::instance(&first))));
        }

        #[test]
        fn r7785000_with_one_enemy_unit_standing_it_is_contained() {
            let mut s = scenario(json!({
                "p1": { "hand": [card_spec(ID, true)], "field": [UNIT], "library": crate::filler(3), "mana": 8 },
                "p2": { "field": [UNIT], "library": crate::filler(3) },
            }));
            let only = s.unit_at(P2, 1);
            s.play(ID, pick::targets(pick::instance(&only)));
            let held = s.unit_at(P2, 1).id.clone();
            assert!(!attackable(&s, &held), "the lone Unit is Contained on the caster's turn");
            s.end_turn();
            assert!(!offers_attack(&s, &held), "still contained on the intervening turn");
            s.end_turn();
            assert!(attackable(&s, &held), "containment ends as your next turn begins");
        }

        #[test]
        fn two_enemy_units_are_contained() {
            let mut s = board(true);
            let first = s.unit_at(P2, 1);
            let second = s.unit_at(P2, 2);
            s.play(
                ID,
                json!({ "targets": [
                    { "pick": "instance", "instanceId": first.id },
                    { "pick": "instance", "instanceId": second.id },
                ] }),
            );
            let one = s.unit_at(P2, 1).id.clone();
            let two = s.unit_at(P2, 2).id.clone();
            assert!(!offers_attack(&s, &one));
            assert!(!offers_attack(&s, &two));
            s.end_turn();
            assert!(!offers_attack(&s, &one), "still contained on the intervening turn");
            assert!(!offers_attack(&s, &two), "still contained on the intervening turn");
            s.end_turn();
            assert!(attackable(&s, &one), "containment ends as your next turn begins");
            assert!(attackable(&s, &two), "containment ends as your next turn begins");
        }
    }
}
