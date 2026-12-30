//! SPEC §8.20 JJ #17 ISDA Agreement.
//! `gain_buys`; the base face then exiles the card, so it leaves the deck.

use jackioh_engine::effects::exile;
use jackioh_engine::prelude::*;

pub const ID: &str = "jlorejlards-017";

fn agreement(once: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let amount = param(&*ctx, "buys");
            let mut effects = vec![gain_buys(JlardsAmountArgs { amount, player: None })];
            if once {
                effects.push(exile(ExileArgs { target: TargetSpec::SelfCard }));
            }
            effects
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: agreement(true),
        radiant: agreement(false),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use jackioh_engine::jlards::buys_of;
    use jackioh_engine::testkit::*;

    use crate::scenario;

    fn played(radiant: bool) -> Scenario {
        let mut s = scenario(json!({ "p1": { "hand": [{ "def": ID, "radiant": radiant }], "mana": 4 } }));
        s.jlards().play(ID, json!({}));
        s
    }

    #[test]
    fn base_gives_four_buys_once() {
        let mut s = played(false);
        assert_eq!(buys_of(s.state(), PlayerId::P1), 5);
        s.expect_in_zone(ID, "exile");
        s.stock("jlorejlards-002", 3); // Silver
        s.buy("jlorejlards-002", false).buy("jlorejlards-002", false); // Silver
        assert_eq!(buys_of(s.state(), PlayerId::P1), 3);
    }

    #[test]
    fn radiant_stays_in_the_deck() {
        let s = played(true);
        assert_eq!(buys_of(s.state(), PlayerId::P1), 5);
        s.expect_in_zone(ID, "graveyard");
    }
}
