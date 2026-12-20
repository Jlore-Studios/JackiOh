//! SPEC §8.16 VG #197 Tempo Discard (R7778005, R7767003, R16, R5865010, R8487000).
//! Start of its controller's turn: a random hand card discarded (R16), each draw Lucky and keeping a card that
//! casts when discarded (R8487000). End of their turn: a hand card they choose (a `choose_from_hand` prompt)
//! takes the `castOnDiscard` enchantment for good (R7767003). Lucky 2 is the Radiant face's catalog keyword.
//! `script_before_lucky_discard` keeps the draw that read no luck, for replays (R767000).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-197";

const GRANT: &str = "grant";

fn tempo(lucky: bool) -> Script {
    Script {
        start_of_turn: Some(hook(move |_ctx| {
            let args = if lucky {
                json!({ "count": 1, "luckyPrefers": "castsOnDiscard" })
            } else {
                json!({ "count": 1 })
            };
            vec![discard_random(json_as(args))]
        })),
        end_of_turn: Some(hook(|_ctx| {
            vec![choose_from_hand(json_as(json!({
                "step": GRANT,
                "count": 1,
                "prompt": "Tempo Discard: give a card in your hand Cast on Discard",
            })))]
        })),
        resume: IndexMap::from([(
            GRANT,
            hook(|_ctx| {
                vec![enchant(json_as(json!({
                    "target": { "of": "chosen", "index": 0 },
                    "enchantment": { "kind": "castOnDiscard" },
                })))]
            }),
        )]),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: tempo(true),
        radiant: tempo(true),
    }
}

pub fn script_before_lucky_discard() -> CardScripts {
    CardScripts {
        base: tempo(false),
        radiant: tempo(false),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::discard_cast::casts_on_discard;

    use super::ID;
    use crate::testing::*;

    const DUMP: &str = "vainglorious-001";
    const BLANK: &str = "stand-in (0) Spell";

    fn tempo(radiant: bool, hand: Value) -> Scenario {
        scenario(json!({
            "p1": { "hand": hand, "backrow": [card_spec(ID, radiant)], "library": filler(6), "mana": 10 },
            "p2": idle(),
        }))
    }

    #[test]
    fn r7778005_the_chosen_card_keeps_cast_on_discard_and_a_later_discard_casts_it() {
        for radiant in [false, true] {
            let mut s = tempo(radiant, json!([MANA_WELL, DUMP, DUMP]));
            let well = s.hand(P1)[0].id.clone();
            s.end_turn();
            s.answer(pick::id(&well));
            assert!(casts_on_discard(s.state(), s.card(well.as_str())), "radiant {radiant}");
            assert!(s.state().pending.is_none());
            // p2's turn passes; p1's turn start discards one at random, a Cataclysm Black the rest.
            s.end_turn();
            if s.card(well.as_str()).zone.z() == ZoneName::Hand {
                s.play(DUMP, json!({}));
            }
            let cast = s
                .events_of("cardPlayed")
                .into_iter()
                .any(|event| matches!(event, GameEvent::CardPlayed { def_id, .. } if def_id == MANA_WELL));
            assert!(cast, "radiant {radiant}: discarded, Mana Well was cast");
        }
    }

    /// p1's hand holds a card to give Cast on Discard (Mana Well) and three blanks; p1 grants it at turn end,
    /// then p1's next turn start runs the discard. Returns the game just after it, and the Mana Well's id.
    fn at_turn_start(seed: &str, radiant: bool) -> (Scenario, String) {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": [MANA_WELL, BLANK, BLANK, BLANK], "backrow": [card_spec(ID, radiant)], "library": filler(6), "mana": 10 },
            "p2": idle(),
        }));
        let well = s.hand(P1)[0].id.clone();
        s.end_turn();
        s.answer(pick::id(&well));
        s.end_turn();
        (s, well)
    }

    /// Whether Mana Well was cast: discarded with Cast on Discard, it leaves the graveyard for the board.
    fn well_cast(s: &Scenario) -> bool {
        s.events_of("cardPlayed")
            .into_iter()
            .any(|event| matches!(event, GameEvent::CardPlayed { def_id, .. } if def_id == MANA_WELL))
    }

    #[test]
    fn r8487000_a_radiant_discard_whose_first_draw_misses_keeps_the_card_that_casts_when_discarded() {
        // The base face discards a blank at this seed (its one draw), so a later draw of the Radiant's three
        // landed on Mana Well.
        let seed = seed_where("tempo-lucky", |seed| {
            !well_cast(&at_turn_start(seed, false).0) && well_cast(&at_turn_start(seed, true).0)
        });
        let (base, _) = at_turn_start(&seed, false);
        let (radiant, well) = at_turn_start(&seed, true);
        assert!(well_cast(&radiant), "discarded, Mana Well was cast (R5865010)");
        assert_ne!(radiant.card(well.as_str()).zone.z(), ZoneName::Hand);
        assert_eq!(base.pile(P1, "graveyard").len(), 1, "the base face's one draw was a blank");
        assert_eq!(radiant.state().rng_cursor, base.state().rng_cursor + 2, "three picks, not one");
    }

    #[test]
    fn r8487000_the_base_face_takes_one_pick_and_the_radiant_three() {
        let seed = seed_where("tempo-picks", |seed| {
            !well_cast(&at_turn_start(seed, false).0) && !well_cast(&at_turn_start(seed, true).0)
        });
        let (base, _) = at_turn_start(&seed, false);
        let (radiant, _) = at_turn_start(&seed, true);
        assert_eq!(radiant.state().rng_cursor, base.state().rng_cursor + 2);
        assert_eq!(base.pile(P1, "graveyard").len(), 1);
        assert_eq!(radiant.pile(P1, "graveyard").len(), 1);
    }

    #[test]
    fn r7778005_each_of_its_turn_starts_discards_a_random_card() {
        let mut s = tempo(false, json!([BLANK, BLANK]));
        let first = s.hand(P1)[0].id.clone();
        s.end_turn();
        s.answer(pick::id(&first));
        assert!(s.pile(P1, "graveyard").is_empty(), "p2's turn start discards nothing of p1's");
        let held = s.hand(P1).len();
        s.end_turn();
        // p1 drew one, then discarded one at random.
        assert_eq!(s.hand(P1).len(), held);
        assert_eq!(s.pile(P1, "graveyard").len(), 1);
    }

    #[test]
    fn r7778005_an_empty_hand_asks_nothing() {
        let mut s = tempo(false, json!([]));
        s.state_mut().players[P1].auto_end_turn = Some(false);
        s.end_turn();
        assert!(s.state().pending.is_none());
    }
}
