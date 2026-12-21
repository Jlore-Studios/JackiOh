//! Play again after a finished co-op match (SPEC §13.9, R2092000, R1398000): the host's book. The HTTP round
//! trip is `crates/server/tests/api/duos_again.rs`'s.

use jackioh_engine::LeanPick;
use jackioh_engine::wire::DuosSeat::{A1, A2};
use jackioh_shared::config::REMATCH_OFFER_TTL_MS;
use jackioh_shared::host::again::{AgainBook, AgainClaim, again_window_lapsed, in_again_window};

const END: i64 = 1_700_000_000_000;
const FINISHED: &str = "finished";

#[test]
fn r1398000_the_window_runs_from_the_end_to_the_ttl_inclusive() {
    assert!(!in_again_window(END, END - 1));
    assert!(in_again_window(END, END));
    assert!(in_again_window(END, END + REMATCH_OFFER_TTL_MS));
    assert!(!in_again_window(END, END + REMATCH_OFFER_TTL_MS + 1));
}

/// R3694000: the reapers' retention read lapses only past the window; a clock read before a match ended (a
/// reaper's `now` precedes the step that ends it) is not past it.
#[test]
fn r3694000_the_retention_read_lapses_only_past_the_ttl_never_before_the_end() {
    assert!(!again_window_lapsed(END, END - 1));
    assert!(!again_window_lapsed(END, END));
    assert!(!again_window_lapsed(END, END + REMATCH_OFFER_TTL_MS));
    assert!(again_window_lapsed(END, END + REMATCH_OFFER_TTL_MS + 1));
}

#[test]
fn r2092000_one_seat_waits_and_the_offer_that_completes_the_pair_makes_the_game_with_both_leans() {
    let mut book = AgainBook::default();
    assert_eq!(book.claim(FINISHED, A1, Some(LeanPick::Newest), END), AgainClaim::Done { answered: None });
    let AgainClaim::Make { creating, leans } = book.claim(FINISHED, A2, None, END + 1) else {
        panic!("the offer that completes the pair makes the game")
    };
    assert_eq!(leans, (Some(LeanPick::Newest), None));
    assert_eq!(book.claim(FINISHED, A1, None, END + 2), AgainClaim::Wait { creating });
    book.made(FINISHED, creating, "new-match", END + 3);
    book.release(FINISHED, creating);
    assert_eq!(
        book.claim(FINISHED, A1, None, END + 4),
        AgainClaim::Done { answered: Some("new-match".to_string()) }
    );
    let seen = book.seen(FINISHED, A2, END + 4);
    assert!(seen.you_offered && seen.teammate_offered);
    assert_eq!(seen.match_id.as_deref(), Some("new-match"));
}

#[test]
fn a_create_whose_claim_is_given_back_lets_the_next_offer_make_the_game_itself() {
    let mut book = AgainBook::default();
    book.claim(FINISHED, A1, None, END);
    let AgainClaim::Make { creating, .. } = book.claim(FINISHED, A2, None, END) else {
        panic!("makes the game")
    };
    book.release(FINISHED, creating + 1);
    assert_eq!(book.claim(FINISHED, A1, None, END), AgainClaim::Wait { creating });
    book.release(FINISHED, creating);
    assert!(matches!(book.claim(FINISHED, A1, None, END), AgainClaim::Make { .. }));
}

#[test]
fn a_game_made_after_its_entry_was_swept_remakes_the_entry() {
    let mut book = AgainBook::default();
    book.claim(FINISHED, A1, None, END);
    let AgainClaim::Make { creating, .. } = book.claim(FINISHED, A2, None, END) else {
        panic!("makes the game")
    };
    assert_eq!(book.sweep(END + REMATCH_OFFER_TTL_MS + 1, |_| false), 1);
    book.made(FINISHED, creating, "g", END + REMATCH_OFFER_TTL_MS + 2);
    assert_eq!(book.seen(FINISHED, A1, END + REMATCH_OFFER_TTL_MS + 2).match_id.as_deref(), Some("g"));
}

#[test]
fn r1398000_a_stale_offer_cannot_meet_a_new_one_and_a_lapsed_offer_keeps_only_a_made_game() {
    let mut book = AgainBook::default();
    book.claim(FINISHED, A1, None, END);
    let late = END + REMATCH_OFFER_TTL_MS + 1;
    assert_eq!(book.claim(FINISHED, A2, None, late), AgainClaim::Done { answered: None });
    assert!(!book.seen(FINISHED, A1, late).teammate_offered || book.seen(FINISHED, A2, late).you_offered);
    assert_eq!(book.lapse(FINISHED), None);
    assert!(book.is_empty());
    book.claim(FINISHED, A1, None, END);
    let AgainClaim::Make { creating, .. } = book.claim(FINISHED, A2, None, END) else {
        panic!("makes the game")
    };
    book.made(FINISHED, creating, "kept", END);
    assert_eq!(book.lapse(FINISHED).as_deref(), Some("kept"));
    assert_eq!(book.len(), 1);
}

