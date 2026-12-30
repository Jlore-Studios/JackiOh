//! SPEC §8.20 JJ #10 Prophet Injection.
//! Prophet (§19.4), then spent mana back, up to what the turn's Currency gave (§19.2).

use jackioh_engine::prelude::*;

pub const ID: &str = "jlorejlards-010";

pub fn script() -> CardScripts {
    let base = Script {
        cry: Some(hook(|ctx| {
            let (amount, refresh) = (param(&*ctx, "prophet"), param(&*ctx, "refresh"));
            vec![
                invoke(JlardsAmountArgs { amount, player: None }),
                refresh_mana(json_as(json!({ "amount": refresh }))),
            ]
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

    /// The Prophet its player has once this is played.
    fn prophet_after(radiant: bool) -> i32 {
        let mut s = scenario(json!({ "p1": { "hand": [{ "def": ID, "radiant": radiant }] } }));
        s.jlards().play(ID, json!({}));
        jackioh_engine::jlards::prophet_of(s.state(), PlayerId::P1)
    }

    #[test]
    fn base_invokes() {
        assert_eq!(prophet_after(false), 1);
    }

    #[test]
    fn radiant_invokes_twice_as_much() {
        assert_eq!(prophet_after(true), 2);
    }

    #[test]
    fn it_gives_back_spent_mana_up_to_what_the_hand_gave() {
        let mut s = scenario(json!({ "p1": { "hand": [ID], "mana": 3 } }));
        s.jlards().play(ID, json!({}));
        s.expect_mana(PlayerId::P1, 3);
    }
}
