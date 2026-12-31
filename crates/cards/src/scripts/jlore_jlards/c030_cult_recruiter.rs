//! SPEC §8.20 JJ #30 Cult Recruiter.
//! Buys (§19.3).

use jackioh_engine::prelude::*;

pub const ID: &str = "jlorejlards-030";

pub fn script() -> CardScripts {
    let base = Script {
        cry: Some(hook(|ctx| {
            let amount = param(&*ctx, "buys");
            vec![gain_buys(JlardsAmountArgs { amount, player: None })]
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

    /// The Buys its player has once this is played, from the turn's 1.
    fn buys_after(radiant: bool) -> i32 {
        let mut s = scenario(json!({ "p1": { "hand": [{ "def": ID, "radiant": radiant }] } }));
        s.jlards().play(ID, json!({ "zone": 1 }));
        jackioh_engine::jlards::buys_of(s.state(), PlayerId::P1)
    }

    #[test]
    fn base_gives_two_buys() {
        assert_eq!(buys_after(false), 3);
    }

    #[test]
    fn radiant_gives_four() {
        assert_eq!(buys_after(true), 5);
    }
}
