//! SPEC §8.20 JJ #18 Express Shipping.
//! `next_buy_to_hand`: the turn's next purchase with mana (§19.3, Riders).

use jackioh_engine::prelude::*;

pub const ID: &str = "jlorejlards-018";

pub fn script() -> CardScripts {
    let base = Script {
        cry: Some(hook(|ctx| {
            let amount = param(&*ctx, "mana");
            vec![next_buy_to_hand(), gain_mana(GainManaArgs { amount, player: None })]
        })),
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use jackioh_engine::testkit::*;

    use crate::scenario;

    const MENACE: &str = "core-019"; // Midrange Menace

    /// Plays this with 5 mana and reads the mana left.
    fn played(radiant: bool) -> (Scenario, i32) {
        let mut s = scenario(json!({ "p1": { "hand": [{ "def": ID, "radiant": radiant }], "mana": 5 } }));
        s.jlards().stock(MENACE, 3).play(ID, json!({}));
        let mana = s.state().players[PlayerId::P1].mana.current;
        (s, mana)
    }

    #[test]
    fn base_gives_two_mana_and_sends_the_next_purchase_to_the_hand() {
        let (mut s, mana) = played(false);
        assert_eq!(mana, 5);
        s.buy(MENACE, false);
        s.expect_in_zone(MENACE, "hand");
    }

    #[test]
    fn radiant_gives_four_mana() {
        let (mut s, mana) = played(true);
        assert_eq!(mana, 7);
        s.buy(MENACE, false);
        s.expect_in_zone(MENACE, "hand");
    }
}
