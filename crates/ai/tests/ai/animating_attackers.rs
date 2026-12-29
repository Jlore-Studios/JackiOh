//! "Animated on your turn" cards in the AI's reads before their controller's turn (R9319000, #9319).

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN, ai_options, close, register_cards, trace, unit};

/// VG #22 Sorrow Blade: a 9/3 Field Spell, Animated on your turn.
const BLADE: &str = "vainglorious-022";
/// S++ #26 Infiltrator: a 5/1 Field Spell, Animated on your turn and nothing else.
const INFILTRATOR: &str = "stinkyscapeplusplus-026";
/// S #157 The Gauntlet: the middle three lanes' Units fight only each other.
const GAUNTLET: &str = "stinkyscape-157";
/// S #174 Aerelret: a Trap with a printed chance to answer an attack.
const AERELRET: &str = "stinkyscape-174";
const VANILLA: &str = "core-008";
const STAND_IN: &str = "stand-in (0) 2/2";
const LIBRARY: &[&str] = &[VANILLA; 6];
/// The life a hero has where no threat here is lethal.
const SAFE: i32 = 60;

const OFF: EvalWeights = EvalWeights {
    animating_attackers_read: false,
    ..AI_EVAL
};

fn board(p1: Value, p2: Value) -> Scenario {
    register_cards();
    let (mut p1, mut p2) = (p1, p2);
    p1["library"] = json!(LIBRARY);
    p2["library"] = json!(LIBRARY);
    scenario(json!({ "seed": "ai-animating", "p1": p1, "p2": p2 }))
}

/// The human's `field` and face-up `backrow`, facing an AI with nothing on its side.
fn enemy(field: Value, backrow: Value) -> GameState {
    board(
        json!({ "health": SAFE }),
        json!({ "field": field, "backrow": backrow }),
    )
    .state()
    .clone()
}

fn body(attack: i32, health: i32) -> Value {
    json!({ "def": STAND_IN, "statsOverride": { "attack": attack, "health": health } })
}

/// `def`'s printed Attack and Health, read from the catalog.
fn printed(def: &str) -> (i32, i32) {
    register_cards();
    let face = &jackioh_cards::CATALOG[def].base;
    (face.attack.expect("attack"), face.health.expect("health"))
}

fn backrow_card(state: &mut GameState, player: PlayerId) -> &mut CardInstance {
    let card = state.players[player].backrow.iter_mut().flatten().next();
    card.expect("a backrow card")
}

fn turn_ended(state: &GameState) -> GameState {
    let action = Action {
        player_id: state.active,
        nonce: Default::default(),
        body: ActionBody::EndTurn {},
        judged: Vec::new(),
    };
    let done = reduce(state, &action);
    assert!(done.error.is_none(), "{:?}", done.error);
    done.state
}

/// The Attack of the human's Units the engine lets attack the AI's hero now.
fn hero_attack(state: &GameState) -> i32 {
    let hero = format!("hero-{AI}");
    legal_actions(state, HUMAN)
        .iter()
        .filter_map(|action| match action {
            ActionBody::Attack {
                attacker_id,
                target_id,
            } if *target_id == hero => find_instance(state, attacker_id),
            _ => None,
        })
        .map(|unit| unit_view(state, unit).attack)
        .sum()
}

#[test]
fn r9319000_every_animated_on_your_turn_card_threatens_what_its_attack_deals() {
    register_cards();
    let mut walked = 0;
    for (id, def) in jackioh_cards::CATALOG.iter() {
        for (radiant, face) in [(false, &def.base), (true, &def.radiant)] {
            if !has_keyword(&face.keywords, KeywordKind::AnimatedOnYourTurn) {
                continue;
            }
            walked += 1;
            let mut s = board(
                json!({ "health": SAFE }),
                json!({ "backrow": [{ "def": id, "radiant": radiant, "faceUp": true }] }),
            );
            let threat = face_threat(s.state(), HUMAN);
            assert!(threat > 0, "{id}, radiant {radiant}");
            assert_eq!(
                face_threat_with(s.state(), HUMAN, &OFF),
                0,
                "{id}, radiant {radiant}"
            );
            s.end_turn();
            assert_eq!(
                face_threat(s.state(), HUMAN),
                threat,
                "{id}, radiant {radiant}: on its turn"
            );
            let before = s.state().players[AI].hero.health;
            let attacker = unit(s.state(), HUMAN, id).id.clone();
            s.attack(attacker.as_str(), "hero");
            let dealt = before - s.state().players[AI].hero.health;
            assert_eq!(threat, dealt, "{id}, radiant {radiant}: dealt");
        }
    }
    assert!(walked > 0, "the catalog holds such a card");
}

