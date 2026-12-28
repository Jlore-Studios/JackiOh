//! M #97 Jlockeed's Evil Blueprints (SPEC §8.8 row 97, §2.4, §6.3, §10.8; R60, R382, R767000, R1280, R278,
//! R279, R381). A Discover of three different buildings drawn uniformly without replacement from the nine (M
//! #97.1 to #97.9, token cards in no other pool but C+ #23's, R382; R60), shown to the chooser only (§10.8),
//! the pick added to hand, the hand cap burning it (§2.4). The prompt names the card as the game's
//! catalog does (`def_of`), so a replay of an older version asks in that version's words (R767000).

use jackioh_engine::effects::{add_to_hand, chosen_options, discover_from_catalog};
use jackioh_engine::prelude::*;

pub const ID: &str = "meditative-097";

/// The nine buildings of the blueprint (M #97.1 to M #97.9).
pub const BUILDINGS: [&str; 9] = [
    "meditative-097-1",
    "meditative-097-2",
    "meditative-097-3",
    "meditative-097-4",
    "meditative-097-5",
    "meditative-097-6",
    "meditative-097-7",
    "meditative-097-8",
    "meditative-097-9",
];

/// §6.3 Discover offers three different options.
const OPTIONS: i32 = 3;

/// The one resume step: the Discover's answer comes back here (§10.6, `prompts::RESUME_HOOK`).
const PICKED: &str = "picked";

fn blueprints(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let name = &def_of(Some(&*ctx.state), ID).name;
            let building = if radiant { "a Radiant building" } else { "a building" };
            vec![discover_from_catalog(json_as(json!({
                "step": PICKED,
                "count": OPTIONS,
                "query": { "defId": BUILDINGS, "withTokens": true },
                "prompt": format!("{name}: Discover {building}"),
                "radiant": radiant,
            })))]
        })),
        resume: IndexMap::from([(
            PICKED,
            hook(move |ctx| {
                let Some(picked) = chosen_options(ctx).into_iter().next() else {
                    return vec![];
                };
                vec![add_to_hand(json_as(json!({ "defId": picked, "radiant": radiant })))]
            }),
        )]),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: blueprints(false),
        radiant: blueprints(true),
    }
}

#[cfg(test)]
mod tests {
    use super::{BUILDINGS, ID};
    use crate::testing::*;

    const FILLER: &str = "core-010"; // Rapid Replenish: a Spell
    const SPARE: &str = "core-005"; // Stockpile: library spare

    const SEEDS: usize = 200;

    fn open_pending(state: &GameState) -> &PendingChoice {
        state.pending.as_ref().expect("pending prompt is open")
    }

    fn setup(seed: &str, radiant: bool) -> Scenario {
        crate::scenario(json!({
            "seed": seed,
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "library": [SPARE, SPARE] },
            "p2": { "hand": [FILLER], "library": [SPARE, SPARE] },
        }))
    }

    mod base {
        use super::*;

        #[test]
        fn r1280_offers_three_different_options_all_from_the_nine() {
            crate::register_all();
            let mut s = setup("bp-three", false);
            s.play(ID, json!({}));

            let pending = open_pending(s.state());
            assert_eq!(pending.kind, PromptKind::Discover);
            assert_eq!(pending.player_id, P1);
            let options = s.prompt_modes();
            assert_eq!(options.len(), 3);

            let unique: IndexSet<_> = options.iter().collect();
            assert_eq!(unique.len(), 3, "options are 3 distinct buildings");

            for opt in &options {
                assert!(
                    BUILDINGS.contains(&opt.as_str()),
                    "option {opt} must be one of the nine buildings"
                );
            }
        }

        #[test]
        fn r1280_across_seed_sweep_every_building_is_offered_and_nothing_else_ever_is() {
            crate::register_all();
            let mut seen = IndexSet::new();

            for n in 0..SEEDS {
                let mut s = setup(&format!("bp-sweep-{n}"), false);
                s.play(ID, json!({}));

                let options = s.prompt_modes();
                for opt in options {
                    assert!(
                        BUILDINGS.contains(&opt.as_str()),
                        "option {opt} must be one of the nine buildings"
                    );
                    seen.insert(opt);
                }
            }

            assert_eq!(seen.len(), 9, "all 9 buildings must be offered across 200 seeds");
        }

        #[test]
        fn r1280_p2_view_shows_no_options() {
            crate::register_all();
            let mut s = setup("bp-p2-view", false);
            s.play(ID, json!({}));

            let p2_view = view_for(s.state(), P2);
            match p2_view.pending {
                Some(PendingView::Elsewhere(elsewhere)) => {
                    assert!(!elsewhere.for_you);
                    assert_eq!(elsewhere.pending_for, P1);
                }
                other => panic!("expected PendingView::Elsewhere, got {other:?}"),
            }
        }

        #[test]
        fn r1280_pick_goes_to_hand_plain_on_base_face() {
            crate::register_all();
            let mut s = setup("bp-pick-base", false);
            s.play(ID, json!({}));

            let picked = s.prompt_modes()[0].clone();
            s.answer(json!(picked));

            let hand = s.hand(P1);
            let added = hand.iter().find(|c| c.def_id == picked).expect("picked card in hand");
            assert!(!added.radiant, "base face adds plain card");
        }

        #[test]
        fn r1280_a_full_hand_burns_it() {
            let mut s = crate::scenario(json!({
                "seed": "bp-burn",
                "p1": {
                    "hand": [
                        { "def": ID },
                        FILLER, FILLER, FILLER, FILLER, FILLER,
                        FILLER, FILLER, FILLER, FILLER, FILLER
                    ],
                    "library": [SPARE, SPARE]
                },
                "p2": { "hand": [FILLER], "library": [SPARE, SPARE] },
            }));

            s.play(ID, json!({}));
            assert_eq!(s.hand(P1).len(), 10, "hand is full (10 cards) after play");

            let picked = s.prompt_modes()[0].clone();
            s.answer(json!(picked));

            assert_eq!(s.hand(P1).len(), 10, "hand remains at cap (10)");
            let burned = s
                .last_events()
                .iter()
                .any(|e| matches!(e, GameEvent::Burned { def_id, .. } if def_id == &picked));
            assert!(burned, "card was burned per §2.4 and R11");
        }

        #[test]
        fn r767000_the_prompt_names_the_card_as_the_version_the_game_runs_under_does() {
            crate::register_all();
            let prompt = || {
                let mut s = setup("bp-prompt", false);
                s.play(ID, json!({}));
                open_pending(s.state()).prompt.clone()
            };
            assert_eq!(prompt(), "Jlockeed's Evil Blueprints: Discover a building");
            // Older versions spelled the faction the designer's way.
            let shipped = crate::shipped_catalog("v0.3.0c").expect("v0.3.0c is carried");
            let named = &shipped.defs()[ID].name;
            assert_ne!(*named, crate::card_def(ID).name);
            jackioh_engine::with_shipped(Some(shipped), || {
                assert_eq!(prompt(), format!("{named}: Discover a building"));
            });
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r1280_pick_goes_to_hand_radiant_on_radiant_face() {
            crate::register_all();
            let mut s = setup("bp-pick-radiant", true);
            s.play(ID, json!({}));

            let picked = s.prompt_modes()[0].clone();
            s.answer(json!(picked));

            let hand = s.hand(P1);
            let added = hand.iter().find(|c| c.def_id == picked).expect("picked card in hand");
            assert!(added.radiant, "radiant face adds radiant card");
        }
    }
}
