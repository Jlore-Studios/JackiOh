//! SPEC §8.12 S+ #30 Yeah I'm a War Hero (R1420, R3535000; R3553002, R3, R4, §2.1, §2.4, §3.2, R767000).
//! A draw hook: `static_flags.warhero_draws`. `draw_one` reads it off the backrow before the turn's
//! first draw and `add_to_hand`s the §8 "T-warhero-token" token (a hand card, never a summon), the
//! library top staying; Radiant mints a Radiant token. The engine owns R4 (full hand burns it), R3
//! (empty library fatigues) and the setup guard (§2.1). §3.2: destroying the Field Spell ends it. Since
//! #10343 its Cry (R1) draws the declared `draw`: an ordinary draw, so a Warhero Token when it is the turn's first.

use jackioh_engine::effects::draw;
use jackioh_engine::prelude::*;

use crate::live_counts::{on_field, once};

pub const ID: &str = "stinkyscapeplus-030";

/// R3553002: the first draw each turn is a Warhero Token; the source's face picks the token.
fn war_hero(draws: bool) -> Script {
    Script {
        cry: draws.then(|| hook(|ctx| vec![draw(json_as(json!({ "count": param(&*ctx, "draw") })))])),
        static_flags: Some(StaticFlags {
            warhero_draws: Some(true),
            ..StaticFlags::default()
        }),
        preview: Some(on_field(|ctx| {
            [once("The first card you draw each turn", draws_this_turn(ctx.state, ctx.controller) > 0)]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    let base = war_hero(true);
    let radiant = base.clone();
    CardScripts { base, radiant }
}

/// R767000: before #10343 it had no Cry.
pub fn script_before_10343() -> CardScripts {
    let base = war_hero(false);
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const WARHERO: &str = "stinkyscapeplus-t-warhero-token";
    const ANCHOR: &str = "core-010"; // Rapid Replenish: a Spell

    fn standing(radiant: bool, seed: &str, hand: Value, library: Value) -> Scenario {
        scenario(json!({
            "seed": seed,
            "p1": { "backrow": [card_spec(ID, radiant)], "hand": hand, "library": library },
            "p2": idle(),
        }))
    }

    fn warhero_tokens(s: &Scenario, player: PlayerId) -> Vec<CardInstance> {
        s.hand(player)
            .into_iter()
            .filter(|card| card.def_id == WARHERO)
            .collect()
    }

    #[test]
    fn r3553002_its_cry_draws_1_which_is_the_token_when_nothing_was_drawn_this_turn() {
        for radiant in [false, true] {
            let cast = || {
                let mut s = scenario(json!({
                    "seed": "s30-cry",
                    "p1": { "hand": [card_spec(ID, radiant)], "library": [ANCHOR, FILLER], "mana": 10 },
                    "p2": idle(),
                }));
                s.state_mut().players[P1].auto_end_turn = Some(false);
                s.play(ID, json!({}));
                s
            };
            let s = cast();
            let tokens = warhero_tokens(&s, P1);
            assert_eq!((tokens.len(), s.hand(P1).len()), (1, 1), "radiant {radiant}");
            assert_eq!(tokens[0].radiant, radiant);
            assert_eq!(s.pile(P1, "library").len(), 2, "the card replaced stays on top");
            crate::under_kept(ID, script_before_10343(), || {
                assert!(cast().hand(P1).is_empty(), "R767000: no Cry");
            });
        }
    }

    mod base {
        use super::*;

        #[test]
        fn r3553002_the_first_draw_is_a_warhero_token_and_the_library_top_stays() {
            let mut s = standing(false, "s30-first", json!([FILLER]), json!([ANCHOR, FILLER]));

            s.start_turn();

            let tokens = warhero_tokens(&s, P1);
            assert_eq!(tokens.len(), 1);
            assert!(!tokens[0].radiant);
            s.expect_in_zone(&tokens[0], "hand");
            assert_eq!(s.pile(P1, "library").len(), 2);
            s.expect_events(json!(["turnStarted", "drawn", "addedToHand"]));

            s.play(FILLER, json!({}));
            assert!(s.hand(P1).iter().any(|card| card.def_id == ANCHOR));
            assert!(s.pile(P1, "library").is_empty());
            assert!(warhero_tokens(&s, P1).iter().any(|card| card.def_id == WARHERO));
        }

        #[test]
        fn second_draw_is_normal() {
            let mut s = standing(false, "s30-second", json!([FILLER]), json!([ANCHOR, FILLER, FILLER]));
            s.start_turn();
            assert_eq!(warhero_tokens(&s, P1).len(), 1);

            s.play(FILLER, json!({}));

            assert_eq!(warhero_tokens(&s, P1).len(), 1);
            assert!(s.pile(P1, "library").len() == 1);
        }

        #[test]
        fn empty_library_first_draw_fatigues_without_a_token() {
            let mut s = standing(false, "s30-empty", json!([FILLER]), json!([]));
            s.start_turn();
            assert!(warhero_tokens(&s, P1).is_empty());
            assert_eq!(s.state().players.p1.fatigue_count, 1);
            s.expect_health(P1, 29);
        }

        #[test]
        fn full_hand_burns_the_token() {
            let hand = Value::Array((0..HAND_CAP).map(|_| json!(FILLER)).collect());
            let mut s = standing(false, "s30-full", hand, json!([ANCHOR]));
            s.start_turn();
            assert!(warhero_tokens(&s, P1).is_empty(), "no room: the token burns (R4)");
            assert_eq!(s.hand(P1).len(), HAND_CAP as usize);
            assert_eq!(s.pile(P1, "library").len(), 1, "the library top stays");
            assert!(
                s.events().iter().any(|event| matches!(
                    event,
                    GameEvent::Burned { def_id, .. } if def_id == WARHERO
                )),
                "the token burned"
            );
        }

        #[test]
        fn destroying_the_field_spell_ends_it() {
            let mut s = standing(false, "s30-nether", json!([NETHER, FILLER]), json!([ANCHOR, FILLER]));
            s.start_turn();
            assert_eq!(warhero_tokens(&s, P1).len(), 1);
            s.play(NETHER, json!({}));
            s.expect_in_zone(ID, "graveyard");
            s.end_turn();
            s.end_turn();
            assert_eq!(warhero_tokens(&s, P1).len(), 1, "no new token");
            assert!(s.hand(P1).iter().any(|card| card.def_id == ANCHOR));
        }

        #[test]
        fn opponents_draws_are_untouched() {
            let mut s = scenario(json!({
                "seed": "s30-opp",
                "p1": { "backrow": [ID], "hand": [FILLER], "library": [ANCHOR] },
                "p2": { "hand": [FILLER], "library": [ANCHOR, FILLER] },
            }));
            s.end_turn();
            assert!(warhero_tokens(&s, P2).is_empty());
            assert!(s.hand(P2).iter().any(|card| card.def_id == ANCHOR));
            s.end_turn();
            assert_eq!(warhero_tokens(&s, P1).len(), 1);
        }

        #[test]
        fn skipped_cast_on_draw_card_does_not_cast() {
            let mut s = standing(false, "s30-hinder", json!([FILLER]), json!([HINDER, FILLER]));
            s.start_turn();
            assert_eq!(warhero_tokens(&s, P1).len(), 1);
            assert!(
                !s.events().iter().any(|event| matches!(event, GameEvent::CardPlayed { .. })),
                "Hinder stayed on top, uncast"
            );
            assert_eq!(s.pile(P1, "library").len(), 2);
            assert_eq!(s.pile(P1, "library")[0].def_id, HINDER);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn radiant_face_gives_a_radiant_token() {
            let mut s = standing(true, "s30-radiant", json!([FILLER]), json!([ANCHOR]));
            s.start_turn();
            let tokens = warhero_tokens(&s, P1);
            assert_eq!(tokens.len(), 1);
            assert!(tokens[0].radiant, "a Radiant Warhero Token");
        }
    }
}
