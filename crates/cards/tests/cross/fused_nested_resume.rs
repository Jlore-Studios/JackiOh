//! R102, B3.4 rule 5: a nested fusion names its running ingredient by a path of indices from the
//! outermost card (`work.PART_KEY`), which `param` walks down, each level's hooks adding theirs. From
//! fuzz-handicap seed 598, with the fusion ids spelled out, not its digest ids (R468). Test paths:
//! SURFACE §4.1, §8.

use jackioh_engine::PlayerId::{P1, P2};
use jackioh_engine::subsystems::fuse::FuseArgs;
use jackioh_engine::testkit::*;

const GAMBIT: &str = "classic-052"; // Final Gambit: its heal and draw run in a resume step
const INCOME_TAX: &str = "classic-009"; // Income Tax: steps of its own, no "heal"
const COUNTERSPELL: &str = "classic-017"; // Counterspell: no steps; the outer ingredient
const FILLER: &str = "core-005";
const ATTACKER: &str = "stand-in (1) 4/4 R12/12";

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

fn lethal_against_nested() -> Scenario {
    let mut s = scenario(json!({
        // Arbitrary seed: nothing random decides this test.
        "seed": "fused-nested-resume",
        "p1": { "hand": [GAMBIT, INCOME_TAX, COUNTERSPELL, FILLER], "library": [FILLER, FILLER, FILLER, FILLER, FILLER], "health": 4, "mana": 10 },
        "p2": { "hand": [FILLER], "field": [ATTACKER], "library": [FILLER, FILLER, FILLER, FILLER, FILLER] },
    }));
    let gambit = s.card(GAMBIT).clone();
    let income_tax = s.card(INCOME_TAX).clone();
    let inner = craft(&mut s, [gambit, income_tax]);
    let counterspell = s.card(COUNTERSPELL).clone();
    let outer = craft(&mut s, [counterspell, inner]);
    s.play(&outer.id, json!({}));
    s.end_turn();
    s.attack(ATTACKER, "hero");
    s
}

mod r102_a_final_gambit_under_a_fusion_whose_other_ingredients_hold_no_table_of_steps {
    use super::*;

    #[test]
    fn r102_resumes_its_own_step_the_hit_is_canceled_the_hero_heals_10_and_draws_3_as_a_final_gambit_standing_alone_does()
     {
        let mut s = lethal_against_nested();

        s.expect_events(json!(["attackDeclared", "trapFired", "healed"]));
        assert!(
            !s.events()
                .iter()
                .any(|event| matches!(event, GameEvent::Redirected { .. } | GameEvent::Damage { .. }))
        );
        s.expect_health(P1, 14);
        s.expect_health(P2, 30);
        assert_eq!(s.hand(P1).len(), 4);
    }
}
