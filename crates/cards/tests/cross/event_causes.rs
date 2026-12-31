//! R8517000: every event names its cause (its source, its parent, its depth), shown on the issue's four
//! chains with shipped cards: a Radiant Jogg's Box (C+ #47), a Death that kills a Unit with a Death (IA #17
//! Cluster Drone), a trap answering an attack (TG #13 Explosive Trap) and a board wipe (Core #17 Flood's
//! Radiant destroy mode).

use jackioh_engine::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

use super::scenario;

const BOX: &str = "classicplus-047";
const RADIANT_CASTS: usize = 20;
const DRONE: &str = "infiniteassault-017";
const HIT_JOB: &str = "core-016";
const FLOOD: &str = "core-017";
const DESTROY_ENEMY: &str = "destroy all enemy units";
const EXPLOSIVE_TRAP: &str = "traininggrounds-013";
const VANILLA: &str = "core-008";
const MENACE: &str = "core-019";
const FILLER: &str = "core-010";
const DOMINO: &str = "puzzlebox-006";
const SEESAW: &str = "puzzlebox-031";
const MATCH_MAKING: &str = "vainglorious-209";
const IRON_CURTAIN: &str = "infiniteassault-165";
const SPELL_TYRANT: &str = "classic-056";
const SHADOWSTEP: &str = "classic-014";
const GAOKAO: &str = "meditative-034";
const MANDATE: &str = "meditative-078";

/// The newest action's events and causes, one cause per event, each parent before its child and each depth
/// its parent's plus one (0 at a root).
fn caused(s: &Scenario) -> (Vec<GameEvent>, Vec<EventCause>) {
    let entry = s.state().applied.last().expect("an action was remembered");
    assert_eq!(entry.events, s.last_events(), "the newest entry is the step's");
    assert_eq!(entry.causes.len(), entry.events.len(), "one cause per event");
    for (at, cause) in entry.causes.iter().enumerate() {
        match cause.parent {
            Some(parent) => {
                let parent = parent as usize;
                assert!(parent < at, "event {at}'s parent {parent} comes after it");
                assert_eq!(cause.depth, entry.causes[parent].depth + 1, "event {at}'s depth");
            }
            None => assert_eq!(cause.depth, 0, "root {at}'s depth"),
        }
    }
    (entry.events.clone(), entry.causes.clone())
}

fn source_of(cause: &EventCause) -> Option<&str> {
    cause.source_id.as_deref()
}

fn played_at(events: &[GameEvent], id: &str) -> usize {
    events
        .iter()
        .position(|event| matches!(event, GameEvent::CardPlayed { instance_id, .. } if instance_id == id))
        .expect("the card was played")
}

fn destroyed_at(events: &[GameEvent], id: &str) -> usize {
    events
        .iter()
        .position(|event| matches!(event, GameEvent::Destroyed { instance_id, .. } if instance_id == id))
        .expect("the unit was destroyed")
}

/// The `damage` events `source` dealt, by place.
fn hits_by(events: &[GameEvent], source: &str) -> Vec<usize> {
    events
        .iter()
        .enumerate()
        .filter(|(_, event)| {
            matches!(event, GameEvent::Damage { source_id: Some(from), amount, .. } if from == source && *amount > 0)
        })
        .map(|(at, _)| at)
        .collect()
}

