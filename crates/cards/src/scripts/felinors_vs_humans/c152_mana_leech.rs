//! SPEC §8.14 FvH #152 Plagiarized: Mana Leech, a copy of IA #135 Mana Leech (R2195003, FV4), a card of the
//! Felinors vs Humans set, built by #5235.
//!
//! The code is a copy of the IA card's as it stood when the set was founded, not a re-export, so a later IA
//! patch does not move it (R2195003). Its `ID` is its own, so every read of it names this card; it is named
//! `Plagiarized: Mana Leech`, tagged Plagiarized only, and a token it makes stays the IA token. Its changes
//! from IA #135: it costs (3), from (2); and since issue #5382 (R5382002) the crystals it steals come to its
//! controller empty, `steal_some_empty_mana_crystals`: their max mana grows and their mana this turn does not
//! (through v0.7.0 they came filled, `script_before_5382`, R767000). The IA file's notes, as they stood:
//!
//! SPEC §8.13 IA #135 Mana Leech ((2) Unit, Rare, 2/4 → 4/8), a card of the held Infinite Assault set (R4577000).
//!   Base:    "Cry: Steal one of your opponent's mana crystals."
//!   Radiant: "Cry: Steal two of your opponent's mana crystals."
//!
//! `stealSomeManaCrystals` (R4590002): N crystals counted from the capped maximum — the victim's
//! own first, then crystals they had stolen — held past the cap by the thief.

use jackioh_engine::effects::{steal_some_empty_mana_crystals, steal_some_mana_crystals};
use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-152";

/// "Steal one" (base) or "two" (Radiant) of the opponent's mana crystals.
const CRYSTALS: i32 = 1;
const RADIANT_CRYSTALS: i32 = 2;

/// One face: `crystals` stolen, `empty` since issue #5382 (R5382002), filled through v0.7.0.
fn leech(crystals: i32, empty: bool) -> Script {
    Script {
        cry: Some(hook(move |_ctx| {
            let args = StealSomeManaCrystalsArgs { count: crystals };
            vec![if empty { steal_some_empty_mana_crystals(args) } else { steal_some_mana_crystals(args) }]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: leech(CRYSTALS, true),
        radiant: leech(RADIANT_CRYSTALS, true),
    }
}

/// R767000: the scripts through v0.7.0, whose stolen crystals came filled (issue #5382). `KEPT_SCRIPTS` folds
/// those replays under it.
pub fn script_before_5382() -> CardScripts {
    CardScripts {
        base: leech(CRYSTALS, false),
        radiant: leech(RADIANT_CRYSTALS, false),
    }
}

// FvH #152 Plagiarized: Mana Leech — SPEC §8.14 row 152; IA #135's tests (SPEC §8.13 row 135, R4590002), on
// this card.
#[cfg(test)]
mod tests {
    use super::ID;
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    use crate::scenario;

    fn leeched(radiant: bool, turns: i32) -> Scenario {
        let mut s = scenario(json!({
            "seed": "mana-leech",
            "p1": { "hand": [{ "def": ID, "radiant": radiant }], "mana": 10 },
            "p2": { "hand": ["core-005"], "mana": 10 },
        }));
        s.state_mut().players.p2.turns_started = turns;
        s
    }

    fn crystals(s: &Scenario, player: PlayerId) -> i32 {
        jackioh_engine::mana::mana_crystal_count(&s.state().players[player])
    }

    /// R5382002: the thief's max mana grows by the crystals stolen, its mana this turn only by what the play
    /// spent; through v0.7.0 (`script_before_5382`) the crystals came filled.
    #[test]
    fn r5382002_the_stolen_crystals_come_empty() {
        for (radiant, stolen) in [(false, 1), (true, 2)] {
            let mut s = leeched(radiant, 4);
            let (max, current) = (s.state().players.p1.mana.max, s.state().players.p1.mana.current);
            let cost = effective_cost(s.state(), s.card(ID), Default::default());
            s.play(ID, json!({ "zone": 1 }));
            assert_eq!(s.state().players.p1.mana.max, max + stolen, "radiant {radiant}");
            assert_eq!(s.state().players.p1.mana.current, current - cost, "radiant {radiant}: empty");
        }
    }

    /// R767000: the script kept for v0.7.0 and before filled the stolen crystals.
    #[test]
    fn r767000_the_kept_script_fills_the_stolen_crystals() {
        crate::under_kept(ID, super::script_before_5382(), || {
            let mut s = leeched(false, 4);
            let current = s.state().players.p1.mana.current;
            let cost = effective_cost(s.state(), s.card(ID), Default::default());
            s.play(ID, json!({ "zone": 1 }));
            assert_eq!(s.state().players.p1.mana.current, current - cost + 1);
        });
    }

    mod base {
        use super::*;

        #[test]
        fn r4590002_cry_steals_one_mana_crystal() {
            let mut s = leeched(false, 4);
            assert_eq!(crystals(&s, P2), 4);
            s.play(ID, json!({ "zone": 1 }));
            assert_eq!(crystals(&s, P2), 3, "the victim drops to three inside the cap");
            assert_eq!(
                jackioh_engine::mana::stolen_mana_crystals_of(&s.state().players[P1]),
                1,
                "the thief holds it past the cap"
            );
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r4590002_cry_steals_two_mana_crystals() {
            let mut s = leeched(true, 4);
            s.play(ID, json!({ "zone": 1 }));
            assert_eq!(crystals(&s, P2), 2, "the victim drops to two inside the cap");
            assert_eq!(
                jackioh_engine::mana::stolen_mana_crystals_of(&s.state().players[P1]),
                2,
                "the thief holds them past the cap"
            );
        }
    }
}
