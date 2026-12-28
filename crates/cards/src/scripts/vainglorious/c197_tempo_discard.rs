//! SPEC §8.16 VG #197 Tempo Discard (R7778005, R7767003, R16, R5865010, R8487000, R9994004).
//! Start of its controller's turn: they choose `discards` of their hand cards to discard. End of their turn: `cards`
//! random cards of their hand (Radiant: every one) take the `castOnDiscard` enchantment for good (R7767003).
//! Until #9994 (`script_before_9994`) the discard was random (R16), each draw Lucky (R8487000), and the card
//! enchanted was chosen; `script_before_lucky_discard` keeps the draw that read no luck, for replays (R767000).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-197";

const GRANT: &str = "grant";
const DISCARD: &str = "discard";
fn discards_chosen(radiant: bool) -> Script {
    Script {
        start_of_turn: Some(hook(|ctx| {
            vec![choose_from_hand(json_as(json!({
                "step": DISCARD,
                "count": param(&*ctx, "discards"),
                "prompt": "Tempo Discard: discard from your hand",
            })))]
        })),
        end_of_turn: Some(hook(move |ctx| {
            let hand: Vec<String> = zone_cards(&*ctx.sink.state, ctx.controller, OffFieldZone::Hand)
                .into_iter()
                .map(|card| card.id)
                .collect();
            let grants = if radiant { hand.len() } else { usize::try_from(param(&*ctx, "cards")).unwrap_or(0) };
            let granted: Vec<String> = if hand.len() <= grants {
                hand
            } else {
                ctx.sink.rng.shuffle(&hand).into_iter().take(grants).collect()
            };
            granted
                .into_iter()
                .map(|id| {
                    enchant(json_as(json!({
                        "target": { "of": "instance", "instanceId": id },
                        "enchantment": { "kind": "castOnDiscard" },
                    })))
                })
                .collect()
        })),
        resume: IndexMap::from([(
            DISCARD,
            hook(|ctx| {
                (0..ctx.targets.len())
                    .map(|index| discard(json_as(json!({ "target": { "of": "chosen", "index": index } }))))
                    .collect()
            }),
        )]),
        ..Script::default()
    }
}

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
        base: discards_chosen(false),
        radiant: discards_chosen(true),
    }
}

pub fn script_before_9994() -> CardScripts {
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

    use super::{ID, script_before_9994};
    use crate::testing::*;

    const DUMP: &str = "vainglorious-001";
    const BLANK: &str = "stand-in (0) Spell";

    fn tempo(radiant: bool, hand: Value) -> Scenario {
        scenario(json!({
            "p1": { "hand": hand, "backrow": [card_spec(ID, radiant)], "library": filler(6), "mana": 10 },
            "p2": idle(),
        }))
    }

    /// R8487000: the Radiant face as printed until #9994.
    fn radiant_lucky_2(def: &mut CardDef) {
        def.radiant.keywords = vec![Keyword::Lucky { n: 2 }];
    }

    fn hand_ids(s: &Scenario) -> Vec<String> {
        s.hand(P1).iter().map(|card| card.id.clone()).collect()
    }

    #[test]
    fn r9994004_the_base_end_of_turn_gives_2_random_hand_cards_cast_on_discard() {
        let granted = |seed: &str| {
            let mut s = scenario(json!({
                "seed": seed,
                "p1": { "hand": [BLANK, BLANK, BLANK, BLANK], "backrow": [ID], "library": filler(6), "mana": 10 },
                "p2": idle(),
            }));
            let hand = hand_ids(&s);
            s.end_turn();
            assert!(s.state().pending.is_none(), "it asks nothing");
            let at = |id: &String| casts_on_discard(s.state(), s.card(id.as_str()));
            hand.iter().map(at).collect::<Vec<_>>()
        };
        let first = granted("tempo-grants");
        assert_eq!(first.iter().filter(|given| **given).count(), 2);
        seed_where("tempo-grants", |seed| granted(seed) != first);
    }

    #[test]
    fn r9994004_the_radiant_end_of_turn_gives_every_hand_card_cast_on_discard() {
        let mut s = tempo(true, json!([BLANK, BLANK, BLANK, BLANK]));
        let hand = hand_ids(&s);
        s.end_turn();
        assert!(s.state().pending.is_none(), "it asks nothing");
        assert!(hand.iter().all(|id| casts_on_discard(s.state(), s.card(id.as_str()))));
    }

    #[test]
    fn r9994004_the_start_of_turn_discards_the_cards_its_controller_picks() {
        for (radiant, count) in [(false, 1), (true, 2)] {
            let mut s = tempo(radiant, json!([MANA_WELL, BLANK, BLANK, BLANK]));
            let hand = hand_ids(&s);
            s.end_turn();
            s.end_turn();
            let picked: Vec<String> = hand.iter().rev().take(count).cloned().collect();
            s.answer(json!(picked));
            assert!(s.state().pending.is_none(), "radiant {radiant}: one prompt");
            for id in &hand {
                assert_eq!(s.card(id.as_str()).zone.z() != ZoneName::Hand, picked.contains(id), "radiant {radiant}");
            }
        }
    }

    #[test]
    fn r9994004_a_granted_card_it_discards_is_cast() {
        let mut s = tempo(true, json!([MANA_WELL, BLANK]));
        let hand = hand_ids(&s);
        s.end_turn();
        s.end_turn();
        s.answer(json!(hand));
        assert!(well_cast(&s));
    }

    #[test]
    fn r7778005_the_chosen_card_keeps_cast_on_discard_and_a_later_discard_casts_it() {
        crate::under_kept_as(ID, script_before_9994(), radiant_lucky_2, || {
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
        });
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
        crate::under_kept_as(ID, script_before_9994(), radiant_lucky_2, || {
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
        });
    }

    #[test]
    fn r8487000_the_base_face_takes_one_pick_and_the_radiant_three() {
        crate::under_kept_as(ID, script_before_9994(), radiant_lucky_2, || {
            let seed = seed_where("tempo-picks", |seed| {
                !well_cast(&at_turn_start(seed, false).0) && !well_cast(&at_turn_start(seed, true).0)
            });
            let (base, _) = at_turn_start(&seed, false);
            let (radiant, _) = at_turn_start(&seed, true);
            assert_eq!(radiant.state().rng_cursor, base.state().rng_cursor + 2);
            assert_eq!(base.pile(P1, "graveyard").len(), 1);
            assert_eq!(radiant.pile(P1, "graveyard").len(), 1);
        });
    }

    #[test]
    fn r7778005_each_of_its_turn_starts_discards_a_random_card() {
        crate::under_kept_as(ID, script_before_9994(), radiant_lucky_2, || {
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
        });
    }

    #[test]
    fn r7778005_an_empty_hand_asks_nothing() {
        let mut s = tempo(false, json!([]));
        s.state_mut().players[P1].auto_end_turn = Some(false);
        s.end_turn();
        assert!(s.state().pending.is_none());
    }
}