#[test]
fn r8517000_radiant_joggs_box_casts_hang_under_the_box_and_their_effects_under_each_cast() {
    for i in 0..60 {
        let mut s = scenario(json!({
            "seed": format!("event-causes-box-{i}"),
            "p1": {
                "hand": [{ "def": BOX, "radiant": true }, FILLER],
                "library": [VANILLA, VANILLA, VANILLA],
                "field": [VANILLA],
            },
            "p2": { "hand": [FILLER, FILLER], "field": [VANILLA], "library": [VANILLA, VANILLA] },
        }));
        let box_id = s.card(BOX).id.clone();
        s.play(BOX, json!({}));
        if s.state().pending.is_some() || s.state().result.is_some() {
            continue;
        }
        let (events, causes) = caused(&s);
        let opened = played_at(&events, &box_id);
        assert_eq!(causes[opened], EventCause::default(), "the Box's play is the action's own");
        let casts: Vec<(usize, String)> = events
            .iter()
            .enumerate()
            .filter_map(|(at, event)| match event {
                GameEvent::CardPlayed { instance_id, .. } if causes[at].parent == Some(opened as u32) => {
                    Some((at, instance_id.clone()))
                }
                _ => None,
            })
            .collect();
        if casts.len() != RADIANT_CASTS {
            continue;
        }
        let mut effects = 0;
        for (cast_at, cast_id) in &casts {
            // Each cast hangs under the Box's play, the Box's doing.
            assert_eq!(causes[*cast_at].depth, 1);
            assert_eq!(source_of(&causes[*cast_at]), Some(box_id.as_str()));
            let resolved = events
                .iter()
                .position(|event| matches!(event, GameEvent::CardResolved { instance_id, .. } if instance_id == cast_id));
            if let Some(resolved) = resolved {
                assert_eq!(causes[resolved].parent, Some(opened as u32), "{cast_id}'s `cardResolved`");
                assert_eq!(source_of(&causes[resolved]), Some(box_id.as_str()));
            }
            // Its own effects hang under its play, its doing, one deeper.
            for (at, cause) in causes.iter().enumerate() {
                if cause.parent == Some(*cast_at as u32) && source_of(cause) == Some(cast_id.as_str()) {
                    assert_eq!(cause.depth, 2, "event {at} of {cast_id}");
                    effects += 1;
                }
            }
        }
        assert!(effects > 0, "some cast did something");
        return;
    }
    panic!("no seed cast all 20 Spells quietly");
}

#[test]
fn r8517000_a_death_that_kills_runs_its_death_under_the_destroyed() {
    let mut s = scenario(json!({
        "p1": { "hand": [HIT_JOB], "field": [DRONE], "library": [FILLER], "mana": 10 },
        "p2": { "field": [DRONE, MENACE], "library": [FILLER] },
    }));
    let mine = s.unit_at(P1, 1);
    let theirs = s.unit_at(P2, 1);
    let menace = s.unit_at(P2, 2);
    let job = s.card(HIT_JOB).id.clone();
    s.play(HIT_JOB, json!({ "targets": pick::instance(&theirs) }));
    let (events, causes) = caused(&s);

    let played = played_at(&events, &job);
    let first = destroyed_at(&events, &theirs.id);
    assert_eq!(causes[first].parent, Some(played as u32));
    assert_eq!(causes[first].depth, 1);
    // Its Death hits my drone, under its `destroyed`, its doing.
    let hit = hits_by(&events, &theirs.id)
        .into_iter()
        .find(|at| matches!(&events[*at], GameEvent::Damage { target_id, .. } if *target_id == mine.id))
        .expect("the first Death hits my drone");
    assert_eq!(causes[hit].parent, Some(first as u32));
    assert_eq!(causes[hit].depth, 2);
    // My drone's death answers that hit, and its Death hangs under it.
    let second = destroyed_at(&events, &mine.id);
    assert_eq!(causes[second].parent, Some(hit as u32));
    assert_eq!(causes[second].depth, 3);
    let back = hits_by(&events, &mine.id)
        .into_iter()
        .find(|at| matches!(&events[*at], GameEvent::Damage { target_id, .. } if *target_id == menace.id))
        .expect("the second Death hits their Menace");
    assert_eq!(source_of(&causes[back]), Some(mine.id.as_str()));
    assert_eq!(causes[back].parent, Some(second as u32));
    assert_eq!(causes[back].depth, 4);
}

#[test]
fn r8517000_a_trap_answering_an_attack_hangs_under_attack_declared() {
    let mut s = scenario(json!({
        "active": "p2",
        "p1": {
            "hand": [FILLER],
            "library": [FILLER, FILLER],
            "backrow": [{ "def": EXPLOSIVE_TRAP, "faceUp": false, "lane": 2 }],
        },
        "p2": { "hand": [FILLER], "field": [VANILLA, MENACE], "library": [FILLER, FILLER] },
    }));
    let trap = s.card(EXPLOSIVE_TRAP).id.clone();
    let attacker = s.unit_at(P2, 1);
    s.attack(&attacker, "hero");
    let (events, causes) = caused(&s);

    let declared = events
        .iter()
        .position(|event| matches!(event, GameEvent::AttackDeclared { .. }))
        .expect("the attack is declared");
    assert_eq!(causes[declared], EventCause::default(), "the attack is the action's own");
    let fired = events
        .iter()
        .position(|event| matches!(event, GameEvent::TrapFired { instance_id, .. } if *instance_id == trap))
        .expect("the trap fires");
    assert_eq!(causes[fired].parent, Some(declared as u32));
    assert_eq!(causes[fired].depth, 1);
    let hits = hits_by(&events, &trap);
    assert_eq!(hits.len(), 2, "it hits every enemy Unit");
    for hit in hits {
        assert_eq!(source_of(&causes[hit]), Some(trap.as_str()));
        assert_eq!(causes[hit].parent, Some(fired as u32));
        assert_eq!(causes[hit].depth, 2);
    }
}

