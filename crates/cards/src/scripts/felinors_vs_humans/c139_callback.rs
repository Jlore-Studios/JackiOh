//! SPEC §8.14 FvH #139 Plagiarized: Callback (R2195003, R4577000, R4589000, R4589002, R129, R5235001,
//! R5237013, R7087000).
//! A copy of IA #105 as of the set's founding (FV4), not a re-export; no change. The Death takes the newest
//! entry of the controller's `played_this_game` log (R4589000) that is a Spell (a Field Spell is none, R4589002)
//! and adds it on the face it was played with, twice on Radiant. No such entry: nothing (R129). Arriving mid-game
//! (FvH #100's entry 4 casts it), it reads the plays before it whenever FvH #100 is in the game (R7087000).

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
    use crate::testing::*;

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

    /// R7087000: p1 casts a Spell with `library` and no Callback anywhere (Stockpile keeps the turn open,
    /// §2.5), then Callback reaches p1's hand and is played, and p2 kills it.
    fn arriving_after_the_spell(library: Value) -> Scenario {
        let mut s = scenario(json!({
            "p1": { "hand": [SPELL, STOCKPILE], "library": library, "mana": 10 },
            "p2": { "hand": [HIT_JOB], "library": crate::filler(3), "mana": 10 },
        }));
        s.play(SPELL, json!({}));
        let arrived = jackioh_engine::state::new_instance(
            s.state_mut(),
            ID,
            P1,
            jackioh_engine::Zone::Hand { player: P1 },
        );
        s.state_mut().players[P1].hand.push(arrived.clone());
        s.play(&arrived, json!({ "zone": 1 }));
        s.end_turn();
        let callback = s.unit_at(P1, 1);
        s.play(HIT_JOB, pick::targets(pick::instance(&callback)));
        s.expect_in_zone(&arrived, "graveyard");
        s
    }

    #[test]
    fn r7087000_arriving_mid_game_it_adds_a_spell_played_before_it_arrived() {
        const MAKER: &str = "felinorsvshumans-100";
        let s = arriving_after_the_spell(json!([MAKER, FILLER, FILLER]));
        assert_eq!(spells_back(&s), 1);
    }

    #[test]
    fn r7087000_with_no_maker_it_adds_nothing_played_before_it_arrived() {
        let s = arriving_after_the_spell(json!([FILLER, FILLER, FILLER]));
        assert_eq!(spells_back(&s), 0, "R129: the log opened after the Spell");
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