/// Sorrow Blade's Equip turns its host into an Animated on your turn Field Spell (R5865216), as Mechanic
/// Break does.
#[test]
fn r9319000_a_unit_made_an_animated_field_spell_threatens_too() {
    let mut s = board(
        json!({ "health": SAFE }),
        json!({ "field": [body(6, 4)], "hand": [BLADE] }),
    );
    let host = unit(s.state(), HUMAN, STAND_IN).clone();
    let blade = s.card(BLADE).id.clone();
    s.end_turn();
    s.state_mut().players[HUMAN].mana.current = 10;
    let equip = json!({ "modes": ["equip"], "zone": 2, "targets": pick::instance(&host) });
    s.play(blade.as_str(), equip);
    let attack = s.stats(host.id.as_str()).attack;
    assert!(attack > 6);
    s.end_turn();
    assert!(
        active_units_of(s.state(), HUMAN).is_empty(),
        "home in the backrow"
    );
    assert_eq!(face_threat(s.state(), HUMAN), attack);
}

/// The engine's own answer: what stands on the human's field once its turn has begun.
#[test]
fn r9319000_a_card_counts_only_with_a_unit_zone_to_enter() {
    let wall = body(0, 5);
    let walls = |n: usize| Value::Array(vec![wall.clone(); n]);
    let blade = printed(BLADE).0;
    let locked = |mut state: GameState, lanes: &[i32]| {
        for &lane in lanes {
            let zone = ZoneSlot {
                player: HUMAN,
                row: Row::Units,
                lane,
            };
            lock_zone(&mut state, zone);
        }
        state
    };
    // One zone, and a sleeper in the lane before the Blade's.
    let asleep = |turns: Option<i32>| {
        let mut state = enemy(walls(4), json!([INFILTRATOR, BLADE]));
        let sleeper = backrow_card(&mut state, HUMAN);
        assert_eq!(sleeper.def_id, INFILTRATOR);
        sleeper.slumber = Some(Slumber { turns });
        state
    };
    let one = json!([BLADE]);
    let two = json!([BLADE, INFILTRATOR]);
    let cases = [
        ("an empty row", enemy(json!([]), one.clone()), blade),
        ("a full row", enemy(walls(5), one.clone()), 0),
        // R688: a Lock refuses plays only.
        (
            "every zone locked",
            locked(enemy(json!([]), one), &[1, 2, 3, 4, 5]),
            blade,
        ),
        ("two cards, one zone", enemy(walls(4), two.clone()), blade),
        (
            "two cards, one locked zone",
            locked(enemy(walls(4), two.clone()), &[5]),
            blade,
        ),
        (
            "two cards, room for both",
            enemy(json!([]), two),
            blade + printed(INFILTRATOR).0,
        ),
        // R1839001: a card still asleep stays in the backrow; one that wakes takes the zone, sick.
        ("behind one asleep for 2 turns", asleep(Some(2)), blade),
        ("behind one with no countdown", asleep(None), blade),
        ("behind one that wakes", asleep(Some(1)), 0),
    ];
    for (name, state, expected) in cases {
        assert_eq!(face_threat(&state, HUMAN), expected, "{name}");
        assert_eq!(hero_attack(&turn_ended(&state)), expected, "{name}: the engine");
    }
}

#[test]
fn r9319000_a_taunt_in_defense_stops_it_as_it_stops_a_unit() {
    let (attack, health) = printed(INFILTRATOR);
    let mut wall = body(1, 4);
    wall["position"] = json!("DEF");
    let facing = |field: Value, backrow: Value| {
        let s = board(
            json!({ "field": [wall.clone()] }),
            json!({ "field": field, "backrow": backrow }),
        );
        face_threat(s.state(), HUMAN)
    };
    assert_eq!(facing(json!([]), json!([INFILTRATOR])), 0);
    // A second attacker gets past the Taunt as beside a standing Unit.
    let mate = body(7, 7);
    let animating = facing(json!([mate.clone()]), json!([INFILTRATOR]));
    assert_eq!(animating, facing(json!([mate, body(attack, health)]), json!([])));
    assert!(animating > 0);
}

#[test]
fn r9319000_the_gauntlet_bars_it_by_the_lane_it_enters() {
    let at = |lane: i32| {
        let state = enemy(
            json!([]),
            json!([{ "def": GAUNTLET, "lane": 1 }, { "def": BLADE, "lane": lane }]),
        );
        assert!(gauntlet_acts(&state));
        face_threat(&state, HUMAN)
    };
    assert_eq!(at(3), 0);
    assert_eq!(at(5), printed(BLADE).0);
}

