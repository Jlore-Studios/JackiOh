//! C+ #54 Book of Books (SPEC §8.7 row 54, §6.1, §2.4, R74, R97, R386).
//! Non-token Books of every set (R380) but this one (R387), no repeat until the pool runs out (R3563000);
//! `costOverride` 0 and Temporary (R637), so an unplayed Book is discarded at turn end; the hand cap burns
//! extras. `addRandomFromCatalog` prices only a card that reached the hand (R4). R5482001: the count is one
//! even draw of 1 or 2 from the match rng, as C+ #53 rolled through v0.5.9f; Lucky X (§6.1) rolls X more
//! times keeping the most: Radiant prints Lucky 1, read off the running card (R1438), beside its
//! controller's Luck (R987). The high end is the declared `most` (R8854001).
//! `script_before_5482` keeps the declared `books`, 2 (R767000).

use jackioh_engine::effects::add_random_from_catalog;
use jackioh_engine::prelude::*;

pub const ID: &str = "classicplus-054";

/// R5482001: the printed "1-2".
const FEWEST_BOOKS: i32 = 1;
const MOST_BOOKS: i32 = 2;

fn lucky_of(ctx: &EffectContext<'_>) -> i32 {
    ctx.live_self().map_or(0, |card| lucky_on(&*ctx.state, card))
}

fn roll_of(rng: &mut Rng, most: i32) -> i32 {
    FEWEST_BOOKS + rng.int(most - FEWEST_BOOKS + 1)
}

fn add_books(ctx: &EffectContext<'_>, radiant: bool, count: i32) -> Effect {
    let args = json!({
        "query": { "tags": ["Book"] },
        "count": count,
        // "Each costs (0)": the declared `setCost` (R386).
        "costOverride": param(ctx, "setCost"),
        "radiant": radiant,
    });
    add_random_from_catalog(json_as(crate::query::with_temporary(args, param_or(ctx, "temporary", 1))))
}

fn book_of_books(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
        // R987: the controller's Luck rolls too.
            let lucky = lucky_of(ctx) + luck_of(&*ctx.state, ctx.controller);
        // R5236020: a net luck below 0 rolls again, keeping the worst.
            let most = param_or(&*ctx, "most", MOST_BOOKS).max(FEWEST_BOOKS);
            let count = if lucky != 0 {
                ctx.rng.lucky(lucky, |rng| roll_of(rng, most), |a, b| a.max(b))
            } else {
                roll_of(&mut *ctx.rng, most)
            };
            let told = ChanceRoll::range(count, lucky, FEWEST_BOOKS, most, |count| format!("Add {count}"));
            vec![report_chance(told), add_books(ctx, radiant, count)]
        })),
        ..Script::default()
    }
}

/// The declared `books`, 2, with no roll (R2657006: read as the 2 it printed).
fn books_before_5482(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| vec![add_books(ctx, radiant, param_or(&*ctx, "books", MOST_BOOKS))])),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: book_of_books(false),
        radiant: book_of_books(true),
    }
}

/// R767000: through issue #5482 the card added its declared `books`; `KEPT_SCRIPTS` folds those replays under it.
pub fn script_before_5482() -> CardScripts {
    CardScripts {
        base: books_before_5482(false),
        radiant: books_before_5482(true),
    }
}

// C+ #54 Book of Books (SPEC §8.7 row 54, R97, R5482001).
#[cfg(test)]
mod tests {
    use crate::testing::*;

    const BOOK: &str = "classicplus-054";

    fn book(radiant: bool, seed: Option<&str>, fillers: Option<usize>) -> Scenario {
        let mut hand = vec![json!({ "def": BOOK, "radiant": radiant })];
        hand.extend((0..fillers.unwrap_or(1)).map(|_| json!(FILLER)));
        scenario(json!({
            "seed": seed.unwrap_or("book-of-books"),
            "p1": { "hand": hand },
            "p2": { "hand": [FILLER] },
        }))
    }

    fn added(s: &Scenario) -> Vec<(String, String)> {
        s.last_events()
            .iter()
            .filter_map(|event| match event {
                GameEvent::AddedToHand { player: PlayerId::P1, instance_id, def_id, .. } => {
                    Some((instance_id.clone(), def_id.clone()))
                }
                _ => None,
            })
            .collect()
    }

    fn added_cards(s: &Scenario) -> Vec<CardInstance> {
        added(s).iter().map(|(id, _)| s.card(id).clone()).collect()
    }

    fn rolled(radiant: bool, seed: &str) -> usize {
        let mut s = book(radiant, Some(seed), None);
        s.play(BOOK, json!({}));
        added(&s).len()
    }

    fn played_rolling(radiant: bool, prefix: &str, count: usize, fillers: Option<usize>) -> Scenario {
        let seed = seed_where(prefix, |seed| rolled(radiant, seed) == count);
        let mut s = book(radiant, Some(&seed), fillers);
        s.play(BOOK, json!({}));
        s
    }

    /// C #55 Book of Wildfire, which its owner's turn's end Replaces by another Book under a fresh id (R671).
    const WILDFIRE: &str = "classic-055";

