//! SPEC §8.16 VG #4.2 Jungle Mobile Loser (R5865100, R7780002, R53, R1183003).
//! Can't attack is printed, so its controller never declares an attack with it. At the end of its controller's turn
//! it makes one forced attack (R53, which Can't attack does not stop) on "the Pareto Optimal enemy": the enemy Unit
//! or hero it may attack whose attack, tried on its controller's concealed copy, the autopilot's scorer ranks best
//! (`forced_attack_best`, R7780002). With none it may attack, nothing happens.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-004-2";

pub fn script() -> CardScripts {
    let base = Script {
        end_of_turn: Some(hook(|_ctx| {
            vec![forced_attack_best(ForcedAttackBestArgs {
                attacker: TargetSpec::SelfCard,
                among: None,
            })]
        })),
        ..Script::default()
    };
    // The Radiant face adds Pierce and doubles the stats: catalog data only.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    /// No text; a 2/1 it kills, a 1/9 it does not.
    const SMALL: &str = "stand-in (1) 2/1";
    const WALL: &str = "stand-in (1) 1/9";

    fn seated(radiant_face: bool, theirs: Value) -> Scenario {
        crate::register_all();
        scenario(json!({
            "p1": { "field": [{ "def": ID, "radiant": radiant_face, "position": "ATK", "lane": 3 }],
                    "hand": [FILLER], "library": filler(4) },
            "p2": { "field": theirs, "hand": [FILLER], "library": filler(4) },
        }))
    }

    fn attacked(s: &Scenario) -> Vec<String> {
        collect_events!(s.events(), GameEvent::AttackDeclared { target_id, .. } => target_id.clone())
    }

    #[test]
    fn r53_its_controller_may_not_declare_an_attack_with_it() {
        let s = seated(false, json!([{ "def": SMALL, "lane": 1 }]));
        let me = unit_or_blank(&s, P1, 3);
        assert!(!s.offered(P1).iter().any(|action| matches!(action, ActionBody::Attack { attacker_id, .. } if *attacker_id == me)));
    }

    #[test]
    fn r7780002_at_the_end_of_turn_it_attacks_the_enemy_whose_attack_ranks_best() {
        for radiant_face in [false, true] {
            // Poisonous kills either Unit, so a clear-less trade ranks by balance: the 1/9 Wall is worth more.
            let mut s = seated(radiant_face, json!([{ "def": SMALL, "lane": 1 }, { "def": WALL, "lane": 2 }]));
            let wall = unit_or_blank(&s, P2, 2);
            s.end_turn();
            assert_eq!(attacked(&s), vec![wall.clone()], "radiant {radiant_face}");
            assert!(s.unit(P2, 2).is_none(), "Poisonous killed the Wall");
        }
    }

    #[test]
    fn r7780002_a_lone_enemy_unit_it_clears_outranks_the_hero() {
        let mut s = seated(false, json!([{ "def": SMALL, "lane": 1 }]));
        let small = unit_or_blank(&s, P2, 1);
        s.end_turn();
        assert_eq!(attacked(&s), vec![small]);
    }

    #[test]
    fn r7780002_with_no_enemy_unit_it_attacks_the_hero() {
        let mut s = seated(false, json!([]));
        let before = s.state().players[P2].hero.health;
        s.end_turn();
        assert_eq!(s.state().players[P2].hero.health, before - 1);
    }
}
