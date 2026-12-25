//! Rematch offers (SPEC §9.5, R672, R2685000, R1638000), pure: the host's book beside the machine; the HTTP
//! round trip is `crates/server/tests/api/rematch.rs`'s.

use jackioh_engine::PlayerId::{P1, P2};
use jackioh_engine::{Format, LeanPick, SetName};
use jackioh_shared::config::REMATCH_OFFER_TTL_MS;
use jackioh_shared::deck::DeckSlots;
use jackioh_shared::host::rematch::{
    FinishedSeats, OfferFacts, OfferOutcome, RematchBook, RematchRefusal, STAKE_DOUBLE, STAKE_NORMAL,
    check_offer, in_rematch_window, next_seats, stakes_of,
};

const END: i64 = 1_700_000_000_000;

fn book_with(offers: &[(jackioh_engine::PlayerId, i32)], now: i64) -> RematchBook {
    let mut book = RematchBook::default();
    for (seat, stakes) in offers {
        book.offer("m1", Some(END), *seat, *stakes, None, now, "g1");
    }
    book
}

/// A pair of equal offers at `now` whose create made the game `g1` (R5296000).
fn made_book(now: i64) -> RematchBook {
    let mut book = book_with(&[(P1, STAKE_NORMAL)], now);
    let OfferOutcome::Claimed { generation, .. } =
        book.offer("m1", Some(END), P2, STAKE_NORMAL, None, now, "g1")
    else {
        panic!("a game was claimed")
    };
    book.made("m1", generation, "g1");
    book
}

#[test]
fn the_rematch_window_runs_from_the_end_to_the_ttl_inclusive_and_never_without_an_end() {
    assert!(!in_rematch_window(None, END));
    assert!(!in_rematch_window(Some(END), END - 1));
    assert!(in_rematch_window(Some(END), END));
    assert!(in_rematch_window(Some(END), END + REMATCH_OFFER_TTL_MS));
    assert!(!in_rematch_window(Some(END), END + REMATCH_OFFER_TTL_MS + 1));
}

#[test]
fn r672_the_stakes_are_a_rematch_or_a_double_or_nothing_and_nothing_else() {
    assert_eq!(stakes_of(Some(1.0)), Some(STAKE_NORMAL));
    assert_eq!(stakes_of(Some(2.0)), Some(STAKE_DOUBLE));
    for other in [None, Some(0.0), Some(3.0), Some(1.5), Some(f64::NAN)] {
        assert_eq!(stakes_of(other), None, "{other:?}");
    }
}

#[test]
fn r672_r1638000_an_offer_is_refused_before_it_is_recorded_in_the_order_stakes_state_kind_cards() {
    let ok = OfferFacts {
        stakes: STAKE_NORMAL,
        automated_seat: false,
        ranked: Some(false),
        finished: true,
        series_game: false,
        catalog_current: true,
    };
    assert_eq!(check_offer(&ok), Ok(()));
    let nothing_holds = OfferFacts {
        stakes: STAKE_DOUBLE,
        automated_seat: false,
        ranked: None,
        finished: false,
        series_game: true,
        catalog_current: false,
    };
    assert_eq!(check_offer(&nothing_holds), Err(RematchRefusal::DoubleRequiresRanked));
    let ranked_double = OfferFacts { ranked: Some(true), ..nothing_holds.clone() };
    assert_eq!(check_offer(&ranked_double), Err(RematchRefusal::MatchNotFinished));
    let finished = OfferFacts { finished: true, ..ranked_double };
    assert_eq!(check_offer(&finished), Err(RematchRefusal::SeriesGame));
    let not_series = OfferFacts { series_game: false, ..finished };
    assert_eq!(check_offer(&not_series), Err(RematchRefusal::UpdateRequired));
}

