//! SPEC §8.14 FvH #102 Diving Gryphon (R5235000, R60, R5261006, R55, R129, R1061, §10.4, §6.3, R172).
//! Death: one uniform pick of the match rng (R60) among its controller's library cards whose keywords, printed
//! or given, hold Rush (§10.4; R5261006), then `draw_from_library` of it (§6.3 Draw: R55, hand cap, cast on
//! draw). The pick is made as the effect applies (`for_each_card`'s read, memoized), so a list a drawn
//! card's question pauses resumes on the same card. No Rush card draws and fatigues nothing (R129).
//! Radiant: the `radiant` rider makes the drawn card Radiant in hand; one cast on draw or burned stays (R1061).

use jackioh_engine::effects::draw_from_library;
use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-102";

/// R5261006: one of the library's Rush cards, picked uniformly by the match rng (R129).
fn random_rush_card(ctx: &mut EffectContext<'_>) -> Vec<String> {
    let rush: Vec<CardInstance> = zone_cards(ctx.state, ctx.controller, OffFieldZone::Library)
        .into_iter()
        .filter(|card| has_keyword(&unit_view(ctx.state, card).keywords, KeywordKind::Rush))
        .collect();
    let picked = if rush.len() <= 1 {
        rush.first().cloned()
    } else {
        ctx.rng.pick(&rush).cloned()
    };
    picked.map(|card| vec![card.id]).unwrap_or_default()
}

