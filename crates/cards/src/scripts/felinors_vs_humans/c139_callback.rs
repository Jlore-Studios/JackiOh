//! SPEC §8.14 FvH #139 Plagiarized: Callback (R2195003, R4577000, R4589000, R4589002, R129).
//! A copy of IA #105 as of the set's founding (FV4), not a re-export; no change. The Death takes the newest
//! entry of the controller's `played_this_game` log (R4589000) that is a Spell (a Field Spell is none, R4589002)
//! and adds it on the face it was played with, twice on Radiant. No such entry: nothing (R129).

use jackioh_engine::effects::add_to_hand;
use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-139";

const COPIES: i32 = 1;
const RADIANT_COPIES: i32 = 2;

fn callback(copies: i32) -> Script {
    Script {
        death: Some(hook(move |ctx| {
            let last = played_this_game(&*ctx.state, ctx.controller)
                .into_iter()
                .rev()
                .find(|record| record.type_ == CardType::Spell);
            let Some(last) = last else {
                return vec![];
            };
            (0..copies)
                .map(|_| {
                    add_to_hand(json_as(json!({
                        "defId": last.def_id.clone(),
                        "radiant": last.radiant,
                    })))
                })
                .collect()
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: callback(COPIES),
        radiant: callback(RADIANT_COPIES),
    }
}

// FvH #139 — SPEC §8.14 row 139; IA #105's tests (SPEC §8.13 row 105, R4589002), on this card.
#[cfg(test)]
mod tests {
    use super::ID;
    use jackioh_engine::testkit::PlayerId::P1;
    use jackioh_engine::testkit::*;

    use crate::scenario;

    const HIT_JOB: &str = "core-016"; // Hit Job
    const SPELL: &str = "stand-in (0) Spell";
    const FILLER: &str = "stand-in (0) Spell";

    /// p1 casts a Spell and plays Callback, then p2 kills it (a Hit Job of p1's own would be the last Spell,
    /// R4589002), with IA #97 in the library to keep the log.
    fn called_back(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "p1": {
                "hand": [SPELL, { "def": ID, "radiant": radiant }],
                "library": ["infiniteassault-097", FILLER, FILLER],
                "mana": 10,
            },
            "p2": { "hand": [HIT_JOB], "library": crate::filler(3), "mana": 10 },
        }));
        s.play(SPELL, json!({}));
        s.play(ID, json!({ "zone": 1 }));
        s.end_turn();
        let callback = s.unit_at(P1, 1);
        s.play(HIT_JOB, pick::targets(pick::instance(&callback)));
        s
    }

    fn spells_back(s: &Scenario) -> usize {
        s.hand(P1).iter().filter(|card| card.def_id == SPELL).count()
    }

    mod base {
        use super::*;

        #[test]
        fn r4589002_adds_the_last_spell() {
            let s = called_back(false);
            assert_eq!(spells_back(&s), 1);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r4589002_adds_two_copies_of_the_last_spell() {
            let s = called_back(true);
            assert_eq!(spells_back(&s), 2);
        }
    }
}