#[test]
fn r8804000_a_token_s_seat_refuses_an_offer_before_every_other_reason() {
    for stakes in [STAKE_NORMAL, STAKE_DOUBLE] {
        for ranked in [None, Some(false), Some(true)] {
            let all_fail = OfferFacts {
                stakes,
                automated_seat: true,
                ranked,
                finished: false,
                series_game: true,
                catalog_current: false,
            };
            assert_eq!(check_offer(&all_fail), Err(RematchRefusal::AutomatedSeat), "{all_fail:?}");
            let only_the_seat =
                OfferFacts { finished: true, series_game: false, catalog_current: true, ..all_fail };
            assert_eq!(check_offer(&only_the_seat), Err(RematchRefusal::AutomatedSeat), "{only_the_seat:?}");
        }
    }
    // The same facts with no token's seat are refused as ever.
    let no_token = OfferFacts {
        stakes: STAKE_DOUBLE,
        automated_seat: false,
        ranked: None,
        finished: false,
        series_game: true,
        catalog_current: false,
    };
    assert_eq!(check_offer(&no_token), Err(RematchRefusal::DoubleRequiresRanked));
}

#[test]
fn r672_two_equal_offers_make_exactly_one_game_with_the_leans_of_both_seats() {
    let mut book = RematchBook::default();
    let first = book.offer("m1", Some(END), P1, STAKE_NORMAL, Some(LeanPick::Newest), END + 1, "g1");
    assert_eq!(first, OfferOutcome::Waiting { answered: None });
    let second =
        book.offer("m1", Some(END), P2, STAKE_NORMAL, Some(LeanPick::Set(SetName::Core)), END + 2, "g2");
    let OfferOutcome::Claimed { match_id, generation, leans } = second else { panic!("{second:?}") };
    assert_eq!(match_id, "g2");
    assert_eq!(leans, (Some(LeanPick::Newest), Some(LeanPick::Set(SetName::Core))));
    // R5296000: while the create runs, a third offer waits with no id and claims nothing.
    let midway = book.offer("m1", Some(END), P1, STAKE_NORMAL, None, END + 3, "g3");
    assert_eq!(midway, OfferOutcome::Waiting { answered: None });
    assert_eq!(book.seen("m1", P1, END + 3).match_id, None);
    book.made("m1", generation, "g2");
    let third = book.offer("m1", Some(END), P1, STAKE_NORMAL, None, END + 4, "g4");
    assert_eq!(third, OfferOutcome::Waiting { answered: Some("g2".to_string()) });
    let seen = book.seen("m1", P1, END + 4);
    assert_eq!(seen.match_id.as_deref(), Some("g2"));
    assert_eq!((seen.you_offered, seen.opponent_offer), (Some(STAKE_NORMAL), Some(STAKE_NORMAL)));
}

#[test]
fn r672_unequal_stakes_wait_and_a_changed_mind_meets_the_other_offer() {
    let mut book = book_with(&[(P1, STAKE_NORMAL)], END + 1);
    let mismatch = book.offer("m1", Some(END), P2, STAKE_DOUBLE, None, END + 2, "g2");
    assert_eq!(mismatch, OfferOutcome::Waiting { answered: None });
    let seen = book.seen("m1", P2, END + 2);
    assert_eq!((seen.you_offered, seen.opponent_offer), (Some(STAKE_DOUBLE), Some(STAKE_NORMAL)));
    assert_eq!(seen.match_id, None);
    let agreed = book.offer("m1", Some(END), P2, STAKE_NORMAL, None, END + 3, "g3");
    assert!(matches!(agreed, OfferOutcome::Claimed { .. }), "{agreed:?}");
}

#[test]
fn r2685000_an_offer_past_the_finished_matchs_window_lapses_and_records_nothing() {
    let mut book = RematchBook::default();
    let late = END + REMATCH_OFFER_TTL_MS + 1;
    assert_eq!(
        book.offer("m1", Some(END), P1, STAKE_NORMAL, None, late, "g1"),
        OfferOutcome::Lapsed { answered: None }
    );
    assert!(book.is_empty());
    assert_eq!(
        book.offer("m1", None, P1, STAKE_NORMAL, None, END, "g1"),
        OfferOutcome::Lapsed { answered: None }
    );
    assert!(book.is_empty());
}

#[test]
fn r2685000_an_old_offer_cannot_meet_a_new_one_but_a_game_made_inside_the_window_keeps_its_id() {
    let mut book = book_with(&[(P1, STAKE_NORMAL)], END + 1);
    let late = END + REMATCH_OFFER_TTL_MS + 1;
    assert_eq!(
        book.offer("m1", Some(END), P2, STAKE_NORMAL, None, late, "g2"),
        OfferOutcome::Lapsed { answered: None }
    );
    assert!(book.is_empty());

    let mut made = made_book(END + 1);
    assert_eq!(
        made.offer("m1", Some(END), P1, STAKE_NORMAL, None, late, "g9"),
        OfferOutcome::Lapsed { answered: Some("g1".to_string()) }
    );
    assert_eq!(made.len(), 1);
}

