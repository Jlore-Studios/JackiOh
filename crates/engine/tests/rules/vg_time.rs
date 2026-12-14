//! Vainglorious time pieces (B4) on `vg-time-` fixtures: "all effects set to happen in a future turn happen
//! a turn sooner" for the controller's effects (R5865313).

use jackioh_engine::effects::{self, delay};
use jackioh_engine::slumber::{is_slumbering, slumber_turns_of};
use jackioh_engine::state::Slumber;
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

use crate::rules::fixtures::harness::{Bench, setup_catalog};

/// (0) 1/9 Unit whose `bolt` step deals `data.amount` to the enemy hero.
const SCRIBE: &str = "vg-time-scribe";
/// (0) 1/1 vanilla Unit.
const PAWN: &str = "vg-time-pawn";

const BOLT_STEP: &str = "bolt";
const MANA: i32 = 10;
const AMOUNT: i32 = 2;
const TURNS: i32 = 3;

fn card(index: u32, id: &str, health: i32) -> CardDef {
    let face = json!({ "attack": 1, "health": health, "keywords": [], "text": id });
    json_as(json!({
        "id": id,
        "index": index.to_string(),
        "name": format!("{id} (VG time fixture)"),
        "set": "Core",
        "type": "Unit",
        "tags": [],
        "rarity": "Common",
        "token": false,
        "cost": 0,
        "base": face.clone(),
        "radiant": face,
    }))
}

fn bolt_hook() -> Hook {
    hook(|ctx| {
        let amount = ctx.data.get("amount").and_then(Value::as_i64).unwrap_or(0) as i32;
        vec![effects::damage(json_as(
            json!({ "to": { "of": "enemyHero" }, "amount": amount }),
        ))]
    })
}

fn board(seed: &str) -> Scenario {
    setup_catalog();
    let mut catalog: CardDefs = registered_catalog().clone();
    catalog.insert(SCRIBE.to_string(), card(5865318, SCRIBE, 9));
    catalog.insert(PAWN.to_string(), card(5865319, PAWN, 1));
    register_catalog(catalog);
    let mut scripts: IndexMap<String, CardScripts> = registered_scripts().clone();
    let script = Script {
        delayed: Some(bolt_hook()),
        resume: [(BOLT_STEP, bolt_hook())].into_iter().collect(),
        ..Script::default()
    };
    scripts.insert(
        SCRIBE.to_string(),
        CardScripts {
            base: script.clone(),
            radiant: script,
        },
    );
    scripts.insert(PAWN.to_string(), CardScripts::default());
    register_scripts(scripts);
    let side = json!({ "field": [SCRIBE, PAWN, PAWN], "hand": [PAWN, PAWN], "library": [PAWN, PAWN, PAWN, PAWN, PAWN, PAWN, PAWN, PAWN], "mana": MANA });
    let mut s = scenario(json!({ "seed": seed, "p1": side.clone(), "p2": side }));
    for player in [P1, P2] {
        s.state_mut().players[player].auto_end_turn = Some(false);
    }
    s
}

fn scribe_of(s: &Scenario, player: PlayerId) -> CardInstance {
    jackioh_engine::zones::active_units_of(s.state(), player)
        .into_iter()
        .find(|card| card.def_id == SCRIBE)
        .cloned()
        .expect("a scribe")
}

/// Effects run by `player`'s Scribe, then settle.
fn run(s: &mut Scenario, player: PlayerId, effects: Vec<Effect>) {
    let scribe = scribe_of(s, player);
    let state = s.state_mut();
    let mut bench = Bench::new(state);
    {
        let mut engine = bench.sink(state);
        for effect in effects {
            let mut ctx = make_context(
                &mut engine,
                Some(&scribe),
                HookOptions {
                    controller: Some(player),
                    ..Default::default()
                },
            );
            (effect.apply)(&mut ctx);
        }
        settle(&mut engine, Default::default());
    }
    state.rng_cursor = bench.rng.cursor();
}

fn later(at: Value, extra: Value) -> Effect {
    let mut args = json!({ "at": at, "step": BOLT_STEP, "data": { "amount": AMOUNT } });
    if let (Some(args), Some(extra)) = (args.as_object_mut(), extra.as_object()) {
        args.extend(extra.clone());
    }
    delay(json_as(args))
}

fn health(s: &Scenario, player: PlayerId) -> i32 {
    s.state().players[player].hero.health
}

mod r5865313_future_effects_happen_a_turn_sooner {
    use super::*;

    #[test]
    fn r5865313_one_due_next_turn_happens_now_and_never_again() {
        let mut s = board("vg-time-next");
        run(
            &mut s,
            P1,
            vec![later(json!({ "phase": "start", "player": "self" }), json!({}))],
        );
        assert_eq!(s.state().delayed.len(), 1);
        let before = health(&s, P2);
        run(&mut s, P1, vec![effects::bring_effects_forward()]);
        assert_eq!(health(&s, P2), before - AMOUNT);
        assert!(s.state().delayed.is_empty());
        s.end_turn();
        s.end_turn();
        assert_eq!(health(&s, P2), before - AMOUNT);
    }

    #[test]
    fn r5865313_one_in_n_turns_counts_a_turn_less() {
        let mut s = board("vg-time-count");
        run(
            &mut s,
            P1,
            vec![later(
                json!({ "phase": "start", "player": "self" }),
                json!({ "turns": TURNS }),
            )],
        );
        let due = s.state().delayed[0].due_own_turn.expect("counted");
        run(&mut s, P1, vec![effects::bring_effects_forward()]);
        assert_eq!(s.state().delayed[0].due_own_turn, Some(due - 1));
    }

    #[test]
    fn r5865313_one_due_at_the_end_of_this_turn_and_the_opponents_stay() {
        let mut s = board("vg-time-mine");
        run(
            &mut s,
            P1,
            vec![later(json!({ "phase": "end", "player": "self" }), json!({}))],
        );
        run(
            &mut s,
            P2,
            vec![later(json!({ "phase": "start", "player": "self" }), json!({}))],
        );
        let before = (health(&s, P1), health(&s, P2));
        run(&mut s, P1, vec![effects::bring_effects_forward()]);
        assert_eq!((health(&s, P1), health(&s, P2)), before);
        assert_eq!(s.state().delayed.len(), 2);
    }

    #[test]
    fn r5865313_a_dormant_countdown_of_the_controllers_moves_a_turn_closer() {
        let mut s = board("vg-time-dormant");
        let pawns_of = |s: &Scenario, player: PlayerId| -> Vec<String> {
            jackioh_engine::zones::active_units_of(s.state(), player)
                .into_iter()
                .filter(|card| card.def_id == PAWN)
                .map(|card| card.id.clone())
                .collect()
        };
        let (mine, theirs) = (pawns_of(&s, P1), pawns_of(&s, P2));
        for (id, turns) in [(&mine[0], 2), (&mine[1], 1), (&theirs[0], 2)] {
            jackioh_engine::state::find_instance_mut(s.state_mut(), id)
                .expect("live")
                .slumber = Some(Slumber { turns: Some(turns) });
        }
        run(&mut s, P1, vec![effects::bring_effects_forward()]);
        assert_eq!(slumber_turns_of(s.card(&mine[0])), Some(1));
        assert!(!is_slumbering(s.card(&mine[1])));
        assert_eq!(slumber_turns_of(s.card(&theirs[0])), Some(2));
    }
}
