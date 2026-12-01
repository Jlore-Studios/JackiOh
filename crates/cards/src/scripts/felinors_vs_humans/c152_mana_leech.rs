//! SPEC §8.14 FvH #152 Plagiarized: Mana Leech (R2195003, R4577000, R5382002, R767000, R4590002).
//! A copy of IA #135 as of the set's founding (FV4), not a re-export. Changes: it costs (3), from (2); and the
//! crystals it steals come to its controller empty (`steal_some_empty_mana_crystals`, R5382002): max mana grows,
//! mana this turn does not. `stealSomeManaCrystals` (R4590002): N crystals counted from the capped maximum, the
//! victim's own first, then ones they had stolen, held past the cap by the thief.

use jackioh_engine::effects::{steal_some_empty_mana_crystals, steal_some_mana_crystals};
use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-152";

const CRYSTALS: i32 = 1;
const RADIANT_CRYSTALS: i32 = 2;

/// One face: `crystals` stolen, `empty` (R5382002) or filled (through v0.7.0).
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

/// R767000: the scripts through v0.7.0, whose stolen crystals came filled. `KEPT_SCRIPTS` folds those replays.
pub fn script_before_5382() -> CardScripts {
    CardScripts {
        base: leech(CRYSTALS, false),
        radiant: leech(RADIANT_CRYSTALS, false),
    }
}

// FvH #152 — SPEC §8.14 row 152; IA #135's tests (SPEC §8.13 row 135, R4590002), on this card.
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
    /// spent (`script_before_5382` filled them).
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

    /// R767000: the kept script (v0.7.0 and before) filled the stolen crystals.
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
