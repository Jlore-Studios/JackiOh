//! SPEC §8.19 VG+ #3 Skye (R9663000, R5865208, R5236001). Its Alt-Attack, in place of an attack, gives it
//! Evasive and Ranged for good; its 1 Durability pays for one. Both faces share the script.

use jackioh_engine::effects::{GrantKeywordsArgs, grant_keywords};
use jackioh_engine::prelude::*;

pub const ID: &str = "vaingloriousplus-003";

fn skye() -> Script {
    Script {
        activations: vec![ActivationDecl {
            id: "barrage".to_string(),
            label: "Alt-Attack: Gain Evasive and Ranged".to_string(),
            uses: ActivationUses::Count(1),
            cost: Some(ActivationCost {
                attack: Some(true),
                ..ActivationCost::default()
            }),
            targets: vec![],
            modes: vec![],
            can_activate: None,
            has: None,
            run: hook(|_ctx| {
                vec![grant_keywords(GrantKeywordsArgs {
                    target: TargetSpec::SelfCard,
                    keywords: vec![Keyword::Evasive, Keyword::Ranged],
                })]
            }),
        }],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: skye(),
        radiant: skye(),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const WALL: &str = "stand-in (1) 1/30";

    fn board(radiant: bool, row: &str) -> Scenario {
        let mut s = scenario(json!({
            "p1": {
                "field": [{ "def": ID, "radiant": radiant, "position": "ATK", "lane": 2, "row": row }],
                "hand": [FILLER],
                "library": filler(6),
            },
            "p2": { "field": [WALL], "hand": [FILLER], "library": filler(6) },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s
    }

    fn holds(s: &Scenario) -> [bool; 2] {
        let held = s.stats(ID).keywords;
        [KeywordKind::Evasive, KeywordKind::Ranged].map(|kind| has_keyword(&held, kind))
    }

    fn gains_both_in_place_of_an_attack(radiant: bool, attack: i32) {
        let mut s = board(radiant, "units");
        assert_eq!(holds(&s), [false, false]);
        s.activate(ID, json!({}));
        assert_eq!(holds(&s), [true, true]);
        assert!(s.attacks_of(ID).is_empty(), "it spent its attack");
        s.end_turn();
        s.end_turn();
        assert_eq!(holds(&s), [true, true], "kept for good");
        assert!(s.activations_of(ID).is_empty(), "R5236001: no Durability left");
        let wall = s.unit_at(P2, 1).id;
        s.attack(ID, wall.as_str());
        assert_eq!(s.card(wall.as_str()).damage, attack);
        assert_eq!(s.card(ID).damage, 0, "Ranged takes no strike back");
    }

    #[test]
    fn base_it_gains_evasive_and_ranged_in_place_of_an_attack() {
        gains_both_in_place_of_an_attack(false, 7);
    }

    #[test]
    fn radiant_it_gains_evasive_and_ranged_in_place_of_an_attack() {
        gains_both_in_place_of_an_attack(true, 14);
    }

    #[test]
    fn r5865208_after_an_attack_it_is_refused() {
        let mut s = board(false, "units");
        s.attack(ID, "hero");
        assert!(s.activations_of(ID).is_empty());
    }
}