/// R5296000: the claim names no game while it is held, and only the entry's own generation gives it back.
#[test]
fn a_failed_create_clears_the_claim_of_that_entry_only() {
    let mut book = RematchBook::default();
    book.offer("m1", Some(END), P1, STAKE_NORMAL, None, END + 1, "g1");
    let OfferOutcome::Claimed { generation, .. } =
        book.offer("m1", Some(END), P2, STAKE_NORMAL, None, END + 2, "g2")
    else {
        panic!("a game was claimed")
    };
    let seen = book.seen("m1", P1, END + 3);
    assert_eq!(
        (seen.you_offered, seen.opponent_offer, seen.match_id),
        (Some(STAKE_NORMAL), Some(STAKE_NORMAL), None)
    );
    book.release("m1", generation + 1);
    assert_eq!(
        book.offer("m1", Some(END), P1, STAKE_NORMAL, None, END + 3, "g3"),
        OfferOutcome::Waiting { answered: None }
    );
    book.release("m1", generation);
    assert_eq!(book.seen("m1", P1, END + 4).match_id, None);
    let again = book.offer("m1", Some(END), P1, STAKE_NORMAL, None, END + 4, "g4");
    assert!(matches!(again, OfferOutcome::Claimed { .. }), "{again:?}");
}

/// R5296000: a pair's game is published by `made` for that pair's generation, and no read names it before.
#[test]
fn r5296000_a_pair_publishes_no_id_until_made_for_that_generation() {
    let mut book = book_with(&[(P1, STAKE_NORMAL)], END + 1);
    let OfferOutcome::Claimed { generation, .. } =
        book.offer("m1", Some(END), P2, STAKE_NORMAL, None, END + 2, "g2")
    else {
        panic!("a game was claimed")
    };
    assert_eq!(book.seen("m1", P1, END + 2).match_id, None);
    assert_eq!(book.seen("m1", P2, END + 2).match_id, None);
    book.made("m1", generation + 1, "g9");
    assert_eq!(book.seen("m1", P1, END + 2).match_id, None);
    book.made("m1", generation, "g2");
    assert_eq!(book.seen("m1", P1, END + 3).match_id.as_deref(), Some("g2"));
    assert_eq!(book.seen("m1", P2, END + 3).match_id.as_deref(), Some("g2"));
    book.release("m1", generation);
    assert_eq!(
        book.offer("m1", Some(END), P2, STAKE_NORMAL, None, END + 4, "g4"),
        OfferOutcome::Waiting { answered: Some("g2".to_string()) }
    );
}

/// R5296000: an offer during a create records its stakes, answers no id and claims nothing until released.
#[test]
fn r5296000_an_offer_landing_mid_create_waits_with_no_id_and_claims_nothing() {
    let mut book = book_with(&[(P1, STAKE_NORMAL)], END + 1);
    let OfferOutcome::Claimed { generation, .. } =
        book.offer("m1", Some(END), P2, STAKE_NORMAL, None, END + 2, "g2")
    else {
        panic!("a game was claimed")
    };
    assert_eq!(
        book.offer("m1", Some(END), P2, STAKE_NORMAL, None, END + 3, "g3"),
        OfferOutcome::Waiting { answered: None }
    );
    assert_eq!(
        book.offer("m1", Some(END), P1, STAKE_DOUBLE, None, END + 4, "g4"),
        OfferOutcome::Waiting { answered: None }
    );
    assert_eq!(book.seen("m1", P2, END + 4).opponent_offer, Some(STAKE_DOUBLE));
    book.release("m1", generation);
    let again = book.offer("m1", Some(END), P1, STAKE_NORMAL, None, END + 5, "g5");
    assert!(matches!(again, OfferOutcome::Claimed { .. }), "{again:?}");
}

