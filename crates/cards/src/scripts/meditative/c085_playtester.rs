//! M #85 Playtester (SPEC §8.8 row 85, R62, R2179004, R387, R1161, R386, R767000, R8688001).
//! At its controller's start of turn, one uniform pick of C+ #71 or C+ #72 by the match rng, then
//! `add_to_hand` of {books} copies of it (Radiant: `radiant: true`). Both are named cards, so no pool
//! and no R387. No prompt opens; the opponent sees a hidden card arrive.

use jackioh_engine::prelude::*;

pub const ID: &str = "meditative-085";

/// C+ #71 Book of Buff.
const BUFF_BOOK: &str = "classicplus-071";
/// C+ #72 Book of Nerf.
const NERF_BOOK: &str = "classicplus-072";

/// R2179004: the two Books one pick is made among.
const BOOKS: [&str; 2] = [BUFF_BOOK, NERF_BOOK];

/// v0.5.2's prompt modes, the same labels on both faces.
const BUFF: &str = "Book of Buff";
const NERF: &str = "Book of Nerf";

/// The resume step v0.5.2's mode prompt re-entered (§10.6).
const STEP_BOOK: &str = "book";

fn add_books(ctx: &EffectContext<'_>, id: &str, radiant: bool) -> Vec<Effect> {
    let n = param(ctx, "books").max(0) as usize;
    (0..n)
        .map(|_| add_to_hand(json_as(json!({ "defId": id, "radiant": radiant }))))
        .collect()
}

fn playtester(radiant: bool) -> Script {
    Script {
        start_of_turn: Some(hook(move |ctx| {
            let Some(id) = ctx.rng.pick(&BOOKS).copied() else {
                return vec![];
            };
            add_books(ctx, id, radiant)
        })),
        ..Script::default()
    }
}