#[test]
fn r9319000_on_its_owners_turn_the_threat_is_unchanged() {
    for full in [false, true] {
        let field = if full {
            Value::Array(vec![body(0, 5); 5])
        } else {
            json!([])
        };
        let state = turn_ended(&enemy(field, json!([BLADE])));
        assert_eq!(state.active, HUMAN);
        let expected = if full { 0 } else { printed(BLADE).0 };
        assert_eq!(face_threat(&state, HUMAN), expected, "full {full}");
        assert_eq!(face_threat_with(&state, HUMAN, &OFF), expected, "full {full}");
    }
}

#[test]
fn r9319000_a_brittle_or_dormant_card_threatens_nothing() {
    let base = enemy(json!([]), json!([BLADE]));
    let mut brittle = base.clone();
    // Its count began on its controller's last turn, so it ticks as the next one starts (R385).
    let since = brittle.turn - 1;
    backrow_card(&mut brittle, HUMAN).brittle = Some(BrittleCounter {
        count: 1,
        since,
        printed: None,
    });
    let mut dormant = base.clone();
    backrow_card(&mut dormant, HUMAN).slumber = Some(Slumber { turns: Some(2) });
    assert!(face_threat(&base, HUMAN) > 0);
    assert_eq!(face_threat(&brittle, HUMAN), 0, "it crumbles before it animates");
    assert!(
        active_units_of(&turn_ended(&brittle), HUMAN).is_empty(),
        "the engine"
    );
    assert_eq!(face_threat(&dormant, HUMAN), 0);
}

/// The flag adds the threat (or the pressure) of one attack and nothing else: `animated_share` pays for the
/// body, as `unit_worth` does a standing Unit's.
#[test]
fn r9319000_its_attack_is_paid_once() {
    let gain = |state: &GameState| {
        evaluate(state, AI, NextSwing::Enemy, &AI_EVAL) - evaluate(state, AI, NextSwing::Enemy, &OFF)
    };
    let attack = f64::from(printed(BLADE).0);
    close(
        gain(&enemy(json!([]), json!([BLADE]))),
        -AI_EVAL.threat_per_damage * attack,
    );
    let own = board(json!({ "backrow": [BLADE] }), json!({ "health": SAFE }));
    // The AI's own card, between its turns.
    let own = turn_ended(own.state());
    assert_eq!(own.active, HUMAN);
    close(gain(&own), AI_EVAL.pressure_per_damage * attack);
}

#[test]
fn r9319000_a_stand_down_and_an_attack_trap_count_it() {
    let (attack, health) = printed(BLADE);
    // A Unit the Blade kills and survives.
    let facing = |backrow: Value| {
        let s = board(
            json!({ "field": [body(health - 1, attack - 1)], "backrow": [AERELRET] }),
            json!({ "backrow": backrow }),
        );
        s.state().clone()
    };
    let stands = |state: &GameState| {
        let instance_id = unit(state, AI, STAND_IN).id.clone();
        stands_down(state, &ActionBody::SwitchPosition { instance_id })
    };
    let chance = |state: &GameState| {
        let trap = state.players[AI]
            .backrow
            .iter()
            .flatten()
            .next()
            .expect("the Trap");
        reveal_chance(state, trap)
    };
    let (none, one, two) = (
        facing(json!([])),
        facing(json!([BLADE])),
        facing(json!([BLADE, INFILTRATOR])),
    );
    assert!(!stands(&none));
    assert!(stands(&one));
    // R1849009: one roll for each coming attacker, at least one.
    let roll = chance(&none);
    close(chance(&one), roll);
    close(chance(&two), 1.0 - (1.0 - roll).powi(2));
}

#[test]
fn r9319000_hard_defends_against_sorrow_blade_at_12_life() {
    let turn = |p2: Value| {
        let s = board(json!({ "health": 12, "field": [body(5, 12)] }), p2);
        play_ai_turn(s.state(), AI, &mut ai_options("ai-animating", AI_GATE_BUDGET))
    };
    let defends = |turn: &AiTurnResult| {
        let switch = |action: &Action| matches!(action.body, ActionBody::SwitchPosition { .. });
        turn.actions.iter().any(switch)
    };
    let blade = turn(json!({ "backrow": [BLADE] }));
    assert!(defends(&blade), "{}", trace(&blade));
    // A standing Unit of its Attack that the 5/12 cannot kill first.
    let visible = turn(json!({ "field": [body(printed(BLADE).0, 90)] }));
    assert!(defends(&visible), "{}", trace(&visible));
    let nothing = turn(json!({}));
    assert!(!defends(&nothing), "{}", trace(&nothing));
}

#[test]
fn r9319000_greedy_eval_reads_as_before() {
    const { assert!(AI_EVAL.animating_attackers_read) };
    const { assert!(!GREEDY_EVAL.animating_attackers_read) };
    let state = enemy(json!([]), json!([BLADE]));
    assert_eq!(face_threat_with(&state, HUMAN, &GREEDY_EVAL), 0);
}
