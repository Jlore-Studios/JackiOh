//! SPEC §8.16 VG #197 Tempo Discard (R7778005, R7767003, R16, R5865010).
//! Start of its controller's turn: a random hand card discarded (R16). End of their turn: a hand card they
//! choose (a `choose_from_hand` prompt) takes the `castOnDiscard` enchantment for good (R7767003). Lucky 2 is
//! the Radiant face's catalog keyword.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-197";

const GRANT: &str = "grant";

fn tempo() -> Script {
    Script {
        start_of_turn: Some(hook(|_ctx| vec![discard_random(json_as(json!({ "count": 1 })))])),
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
        base: tempo(),
        radiant: tempo(),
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
