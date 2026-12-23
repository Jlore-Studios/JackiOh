//! SPEC §8.12 S+ #82 Endless Expedition (R1420, R3535000, R3569007, R3569008, R4154101, R8846005, R640, R458, R1).
//! The Cry (R4154101) leaves `forRestOfGame` (C+ #52's, R458), a badge (R169) whose step adds a card at each
//! of its caster's turn starts from the next, in R62's delayed stage before the draw; none now. Each card is
//! drawn from the Terminus pool, every shipped Terminus card, tokens included (R3552001, R380), through the
//! generator (R387), costing `TERMINUS_COST` whatever it printed (R3569007), Radiant on the Radiant face.
//! Quickdraw (R640) is a static flag. R5888000: since #5888 the Cry first exiles its caster's hand
//! (`exile_hand`), and the card comes at every other one of the caster's turn starts, the first, third and
//! so on from the next: the step keeps the caster's `turns_started` at the cast (`STARTED_AT`) and adds a
//! card when an odd number of their turns has started since, so an extra turn counts as one of theirs.
//! Kept scripts (R767000): `script_before_8846` (max mana lowered by `mana` for the rest of the game too,
//! `loseMaxMana`, R3569008), `script_before_5888` (no exile, a card at each turn start),
//! `script_v0_6_6h` (card now and each turn start, costing 2, no mana lost),
//! `script_v0_6_5b` (max mana lowered, one card costing 2), `script_v0_6_4c` (that card cost 3).

use jackioh_engine::effects::for_rest_of_game;
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-082";

/// "It costs (3)": the added card's cost.
const TERMINUS_COST: i32 = 3;
/// Replays through v0.6.6h: "It costs (2)".
const TERMINUS_COST_V0_6_6H: i32 = 2;
/// Replays through v0.6.4c: "it costs (3)".
const TERMINUS_COST_V0_6_4C: i32 = 3;
const EXPEDITION_STEP: &str = "expedition";
/// R5888000: the step's data, its caster's `turns_started` as it was cast.
const STARTED_AT: &str = "startedAt";

fn quickdraw() -> Option<StaticFlags> {
    Some(StaticFlags {
        quickdraw: Some(true),
        ..StaticFlags::default()
    })
}

fn add_terminus(radiant: bool, cost: i32) -> Effect {
    add_random_from_catalog(json_as(json!({
        "query": crate::query::terminus_cards(),
        "radiant": radiant,
        "costOverride": cost,
    })))
}

/// R5888000: the hand exiled and the rest-of-game step adding a card at every other one of its caster's turn
/// starts from the next; none now. `drain` lowers max mana by `mana` between them (R3569008), as before #8846.
fn expedition(radiant: bool, drain: bool) -> Script {
    Script {
        static_flags: quickdraw(),
        cry: Some(hook(move |ctx| {
            let face = if radiant { FaceKind::Radiant } else { FaceKind::Base };
            let label = fill_params(def_of(Some(&*ctx.state), ID), face, None);
            let started = turns_started_of(ctx.state, ctx.controller);
            let mut effects = vec![exile_hand(json_as(json!({})))];
            if drain {
                effects.push(lose_max_mana(json_as(json!({ "amount": param(ctx, "mana") }))));
            }
            effects.push(for_rest_of_game(json_as(json!({
                "step": EXPEDITION_STEP,
                "label": label,
                "data": { STARTED_AT: started },
            }))));
            effects
        })),
        delayed: Some(hook(move |ctx| {
            let started = ctx
                .data
                .get(STARTED_AT)
                .and_then(Value::as_i64)
                .and_then(|value| i32::try_from(value).ok());
            let since = started.map(|at| turns_started_of(ctx.state, ctx.controller) - at);
            if since.is_some_and(|turns| turns % 2 == 1) {
                vec![add_terminus(radiant, TERMINUS_COST)]
            } else {
                vec![]
            }
        })),
        ..Script::default()
    }
}

/// R4154101 (before #5888): max mana lowered by `mana` (R3569008) and the rest-of-game step adding a card at
/// each turn start; none now.
fn expedition_before_5888(radiant: bool) -> Script {
    Script {
        static_flags: quickdraw(),
        cry: Some(hook(move |ctx| {
            let face = if radiant { FaceKind::Radiant } else { FaceKind::Base };
            let label = fill_params(def_of(Some(&*ctx.state), ID), face, None);
            vec![
                lose_max_mana(json_as(json!({ "amount": param(ctx, "mana") }))),
                for_rest_of_game(json_as(json!({ "step": EXPEDITION_STEP, "label": label }))),
            ]
        })),
        delayed: Some(hook(move |_ctx| vec![add_terminus(radiant, TERMINUS_COST)])),
        ..Script::default()
    }
}