/// R5296000: the sweep keeps an entry whose create is in flight until `made` or `release` names it.
#[test]
fn r5296000_an_entry_whose_create_is_in_flight_outlives_the_sweep_a_read_and_a_late_offer() {
    let mut book = book_with(&[(P1, STAKE_NORMAL)], END + 1);
    let OfferOutcome::Claimed { generation, .. } =
        book.offer("m1", Some(END), P2, STAKE_NORMAL, None, END + 1, "g1")
    else {
        panic!("a game was claimed")
    };
    let late = END + 1 + REMATCH_OFFER_TTL_MS + 1;
    assert_eq!(book.sweep(late, |_| false), 0);
    let seen = book.seen("m1", P1, late);
    assert_eq!(
        (seen.you_offered, seen.opponent_offer, seen.match_id),
        (Some(STAKE_NORMAL), Some(STAKE_NORMAL), None)
    );
    assert_eq!(
        book.offer("m1", Some(END), P1, STAKE_NORMAL, None, late, "g9"),
        OfferOutcome::Lapsed { answered: None }
    );
    assert_eq!(book.len(), 1);
    book.made("m1", generation, "g1");
    assert_eq!(book.seen("m1", P2, late).match_id.as_deref(), Some("g1"));
    assert_eq!(book.sweep(late, |_| false), 1);
}

#[test]
fn an_entry_whose_latest_offer_is_stale_is_dropped_when_read_but_one_with_a_game_stays() {
    let mut book = book_with(&[(P1, STAKE_NORMAL)], END + 1);
    let stale = END + 1 + REMATCH_OFFER_TTL_MS + 1;
    assert_eq!(book.seen("m1", P1, stale).you_offered, None);
    assert!(book.is_empty());

    let mut made = made_book(END + 1);
    assert_eq!(made.seen("m1", P1, stale).match_id.as_deref(), Some("g1"));
    assert_eq!(made.len(), 1);
}

/// R2685000: the window is the match's end to the TTL inclusive; a read past it drops the unmet entry.
#[test]
fn r2685000_an_offer_at_the_windows_end_is_still_read_and_dropped_after() {
    let mut book = book_with(&[(P1, STAKE_NORMAL)], END);
    book.offer("m2", Some(END), P1, STAKE_NORMAL, None, END, "g1");
    assert_eq!((book.len(), book.is_empty()), (2, false));
    let edge = END + REMATCH_OFFER_TTL_MS;
    assert!(book.seen("m1", P1, edge).you_offered.is_some());
    assert_eq!(book.len(), 2);
    assert!(book.seen("m1", P1, edge + 1).you_offered.is_none());
    assert_eq!(book.len(), 1);
}

#[test]
fn the_sweep_drops_old_entries_with_no_live_host_and_keeps_the_rest() {
    let mut book = book_with(&[(P1, STAKE_NORMAL)], END + 1);
    book.offer("m2", Some(END), P1, STAKE_NORMAL, None, END + 1, "g1");
    let stale = END + 1 + REMATCH_OFFER_TTL_MS + 1;
    assert_eq!(book.sweep(END + 2, |_| false), 0);
    assert_eq!(book.sweep(stale, |id| id == "m2"), 1);
    assert_eq!(book.len(), 1);
    assert_eq!(book.sweep(stale, |_| false), 1);
    assert!(book.is_empty());
}

#[test]
fn the_book_reads_back_from_json() {
    let mut book = book_with(&[(P1, STAKE_NORMAL)], END + 1);
    book.offer("m2", Some(END), P2, STAKE_DOUBLE, Some(LeanPick::Newest), END + 1, "g1");
    let json = serde_json::to_string(&book).expect("the book serializes");
    let back: RematchBook = serde_json::from_str(&json).expect("the book reads back");
    assert_eq!(back, book);
}

/// R672, R1372: a seat offering again is held to its latest offer, lean included; the game is made from the
/// leans of the offers that met (implicit-states §14 O6).
#[test]
fn a_seat_that_offers_again_is_held_to_its_latest_lean() {
    let mut book = RematchBook::default();
    book.offer("m1", Some(END), P1, STAKE_NORMAL, Some(LeanPick::Newest), END + 1, "g1");
    let again = book.offer("m1", Some(END), P1, STAKE_NORMAL, None, END + 2, "g2");
    assert_eq!(again, OfferOutcome::Waiting { answered: None });
    let met =
        book.offer("m1", Some(END), P2, STAKE_NORMAL, Some(LeanPick::Set(SetName::Core)), END + 3, "g3");
    let OfferOutcome::Claimed { match_id, leans, .. } = met else { panic!("{met:?}") };
    assert_eq!(match_id, "g3");
    assert_eq!(leans, (None, Some(LeanPick::Set(SetName::Core))));
}

