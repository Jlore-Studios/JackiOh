//! SPEC §8.17 PB #4 Mana Key (R8363000).
//! `gain_mana` (§6.3) may pass the max, for this turn alone (§2.3).

use jackioh_engine::prelude::*;

pub const ID: &str = "puzzlebox-004";

pub fn script() -> CardScripts {
    let base = Script {
        cry: Some(hook(|ctx| vec![gain_mana(json_as(json!({ "amount": param(&*ctx, "mana") })))])),
        ..Script::default()
    };
    // The same script: the Radiant face's 4 is its declared `mana`.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    fn gained(radiant: bool) -> i32 {
        let mut s = scenario(json!({
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "library": crate::filler(2) },
            "p2": { "library": crate::filler(2) },
        }));
        let before = s.state().players[P1].mana.current;
        s.play(ID, json!({}));
        s.state().players[P1].mana.current - before
    }

    #[test]
    fn base_gains_2_mana_for_nothing() {
        assert_eq!(gained(false), 2);
    }

    #[test]
    fn radiant_gains_4_mana_for_nothing() {
        assert_eq!(gained(true), 4);
    }
}
