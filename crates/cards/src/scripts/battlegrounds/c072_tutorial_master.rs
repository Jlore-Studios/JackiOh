//! SPEC §8.18 BG #72 Tutorial Master (R9249052, R9249053, R9965000, §4.2).
//! TG #38 that teaches by taking blows: an attack declared at it, whoever's.

use jackioh_engine::prelude::*;

use crate::battlegrounds_lasting::{Kin, for_good};

pub const ID: &str = "battlegrounds-072";

fn on_an_attack() -> TriggerDef {
    TriggerDef::new("tutorial-master", &[GameEventType::AttackDeclared], |ctx, event| {
        let at_me = matches!(event, GameEvent::AttackDeclared { target_id, .. }
            if ctx.self_.as_ref().is_some_and(|me| me.id == *target_id));
        if !at_me {
            return Vec::new();
        }
        for_good(ctx, Kin::Human, 0, param(&*ctx, "health"))
    })
}

pub fn script() -> CardScripts {
    let base = Script {
        triggers: vec![on_an_attack()],
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::battlegrounds_lasting::stage::*;
    use crate::testing::*;

    /// What p1 has gained after two attacks on it, or on the Unit beside it, and keeps.
    fn attacked(radiant: bool, at: i32) -> (Vec<(i32, i32)>, (i32, i32)) {
        let foe = "stand-in (1) 1/90";
        let mine = json!([card_spec(ID, radiant), "stand-in (1) 0/40 Taunt", HUMAN]);
        let mut s = fight(mine, json!([foe, foe]));
        strike(&mut s, P2, 1, at);
        strike(&mut s, P2, 2, at);
        (gained(&s), kept(&s, "Human"))
    }

    #[test]
    fn base_each_attack_on_it_gives_your_humans_1_health_for_good() {
        assert_eq!(attacked(false, 1), (vec![(0, 2), (0, 0), (0, 2)], (0, 2)));
    }

    #[test]
    fn radiant_gives_them_2() {
        assert_eq!(attacked(true, 1), (vec![(0, 4), (0, 0), (0, 4)], (0, 4)));
    }

    #[test]
    fn an_attack_on_another_gives_nothing() {
        assert_eq!(attacked(false, 2), (vec![(0, 0); 3], (0, 0)));
    }
}
