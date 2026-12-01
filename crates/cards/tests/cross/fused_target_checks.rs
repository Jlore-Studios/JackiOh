//! R102, §10.6: a fused card carries every ingredient's declared targets, and a filter's `TargetFilter.check` predicate is a
//! pure read, so the fused card must answer it with a boolean. Fuzz-gate find: a fusion of two ingredients that each define
//! `targetChecks` (Classic #48, C+ #41) broke `legalActions` and `reduce` in a hand (R82). A panic fails it. SURFACE §4.1, §8.

use jackioh_engine::PlayerId::P1;
use jackioh_engine::subsystems::fuse::FuseArgs;
use jackioh_engine::testkit::*;

const KYS_CONSTANT: &str = "classicplus-041"; // KY's Constant: Cry, pick a hand card (check: "number")
const REWIND: &str = "classic-054"; // Rewind: Cry, pick an ally Unit or graveyard card with a Cry (check: "hasCry").
const SHRIMP: &str = "classic-048"; // Hired Shrimp: Unit with a Cry: a card Rewind's predicate admits.
const HIT_JOB: &str = "core-016"; // Hit Job: a hand card for KY's Constant's pick to name
const ANCHOR: &str = "core-010"; // Rapid Replenish: a free Spell that keeps the turn open; never played.

use super::scenario;

fn craft(s: &mut Scenario, ingredients: [CardInstance; 2]) -> CardInstance {
    let mut events: Vec<GameEvent> = Vec::new();
    let mut rng = Rng::new(&s.state().seed, s.state().rng_cursor);
    let mut sink = EngineSink::new(s.state_mut(), &mut events, &mut rng);
    let fused = subsystems::fuse::fuse(
        &mut sink,
        FuseArgs {
            ingredients: ingredients.to_vec(),
            to_hand: Some(P1),
            ..Default::default()
        },
    );
    match fused {
        Some(card) => card,
        None => panic!("the fusion did not happen"),
    }
}

mod r102_a_fused_cards_declared_targets_keep_working_when_two_ingredients_define_targetchecks {
    use super::*;

    #[test]
    fn r102_a_crafted_rewind_kys_constant_offers_plays_that_pick_for_both_declarations_instead_of_throwing_from_legalactions()
     {
        let mut s = scenario(json!({
            // Arbitrary seed: nothing random decides this test (#848).
            "seed": "fused-target-checks",
            "p1": { "hand": [REWIND, KYS_CONSTANT, HIT_JOB, ANCHOR], "field": [{ "def": SHRIMP, "lane": 1 }], "mana": 10 },
        }));
        let rewind = s.card(REWIND).clone();
        let constant = s.card(KYS_CONSTANT).clone();
        let fused = craft(&mut s, [rewind, constant]);

        let _listed = legal_actions(s.state(), P1);
        assert!(s.plays_of(&fused).iter().any(
            |play| matches!(play, ActionBody::Play { targets: Some(targets), .. } if targets.len() == 2)
        ));
    }

    #[test]
    fn r102_ingredients_that_name_the_same_predicate_must_each_admit_the_candidate_a_crafted_kys_constant_kys_constant()
     {
        let mut s = scenario(json!({
            "seed": "fused-target-checks",
            "p1": { "hand": [KYS_CONSTANT, KYS_CONSTANT, HIT_JOB, ANCHOR], "mana": 10 },
        }));
        let constants: Vec<CardInstance> = s
            .hand(P1)
            .iter()
            .filter(|card| card.def_id == KYS_CONSTANT)
            .cloned()
            .collect();
        let (Some(first), Some(second)) = (constants.first().cloned(), constants.get(1).cloned()) else {
            panic!("setup: two KY's Constant in hand");
        };
        let fused = craft(&mut s, [first, second]);

        let _listed = legal_actions(s.state(), P1);
        assert!(s.can_play(&fused));
    }
}