    /// `played_rolling` with 2 Books on the first seed of `prefix` whose Books hold no Wildfire (#848).
    fn played_adding_two_but_no_wildfire(radiant: bool, prefix: &str) -> Scenario {
        let seed = seed_where(prefix, |seed| {
            let mut s = book(radiant, Some(seed), None);
            s.play(BOOK, json!({}));
            let books = added(&s);
            books.len() == 2 && books.iter().all(|(_, def_id)| def_id != WILDFIRE)
        });
        let mut s = book(radiant, Some(&seed), None);
        s.play(BOOK, json!({}));
        s
    }

    fn own_hand(s: &Scenario) -> Vec<CardView> {
        match s.view(PlayerId::P1).you.hand {
            HandView::Cards(cards) => cards,
            HandView::Count { .. } => Vec::new(),
        }
    }

    fn is_hidden(event: &GameEvent) -> bool {
        matches!(event, GameEvent::AddedToHand { instance_id, def_id, .. } if instance_id == "hidden" && def_id == "hidden")
    }

    fn twos_of(radiant: bool, prefix: &str, seeds: usize) -> usize {
        let mut twos = 0;
        for n in 0..seeds {
            let count = rolled(radiant, &format!("{prefix}-{n}"));
            assert!((1..=2).contains(&count), "{prefix}-{n}: {count} Books");
            if count == 2 {
                twos += 1;
            }
        }
        twos
    }

    mod base {
        use super::*;

        #[test]
        fn r5482001_adds_1_or_2_random_books_to_your_hand_each_costing_0() {
            for count in [1, 2] {
                let s = played_rolling(false, "r5482001-adds", count, None);
                let books = added_cards(&s);
                assert_eq!(books.len(), count);
                for card in &books {
                    assert_eq!(card.zone.z(), ZoneName::Hand);
                    assert!(def_of(Some(s.state()), &card.def_id).tags.contains(&Tag::Book));
                    assert_eq!(card.cost_override, Some(0));
                    assert!(!card.radiant);
                }
                let mine = own_hand(&s);
                assert!(books.iter().all(|card| mine.iter().any(|view| view.instance_id == card.id && view.cost == 0)));
            }
        }

        #[test]
        fn r5482001_one_book_and_two_come_up_about_evenly() {
            crate::register_all();
            let twos = twos_of(false, "r5482001-odds", 400);
            assert!((160..=240).contains(&twos), "{twos} of 400 added two");
        }

        #[test]
        fn r5482001_a_given_lucky_adds_a_roll() {
            crate::register_all();
            let twos = |lucky: bool| -> usize {
                let mut found = 0;
                for n in 0..40 {
                    let mut s = book(false, Some(&format!("r5482001-luck-{n}")), None);
                    if lucky {
                        crate::give_lucky(&mut s, BOOK, 1);
                    }
                    s.play(BOOK, json!({}));
                    if added(&s).len() == 2 {
                        found += 1;
                    }
                }
                found
            };
            assert!(twos(true) > twos(false));
        }

        #[test]
        fn r767000_the_script_kept_from_before_issue_5482_adds_its_declared_2() {
            crate::under_kept(BOOK, super::super::script_before_5482(), || {
                for n in 0..10 {
                    let mut s = book(false, Some(&format!("r5482001-kept-{n}")), None);
                    s.play(BOOK, json!({}));
                    assert_eq!(added(&s).len(), 2, "r5482001-kept-{n}");
                }
            });
        }

        #[test]
        fn r380_r387_over_many_seeds_books_of_several_sets_never_a_token_never_book_of_books() {
            let mut seen: IndexSet<String> = IndexSet::new();
            for i in 0..80 {
                let mut s = book(false, Some(&format!("books-{i}")), None);
                s.play(BOOK, json!({}));
                for (_, def_id) in added(&s) {
                    seen.insert(def_id);
                }
            }
            assert!(!seen.contains(BOOK));
            let pool: Vec<String> = query(&json_as(json!({ "tags": ["Book"] })))
                .iter()
                .map(|entry| entry.id.clone())
                .collect();
            for id in &seen {
                assert!(pool.contains(id), "{id} in the Book pool");
            }
            let fresh = book(false, None, None);
            let sets: IndexSet<SetName> = seen.iter().map(|id| def_of(Some(fresh.state()), id).set).collect();
            assert!(sets.contains(&SetName::Classic));
            assert!(sets.contains(&SetName::ClassicPlus));
            assert!(seen.iter().all(|id| !def_of(Some(fresh.state()), id).token));
        }

        /// R3563000: the Books of one play are different cards while the pool lasts (R60's repeats no longer
        /// stand for a generated card): the pool holds fifteen.
        #[test]
        fn r3563000_the_picks_are_distinct_until_the_pool_runs_out() {
            let mut pairs = 0;
            for i in 0..80 {
                let mut s = book(false, Some(&format!("repeat-{i}")), None);
                s.play(BOOK, json!({}));
                let found = added(&s);
                if found.len() == 2 {
                    pairs += 1;
                    assert_ne!(found[0].1, found[1].1, "repeat-{i}: {found:?}");
                }
            }
            assert!(pairs > 0, "PREMISE: some play added two");
        }

