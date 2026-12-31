//! SPEC §8.20 JJ #34 Tilted Towers.
//! Reborn (§6.1) builds it back once, and the second fall pays again.

use jackioh_engine::prelude::*;

pub const ID: &str = "jlorejlards-034";

pub fn script() -> CardScripts {
    let base = Script {
        death: Some(hook(|ctx| {
            let amount = param(&*ctx, "valor");
            vec![gain_valor(JlardsAmountArgs { amount, player: None })]
        })),
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const KILL: &str = "core-016"; // Hit Job: the removal

    /// Its controller's Valor after each of two removals.
    fn valor_after_each(radiant: bool) -> [i32; 2] {
        let mut s = scenario(json!({
            "p1": { "field": [{ "def": ID, "lane": 3, "radiant": radiant }] },
            "p2": { "hand": [KILL, KILL], "mana": 10 },
            "active": "p2",
        }));
        s.jlards();
        [(); 2].map(|()| {
            let tower = s.unit_at(PlayerId::P1, 3).id;
            let kill = s.hand("p2")[0].id.clone();
            s.play(kill.as_str(), pick::targets(pick::id(&tower)));
            jackioh_engine::jlards::valor_of(s.state(), PlayerId::P1)
        })
    }

    #[test]
    fn base_pays_each_time_it_falls() {
        assert_eq!(valor_after_each(false), [2, 4]);
    }

    #[test]
    fn radiant_pays_twice_as_much() {
        assert_eq!(valor_after_each(true), [4, 8]);
    }
}