#[test]
fn r8517000_a_board_wipe_hangs_each_destroyed_under_the_wipe_and_each_death_under_its_destroyed() {
    let mut s = scenario(json!({
        "p1": {
            "hand": [{ "def": FLOOD, "radiant": true }],
            "field": [MENACE],
            "library": [FILLER, FILLER],
            "mana": 10,
        },
        "p2": { "field": [DRONE, DRONE], "library": [FILLER] },
    }));
    let flood = s.card(FLOOD).id.clone();
    let menace = s.unit_at(P1, 1);
    let drones = [s.unit_at(P2, 1), s.unit_at(P2, 2)];
    s.play(FLOOD, json!({ "modes": [DESTROY_ENEMY] }));
    let (events, causes) = caused(&s);

    let wipe = played_at(&events, &flood);
    assert_eq!(causes[wipe], EventCause::default());
    for drone in &drones {
        let died = destroyed_at(&events, &drone.id);
        assert_eq!(causes[died].parent, Some(wipe as u32), "{}'s death answers the wipe", drone.id);
        assert_eq!(causes[died].depth, 1);
        assert_eq!(source_of(&causes[died]), Some(flood.as_str()), "R8519005: the wipe's doing");
        let hit = hits_by(&events, &drone.id)
            .into_iter()
            .find(|at| matches!(&events[*at], GameEvent::Damage { target_id, .. } if *target_id == menace.id))
            .expect("each Death hits the Menace");
        assert_eq!(causes[hit].parent, Some(died as u32), "{}'s Death", drone.id);
        assert_eq!(causes[hit].depth, 2);
    }
}

/// R8519005: a Domino that destroys the next is that death's source, and the wall that killed the first is not.
#[test]
fn r8519005_a_row_of_dominoes_falls_each_by_the_one_before() {
    let mut s = scenario(json!({
        "p1": { "field": [DOMINO, DOMINO, DOMINO], "hand": [FILLER], "library": [FILLER, FILLER] },
        "p2": { "field": ["stand-in (1) 9/9"], "library": [FILLER, FILLER] },
    }));
    let row = [1, 2, 3].map(|lane| s.unit_at(P1, lane));
    let wall = s.unit_at(P2, 1);
    s.attack(&row[0], &wall);
    let (events, causes) = caused(&s);
    let died = [0, 1, 2].map(|at| destroyed_at(&events, &row[at].id));
    assert_eq!(source_of(&causes[died[0]]), None, "a hit's death: its `damage` names the wall");
    for at in [1, 2] {
        assert_eq!(source_of(&causes[died[at]]), Some(row[at - 1].id.as_str()));
        assert_eq!(causes[died[at]].parent, Some(died[at - 1] as u32));
    }
}

/// R8519005: a trigger that destroys is the source, not what killed the Unit it answered.
#[test]
fn r8519005_a_seesaw_is_the_source_of_the_death_it_causes() {
    let mut s = scenario(json!({
        "p1": {
            "field": ["stand-in (1) 9/9", { "def": "stand-in (1) 1/9", "lane": 3 }],
            "backrow": [{ "def": SEESAW, "faceUp": true }],
            "hand": [FILLER],
            "library": [FILLER, FILLER],
        },
        "p2": { "field": [{ "def": "stand-in (1) 1/1", "lane": 3 }], "library": [FILLER, FILLER] },
    }));
    let seesaw = s.card(SEESAW).id.clone();
    let (killer, across, prey) = (s.unit_at(P1, 1), s.unit_at(P1, 3), s.unit_at(P2, 3));
    s.attack(&killer, &prey);
    let (events, causes) = caused(&s);
    let (first, second) = (destroyed_at(&events, &prey.id), destroyed_at(&events, &across.id));
    assert_eq!(source_of(&causes[second]), Some(seesaw.as_str()));
    assert_eq!(causes[second].parent, Some(first as u32));
}