/// R2685000: a clock before the match's end is outside the window: a pre-end read sweeps and
/// drops the entry, and an offer there lapses recording nothing.
#[test]
fn r2685000_a_pre_end_clock_sweeps_and_lapses_the_rematch_entry() {
    let mut swept = book_with(&[(P1, STAKE_NORMAL)], END);
    assert_eq!(swept.sweep(END - 1, |_| false), 1);
    assert!(swept.is_empty());

    let mut read = book_with(&[(P1, STAKE_NORMAL)], END);
    let seen = read.seen("m1", P1, END - 1);
    assert_eq!((seen.you_offered, seen.opponent_offer, seen.match_id), (None, None, None));
    assert!(read.is_empty());

    let mut lapsed = book_with(&[(P1, STAKE_NORMAL)], END);
    assert_eq!(
        lapsed.offer("m1", Some(END), P2, STAKE_NORMAL, None, END - 1, "g2"),
        OfferOutcome::Lapsed { answered: None }
    );
    assert!(lapsed.is_empty());
}

/// R2685000: a call whose clock was read a moment before another seat's offer landed (the server reads
/// its clock before it locks the book) still meets that offer: it neither drops nor misses it.
#[test]
fn r2685000_a_clock_read_just_before_a_recorded_offer_keeps_it() {
    let mut read = book_with(&[(P1, STAKE_NORMAL)], END + 5);
    let seen = read.seen("m1", P2, END + 4);
    assert_eq!(seen.opponent_offer, Some(STAKE_NORMAL));
    assert_eq!(read.len(), 1);

    let mut met = book_with(&[(P1, STAKE_NORMAL)], END + 5);
    let outcome = met.offer("m1", Some(END), P2, STAKE_NORMAL, None, END + 4, "g2");
    assert!(matches!(outcome, OfferOutcome::Claimed { .. }), "{outcome:?}");
}

/// R2685000: a read past the window drops an unmet entry (implicit-states §14 O10).
#[test]
fn r2685000_a_read_past_the_window_drops_an_unmet_offer() {
    let mut book = book_with(&[(P1, STAKE_NORMAL)], END + 5);
    let past = END + REMATCH_OFFER_TTL_MS + 1;
    let seen = book.seen("m1", P2, past);
    assert_eq!((seen.you_offered, seen.opponent_offer, seen.match_id), (None, None, None));
    assert!(book.is_empty());
}

/// R3694000: a game made in the window's last moment survives the sweep, so the result screen's last status
/// read finds it (implicit-states §14 O14).
#[test]
fn r3694000_a_game_claimed_at_the_windows_last_moment_survives_the_sweep_at_its_end() {
    let last = END + REMATCH_OFFER_TTL_MS;
    let mut book = made_book(last);
    assert_eq!(book.sweep(last + 1, |_| false), 0);
    assert_eq!(book.seen("m1", P1, last + 1).match_id.as_deref(), Some("g1"));
    assert_eq!(book.seen("m1", P2, last + 1).match_id.as_deref(), Some("g1"));
}

/// O18: an offer newer than the sweep's clock is kept.
#[test]
fn r3694000_a_sweep_whose_clock_was_read_before_an_offer_keeps_it() {
    let mut book = book_with(&[(P1, STAKE_NORMAL)], END + 5);
    assert_eq!(book.sweep(END + 4, |_| false), 0);
    assert_eq!(book.seen("m1", P2, END + 5).opponent_offer, Some(STAKE_NORMAL));
}

fn finished() -> FinishedSeats {
    let slots = |name: &str| DeckSlots {
        table: Some(format!("table-{name}")),
        field: None,
        card_back: Some(format!("back-{name}")),
    };
    FinishedSeats {
        players: ("alice".to_string(), "bob".to_string()),
        decks: (vec!["a1".to_string(), "a2".to_string()], vec!["b1".to_string(), "b2".to_string()]),
        portraits: Some(("vanilla".to_string(), "nightowl".to_string())),
        slots: Some((slots("alice"), slots("bob"))),
    }
}