#[test]
fn the_sweep_keeps_the_entries_a_live_host_holds() {
    let mut book = AgainBook::default();
    book.claim("a", A1, None, END);
    book.claim("b", A1, None, END);
    let stale = END + REMATCH_OFFER_TTL_MS + 1;
    assert_eq!(book.sweep(stale, |id| id == "b"), 1);
    assert_eq!(book.len(), 1);
}

#[test]
fn the_book_reads_back_from_json() {
    let mut book = AgainBook::default();
    book.claim(FINISHED, A1, Some(LeanPick::Newest), END);
    let json = serde_json::to_string(&book).expect("serializes");
    assert_eq!(serde_json::from_str::<AgainBook>(&json).expect("reads back"), book);
}

/// R2092000: the book counts the finished matches it holds an entry for; a sweep at the offers' time keeps
/// them.
#[test]
fn r2092000_the_book_counts_its_matches_and_a_fresh_offer_survives_a_sweep() {
    let mut book = AgainBook::default();
    assert!(book.is_empty());
    book.claim("m1", A1, None, END);
    book.claim("m2", A1, None, END);
    assert_eq!((book.len(), book.is_empty()), (2, false));
    assert_eq!(book.sweep(END, |_| false), 0);
    assert_eq!(book.len(), 2);
}

/// R1398000, R2092000: an unanswered offer pairs at exactly REMATCH_OFFER_TTL_MS and lapses 1 ms later.
#[test]
fn r1398000_an_unanswered_offer_still_pairs_at_the_ttl() {
    let mut book = AgainBook::default();
    book.claim(FINISHED, A1, None, END);
    let at_ttl = book.claim(FINISHED, A2, None, END + REMATCH_OFFER_TTL_MS);
    assert!(matches!(at_ttl, AgainClaim::Make { .. }), "{at_ttl:?}");
    let mut late = AgainBook::default();
    late.claim(FINISHED, A1, None, END);
    let past = late.claim(FINISHED, A2, None, END + REMATCH_OFFER_TTL_MS + 1);
    assert!(matches!(past, AgainClaim::Done { answered: None }), "{past:?}");
}

/// R1398000: a clock before the latest offer is not fresh: a pre-end read sweeps and lapses the
/// co-op entry, and a fresh offer there starts a new entry instead of meeting the old one.
#[test]
fn r1398000_a_pre_end_clock_sweeps_and_lapses_the_coop_entry() {
    let mut swept = AgainBook::default();
    swept.claim(FINISHED, A1, None, END);
    assert_eq!(swept.sweep(END - 1, |_| false), 1);
    assert!(swept.is_empty());

    let mut read = AgainBook::default();
    read.claim(FINISHED, A1, None, END);
    let seen = read.seen(FINISHED, A1, END - 1);
    assert!(!seen.you_offered && !seen.teammate_offered);
    assert_eq!(seen.match_id, None);
    assert!(read.is_empty());

    let mut fresh = AgainBook::default();
    fresh.claim(FINISHED, A1, None, END);
    assert_eq!(fresh.claim(FINISHED, A2, None, END - 1), AgainClaim::Done { answered: None });
    let seen = fresh.seen(FINISHED, A2, END - 1);
    assert!(seen.you_offered && !seen.teammate_offered);
}

/// R2092000: publishing keeps the entry holding the claim; a create whose claim it lost remakes it then.
#[test]
fn r2092000_made_keeps_the_entry_its_claim_holds_and_remakes_any_other() {
    let entry_at =
        |book: &AgainBook| serde_json::to_value(book).expect("a book")["entries"][FINISHED]["at"].clone();
    for (offset, kept) in [(0, true), (1, false)] {
        let mut book = AgainBook::default();
        book.claim(FINISHED, A1, None, END);
        let AgainClaim::Make { creating, .. } = book.claim(FINISHED, A2, None, END + 1) else {
            panic!("the pair makes the game")
        };
        book.made(FINISHED, creating + offset, "g1", END + 2);
        assert_eq!(entry_at(&book), if kept { END + 1 } else { END + 2 });
    }
}