/// Replays through v0.6.6h: the card now and at each turn start, costing (2).
fn expedition_v0_6_6h(radiant: bool) -> Script {
    Script {
        static_flags: quickdraw(),
        cry: Some(hook(move |ctx| {
            let face = if radiant { FaceKind::Radiant } else { FaceKind::Base };
            let label = fill_params(def_of(Some(&*ctx.state), ID), face, None);
            vec![
                add_terminus(radiant, TERMINUS_COST_V0_6_6H),
                for_rest_of_game(json_as(json!({ "step": EXPEDITION_STEP, "label": label }))),
            ]
        })),
        delayed: Some(hook(move |_ctx| vec![add_terminus(radiant, TERMINUS_COST_V0_6_6H)])),
        ..Script::default()
    }
}

/// Replays through v0.6.5b: max mana lowered and one card added costing `cost`.
fn expedition_v0_6_5b(radiant: bool, cost: i32) -> Script {
    Script {
        static_flags: quickdraw(),
        cry: Some(hook(move |ctx| {
            vec![
                lose_max_mana(json_as(json!({ "amount": param(ctx, "mana") }))),
                add_terminus(radiant, cost),
            ]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: expedition(false, false),
        radiant: expedition(true, false),
    }
}

/// R767000: until issue #8846 it lowered its caster's max mana by `mana` (R3569008).
pub fn script_before_8846() -> CardScripts {
    CardScripts {
        base: expedition(false, true),
        radiant: expedition(true, true),
    }
}

/// R767000: before #5888, no hand exiled and a card at each of its caster's turn starts (R5888000).
pub fn script_before_5888() -> CardScripts {
    CardScripts {
        base: expedition_before_5888(false),
        radiant: expedition_before_5888(true),
    }
}

/// R767000: replays after v0.6.5b through v0.6.6h: a card costing (2) now and at each turn start.
pub fn script_v0_6_6h() -> CardScripts {
    CardScripts {
        base: expedition_v0_6_6h(false),
        radiant: expedition_v0_6_6h(true),
    }
}

/// R767000: replays after v0.6.4c through v0.6.5b: max mana lowered, one card costing (2).
pub fn script_v0_6_5b() -> CardScripts {
    CardScripts {
        base: expedition_v0_6_5b(false, TERMINUS_COST_V0_6_6H),
        radiant: expedition_v0_6_5b(true, TERMINUS_COST_V0_6_6H),
    }
}

/// R767000: replays through v0.6.4c, whose card cost (3).
pub fn script_v0_6_4c() -> CardScripts {
    CardScripts {
        base: expedition_v0_6_5b(false, TERMINUS_COST_V0_6_4C),
        radiant: expedition_v0_6_5b(true, TERMINUS_COST_V0_6_4C),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    /// Its Cost since #5888.
    const COST: i32 = 2;
    /// The cards held beside it, Fillers, which `added` never counts.
    const HELD: usize = 2;

    fn game(seed: &str, radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": [card_spec(ID, radiant), FILLER, FILLER], "library": filler(10), "mana": 4 },
            "p2": { "library": filler(10) },
        }));
        // Four mana crystals: the fourth turn's, full and open.
        let side = &mut s.state_mut().players[P1];
        side.turns_started = 4;
        side.mana.max = 4;
        side.mana.current = 4;
        for player in [P1, PlayerId::P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s
    }

    fn pool() -> Vec<String> {
        crate::register_all();
        crate::query::query(&crate::query::terminus_cards())
            .into_iter()
            .map(|def| def.id.clone())
            .collect()
    }

    fn added(s: &Scenario) -> Vec<CardInstance> {
        s.hand(P1)
            .into_iter()
            .filter(|card| card.def_id != FILLER)
            .collect()
    }

    fn expect_terminus(s: &Scenario, made: &[CardInstance], radiant: bool, cost: i32) {
        let pool = pool();
        for card in nonempty(made.to_vec(), "the cards added") {
            assert!(pool.contains(&card.def_id), "{} is no Terminus card", card.def_id);
            assert_eq!(card.radiant, radiant, "{}", card.def_id);
            assert_eq!(effective_cost(s.state(), &card, Default::default()), cost, "{}", card.def_id);
        }
    }

    /// R767000: `run` under a kept script.
    fn kept<T>(scripts: CardScripts, run: impl FnOnce() -> T) -> T {
        crate::under_kept_as(
            ID,
            scripts,
            |def| {
                def.params = serde_json::from_value(json!([
                    { "key": "mana", "base": 1, "radiant": 1, "better": "down", "step": 1, "min": 1 }
                ]))
                .expect("the v0.6.5b params");
            },
            run,
        )
    }

    mod base {
        use super::*;

        #[test]
        fn r640_it_is_quickdraw() {
            for scripts in [script(), script_before_8846(), script_v0_6_6h(), script_v0_6_5b(), script_v0_6_4c()] {
                assert_eq!(scripts.base.flags().quickdraw, Some(true));
                assert_eq!(scripts.radiant.flags().quickdraw, Some(true));
            }
        }

        /// R4154101, R8846005: no mana lost, no card now.
        #[test]
        fn r8846005_it_keeps_your_max_mana_and_adds_no_card_now() {
            let mut s = game("expedition-base", false);
            s.play(ID, json!({}));
            assert_eq!(s.state().players[P1].mana.max, 4);
            assert_eq!(s.state().players[P1].mana.current, 4 - COST);
            assert!(added(&s).is_empty(), "no card now");
            s.end_turn().end_turn();
            assert_eq!(s.state().active, P1);
            assert_eq!(s.state().players[P1].mana.max, 4);
        }

        /// R767000, R3569008: before #8846, the max-mana loss, whichever the face, and the hand exiled.
        #[test]
        fn r8846005_r767000_the_script_kept_for_before_8846_lowers_max_mana_for_the_rest_of_the_game() {
            for radiant in [false, true] {
                kept(script_before_8846(), || {
                    let mut s = game("expedition-kept-8846", radiant);
                    s.play(ID, json!({}));
                    // Cast for (2) from 4: 2 left of a max that fell from 4 to 3.
                    assert_eq!(s.state().players[P1].mana.max, 3);
                    assert_eq!(s.state().players[P1].mana.current, 4 - COST);
                    assert!(s.hand(P1).is_empty());
                    s.end_turn().end_turn();
                    assert_eq!(s.state().players[P1].mana.max, 3, "the max stays lower");
                    expect_terminus(&s, &added(&s), radiant, TERMINUS_COST);
                });
            }
        }

        #[test]
        fn r458_it_leaves_a_rest_of_game_modifier_badged_in_its_words_and_goes_to_the_graveyard() {
            let mut s = game("expedition-badge", false);
            s.play(ID, json!({}));
            s.expect_in_zone(ID, "graveyard");
            let label = fill_params(&crate::card_def(ID), FaceKind::Base, None);
            let mine: Vec<String> = s.view(P1).you.modifiers.iter().map(|m| m.label.clone()).collect();
            assert_eq!(mine, vec![label.clone()]);
            let theirs: Vec<String> =
                s.view(PlayerId::P2).opponent.modifiers.iter().map(|m| m.label.clone()).collect();
            assert_eq!(theirs, vec![label]);
        }

        /// R5888000: the hand exiled first, every card of it.
        #[test]
        fn r5888000_it_exiles_your_hand() {
            let mut s = game("expedition-exile", false);
            s.play(ID, json!({}));
            assert!(s.hand(P1).is_empty(), "{:?}", s.hand(P1));
            assert_eq!(crate::def_ids(&s.pile(P1, "exile")), vec![FILLER.to_string(); HELD]);
        }

        /// R458, R62, R3569007, R4154101, R5888000: one card at the start of every other one of the caster's
        /// turns from the next, before the draw, costing (3); none on the opponent's.
        #[test]
        fn r3569007_r4154101_r5888000_every_other_one_of_your_turns_starts_with_a_3_cost_one_and_the_opponents_add_none() {
            let mut s = game("expedition-turns", false);
            s.play(ID, json!({}));
            let mut expected = 0;
            for turn in 1..=4 {
                s.end_turn();
                assert_eq!(s.state().active, PlayerId::P2);
                assert_eq!(added(&s).len(), expected, "the opponent's turn adds none");
                s.end_turn();
                assert_eq!(s.state().active, P1);
                let adds = turn % 2 == 1;
                expected += usize::from(adds);
                let made = added(&s);
                assert_eq!(made.len(), expected, "turn {turn}: {made:?}");
                expect_terminus(&s, &made, false, TERMINUS_COST);
                let events = s.last_events();
                let came = events.iter().position(
                    |event| matches!(event, GameEvent::AddedToHand { player: P1, def_id, .. } if *def_id != FILLER),
                );
                if adds {
                    let drawn = events.iter().rposition(|event| matches!(event, GameEvent::Drawn { .. }));
                    assert!(came.is_some() && came < drawn, "{events:?}");
                } else {
                    assert!(came.is_none(), "turn {turn} adds none: {events:?}");
                }
                assert_eq!(s.state().players[P1].mana.max, 4, "no mana lost");
            }
        }

        /// R767000: before #5888 the hand stayed and a card came at each of the caster's turn starts.
        #[test]
        fn r5888000_the_script_kept_from_before_5888_adds_one_each_turn_and_exiles_nothing() {
            kept(script_before_5888(), || {
                let mut s = game("expedition-kept-5888", false);
                s.play(ID, json!({}));
                assert_eq!(s.hand(P1).len(), HELD, "the hand stays");
                for turn in 1..=3 {
                    s.end_turn().end_turn();
                    let made = added(&s);
                    assert_eq!(made.len(), turn, "turn {turn}: {made:?}");
                    expect_terminus(&s, &made, false, TERMINUS_COST);
                }
            });
        }

        /// R767000: after v0.6.5b through v0.6.6h: no mana lost, a card costing (2) now and each turn start.
        #[test]
        fn r767000_the_script_kept_for_v0_6_6h_adds_a_2_cost_card_now_and_each_turn_and_keeps_max_mana() {
            crate::under_kept(ID, script_v0_6_6h(), || {
                let mut s = game("expedition-kept-v0-6-6e", false);
                s.play(ID, json!({}));
                // Cast for (2) from 4: 2 left of a max that stays 4.
                assert_eq!(s.state().players[P1].mana.max, 4);
                assert_eq!(s.state().players[P1].mana.current, 4 - COST);
                let made = added(&s);
                assert_eq!(made.len(), 1, "{made:?}");
                expect_terminus(&s, &made, false, TERMINUS_COST_V0_6_6H);
                s.end_turn().end_turn();
                let made = added(&s);
                assert_eq!(made.len(), 2, "{made:?}");
                expect_terminus(&s, &made, false, TERMINUS_COST_V0_6_6H);
            });
        }

        /// R767000, R3569008: after v0.6.4c through v0.6.5b: max mana lowered, one card costing (2).
        #[test]
        fn r767000_r3569008_the_script_kept_for_v0_6_5b_lowers_max_mana_and_adds_one_2_cost_card() {
            kept(script_v0_6_5b(), || {
                let mut s = game("expedition-kept-v0-6-5", false);
                s.play(ID, json!({}));
                assert_eq!(s.state().players[P1].mana.max, 3);
                assert_eq!(s.state().players[P1].mana.current, 4 - COST);
                let made = added(&s);
                assert_eq!(made.len(), 1, "{made:?}");
                expect_terminus(&s, &made, false, TERMINUS_COST_V0_6_6H);
                s.end_turn().end_turn();
                assert_eq!(s.state().active, P1);
                // A turn on, the max stays lower and no card comes.
                assert_eq!(s.state().players[P1].mana.max, 3);
                assert_eq!(added(&s).len(), 1);
            });
        }

        #[test]
        fn r767000_the_script_kept_for_v0_6_4c_adds_a_3_cost_terminus_card() {
            kept(script_v0_6_4c(), || {
                let mut s = game("expedition-kept", false);
                s.play(ID, json!({}));
                let made = added(&s);
                assert_eq!(made.len(), 1, "{made:?}");
                assert_eq!(effective_cost(s.state(), &made[0], Default::default()), TERMINUS_COST_V0_6_4C);
            });
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r4154101_r8846005_radiant_keeps_max_mana_and_adds_a_radiant_one_at_its_casters_next_turn() {
            for n in 0..6 {
                let mut s = game(&format!("expedition-radiant-{n}"), true);
                s.play(ID, json!({}));
                assert_eq!(s.state().players[P1].mana.max, 4, "seed {n}");
                assert!(added(&s).is_empty(), "seed {n}: no card now");
                s.end_turn().end_turn();
                let made = added(&s);
                assert_eq!(made.len(), 1, "seed {n}: {made:?}");
                expect_terminus(&s, &made, true, TERMINUS_COST);
            }
        }

        #[test]
        fn r458_its_badge_reads_its_radiant_words() {
            let mut s = game("expedition-radiant-badge", true);
            s.play(ID, json!({}));
            let label = fill_params(&crate::card_def(ID), FaceKind::Radiant, None);
            let mine: Vec<String> = s.view(P1).you.modifiers.iter().map(|m| m.label.clone()).collect();
            assert_eq!(mine, vec![label]);
        }
    }
}
