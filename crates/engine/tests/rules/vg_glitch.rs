//! Vainglorious DC Glitch pieces (B11) on `vg-glitch-` fixtures: a hero immune through two of its player's
//! turns and losing the game (R5865305), and a percentage roll with Lucky (R5865306).

use jackioh_engine::effects::{self, LoseGameArgs, MakeHeroImmuneArgs, PlayerSpec};
use jackioh_engine::rng::Rng;
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

use crate::rules::fixtures::harness::{Bench, both, setup_catalog};

/// (0) 1/1 vanilla Unit, so each side has a play and no turn auto-ends.
const PAWN: &str = "vg-glitch-pawn";

const MANA: i32 = 10;
const HIT: i32 = 4;
const IMMUNE_TURNS: i32 = 2;
/// VG #82's rolls, worst outcome first (lose the game, nothing, the good one).
const WEIGHTS: [i32; 3] = [10, 60, 30];
const LUCKY: i32 = 2;
const SEEDS: u32 = 200;

fn register() {
    setup_catalog();
    let mut catalog: CardDefs = registered_catalog().clone();
    let face = json!({ "attack": 1, "health": 1, "keywords": [], "text": PAWN });
    let def: CardDef = json_as(json!({
        "id": PAWN,
        "index": "5865305",
        "name": "vg-glitch-pawn (VG glitch fixture)",
        "set": "Core",
        "type": "Unit",
        "tags": [],
        "rarity": "Common",
        "token": false,
        "cost": 0,
        "base": face.clone(),
        "radiant": face,
    }));
    catalog.insert(def.id.clone(), def);
    register_catalog(catalog);
    let mut scripts: IndexMap<String, CardScripts> = registered_scripts().clone();
    scripts.insert(PAWN.to_string(), both(Script::default()));
    register_scripts(scripts);
}

fn board(seed: &str) -> Scenario {
    register();
    let side = json!({ "field": [PAWN], "hand": [PAWN, PAWN, PAWN], "library": [PAWN, PAWN, PAWN, PAWN, PAWN, PAWN, PAWN, PAWN], "mana": MANA });
    let mut s = scenario(json!({ "seed": seed, "p1": side.clone(), "p2": side }));
    for player in [P1, P2] {
        s.state_mut().players[player].auto_end_turn = Some(false);
    }
    s
}

fn run(s: &mut Scenario, effect: Effect, controller: PlayerId) {
    let state = s.state_mut();
    let mut bench = Bench::new(state);
    {
        let mut engine = bench.sink(state);
        {
            let mut ctx = make_context(
                &mut engine,
                None,
                HookOptions {
                    controller: Some(controller),
                    ..Default::default()
                },
            );
            (effect.apply)(&mut ctx);
        }
        settle(&mut engine, Default::default());
    }
    state.rng_cursor = bench.rng.cursor();
}

/// What a hit of `HIT` from `from`'s side does to the other hero now.
fn lost_to_a_hit(s: &mut Scenario, from: PlayerId) -> i32 {
    let target = opponent_of(from);
    let before = s.state().players[target].hero.health;
    run(
        s,
        effects::damage(json_as(json!({ "to": { "of": "enemyHero" }, "amount": HIT }))),
        from,
    );
    let after = s.state().players[target].hero.health;
    s.state_mut().players[target].hero.health = before;
    before - after
}

mod r5865305_immune_through_the_opponents_next_two_turns_and_losing {
    use super::*;

    #[test]
    fn r5865305_the_hero_takes_nothing_until_its_players_second_turn_ends() {
        let mut s = board("vg-glitch-immune");
        run(
            &mut s,
            effects::make_hero_immune(MakeHeroImmuneArgs {
                player: Some(PlayerSpec::SelfSide),
                own_turns: Some(IMMUNE_TURNS),
            }),
            P1,
        );
        // P2's turn, P1's, P2's again: immune throughout.
        for _ in 0..3 {
            s.end_turn();
            assert_eq!(lost_to_a_hit(&mut s, P2), 0);
        }
        // P1's second turn is the last; at its end the immunity is gone.
        s.end_turn();
        assert_eq!(s.state().active, P1);
        assert_eq!(lost_to_a_hit(&mut s, P2), 0);
        s.end_turn();
        assert_eq!(lost_to_a_hit(&mut s, P2), HIT);
    }

    #[test]
    fn r5865305_the_badge_says_the_hero_is_immune() {
        let mut s = board("vg-glitch-badge");
        run(
            &mut s,
            effects::make_hero_immune(MakeHeroImmuneArgs {
                player: None,
                own_turns: Some(IMMUNE_TURNS),
            }),
            P1,
        );
        let labels = serde_json::to_string(&s.view(P1).you).expect("serializes");
        assert!(labels.contains("Your hero is immune to damage"), "{labels}");
    }

    #[test]
    fn r5865305_losing_the_game_makes_the_opponent_the_winner() {
        let mut s = board("vg-glitch-lose");
        run(&mut s, effects::lose_game(LoseGameArgs::default()), P1);
        let result = s.state().result.clone().expect("the game is over");
        assert_eq!(result.winner, Winner::from(P2));
    }
}

mod r5865306_a_percentage_roll_with_lucky_keeps_the_best_outcome {
    use super::*;

    fn rolls(x: i32) -> Vec<usize> {
        (0..SEEDS)
            .map(|cursor| Rng::new("vg-glitch-roll", cursor).lucky_outcome(&WEIGHTS, x))
            .collect()
    }

    #[test]
    fn r5865306_lucky_never_does_worse_and_sometimes_better() {
        let plain = rolls(0);
        let lucky = rolls(LUCKY);
        assert!(plain.iter().zip(&lucky).all(|(a, b)| b >= a));
        assert!(plain.iter().zip(&lucky).any(|(a, b)| b > a));
        assert!(plain.iter().all(|outcome| *outcome < WEIGHTS.len()));
    }

    #[test]
    fn r5865306_unlucky_never_does_better() {
        let plain = rolls(0);
        let unlucky = rolls(-LUCKY);
        assert!(plain.iter().zip(&unlucky).all(|(a, b)| b <= a));
    }

    #[test]
    fn r5865306_no_weight_gives_the_first_outcome_without_a_draw() {
        let mut rng = Rng::new("vg-glitch-none", 0);
        assert_eq!(rng.lucky_outcome(&[0, 0], LUCKY), 0);
        assert_eq!(rng.cursor(), 0);
    }
}
