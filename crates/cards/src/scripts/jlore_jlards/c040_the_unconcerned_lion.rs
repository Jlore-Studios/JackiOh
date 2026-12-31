//! SPEC §8.20 JJ #40 The Unconcerned Lion.
//! Resources among the cards drawn cast at once, and are not replaced (§19.1).

use jackioh_engine::prelude::*;

pub const ID: &str = "jlorejlards-040";

pub fn script() -> CardScripts {
    let base = Script {
        cry: Some(hook(|ctx| vec![draw(json_as(json!({ "count": param(&*ctx, "draw") })))])),
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const CARD: &str = "stand-in (1) 1/1";
    const SILVER: &str = "jlorejlards-002";

    /// The hand and the mana its player has once this is played on 3 mana, a Silver on top of their library.
    fn after(radiant: bool) -> (usize, i32) {
        let mut s = scenario(json!({ "p1": {
            "hand": [{ "def": ID, "radiant": radiant }],
            "library": [SILVER, CARD, CARD, CARD, CARD],
            "mana": 3,
        } }));
        s.jlards().play(ID, json!({ "zone": 1 }));
        (s.hand("p1").len(), s.state().players[PlayerId::P1].mana.current)
    }

    #[test]
    fn base_draws_two() {
        assert_eq!(after(false), (1, 2));
    }

    #[test]
    fn radiant_draws_four() {
        assert_eq!(after(true), (3, 2));
    }
}
