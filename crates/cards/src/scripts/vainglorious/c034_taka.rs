//! SPEC §8.16 VG #34 Taka (R5865100, R1, R5237001).
//! Base Cry (R1): Evasive on itself by `grant_for_turns` with `turns` 1 (R5237001), so until its
//! controller's next turn starts (VG2 #34). The Radiant face prints Evasive and has no Cry; Frenzy and
//! Poisonous are catalog data.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-034";

/// "For a turn" (R5237001).
const TURNS: i32 = 1;

pub fn script() -> CardScripts {
    let base = Script {
        cry: Some(hook(|_ctx| {
            vec![grant_for_turns(GrantForTurnsArgs {
                target: json_as(json!({ "of": "self" })),
                keywords: vec![Keyword::Evasive],
                attack: None,
                turns: TURNS,
            })]
        })),
        ..Script::default()
    };
    let radiant = Script::default();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    fn board(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER], "library": filler(6) },
            "p2": { "hand": [FILLER], "library": filler(6) },
        }))
    }

    fn evasive(s: &Scenario) -> bool {
        has_keyword(&s.stats(ID).keywords, KeywordKind::Evasive)
    }

    #[test]
    fn r5237001_base_cry_gives_it_evasive_until_its_controllers_next_turn() {
        let mut s = board(false);
        s.play(ID, json!({}));
        assert!(evasive(&s));
        s.end_turn();
        assert!(evasive(&s), "through the opponent's turn");
        s.end_turn();
        assert!(!evasive(&s), "gone as its controller's next turn starts");
    }

    #[test]
    fn radiant_prints_evasive_for_good() {
        let mut s = board(true);
        s.play(ID, json!({}));
        s.end_turn();
        s.end_turn();
        assert!(evasive(&s));
        assert!(has_keyword(&s.stats(ID).keywords, KeywordKind::Poisonous));
    }
}
