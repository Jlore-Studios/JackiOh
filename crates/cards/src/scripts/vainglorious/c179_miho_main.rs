//! SPEC §8.16 VG #179 Miho Main (R5865100, R7758000, R7782001, R9652001; §6.3, R767000).
//! Disciple of #38 Miho (`disciple_cry`), then a #19 Minion's Foot summoned.

use jackioh_engine::prelude::*;

use crate::disciples::disciple_cry;

pub const ID: &str = "vainglorious-179";

const MIHO: &str = "vainglorious-038";
const MINIONS_FOOT: &str = "vainglorious-019";

fn face(radiant: bool) -> Script {
    Script {
        cry: Some(disciple_cry(MIHO, radiant, |_, _| {
            vec![summon(json_as(json!({ "defId": MINIONS_FOOT })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false),
        radiant: face(true),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::{ID, MIHO, MINIONS_FOOT};

    fn adds_miho_and_a_foot(radiant: bool) {
        let mut s = scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }], "mana": 10, "library": filler(4) },
            "p2": { "library": filler(4) },
        }));
        s.play(ID, json!({}));
        let hand = s.hand(P1);
        assert_eq!(def_ids(&hand), vec![MIHO.to_string()]);
        assert_eq!(hand[0].radiant, radiant);
        let backrow: Vec<String> = s.state().players[P1].backrow.iter().flatten().map(|c| c.def_id.clone()).collect();
        assert_eq!(backrow, vec![MINIONS_FOOT.to_string()]);
    }

    mod base {
        use super::*;

        #[test]
        fn r7782001_adds_miho_and_summons_a_minions_foot() {
            adds_miho_and_a_foot(false);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r7782001_adds_a_radiant_miho_and_a_minions_foot() {
            adds_miho_and_a_foot(true);
        }
    }
}
