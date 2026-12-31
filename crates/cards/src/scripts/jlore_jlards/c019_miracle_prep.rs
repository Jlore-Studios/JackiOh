//! SPEC §8.20 JJ #19 Miracle Prep.
//! `discount_next_buy`: the turn's next purchase with mana, and copies of it add up (§19.3, Riders).

use jackioh_engine::prelude::*;

pub const ID: &str = "jlorejlards-019";

pub fn script() -> CardScripts {
    let base = Script {
        cry: Some(hook(|ctx| {
            let amount = param(&*ctx, "discount");
            vec![discount_next_buy(JlardsAmountArgs { amount, player: None })]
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

    const DIAMONDS: &str = "jlorejlards-004"; // Diamonds
    /// Held, so the turn still has a play after the purchase and does not end itself.
    const SPELL: &str = "stand-in (0) Spell";

    /// The mana left of 5 once these are played and Diamonds, a price of (4), are bought.
    fn left_after(faces: &[bool]) -> i32 {
        let mut hand: Vec<Value> = faces.iter().map(|radiant| json!({ "def": ID, "radiant": radiant })).collect();
        hand.push(json!(SPELL));
        let mut s = scenario(json!({ "p1": { "hand": hand, "mana": 5 } }));
        s.jlards();
        for _ in faces {
            s.play(ID, json!({}));
        }
        s.buy(DIAMONDS, false);
        s.expect_in_zone(DIAMONDS, "graveyard");
        s.state().players[PlayerId::P1].mana.current
    }

    #[test]
    fn base_takes_two_off_the_next_purchase() {
        assert_eq!(left_after(&[false]), 3);
    }

    #[test]
    fn radiant_takes_four_off() {
        assert_eq!(left_after(&[true]), 5);
    }

    #[test]
    fn two_of_them_add_up() {
        assert_eq!(left_after(&[false, false]), 5);
    }
}