#[test]
fn r1989000_a_best_of_1_rematch_swaps_the_seats_with_each_profiles_deck_portrait_and_slots() {
    let (first, second) = next_seats(&finished(), false, "seed", (None, None), None);
    assert_eq!((first.profile_id.as_str(), first.player), ("bob", P1));
    assert_eq!((second.profile_id.as_str(), second.player), ("alice", P2));
    assert_eq!(first.deck, vec!["b1", "b2"]);
    assert_eq!(second.deck, vec!["a1", "a2"]);
    assert_eq!(first.portrait.as_deref(), Some("nightowl"));
    assert_eq!(second.portrait.as_deref(), Some("vanilla"));
    assert_eq!(first.deck_slots.as_ref().and_then(|slots| slots.table.as_deref()), Some("table-bob"));
    assert_eq!(second.deck_slots.as_ref().and_then(|slots| slots.card_back.as_deref()), Some("back-alice"));
    let bare = FinishedSeats { portraits: None, slots: None, ..finished() };
    let (first, second) = next_seats(&bare, false, "seed", (None, None), None);
    assert_eq!(
        (first.portrait, first.deck_slots, second.portrait, second.deck_slots),
        (None, None, None, None)
    );
}

#[test]
fn r1372_r924000_an_all_random_rematch_deals_fresh_decks_and_portraits_and_wears_no_frozen_slots() {
    jackioh_cards::register_all();
    let (first, second) = next_seats(&finished(), true, "seed", (Some(LeanPick::Newest), None), None);
    assert_eq!((first.profile_id.as_str(), second.profile_id.as_str()), ("bob", "alice"));
    assert_eq!(first.deck.len(), jackioh_engine::DECK_SIZE as usize);
    assert_eq!(second.deck.len(), jackioh_engine::DECK_SIZE as usize);
    assert_ne!(first.deck, vec!["b1", "b2"]);
    assert!(first.portrait.is_some() && second.portrait.is_some());
    assert_eq!((first.deck_slots, second.deck_slots), (None, None));
    let again = next_seats(&finished(), true, "seed", (Some(LeanPick::Newest), None), None);
    assert_eq!((first.deck.clone(), second.deck.clone()), (again.0.deck, again.1.deck));
    let other = next_seats(&finished(), true, "seed", (None, Some(LeanPick::Set(SetName::Core))), None);
    assert_ne!(other.0.deck, first.deck);
}

/// R9288000: an All Random rematch and a ladder bot's random deck are a player's deal, primed.
#[test]
fn r9288000_a_rematch_and_a_ladder_bot_are_dealt_primed_decks() {
    jackioh_cards::register_all();
    let deal = |seed: &str| {
        let mut rng = jackioh_engine::Rng::new(seed, 0);
        jackioh_ai::build_ai_deck(&mut rng, jackioh_engine::DECK_SIZE, &jackioh_ai::AiDeckOptions::player())
    };
    let (first, second) = next_seats(&finished(), true, "r9288000", (None, None), None);
    assert_eq!((first.deck, second.deck), (deal("r9288000:p1-deck"), deal("r9288000:p2-deck")));
    let bot = jackioh_shared::bots::pool::deal_bot_deck("r9288000-bot", None, 0.0, None);
    assert_eq!(bot, deal("r9288000-bot"));
}

#[test]
fn r6370000_next_seats_deals_both_seats_in_the_format() {
    jackioh_cards::register_all();
    for format in Format::ALL {
        // A lean inside the format leans there; one outside it deals with no lean rather than panic.
        let outside =
            jackioh_engine::SHIPPED_SETS.iter().copied().find(|set| !format.holds(*set)).map(LeanPick::Set);
        let (first, second) =
            next_seats(&finished(), true, "r6370000", (Some(LeanPick::Newest), outside), Some(*format));
        for seat in [&first, &second] {
            assert_eq!(seat.deck.len(), jackioh_engine::DECK_SIZE as usize, "{format}");
            for id in &seat.deck {
                let set = jackioh_engine::catalog::def_of(None, id).set;
                assert!(format.holds(set), "{format}: {id} is of {set}");
            }
        }
        // No format is the deal R6370000 leaves alone.
        let unformatted = next_seats(&finished(), true, "r6370000", (Some(LeanPick::Newest), None), None);
        assert_eq!(unformatted.0.deck.len(), jackioh_engine::DECK_SIZE as usize);
    }
}
