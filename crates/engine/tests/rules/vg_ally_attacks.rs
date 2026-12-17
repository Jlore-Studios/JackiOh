//! "When one of your Units attacks" (`allyAttacks`, R7759004) on a `vg-ally-attacks-` fixture.

use jackioh_engine::combat::ally_attacks_attacker;
use jackioh_engine::effects::{self, ForcedAttackArgs};
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::seams;
use jackioh_engine::testkit::*;

use crate::rules::fixtures::harness::{Bench, both, setup_catalog};

/// (0) Field Spell: "When one of your Units attacks, it gains +`GAIN` Attack".
const BANNER: &str = "vg-ally-attacks-banner";
const BODY: &str = "stand-in (0) 2/9 Rush";
const WALL: &str = "stand-in (0) 0/30";
const GAIN: i32 = 3;
const ATTACK: i32 = 2;
const WALL_HEALTH: i32 = 30;

fn register() {
    setup_catalog();
    let mut catalog: CardDefs = registered_catalog().clone();
    let face = json!({ "keywords": [], "text": BANNER });
    let def: CardDef = json_as(json!({
        "id": BANNER,
        "index": "7759004",
        "name": "vg-ally-attacks-banner (allyAttacks fixture)",
        "set": "Core",
        "type": "Field Spell",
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
    scripts.insert(
        BANNER.to_string(),
        both(Script {
            ally_attacks: Some(hook(|ctx| {
                let Some(attacker) = ally_attacks_attacker(ctx) else {
                    return vec![];
                };
                vec![effects::buff(json_as(json!({
                    "target": { "of": "instance", "instanceId": attacker },
                    "attack": GAIN,
                })))]
            })),
            ..Script::default()
        }),
    );
    register_scripts(scripts);
}

fn board(seed: &str) -> Scenario {
    register();
    scenario(json!({
        "seed": seed,
        "p1": { "backrow": [{ "def": BANNER, "faceUp": true, "lane": 1 }], "field": [{ "def": BODY, "lane": 1 }] },
        "p2": { "field": [{ "def": WALL, "lane": 1 }, { "def": BODY, "lane": 2 }] },
    }))
}

/// R7759004: a declared attack's own combat deals the gain.
#[test]
fn r7759004_a_declared_attack_gains_before_its_combat() {
    let mut s = board("r7759004-declared");
    let (mine, wall) = (s.unit_at(P1, 1), s.unit_at(P2, 1));
    s.attack(&mine, &wall);
    assert_eq!(s.stats(&wall).health, WALL_HEALTH - ATTACK - GAIN);
}

/// R7759004: a forced attack gains as well, before its combat.
#[test]
fn r7759004_a_forced_attack_gains_before_its_combat() {
    let mut s = board("r7759004-forced");
    let (mine, wall) = (s.unit_at(P1, 1), s.unit_at(P2, 1));
    let forced = effects::forced_attack(ForcedAttackArgs {
        attacker: json_as(json!({ "of": "instance", "instanceId": mine.id })),
        target: json_as(json!({ "of": "instance", "instanceId": wall.id })),
        allies: None,
    });
    let state = s.state_mut();
    let mut bench = Bench::new(state);
    {
        let mut engine = bench.sink(state);
        {
            let mut ctx = make_context(
                &mut engine,
                None,
                HookOptions {
                    controller: Some(P1),
                    ..Default::default()
                },
            );
            (forced.apply)(&mut ctx);
        }
        settle(&mut engine, Default::default());
    }
    state.rng_cursor = bench.rng.cursor();
    assert_eq!(s.stats(&wall).health, WALL_HEALTH - ATTACK - GAIN);
}

/// R7759004: only the holder's side's attacks run it.
#[test]
fn r7759004_an_enemy_attack_runs_nothing() {
    let mut s = board("r7759004-enemy");
    s.end_turn();
    let theirs = s.unit_at(P2, 2);
    s.attack(&theirs, "hero");
    assert_eq!(s.stats(&theirs).attack, ATTACK);
}

/// R7759004, R5453000: each run is reported as an attack hook, so the fuzz's I18 reads its gain as no forecast
/// drift.
#[test]
fn r7759004_r5453000_each_run_is_reported_as_an_attack_hook() {
    let mut s = board("r7759004-reported");
    let (mine, wall) = (s.unit_at(P1, 1), s.unit_at(P2, 1));
    let banner = s.backrow(P1, 1).expect("the banner").id;
    seams::start_hook_runs();
    s.attack(&mine, &wall);
    let runs = seams::take_hook_runs();
    let attack_hook = seams::HookRunKind::AttackHook(jackioh_engine::combat::ALLY_ATTACKS_WORK);
    assert!(
        runs.iter()
            .any(|run| run.card_id == banner && run.kind == attack_hook),
        "{runs:?}"
    );
}
