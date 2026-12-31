//! SPEC §8.20 JJ #35 Midnight Raid.
//! Its caster gains only what the enemy had to lose (§19.4).

use jackioh_engine::prelude::*;

pub const ID: &str = "jlorejlards-035";

pub fn script() -> CardScripts {
    let base = Script {
        cry: Some(hook(|ctx| vec![steal_valor(StealValorArgs { amount: param(&*ctx, "valor") })])),
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    /// Both players' Valor once this is cast, from 5 and `enemy`.
    fn valor_after(radiant: bool, enemy: i32) -> (i32, i32) {
        let mut s = scenario(json!({ "p1": { "hand": [{ "def": ID, "radiant": radiant }] } }));
        s.jlards().set_valor(PlayerId::P1, 5, 0).set_valor(PlayerId::P2, enemy, 0);
        s.play(ID, json!({}));
        let valor = |seat| jackioh_engine::jlards::valor_of(s.state(), seat);
        (valor(PlayerId::P1), valor(PlayerId::P2))
    }

    #[test]
    fn base_steals_three() {
        assert_eq!(valor_after(false, 9), (8, 6));
    }

    #[test]
    fn radiant_steals_six() {
        assert_eq!(valor_after(true, 9), (11, 3));
    }

    #[test]
    fn it_steals_no_more_than_there_is() {
        assert_eq!(valor_after(true, 2), (7, 0));
    }
}
