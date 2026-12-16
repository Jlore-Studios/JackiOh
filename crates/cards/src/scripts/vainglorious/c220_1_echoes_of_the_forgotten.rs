//! SPEC §8.16 VG #220.1 Echoes of the Forgotten (R7778003, R16).
//! Ours until the designer writes it (VG4 item 1): the Cry discards at random from the opponent's hand.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-220-1";

/// "Your opponent discards a random card" (Radiant: 2).
const DISCARDS: i32 = 1;
const RADIANT_DISCARDS: i32 = 2;

fn echoes(count: i32) -> Script {
    Script {
        cry: Some(hook(move |_ctx| {
            vec![discard_random(json_as(json!({ "player": "enemy", "count": count })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: echoes(DISCARDS),
        radiant: echoes(RADIANT_DISCARDS),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    fn played(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "p1": { "hand": [card_spec(ID, radiant)], "library": filler(4), "mana": 10 },
            "p2": { "hand": [FILLER, FILLER, FILLER], "library": filler(4) },
        }));
        s.play(ID, json!({ "zone": 1 }));
        s
    }

    /// R7778003: the opponent discards one random card; Radiant two.
    #[test]
    fn r7778003_its_cry_makes_the_opponent_discard_one_at_random() {
        let s = played(false);
        assert_eq!(s.hand(P2).len(), 2);
        assert_eq!(s.pile(P2, "graveyard").len(), 1);
        assert!(s.pile(P1, "graveyard").is_empty());
    }

    #[test]
    fn r7778003_the_radiant_cry_makes_them_discard_two() {
        let s = played(true);
        assert_eq!(s.hand(P2).len(), 1);
        assert_eq!(s.pile(P2, "graveyard").len(), 2);
    }
}
