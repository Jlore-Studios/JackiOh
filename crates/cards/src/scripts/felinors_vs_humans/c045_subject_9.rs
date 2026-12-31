//! SPEC §8.14 FvH #45 Subject 9 (R5235000, R767000).
//! The Cry (R1); "Trap" is a Trap or a Field Trap card. Base draws up to `traps` different deck Traps,
//! picked by the match rng (R60), each a real draw (`draw_from_library`: hand cap, cast on draw, R55), then
//! adds a random shipped Trap (R380) for each the deck lacked. Radiant Recruits Traps top down, face-down
//! into the backrow (R64), then summons a random Trap for each lacked; a full backrow stops both (R129).
//! The shortfall is counted once, as the Cry reaches it, before any Trap leaves the deck, and the picks
//! drawn with it (`for_each_card`, R113), so a pause in between resumes over the same list. `traps` is read
//! by its Cry (R1748000).

use crate::query::TRAP_TYPES;
use jackioh_engine::effects::{add_random_from_catalog, draw_from_library, recruit, summon_random};
use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-045";

/// A Trap the deck lacked, beside the drawn Traps' instance ids (which never read so).
const SHORTFALL: &str = "shortfall";
const RECRUIT: &str = "recruit";

fn is_trap(kind: CardType) -> bool {
    TRAP_TYPES.contains(&kind)
}

fn deck_traps(ctx: &EffectContext<'_>) -> Vec<String> {
    let state: &GameState = ctx.state;
    zone_cards(state, ctx.controller, OffFieldZone::Library)
        .iter()
        .filter(|card| is_trap(card_type_of(state, card)))
        .map(|card| card.id.clone())
        .collect()
}

/// Every shipped Trap and Field Trap, no token (§5.1).
fn trap_pool() -> Value {
    json!({ "type": TRAP_TYPES })
}

/// `wanted` keys: the `taken` ones, then `SHORTFALL` for each the deck lacked.
fn with_shortfall(mut taken: Vec<String>, wanted: usize) -> Vec<String> {
    taken.truncate(wanted);
    taken.resize(wanted, SHORTFALL.to_string());
    taken
}

fn draw_or_add(key: &str) -> Effect {
    if key == SHORTFALL {
        return add_random_from_catalog(json_as(json!({ "query": trap_pool(), "count": 1 })));
    }
    draw_from_library(json_as(json!({ "instanceId": key })))
}

fn recruit_or_summon(key: &str) -> Effect {
    if key == RECRUIT {
        return recruit(json_as(json!({ "filter": trap_pool() })));
    }
    summon_random(json_as(json!({ "query": trap_pool() })))
}