fn gryphon(radiant: bool) -> Script {
    Script {
        death: Some(hook(move |_ctx| {
            vec![for_each_card(ForEachCardArgs {
                cards: Arc::new(random_rush_card),
                each: Arc::new(move |id| {
                    draw_from_library(json_as(json!({ "instanceId": id, "radiant": radiant })))
                }),
            })]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: gryphon(false),
        radiant: gryphon(true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const RUSHER: &str = "stand-in (1) 3/3 Rush";
    const OTHER_RUSHER: &str = "stand-in (1) 4/4 Rush";
    const PLAIN: &str = "stand-in (1) 2/2";
    const WALL: &str = "stand-in (1) 1/20";
    const BIG_WALL: &str = "stand-in (1) 2/20";

    fn board(radiant: bool, library: Value) -> Scenario {
        seeded(radiant, "diving-gryphon", library)
    }

    fn seeded(radiant: bool, seed: &str, library: Value) -> Scenario {
        scenario(json!({
            "seed": seed,
            "p1": {
                "field": [{ "def": ID, "lane": 1, "radiant": radiant }],
                "hand": [FILLER],
                "library": library,
            },
            "p2": { "hand": [FILLER], "field": [WALL, BIG_WALL], "library": crate::filler(4) },
        }))
    }

    fn dives(s: &mut Scenario, radiant: bool) {
        let gryphon = s.unit_at(P1, 1);
        let wall = if radiant { s.unit_at(P2, 2) } else { s.unit_at(P2, 1) };
        s.attack(&gryphon, &wall);
        s.expect_in_zone(&gryphon, "graveyard");
    }

    fn drawn(s: &Scenario, def_id: &str) -> Vec<CardInstance> {
        s.hand(P1).into_iter().filter(|card| card.def_id == def_id).collect()
    }

    mod base {
        use super::*;

        #[test]
        fn declares_no_tuned_numbers() {
            assert!(crate::card_def(ID).params.is_none());
        }

        #[test]
        fn rush_reaches_play_it_attacks_a_unit_the_turn_it_is_played() {
            let mut s = scenario(json!({
                "p1": { "hand": [ID, FILLER], "library": crate::filler(4) },
                "p2": { "hand": [FILLER], "field": [PLAIN], "library": crate::filler(4) },
            }));
            s.play(ID, json!({ "zone": 1 }));
            let gryphon = s.unit_at(P1, 1);
            let enemy = s.unit_at(P2, 1);
            s.attack(&gryphon, &enemy);
            s.expect_in_zone(&enemy, "graveyard");
        }

        #[test]
        fn r5261006_its_death_draws_the_rush_card_from_your_deck() {
            let mut s = board(false, json!([FILLER, RUSHER, PLAIN, FILLER]));
            dives(&mut s, false);
            let got = drawn(&s, RUSHER);
            assert_eq!(got.len(), 1, "the Rush card is drawn");
            assert!(!got[0].radiant);
            let library = crate::def_ids(&s.pile(P1, "library"));
            assert_eq!(library, vec![FILLER, PLAIN, FILLER], "the other cards stay where they were");
        }

        #[test]
        fn r5261006_a_rush_card_is_one_of_the_deck_s_rush_cards_at_random() {
            let mut radiant_drawn: Vec<bool> = Vec::new();
            for seed in 0..12 {
                let mut s = scenario(json!({
                    "seed": format!("diving-gryphon-{seed}"),
                    "p1": {
                        "field": [{ "def": ID, "lane": 1 }],
                        "hand": [FILLER],
                        "library": [RUSHER, PLAIN, { "def": RUSHER, "radiant": true }, FILLER],
                    },
                    "p2": { "hand": [FILLER], "field": [WALL], "library": crate::filler(4) },
                }));
                dives(&mut s, false);
                let library = s.pile(P1, "library");
                assert_eq!(library.len(), 3, "one card is drawn");
                let left: Vec<&CardInstance> = library.iter().filter(|card| card.def_id == RUSHER).collect();
                assert_eq!(left.len(), 1, "one of the two Rush cards is drawn");
                let got = drawn(&s, RUSHER);
                assert_eq!(got.len(), 1);
                // The base face leaves the drawn card's face as it was: the Radiant one tells the two apart.
                if !radiant_drawn.contains(&got[0].radiant) {
                    radiant_drawn.push(got[0].radiant);
                }
            }
            assert_eq!(
                radiant_drawn.len(),
                2,
                "either Rush card is drawn, by the seed: {radiant_drawn:?}"
            );
        }

        #[test]
        fn r5261006_a_given_rush_counts() {
            let mut s = scenario(json!({
                "seed": "diving-gryphon-given",
                "p1": {
                    "field": [{ "def": ID, "lane": 1 }],
                    "hand": [FILLER],
                    "library": [FILLER, PLAIN, FILLER],
                },
                "p2": { "hand": [FILLER], "field": [WALL], "library": crate::filler(4) },
            }));
            let plain = must(
                s.pile(P1, "library").into_iter().find(|card| card.def_id == PLAIN),
                "the plain card",
            );
            s.card_mut(&plain).granted_keywords.push(Keyword::Rush);
            dives(&mut s, false);
            s.expect_in_zone(&plain, "hand");
        }

        #[test]
        fn r5261006_with_no_rush_card_in_your_deck_nothing_is_drawn() {
            let mut s = board(false, json!([FILLER, PLAIN]));
            let hand = s.hand(P1).len();
            dives(&mut s, false);
            assert_eq!(s.hand(P1).len(), hand, "nothing drawn");
            assert_eq!(s.pile(P1, "library").len(), 2, "the deck keeps its cards");
            assert_eq!(s.count(GameEventType::Fatigue), 0, "and nothing fatigues");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn rush_reaches_play_it_attacks_a_unit_the_turn_it_is_played() {
            let mut s = scenario(json!({
                "p1": { "hand": [{ "def": ID, "radiant": true }, FILLER], "library": crate::filler(4) },
                "p2": { "hand": [FILLER], "field": [PLAIN], "library": crate::filler(4) },
            }));
            s.play(ID, json!({ "zone": 1 }));
            let gryphon = s.unit_at(P1, 1);
            let enemy = s.unit_at(P2, 1);
            s.attack(&gryphon, &enemy);
            s.expect_in_zone(&enemy, "graveyard");
        }

        #[test]
        fn r5261006_its_death_draws_the_rush_card_and_makes_it_radiant() {
            let mut s = board(true, json!([FILLER, RUSHER, PLAIN]));
            dives(&mut s, true);
            let got = drawn(&s, RUSHER);
            assert_eq!(got.len(), 1, "the Rush card is drawn");
            assert!(got[0].radiant, "and made Radiant");
            assert!(s.hand(P1).iter().filter(|card| card.def_id != RUSHER).all(|card| !card.radiant));
        }

        #[test]
        fn r5261006_the_card_drawn_is_one_of_the_deck_s_rush_cards_at_random() {
            let mut seen: Vec<String> = Vec::new();
            for seed in 0..12 {
                let mut s = seeded(
                    true,
                    &format!("diving-gryphon-radiant-{seed}"),
                    json!([RUSHER, PLAIN, OTHER_RUSHER, FILLER]),
                );
                dives(&mut s, true);
                let got: Vec<CardInstance> = s
                    .hand(P1)
                    .into_iter()
                    .filter(|card| [RUSHER, OTHER_RUSHER].contains(&card.def_id.as_str()))
                    .collect();
                assert_eq!(got.len(), 1, "{seed}: one of the two Rush cards is drawn");
                assert!(got[0].radiant, "{seed}: and made Radiant");
                assert_eq!(s.pile(P1, "library").len(), 3, "{seed}: the rest stay");
                if !seen.contains(&got[0].def_id) {
                    seen.push(got[0].def_id.clone());
                }
            }
            assert_eq!(seen.len(), 2, "either Rush card is drawn, by the seed: {seen:?}");
        }

        #[test]
        fn r5261006_a_given_rush_counts() {
            let mut s = board(true, json!([FILLER, PLAIN, FILLER]));
            let plain = must(
                s.pile(P1, "library")
                    .into_iter()
                    .find(|card| card.def_id == PLAIN),
                "the plain card",
            );
            s.card_mut(&plain).granted_keywords.push(Keyword::Rush);
            dives(&mut s, true);
            s.expect_in_zone(&plain, "hand");
            assert!(s.card(&plain).radiant, "made Radiant");
        }
    }
}