        #[test]
        fn s2_4_r4_a_full_hand_burns_the_books_which_keep_no_0_price() {
            let s = played_rolling(false, "r5482001-burn", 2, Some(9));
            let burned: Vec<String> = collect_events!(s.last_events(), GameEvent::Burned { instance_id, .. } => instance_id.clone());
            assert_eq!(burned.len(), 1);
            let lost = s.card(&burned[0]).clone();
            assert_eq!(lost.zone.z(), ZoneName::Graveyard);
            assert_eq!(lost.cost_override, None);
            // R637: Temporary is for the card's stay in a hand, so a burned Book carries none.
            assert_eq!(lost.granted_keywords, Vec::<Keyword>::new());
            assert_eq!(added(&s).len(), 1);
        }

        #[test]
        fn r637_each_book_is_temporary_discarded_from_your_hand_at_the_end_of_your_turn_the_filler_kept() {
            let mut s = played_adding_two_but_no_wildfire(false, "r5482001-temporary");
            let books = added_cards(&s);
            assert_eq!(books.len(), 2);
            for card in &books {
                assert_eq!(card.granted_keywords, vec![Keyword::TEMPORARY]);
            }
            let view = own_hand(&s);
            assert!(books.iter().all(|card| view.iter().any(|entry| {
                entry.instance_id == card.id
                    && entry.keywords.as_ref().is_some_and(|keywords| keywords.contains(&Keyword::TEMPORARY))
            })));

            s.end_turn();
            for card in &books {
                assert_eq!(s.card(&card.id).zone.z(), ZoneName::Graveyard);
            }
            let hand = def_ids(&s.hand(PlayerId::P1));
            assert_eq!(hand, vec![FILLER.to_string()]);
        }

        #[test]
        fn r97_the_opponent_sees_the_adds_under_the_sentinel() {
            let mut s = book(false, None, None);
            s.play(BOOK, json!({}));
            let ids: Vec<String> = added(&s).into_iter().map(|(id, _)| id).collect();
            assert!(!ids.is_empty(), "PREMISE: a Book was added");
            let theirs = s.view(PlayerId::P2);
            let events: Vec<&GameEvent> = theirs
                .events
                .iter()
                .filter(|event| matches!(event, GameEvent::AddedToHand { player: PlayerId::P1, .. }))
                .collect();
            assert_eq!(events.len(), ids.len());
            for event in events {
                assert!(is_hidden(event));
            }
            let text = serde_json::to_string(&theirs).unwrap();
            for id in &ids {
                assert!(!text.contains(&format!("\"{id}\"")));
            }
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r5482001_r1438_the_radiant_face_prints_lucky_1_so_two_books_come_up_more_often() {
            crate::register_all();
            let base = twos_of(false, "r5482001-radiant", 200);
            let radiant = twos_of(true, "r5482001-radiant", 200);
            assert!((125..=175).contains(&radiant), "{radiant} of 200 added two");
            assert!(radiant > base, "{radiant} Radiant twos against {base} base");
        }

        #[test]
        fn r74_the_books_are_radiant_and_cost_0_never_book_of_books() {
            for i in 0..30 {
                let mut s = book(true, Some(&format!("rbooks-{i}")), None);
                s.play(BOOK, json!({}));
                let books = added_cards(&s);
                assert!((1..=2).contains(&books.len()));
                for card in &books {
                    assert!(card.radiant);
                    assert_eq!(card.cost_override, Some(0));
                    assert_ne!(card.def_id, BOOK);
                }
            }
        }

        #[test]
        fn r637_the_radiant_books_are_temporary_too() {
            let mut s = played_adding_two_but_no_wildfire(true, "r5482001-rtemporary");
            let books = added_cards(&s);
            assert_eq!(books.len(), 2);
            for card in &books {
                assert_eq!(card.granted_keywords, vec![Keyword::TEMPORARY]);
            }

            s.end_turn();
            for card in &books {
                assert_eq!(s.card(&card.id).zone.z(), ZoneName::Graveyard);
            }
        }

        #[test]
        fn s9_3_the_same_seed_adds_the_same_books() {
            let mut a = book(true, Some("same"), None);
            let mut b = book(true, Some("same"), None);
            a.play(BOOK, json!({}));
            b.play(BOOK, json!({}));
            let defs = |s: &Scenario| -> Vec<String> { added(s).into_iter().map(|(_, def_id)| def_id).collect() };
            assert_eq!(defs(&a), defs(&b));
        }

        #[test]
        fn r386_a_degrade_makes_the_books_cost_1_and_an_upgrade_finds_the_cost_at_its_floor_of_0() {
            let mut s = book(false, None, None);
            assert!(!crate::can_upgrade_number(&s, BOOK, "setCost"));
            assert_eq!(crate::degrade_number(&mut s, BOOK, "setCost"), 1);
            s.play(BOOK, json!({}));
            let made = added_cards(&s);
            assert!(!made.is_empty());
            assert!(made.iter().all(|card| card.cost_override == Some(1)));
        }
    }
}
