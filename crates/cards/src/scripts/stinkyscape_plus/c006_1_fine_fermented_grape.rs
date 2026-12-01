//! SPEC §8.12 S+ #6.1 Fine Fermented Grape (1) Spell, Fruit, Token, a token of the Stinkyscape+ set
//! (R1420; R3558005), made by #6 Wines McCheese.
//!   Base:    "Woozy 2 / End of turn: Fuse a different Grape into this."
//!   Radiant: "Woozy 2 / End of turn: Fuse a different Radiant Grape into this."
//!
//! Engine: Woozy 2 is the catalog's keyword (R3548000). The End of turn is a hand trigger (it is a
//! Spell, so a hand is where it waits): at its controller's turn end, E8's `fuseRandomInto` fuses one
//! random Grape — a card whose name holds "Grape", the `nameContains` filter (R3558005) — into it,
//! never this card nor what is already in it (B4.1), so each End of turn adds a different one until
//! none is left. It keeps its instance and its price (R470); the Radiant face's Grape goes in Radiant
//! (R469). Since issue #5560 the Grape is of the pool's simplest complexity level, the pool narrowed after
//! what is in it is left out, so it steps up once the simpler Grapes are in it (`simplest`, R5560000);
//! `script_before_5560`, drawing every Grape, is kept (R767000).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-006-1";

/// R3558005: "a Grape is a card whose name holds 'Grape'".
const GRAPE: &str = "grape";

fn fermented(radiant: bool, simplest: bool) -> Script {
    Script {
        hand_triggers: vec![
            TriggerDef::new(
                "s+6.1-ferment",
                &[GameEventType::TurnEnded],
                move |_ctx, _event| {
                    vec![fuse_random_into(json_as(json!({
                        "into": { "target": { "of": "self" } },
                        "query": { "nameContains": GRAPE },
                        "radiant": radiant,
                        "simplest": simplest,
                    })))]
                },
            )
            .with_when(|ctx, event| {
                matches!(event, GameEvent::TurnEnded { player, .. } if *player == ctx.controller)
            }),
        ],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: fermented(false, true),
        radiant: fermented(true, true),
    }
}

/// R767000: before issue #5560 the Grape was any of the pool (R5560000); `KEPT_SCRIPTS` keeps it.
pub fn script_before_5560() -> CardScripts {
    CardScripts {
        base: fermented(false, false),
        radiant: fermented(true, false),
    }
}

// S+ #6.1 Fine Fermented Grape — SPEC §8.12 row 6.1 (R3558005).
#[cfg(test)]
mod tests {
    use jackioh_engine::subsystems::fuse::fused_ingredients;
    use jackioh_engine::testkit::*;

    use super::ID;
    use crate::{filler, scenario};

    const P1: PlayerId = PlayerId::P1;