/// v0.5.2's face: a mode prompt for its controller (R1161), then the Book chosen.
fn playtester_v0_5_2(radiant: bool) -> Script {
    Script {
        start_of_turn: Some(hook(|_ctx| {
            vec![choose_mode(json_as(json!({
                "options": [BUFF, NERF],
                "step": STEP_BOOK,
                "prompt": "Playtester: choose one",
            })))]
        })),
        resume: IndexMap::from([(
            STEP_BOOK,
            hook(move |ctx| {
                let picked = chosen_options(ctx).into_iter().next();
                let id = match picked.as_deref() {
                    Some(NERF) => NERF_BOOK,
                    _ => BUFF_BOOK,
                };
                add_books(ctx, id, radiant)
            }),
        )]),
        // R8688001: the choice draws the two Books as cards.
        mode_cards: vec![ModeCard::new(BUFF, BUFF_BOOK), ModeCard::new(NERF, NERF_BOOK)],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts { base: playtester(false), radiant: playtester(true) }
}

/// R767000: through v0.5.2 its controller chose the Book.
pub fn script_v0_5_2() -> CardScripts {
    CardScripts { base: playtester_v0_5_2(false), radiant: playtester_v0_5_2(true) }
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const PLAYTESTER: &str = "meditative-085";

    /// p1's Playtester on the field; both sides hold and draw fillers, so turns pass normally.
    fn standing(seed: &str, radiant_face: bool) -> Scenario {
        scenario(json!({
            "seed": seed,
            "p1": {
                "hand": [FILLER],
                "field": [{ "def": PLAYTESTER, "radiant": radiant_face, "lane": 1 }],
                "library": filler(4),
            },
            "p2": idle(),
        }))
    }

    /// The Books p1's start of turn added: the hand cards that are neither `before` nor the turn's draw.
    fn books_added(s: &Scenario, before: &[String]) -> Vec<CardInstance> {
        s.hand(P1)
            .into_iter()
            .filter(|card| !before.contains(&card.id) && BOOKS.contains(&card.def_id.as_str()))
            .collect()
    }

    fn hand_ids(s: &Scenario) -> Vec<String> {
        s.hand(P1).iter().map(|card| card.id.clone()).collect()
    }

    fn option_labels(s: &Scenario) -> Vec<String> {
        s.state()
            .pending
            .as_ref()
            .map(|pending| pending.options.iter().map(|option| option.label.clone()).collect())
            .unwrap_or_default()
    }

    mod m85_playtester {
        use super::*;

        mod base {
            use super::*;

            #[test]
            fn r2179004_your_start_of_turn_adds_one_book_at_random_and_opens_no_prompt() {
                let mut s = standing("playtester", false);
                let before = hand_ids(&s);
                s.start_turn();
                assert_no_prompt(&s);
                let made = books_added(&s, &before);
                assert_eq!(made.len(), 1);
                assert!(!made[0].radiant);
                assert_eq!(s.hand(P1).len(), before.len() + 2);
                // Hidden from the opponent: a count.
                let view: Value = js(&s.view(P2));
                assert_eq!(view["opponent"]["hand"], json!({ "count": s.hand(P1).len() }));
                assert!(!serde_json::to_string(&view["events"]).expect("events").contains(&made[0].def_id));
            }

            #[test]
            fn r2179004_across_seeds_both_books_come_and_the_same_seed_adds_the_same_one() {
                let mut seen: IndexSet<String> = IndexSet::new();
                for n in 0..16 {
                    let mut s = standing(&format!("playtester-{n}"), false);
                    let before = hand_ids(&s);
                    s.start_turn();
                    let made = books_added(&s, &before);
                    let mut again = standing(&format!("playtester-{n}"), false);
                    let again_before = hand_ids(&again);
                    again.start_turn();
                    assert_eq!(def_ids(&made), def_ids(&books_added(&again, &again_before)));
                    seen.extend(def_ids(&made));
                }
                assert_eq!(seen.len(), 2, "{seen:?}");
            }

            #[test]
            fn nothing_at_the_opponents_start_of_turn() {
                let mut s = standing("playtester-foe", false);
                let before = hand_ids(&s);
                s.end_turn();
                assert_no_prompt(&s);
                assert!(books_added(&s, &before).is_empty());
            }

            #[test]
            fn a_full_hand_burns_the_book() {
                let mut s = scenario(json!({
                    "seed": "playtester-full",
                    "p1": {
                        "hand": [FILLER, FILLER, FILLER, FILLER, FILLER, FILLER, FILLER, FILLER, FILLER, FILLER],
                        "field": [{ "def": PLAYTESTER, "lane": 1 }],
                        "library": filler(4),
                    },
                    "p2": idle(),
                }));
                s.start_turn();
                assert!(s.events().iter().any(|event| matches!(event, GameEvent::Burned { .. })));
                assert!(!s.hand(P1).iter().any(|card| BOOKS.contains(&card.def_id.as_str())));
            }

            #[test]
            fn r2179004_r386_books_reads_through_param_and_adds_that_many_of_the_one_picked() {
                crate::register_all();
                let mut s = standing("playtester-param", false);
                crate::upgrade_number(&mut s, PLAYTESTER, "books");
                let before = hand_ids(&s);
                s.start_turn();
                assert_eq!(s.hand(P1).len(), before.len() + 3);
                let made = books_added(&s, &before);
                assert_eq!(made.len(), 2);
                assert_eq!(made[0].def_id, made[1].def_id);
            }
        }

        mod radiant {
            use super::*;

            #[test]
            fn r2179004_radiant_the_book_is_radiant() {
                let mut s = standing("playtester-radiant", true);
                let before = hand_ids(&s);
                s.start_turn();
                assert_no_prompt(&s);
                let made = books_added(&s, &before);
                assert_eq!(made.len(), 1);
                assert!(made[0].radiant);
            }
        }

        /// R767000: kept for the replays of v0.5.2 and before.
        mod v0_5_2 {
            use super::*;

            #[test]
            fn r767000_r1161_a_game_on_v0_5_2_asks_its_controller_and_adds_the_book_chosen() {
                crate::under_kept(PLAYTESTER, script_v0_5_2(), || {
                    let mut s = standing("playtester-kept", false);
                    let before = hand_ids(&s);
                    s.start_turn();
                    let pending = s.state().pending.clone().expect("a prompt is open");
                    assert_eq!(pending.kind, PromptKind::Mode);
                    assert_eq!(option_labels(&s), [BUFF.to_string(), NERF.to_string()]);
                    s.answer(json!(NERF));
                    assert_eq!(def_ids(&books_added(&s, &before)), vec![NERF_BOOK.to_string()]);
                });
            }

            #[test]
            fn r8688001_the_kept_choice_draws_the_two_books_as_cards() {
                crate::under_kept(PLAYTESTER, script_v0_5_2(), || {
                    let mut s = standing("playtester-kept-cards", false);
                    s.start_turn();
                    let Some(PendingView::ForYou(prompt)) = s.view(P1).pending else {
                        panic!("the Choose one is open for its player");
                    };
                    let shown: Vec<Option<String>> = prompt.options.iter().map(|option| option.def_id.clone()).collect();
                    assert_eq!(shown, vec![Some(BUFF_BOOK.to_string()), Some(NERF_BOOK.to_string())]);
                });
            }
        }
    }
}