/// R8519005: VG #209's fight destroys an attacker that a trap's shot left alive: the death answers the shot and
/// names the Field Spell, and the monitor's I34 agrees. A shot that kills it leaves the death the shot's.
#[test]
fn r8519005_a_death_answers_a_hit_it_survived_by_the_card_that_marked_it() {
    for (attacker, survives) in [("stand-in (1) 1/9", true), ("stand-in (1) 1/2", false)] {
        let mut s = scenario(json!({
            "p1": { "hand": [FILLER], "field": [attacker], "library": [FILLER, FILLER] },
            "p2": {
                "field": ["stand-in (1) 1/9"],
                "backrow": [{ "def": MATCH_MAKING, "faceUp": true }, { "def": IRON_CURTAIN, "faceUp": false }],
                "library": [FILLER, FILLER],
            },
        }));
        let (mine, theirs) = (s.unit_at(P1, 1), s.unit_at(P2, 1));
        s.card_mut(&mine.id).rank = Some(1);
        s.card_mut(&theirs.id).rank = Some(6);
        let (fight, trap) = (s.card(MATCH_MAKING).id.clone(), s.card(IRON_CURTAIN).id.clone());
        let mut monitor = create_invariant_monitor(s.state());
        let attack = ActionBody::Attack { attacker_id: mine.id.clone(), target_id: theirs.id.clone() };
        let mut found = monitor.before(s.state(), P1, &attack);
        s.attack(&mine, &theirs);
        found.extend(monitor.after(s.last_events(), s.state()));
        found.retain(|line| !line.starts_with("I3 "));
        assert_eq!(found, Vec::<String>::new(), "survives: {survives}");

        let (events, causes) = caused(&s);
        let shot = hits_by(&events, &trap)[0];
        let died = destroyed_at(&events, &mine.id);
        assert_eq!(causes[died].parent, Some(shot as u32), "survives: {survives}");
        assert_eq!(source_of(&causes[died]), survives.then_some(fight.as_str()));
    }
}

/// R8519005 (handicap fuzz seed 2602): a Radiant Shadowstep Flickers a Unit 高考 marked, and Occidentless
/// Mandate destroys it later in the same step: the death names Mandate, and the monitor's I34 agrees.
#[test]
fn r8519005_a_unit_shadowstep_saved_from_one_destroy_dies_by_the_next() {
    let mut s = scenario(json!({
        "p1": {
            "hand": [{ "def": SPELL_TYRANT, "radiant": true }, FILLER],
            "graveyard": [GAOKAO, MANDATE],
            "library": [FILLER, FILLER],
            "mana": 10,
        },
        "p2": {
            "hand": [FILLER],
            "field": [VANILLA],
            "backrow": [{ "def": SHADOWSTEP, "faceUp": false, "radiant": true }],
            "library": [FILLER, FILLER],
        },
    }));
    let unit = s.unit_at(P2, 1);
    let (tyrant, mandate) = (s.card(SPELL_TYRANT).id.clone(), s.card(MANDATE).id.clone());
    let mut monitor = create_invariant_monitor(s.state());
    let zone = json!({ "row": "units", "lane": 1 });
    let play: ActionBody =
        serde_json::from_value(json!({ "type": "play", "instanceId": tyrant, "zone": zone }))
            .expect("a play");
    let mut found = monitor.before(s.state(), P1, &play);
    s.play(SPELL_TYRANT, json!({ "zone": 1 }));
    found.extend(monitor.after(s.last_events(), s.state()));
    found.retain(|line| !line.starts_with("I3 "));
    assert_eq!(found, Vec::<String>::new());

    let (events, causes) = caused(&s);
    let saved = events
        .iter()
        .position(
            |event| matches!(event, GameEvent::Flickered { instance_id, .. } if *instance_id == unit.id),
        )
        .expect("Shadowstep saved the Unit from 高考");
    let died = destroyed_at(&events, &unit.id);
    assert!(saved < died, "saved at {saved}, dead at {died}");
    assert_eq!(source_of(&causes[died]), Some(mandate.as_str()));
}