    /// p1 holds the Grape (`radiant` its face) and ends the turn: the Grape after it.
    fn fermented(seed: &str, radiant: bool) -> (Scenario, CardInstance) {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, "core-005"], "library": filler(4) },
            "p2": { "hand": ["core-005"], "library": filler(4) },
        }));
        let id = s.hand(P1)[0].id.clone();
        s.end_turn();
        let card = s.card(&id).clone();
        (s, card)
    }

    fn grapes_in(s: &Scenario, card: &CardInstance) -> Vec<String> {
        let ingredients = fused_ingredients(s.state(), &card.def_id).expect("a Grape was fused in");
        assert!(ingredients.contains(&ID.to_string()), "{ingredients:?}");
        let others: Vec<String> = ingredients.into_iter().filter(|def| def != ID).collect();
        for other in &others {
            let name = &def_of(Some(s.state()), other).name;
            assert!(name.to_lowercase().contains("grape"), "{other}: {name}");
        }
        others
    }

    /// R5560000: the Grapes the pool holds (every non-token card whose name holds "Grape", never this one)
    /// and their simplest level, which the fuse draws from.
    fn grape_pool() -> (Vec<String>, Option<Complexity>) {
        crate::register_all();
        let pool = crate::query::pool(ID, &json_as(json!({ "nameContains": super::GRAPE })));
        let level = simplest_level(&pool);
        (pool.iter().map(|def| def.id.clone()).collect(), level)
    }

    /// R5560000: today every Grape of the pool is of one level, so these tests lay a line through it: the
    /// first Grape on the Standard level, the others on the Simple one. The Grapes on each side.
    fn split_levels() -> (Vec<String>, Vec<String>) {
        let (pool, _) = grape_pool();
        let (standard, simple) = pool.split_at(1);
        let mut lines: Vec<(&str, usize)> = simple.iter().map(|id| (id.as_str(), SIMPLE_LEVEL_CODE_LINES)).collect();
        lines.extend(standard.iter().map(|id| (id.as_str(), SIMPLE_LEVEL_CODE_LINES + 1)));
        register_code_lines(lines);
        (simple.to_vec(), standard.to_vec())
    }

    /// The cards `def_id` was fused from, a fusion's ingredients read through to theirs.
    fn leaves(s: &Scenario, def_id: &str) -> Vec<String> {
        match fused_ingredients(s.state(), def_id) {
            Some(parts) => parts.iter().flat_map(|part| leaves(s, part)).collect(),
            None => vec![def_id.to_string()],
        }
    }

    /// R5560000: six seeds' Grapes on the `radiant` face, each of the pool's simplest level, Simple.
    fn all_simplest(radiant: bool) {
        let (_, level) = grape_pool();
        assert_eq!(level, Some(Complexity::Simple));
        for n in 0..6 {
            let (s, card) = fermented(&format!("r5560000-fermented-{n}"), radiant);
            for grape in grapes_in(&s, &card) {
                assert_eq!(complexity_of(&grape), level, "r5560000-fermented-{n}: {grape}");
            }
        }
    }

    /// R5560000: since issue #5560 the Grape is of the pool's simplest level (today the pool's two Grapes,
    /// Two Grapes and Vine of Grapes, are both Simple, so the narrowing leaves it whole).
    #[test]
    fn r5560000_its_picks_are_of_the_simplest_level() {
        all_simplest(false);
    }

    /// R5560000: the Radiant face's Grape is of the simplest level too.
    #[test]
    fn r5560000_radiant_picks_are_of_the_simplest_level() {
        all_simplest(true);
    }

    /// R5560000, B4.1: a Grape already in it leaves the pool before the pool narrows, so once every Grape of
    /// the simplest level is in it the next one is of the level above.
    #[test]
    fn r5560000_once_the_simplest_grapes_are_in_it_the_next_steps_up() {
        let mut s = scenario(json!({
            "seed": "r5560000-fermented-step",
            "p1": { "hand": [ID, "core-005"], "library": filler(4) },
            "p2": { "hand": ["core-005"], "library": filler(4) },
        }));
        let (mut simple, standard) = split_levels();
        simple.sort();
        let id = s.hand(P1)[0].id.clone();
        let grapes = |s: &Scenario| -> Vec<String> {
            leaves(s, &s.card(&id).def_id).into_iter().filter(|leaf| leaf != ID).collect()
        };
        // Each of p1's turn ends fuses one, the opponent's between them none.
        for turn in 0..simple.len() {
            if turn > 0 {
                s.end_turn();
            }
            s.end_turn();
        }
        let mut held = grapes(&s);
        held.sort();
        assert_eq!(held, simple, "the Simple Grapes first");
        s.end_turn();
        s.end_turn();
        let held = grapes(&s);
        assert_eq!(held.len(), simple.len() + standard.len(), "{held:?}");
        assert!(standard.iter().all(|grape| held.contains(grape)), "then the Standard one: {held:?}");
    }

    /// R767000, R5560000: the script kept before issue #5560 draws any Grape, past the simplest level, so the
    /// games played on it fold as they were.
    #[test]
    fn r5560000_the_script_kept_before_issue_5560_draws_past_the_simplest_level() {
        crate::under_kept(ID, super::script_before_5560(), || {
            let (_, standard) = split_levels();
            let picks: Vec<String> = (0..12)
                .flat_map(|n| {
                    let (s, card) = fermented(&format!("r5560000-fermented-kept-{n}"), false);
                    grapes_in(&s, &card)
                })
                .collect();
            assert!(picks.iter().any(|grape| standard.contains(grape)), "{picks:?}");
        });
    }

    #[test]
    fn r3558005_at_its_controllers_end_of_turn_a_different_grape_is_fused_in() {
        for n in 0..6 {
            let (s, card) = fermented(&format!("r3558005-fermented-{n}"), false);
            assert_eq!(grapes_in(&s, &card).len(), 1, "{n}");
            assert!(matches!(card.zone, Zone::Hand { .. }), "it stays in hand");
            assert_eq!(effective_cost(s.state(), &card, Default::default()), 1, "its price stays");
        }
    }

    #[test]
    fn r3558005_the_opponents_end_of_turn_fuses_nothing() {
        let mut s = scenario(json!({
            "seed": "r3558005-fermented-p2",
            "p1": { "hand": ["core-005"], "library": filler(4) },
            "p2": { "hand": [ID, "core-005"], "library": filler(4) },
        }));
        let id = s.hand(PlayerId::P2)[0].id.clone();
        s.end_turn();
        assert_eq!(s.card(&id).def_id, ID, "p1's turn end is not its controller's");
    }

    #[test]
    fn r3558005_radiant_fuses_a_radiant_grape() {
        let (s, card) = fermented("r3558005-fermented-radiant", true);
        let fused = def_of(Some(s.state()), &card.def_id).clone();
        for grape in grapes_in(&s, &card) {
            assert!(fused.base.text.contains(&crate::card_def(&grape).radiant.text), "{grape}");
        }
    }
}