fn subject(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let wanted = param(ctx, "traps").max(0) as usize;
            if radiant {
                return vec![for_each_card(ForEachCardArgs {
                    cards: Arc::new(move |c: &mut EffectContext<'_>| {
                        let held = deck_traps(c).len().min(wanted);
                        with_shortfall(vec![RECRUIT.to_string(); held], wanted)
                    }),
                    each: Arc::new(recruit_or_summon),
                })];
            }
            vec![for_each_card(ForEachCardArgs {
                cards: Arc::new(move |c: &mut EffectContext<'_>| {
                    let traps = deck_traps(c);
                    let drawn: Vec<String> = c.rng.shuffle(&traps);
                    with_shortfall(drawn, wanted)
                }),
                each: Arc::new(draw_or_add),
            })]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: subject(false),
        radiant: subject(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const TRAP: &str = "stand-in (1) Trap";
    const FIELD_SPELL: &str = "core-006"; // Mana Well: a Field Spell, to fill a backrow zone

    fn board(radiant: bool, library: Value, backrow: Value) -> Scenario {
        scenario(json!({
            "seed": "subject-9",
            "p1": {
                "hand": [card_spec(ID, radiant), FILLER],
                "library": library,
                "backrow": backrow,
                "mana": 10,
            },
            "p2": { "hand": [FILLER], "library": crate::filler(3) },
        }))
    }

    fn deck(trap_count: usize, filler_count: usize) -> Value {
        let mut cards = vec![json!(TRAP); trap_count];
        cards.extend(vec![json!(FILLER); filler_count]);
        json!(cards)
    }

    fn is_trap(s: &Scenario, card: &CardInstance) -> bool {
        matches!(card_type_of(s.state(), card), CardType::Trap | CardType::FieldTrap)
    }

    fn of_def(cards: &[CardInstance], def_id: &str) -> usize {
        cards.iter().filter(|card| card.def_id == def_id).count()
    }

    fn backrow_cards(s: &Scenario) -> Vec<CardInstance> {
        (1..=BACKROW_ZONES).filter_map(|lane| s.backrow(P1, lane)).collect()
    }

    mod base {
        use super::*;

        #[test]
        fn r60_it_draws_5_of_the_decks_traps_and_adds_none_when_the_deck_holds_enough() {
            let mut s = board(false, deck(6, 2), json!([]));
            s.play(ID, json!({}));
            let hand = s.hand(P1);
            assert_eq!(of_def(&hand, TRAP), 5, "five drawn");
            assert_eq!(hand.iter().filter(|card| is_trap(&s, card)).count(), 5, "and nothing added");
            assert_eq!(of_def(&s.pile(P1, "library"), TRAP), 1, "one left in the deck");
            assert_eq!(s.count("drawn"), 5);
        }

        #[test]
        fn it_adds_random_traps_for_the_ones_the_deck_lacked() {
            let mut s = board(false, deck(2, 3), json!([]));
            s.play(ID, json!({}));
            let hand = s.hand(P1);
            assert_eq!(of_def(&hand, TRAP), 2, "the deck's two are drawn");
            let traps: Vec<&CardInstance> = hand.iter().filter(|card| is_trap(&s, card)).collect();
            assert_eq!(traps.len(), 5, "three random Traps make up the rest");
            assert_eq!(of_def(&s.pile(P1, "library"), TRAP), 0);
            assert_eq!(of_def(&s.pile(P1, "library"), FILLER), 3, "no other card is drawn");
            let added: Vec<&CardInstance> = traps.into_iter().filter(|card| card.def_id != TRAP).collect();
            for card in nonempty(added, "the added Traps") {
                assert!(!crate::card_def(&card.def_id).token, "{}: no token", card.def_id);
            }
        }

        #[test]
        fn a_deck_with_no_trap_adds_five() {
            let mut s = board(false, deck(0, 3), json!([]));
            s.play(ID, json!({}));
            let hand = s.hand(P1);
            assert_eq!(hand.iter().filter(|card| is_trap(&s, card)).count(), 5);
            assert_eq!(s.count("drawn"), 0);
        }

        /// R55: each Trap is a real draw, so a full hand burns what does not fit.
        #[test]
        fn r55_a_full_hand_burns_the_traps_that_do_not_fit() {
            let mut hand = vec![json!(ID)];
            hand.extend(vec![json!(FILLER); 8]);
            let mut s = scenario(json!({
                "seed": "subject-9-full",
                "p1": {
                    "hand": hand,
                    "library": deck(6, 2),
                    "mana": 10,
                },
                "p2": { "hand": [FILLER], "library": crate::filler(3) },
            }));
            s.play(ID, json!({}));
            // Eight cards left once the Cry is played: two Traps fit and the other three burn.
            assert_eq!(of_def(&s.hand(P1), TRAP), 2, "two fit");
            assert_eq!(s.last_count(GameEventType::Burned), 3);
        }

        #[test]
        fn r1748000_the_count_reads_through_param() {
            let mut s = board(false, deck(8, 0), json!([]));
            let wanted = crate::upgrade_number(&mut s, ID, "traps");
            assert_eq!(wanted, 6);
            s.play(ID, json!({}));
            assert_eq!(of_def(&s.hand(P1), TRAP), 6);
            assert_eq!(of_def(&s.pile(P1, "library"), TRAP), 2);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r64_it_recruits_5_traps_face_down_into_the_backrow() {
            let mut s = board(true, deck(6, 2), json!([]));
            s.play(ID, json!({}));
            let backrow = backrow_cards(&s);
            assert_eq!(backrow.len(), 5);
            assert_eq!(of_def(&backrow, TRAP), 5, "all five from the deck");
            for card in nonempty(backrow, "the recruited Traps") {
                assert_ne!(card.face_up, Some(true), "{}: set face-down", card.id);
            }
            assert_eq!(of_def(&s.pile(P1, "library"), TRAP), 1);
            assert_eq!(of_def(&s.hand(P1), TRAP), 0, "nothing is drawn");
        }

        #[test]
        fn it_summons_random_traps_for_the_ones_the_deck_lacked() {
            let mut s = board(true, deck(2, 3), json!([]));
            s.play(ID, json!({}));
            let backrow = backrow_cards(&s);
            assert_eq!(backrow.len(), 5, "two recruited, three random");
            assert_eq!(of_def(&backrow, TRAP), 2);
            assert!(backrow.iter().all(|card| is_trap(&s, card)));
            assert_eq!(of_def(&s.pile(P1, "library"), TRAP), 0);
        }

        #[test]
        fn r129_a_full_backrow_stops_both_alike() {
            let mut s = board(true, deck(1, 3), json!([FIELD_SPELL, FIELD_SPELL, FIELD_SPELL]));
            s.play(ID, json!({}));
            let backrow = backrow_cards(&s);
            assert_eq!(backrow.len(), 5, "two zones were open");
            assert_eq!(of_def(&backrow, TRAP), 1, "the deck's one is recruited");
            assert_eq!(of_def(&backrow, FIELD_SPELL), 3);
        }
    }
}
