//! SPEC §8.20 JJ #12 Pomegranate.
//! Prophet (§19.4).

use jackioh_engine::prelude::*;

pub const ID: &str = "jlorejlards-012";

pub fn script() -> CardScripts {
    let base = Script {
        cry: Some(hook(|ctx| {
            let amount = param(&*ctx, "prophet");
            vec![invoke(JlardsAmountArgs { amount, player: None })]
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
        assert_eq!(prophet_after(false), 2);
    }

    #[test]
    fn radiant_invokes_twice_as_much() {
        assert_eq!(prophet_after(true), 4);
    }
}
