//! SPEC §8.18 BG #48 Sheepish (R9249052, R9249053, R9254007, R23).
//! It answers the declaration, and the attack goes on as the Unit it was. An Immutable Unit stays itself.

use jackioh_engine::prelude::*;

use crate::battlegrounds_traps::enemy_attacks;

pub const ID: &str = "battlegrounds-048";

const SHEEP_TOKEN: &str = "core-t-sheep";

fn sheepish() -> TriggerDef {
    TriggerDef::new("sheepish", &[GameEventType::AttackDeclared], |_ctx, _event| {
        vec![attacker_becomes(SHEEP_TOKEN)]
    })
    .with_when(enemy_attacks)
}

pub fn script() -> CardScripts {
    let base = Script {
        triggers: vec![sheepish()],
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::battlegrounds_traps::stage::*;
    use crate::testing::*;

    fn attacked(radiant: bool, attacker: &str, mine: &str) -> (Scenario, Vec<(String, i32, i32)>) {
        let mut s = staged(ID, radiant, &[mine], &[attacker]);
        strike(&mut s, 1, 1);
        assert_eq!(springs(&s), 1);
        let left = board(&s, P2);
        (s, left)
    }

    fn a_sheep_after_the_blow(radiant: bool) {
        let (s, left) = attacked(radiant, "stand-in (3) 7/9", WALL);
        let sheep = card_def("core-t-sheep").base;
        let printed = (sheep.attack.expect("one"), sheep.health.expect("one"));
        assert_eq!(left, [("core-t-sheep".to_string(), printed.0, printed.1)]);
        assert_eq!(stats(&s, P1), [(0, 33)], "it struck with its own Attack");
    }

    #[test]
    fn r9254007_base_the_attacker_becomes_a_sheep_after_the_attack() {
        a_sheep_after_the_blow(false);
    }

    #[test]
    fn radiant_does_the_same() {
        a_sheep_after_the_blow(true);
    }

    #[test]
    fn an_attacker_that_falls_leaves_no_sheep() {
        let (_, left) = attacked(false, "stand-in (1) 1/1", "stand-in (1) 3/9");
        assert!(left.is_empty());
    }
}
