//! R4808000: what `search_signature` and `unit_lanes` sign beyond the board's face (#4808): the last
//! Spell while a copier of it is in the seat's reach (C #57 Echo), the damage chain a Blood Bonder put a
//! Unit in (S+ #7), and the lane of a Dormant card and of an animated card's home zone. Each part only
//! when there is one, so every other position signs as before. R8786000 (#8786): which Unit a containment, a
//! granted ability or a Heroic option went on, the tripwires, lane sigils and slash of the board, (#8828)
//! which backrow card a Radiant Silence made Vanilla, and (#8725) an attack ramp a re-triggered Cry gave.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, budget_counter, register_cards};

const WILDFIRE: &str = "classic-055";
const ECHO: &str = "classic-057";
const COIN: &str = "core-t-coin";
const CHURNWALKER: &str = "stinkyscapeplus-007";
const SHIP_SMITH: &str = "stinkyscape-017";
const WARAXE: &str = "meditative-066";
const SEVEN: &str = "core-025";
const VANILLA: &str = "core-008";
const LIBRARY: [&str; 3] = [VANILLA, VANILLA, VANILLA];

fn id_of(state: &GameState, def_id: &str) -> String {
    let side = &state.players[AI];
    side.hand
        .iter()
        .chain(side.graveyard.iter())
        .find(|card| card.def_id == def_id)
        .unwrap_or_else(|| panic!("no {def_id}"))
        .id
        .clone()
}

fn plays(state: &GameState, def_id: &str) -> Vec<ActionBody> {
    let id = id_of(state, def_id);
    legal_actions(state, AI)
        .into_iter()
        .filter(|action| matches!(action, ActionBody::Play { instance_id, .. } if *instance_id == id))
        .collect()
}

fn in_lane(state: &GameState, def_id: &str, lane: i32) -> ActionBody {
    plays(state, def_id)
        .into_iter()
        .find(|action| matches!(action, ActionBody::Play { zone: Some(zone), .. } if zone.lane == lane))
        .unwrap_or_else(|| panic!("{def_id} has no play into lane {lane}"))
}

fn at_enemy_hero(state: &GameState, def_id: &str) -> ActionBody {
    plays(state, def_id)
        .into_iter()
        .find(|action| {
            matches!(action, ActionBody::Play { targets: Some(targets), .. }
                if targets.iter().any(|picked| matches!(picked, Selection::Hero { player } if *player == PlayerId::P2)))
        })
        .unwrap_or_else(|| panic!("{def_id} cannot aim at the enemy hero"))
}

fn step(state: &GameState, action: &ActionBody, n: usize) -> GameState {
    let next = reduce(state, &Action::new(action.clone(), AI, format!("r4808000:{n}")));
    assert!(next.error.is_none(), "{:?}", next.error);
    next.state
}

fn keys(actions: &[ActionBody]) -> Vec<String> {
    actions.iter().map(action_key).collect()
}

/// p1 holds C #55 Book of Wildfire, `extra` and The Coin with 1 mana, against a hero at 8.
fn spells_board(extra: Value, graveyard: Value) -> GameState {
    register_cards();
    scenario(json!({
        "seed": "r4808000-echo",
        "p1": { "hand": [WILDFIRE, extra, COIN], "graveyard": graveyard, "library": LIBRARY, "mana": 1 },
        "p2": { "hand": [VANILLA], "library": LIBRARY, "health": 8 },
    }))
    .state()
    .clone()
}

fn two_orders(root: &GameState) -> (GameState, GameState) {
    let coin_first = step(root, &plays(root, COIN)[0], 1);
    let coin_then_fire = step(&coin_first, &at_enemy_hero(&coin_first, WILDFIRE), 2);
    let fire_first = step(root, &at_enemy_hero(root, WILDFIRE), 3);
    let fire_then_coin = step(&fire_first, &plays(&fire_first, COIN)[0], 4);
    (coin_then_fire, fire_then_coin)
}

#[test]
fn r4808000_two_orders_of_two_spells_that_leave_echo_two_texts_sign_apart() {
    let (coin_then_fire, fire_then_coin) = two_orders(&spells_board(json!(ECHO), json!([])));
    assert_ne!(
        keys(&legal_actions(&coin_then_fire, AI)),
        keys(&legal_actions(&fire_then_coin, AI)),
        "Echo is Wildfire after one order and The Coin after the other"
    );
    assert_ne!(
        search_signature(&coin_then_fire, AI),
        search_signature(&fire_then_coin, AI)
    );
}

#[test]
fn r4808000_an_echo_in_the_graveyard_signs_the_last_spell_and_none_in_reach_signs_it_not() {
    let (one, other) = two_orders(&spells_board(json!(VANILLA), json!([ECHO])));
    assert_ne!(search_signature(&one, AI), search_signature(&other, AI));
    let (one, other) = two_orders(&spells_board(json!(VANILLA), json!([])));
    assert_eq!(search_signature(&one, AI), search_signature(&other, AI));
}

#[test]
fn r4808000_the_lethal_solver_finds_coin_wildfire_echo() {
    let root = spells_board(json!(ECHO), json!([]));
    let counter = budget_counter();
    let lethal = find_lethal(
        std::slice::from_ref(&root),
        AI,
        &counter,
        AI_BUDGET.nodes,
        Prices::NONE,
    );
    assert!(
        lethal.is_some(),
        "no lethal found after {} of {} nodes",
        counter.used(),
        AI_BUDGET.nodes
    );
}

#[test]
fn r4808000_decide_plays_the_coin_first_when_only_that_order_wins() {
    let root = spells_board(json!(ECHO), json!([]));
    let mut options = AiOptions::with_budget(create_rng("r4808000", 0), AI_BUDGET);
    let decision = decide(&root, AI, &mut options).expect("a decision");
    assert_eq!(
        action_key(&decision.action),
        action_key(&plays(&root, COIN)[0]),
        "{:?}: {:?}",
        decision.reason,
        keys(&decision.line)
    );
}

#[test]
fn r4808000_the_two_modes_of_a_blood_bonder_sign_apart() {
    register_cards();
    let root = scenario(json!({
        "seed": "r4808000-chain",
        "p1": { "hand": [CHURNWALKER], "field": [{ "def": VANILLA, "lane": 1 }, { "def": SEVEN, "lane": 2 }],
            "library": LIBRARY, "mana": 10 },
        "p2": { "hand": [VANILLA], "library": LIBRARY,
            "field": [{ "def": VANILLA, "lane": 1 }, { "def": VANILLA, "lane": 2 }] },
    }))
    .state()
    .clone();
    let all = plays(&root, CHURNWALKER);
    let mode_of = |action: &ActionBody| match action {
        ActionBody::Play {
            modes: Some(modes), ..
        } => modes.first().cloned(),
        _ => None,
    };
    let enemy = all
        .iter()
        .find(|action| mode_of(action).as_deref() == Some("enemy"))
        .expect("enemy")
        .clone();
    let mut friendly = enemy.clone();
    if let ActionBody::Play { modes, .. } = &mut friendly {
        *modes = Some(vec!["friendly".to_string()]);
    }
    assert!(all.contains(&friendly));
    let (a, b) = (step(&root, &enemy, 1), step(&root, &friendly, 2));
    let attack = legal_actions(&a, AI)
        .into_iter()
        .find(|action| matches!(action, ActionBody::Attack { target_id, .. } if target_id != "hero-p2"))
        .expect("an attack on a unit");
    assert_ne!(
        evaluate(&step(&a, &attack, 3), AI, NextSwing::Enemy, &AI_EVAL),
        evaluate(&step(&b, &attack, 4), AI, NextSwing::Enemy, &AI_EVAL),
        "the two modes play differently"
    );
    assert_ne!(search_signature(&a, AI), search_signature(&b, AI));
    assert_ne!(lane_free_signature(&a, AI), lane_free_signature(&b, AI));
}

#[test]
fn r4808000_a_dormant_units_two_lanes_are_lane_variants() {
    register_cards();
    let root = scenario(json!({
        "seed": "r4808000-dormant",
        "p1": { "hand": [SHIP_SMITH, VANILLA], "library": LIBRARY, "mana": 10 },
        "p2": { "hand": [VANILLA], "library": LIBRARY },
    }))
    .state()
    .clone();
    let (a, b) = (
        step(&root, &in_lane(&root, SHIP_SMITH, 1), 1),
        step(&root, &in_lane(&root, SHIP_SMITH, 3), 2),
    );
    assert_ne!(a.players[AI].units, b.players[AI].units, "two placements");
    assert_ne!(unit_lanes(&a), unit_lanes(&b));
    assert_eq!(lane_free_signature(&a, AI), lane_free_signature(&b, AI));
}

#[test]
fn r4808000_an_animated_cards_two_homes_are_lane_variants() {
    register_cards();
    let root = scenario(json!({
        "seed": "r4808000-home",
        "p1": { "hand": [WARAXE], "field": [{ "def": VANILLA, "lane": 1 }, { "def": VANILLA, "lane": 3 }],
            "library": LIBRARY, "mana": 10 },
        "p2": { "hand": [VANILLA], "library": LIBRARY },
    }))
    .state()
    .clone();
    let (a, b) = (
        step(&root, &in_lane(&root, WARAXE, 1), 1),
        step(&root, &in_lane(&root, WARAXE, 3), 2),
    );
    let waraxe = id_of(&root, WARAXE);
    let home = |state: &GameState| home_of(state, &waraxe).map(|home| home.zone.lane);
    assert_eq!(
        (home(&a), home(&b)),
        (Some(1), Some(3)),
        "animated off two backrow lanes"
    );
    let lane = |state: &GameState| {
        find_instance(state, &waraxe)
            .and_then(|card| slot_of(state, card))
            .map(|slot| slot.lane)
    };
    assert_eq!(lane(&a), lane(&b), "into one unit lane");
    assert_eq!(search_signature(&a, AI), search_signature(&b, AI));
    assert_ne!(unit_lanes(&a), unit_lanes(&b));
    assert_eq!(lane_free_signature(&a, AI), lane_free_signature(&b, AI));
}

const SPECTRE: &str = "stinkyscapeplus-106";
const PAWN: &str = "core-096";

/// p1 holds Mr. Vanilla, and Spectre (S+ #106, GIGA) when `giga`, with three face-down My Pawns closing
/// backrow lanes 3 to 5, so a GIGA fits at lanes 1 and 2 alone; then Vanilla into lane 1 or lane 3: one
/// Unit either way, which `search_signature` lists with no lane.
fn vanilla_placed(giga: bool) -> (GameState, GameState) {
    register_cards();
    let mut hand = vec![VANILLA];
    if giga {
        hand.push(SPECTRE);
    }
    let pawns: Vec<Value> = (3..=5)
        .map(|lane| json!({ "def": PAWN, "faceUp": false, "lane": lane }))
        .collect();
    let root = scenario(json!({
        "seed": "r5344001-giga",
        "p1": { "hand": hand, "backrow": pawns, "library": LIBRARY, "mana": 10 },
        "p2": { "hand": [VANILLA], "library": LIBRARY },
    }))
    .state()
    .clone();
    (
        step(&root, &in_lane(&root, VANILLA, 1), 1),
        step(&root, &in_lane(&root, VANILLA, 3), 2),
    )
}

/// R5344001 (#5344): with a GIGA card in the seat's hand, where its Units stand decides whether it fits,
/// so two placements that block and leave its one fit sign apart and offer different moves.
#[test]
fn r5344001_with_a_giga_card_in_hand_two_placements_that_change_its_fit_sign_apart() {
    let (blocked, open) = vanilla_placed(true);
    assert!(
        plays(&blocked, SPECTRE).is_empty(),
        "Mr. Vanilla in lane 1 leaves Spectre no fit"
    );
    assert!(
        !plays(&open, SPECTRE).is_empty(),
        "in lane 3 it leaves lanes 1 and 2"
    );
    let spectre = id_of(&open, SPECTRE);
    let offers_spectre = |state: &GameState| {
        candidate_actions(state, AI, Prices::NONE)
            .iter()
            .any(|action| matches!(action, ActionBody::Play { instance_id, .. } if *instance_id == spectre))
    };
    assert!(!offers_spectre(&blocked));
    assert!(offers_spectre(&open));
    assert_ne!(search_signature(&blocked, AI), search_signature(&open, AI));
    assert_ne!(lane_free_signature(&blocked, AI), lane_free_signature(&open, AI));
}

/// R5344001: with no GIGA card in hand the same two placements are lane variants.
#[test]
fn r5344001_with_no_giga_card_in_hand_the_two_placements_stay_lane_variants() {
    let (a, b) = vanilla_placed(false);
    assert_ne!(unit_lanes(&a), unit_lanes(&b), "two placements");
    assert_eq!(search_signature(&a, AI), search_signature(&b, AI));
    assert_eq!(lane_free_signature(&a, AI), lane_free_signature(&b, AI));
}

const NURSE_CLEAVER: &str = "classic-073";

/// p1 holds Mr. Vanilla beside a Vanilla in Defense in lane 5 (a Taunt), against `foe` hitting for 6 with
/// Trample granted, so a splash's excess reaches p1's hero (R4805000); then Vanilla into lane 3 or 4,
/// beside the Taunt: the same Units in the same order, which `search_signature` lists with no lane.
fn beside_the_taunt(foe: &str) -> (GameState, GameState) {
    register_cards();
    let mut s = scenario(json!({
        "seed": "r5344008-cleave",
        "p1": {
            "hand": [VANILLA],
            "field": [{ "def": VANILLA, "position": "DEF", "lane": 5 }],
            "library": LIBRARY,
            "mana": 10,
        },
        "p2": {
            "field": [{ "def": foe, "lane": 3, "statsOverride": { "attack": 6, "health": 6 } }],
            "hand": [VANILLA],
            "library": LIBRARY,
        },
    }));
    let foe = s.unit_at(PlayerId::P2, 3).id;
    s.card_mut(&foe).granted_keywords.push(Keyword::Trample);
    let root = s.state().clone();
    (
        step(&root, &in_lane(&root, VANILLA, 3), 1),
        step(&root, &in_lane(&root, VANILLA, 4), 2),
    )
}

/// R5344008 (#5344): against a Cleave unit, a Unit beside the Taunt it must attack takes its splash, whose
/// Trample excess reaches the hero, so the two placements score apart and `search_signature` signs them
/// apart. They stay lane variants (#1797): the lane-free signature reads them as one.
#[test]
fn r5344008_against_a_cleave_unit_two_placements_beside_and_apart_from_its_target_sign_apart() {
    let (apart, beside) = beside_the_taunt(NURSE_CLEAVER);
    assert_ne!(
        evaluate(&apart, AI, NextSwing::Enemy, &AI_EVAL),
        evaluate(&beside, AI, NextSwing::Enemy, &AI_EVAL),
        "the splash meets lane 4 and not lane 3"
    );
    assert_ne!(search_signature(&apart, AI), search_signature(&beside, AI));
    assert_eq!(lane_free_signature(&apart, AI), lane_free_signature(&beside, AI));
}

/// R5344008: against a unit with no Cleave the same two placements are lane variants.
#[test]
fn r5344008_against_no_cleave_unit_the_two_placements_stay_lane_variants() {
    let (apart, beside) = beside_the_taunt(VANILLA);
    assert_ne!(unit_lanes(&apart), unit_lanes(&beside), "two placements");
    assert_eq!(
        evaluate(&apart, AI, NextSwing::Enemy, &AI_EVAL),
        evaluate(&beside, AI, NextSwing::Enemy, &AI_EVAL)
    );
    assert_eq!(search_signature(&apart, AI), search_signature(&beside, AI));
    assert_eq!(lane_free_signature(&apart, AI), lane_free_signature(&beside, AI));
}

/// p1's Mr. Vanilla in lane 1 against `foe` in lane 3, Dormant for 2 turns; then Vanilla into lane 2, beside
/// it, or lane 3, apart. With `lent_cleave` p2's awake Units have Cleave (R1859007).
fn facing_a_sleeper(foe: &str, lent_cleave: bool) -> (GameState, GameState) {
    register_cards();
    let mut s = scenario(json!({
        "seed": "r5344008-dormant",
        "p1": { "hand": [VANILLA], "field": [{ "def": VANILLA, "lane": 1 }], "library": LIBRARY, "mana": 10 },
        "p2": { "hand": [VANILLA], "field": [{ "def": foe, "lane": 3 }], "library": LIBRARY },
    }));
    if lent_cleave {
        s.state_mut().players[PlayerId::P2].mods.push(PlayerModifier {
            id: "r5344008-lend".to_string(),
            kind: ModifierKind::UnitsHaveKeyword {
                keyword: Keyword::Cleave,
                from_spell: None,
            },
            expiry: ModifierExpiry::Never,
        });
    }
    let foe = s.unit_at(PlayerId::P2, 3).id;
    s.card_mut(&foe).slumber = Some(Slumber { turns: Some(2) });
    let root = s.state().clone();
    (
        step(&root, &in_lane(&root, VANILLA, 2), 1),
        step(&root, &in_lane(&root, VANILLA, 3), 2),
    )
}

/// R5344008 (#10244): a Dormant Cleave unit is priced as the Unit it wakes as (R2380000), its splash on
/// Units side by side included (R6714000), a Cleave its side lends the awake Units too, so the two placements
/// score and sign apart.
#[test]
fn r5344008_against_a_dormant_cleave_unit_two_placements_sign_apart() {
    for (foe, lent_cleave) in [(NURSE_CLEAVER, false), (VANILLA, true)] {
        let (beside, apart) = facing_a_sleeper(foe, lent_cleave);
        assert_ne!(
            evaluate(&beside, AI, NextSwing::Enemy, &AI_EVAL),
            evaluate(&apart, AI, NextSwing::Enemy, &AI_EVAL),
            "{foe}: awake, its splash meets two Units side by side"
        );
        assert_ne!(
            search_signature(&beside, AI),
            search_signature(&apart, AI),
            "{foe}"
        );
        assert_eq!(
            lane_free_signature(&beside, AI),
            lane_free_signature(&apart, AI),
            "{foe}"
        );
    }
}

/// R5344008: against a Dormant unit with no Cleave the same two placements are lane variants.
#[test]
fn r5344008_against_a_dormant_unit_without_cleave_the_two_placements_stay_lane_variants() {
    let (beside, apart) = facing_a_sleeper(VANILLA, false);
    assert_ne!(unit_lanes(&beside), unit_lanes(&apart), "two placements");
    assert_eq!(
        evaluate(&beside, AI, NextSwing::Enemy, &AI_EVAL),
        evaluate(&apart, AI, NextSwing::Enemy, &AI_EVAL)
    );
    assert_eq!(search_signature(&beside, AI), search_signature(&apart, AI));
    assert_eq!(lane_free_signature(&beside, AI), lane_free_signature(&apart, AI));
}

const CONTAINMENT: &str = "infiniteassault-157";
const AESTHETIST: &str = "felinorsvshumans-079";
const VIOLA: &str = "vainglorious-054";
const YATES: &str = "vainglorious-069";
const SILVERNAIL: &str = "vainglorious-127";
const LYRA: &str = "vainglorious-106";
const SLASHED_DREAM: &str = "stinkyscapeplus-078";
/// R8786000: the lane each Unit of the scenes below is played into.
const CLEAR_LANE: i32 = 5;

/// `def_id` in p1's hand with 10 mana, `mine` and `theirs` on the field, no turn ending itself (R345).
fn holding(def_id: &str, mine: Value, theirs: Value) -> GameState {
    register_cards();
    let mut s = scenario(json!({
        "seed": "r8786000",
        "p1": { "hand": [def_id, VANILLA], "field": mine, "library": LIBRARY, "mana": 10 },
        "p2": { "hand": [VANILLA], "field": theirs, "library": LIBRARY },
    }));
    for player in PLAYER_IDS {
        s.state_mut().players[player].auto_end_turn = Some(false);
    }
    s.state().clone()
}

/// The one Unit in `player`'s `lane`.
fn unit_in(state: &GameState, player: PlayerId, lane: i32) -> String {
    let slot = ZoneSlot {
        player,
        row: Row::Units,
        lane,
    };
    card_at(state, slot).expect("a Unit in the lane").id.clone()
}

/// `root` after `def_id`'s play (a Unit's into `CLEAR_LANE`) aimed at `target`.
fn aimed_at(root: &GameState, def_id: &str, target: &str) -> GameState {
    let action = plays(root, def_id)
        .into_iter()
        .find(|action| {
            matches!(action, ActionBody::Play { zone, targets: Some(targets), .. }
                if zone.as_ref().is_none_or(|zone| zone.lane == CLEAR_LANE)
                    && targets.iter().any(|picked| matches!(picked,
                        Selection::Instance { instance_id } if instance_id == target)))
        })
        .unwrap_or_else(|| panic!("{def_id} cannot aim at {target}"));
    step(root, &action, 1)
}

/// `root` after `def_id`'s play into `CLEAR_LANE` in `mode`.
fn in_mode(root: &GameState, def_id: &str, mode: &str) -> GameState {
    let action = plays(root, def_id)
        .into_iter()
        .find(|action| {
            matches!(action, ActionBody::Play { zone: Some(zone), modes: Some(modes), .. }
                if zone.lane == CLEAR_LANE && modes.iter().any(|picked| picked == mode))
        })
        .unwrap_or_else(|| panic!("{def_id} has no {mode}"));
    step(root, &action, 1)
}

/// `root` after each answer the seat's open prompt takes.
fn answered(root: &GameState) -> Vec<GameState> {
    legal_actions(root, AI)
        .iter()
        .filter(|action| matches!(action, ActionBody::Answer { .. }))
        .map(|answer| step(root, answer, 2))
        .collect()
}

#[track_caller]
fn assert_all_sign_apart(children: &[GameState]) {
    assert!(children.len() > 1, "a choice of {}", children.len());
    for (at, one) in children.iter().enumerate() {
        for other in &children[at + 1..] {
            assert_ne!(search_signature(one, AI), search_signature(other, AI));
            assert_ne!(lane_free_signature(one, AI), lane_free_signature(other, AI));
        }
    }
}

#[test]
fn r8786000_containing_either_enemy_unit_signs_apart() {
    let theirs = json!([{ "def": SEVEN, "lane": 1 }, { "def": VANILLA, "lane": 3 }]);
    let root = holding(CONTAINMENT, json!([]), theirs);
    assert_all_sign_apart(
        &[1, 3].map(|lane| aimed_at(&root, CONTAINMENT, &unit_in(&root, PlayerId::P2, lane))),
    );
}

#[test]
fn r8786000_the_aesthetists_ability_on_either_human_signs_apart() {
    let mine = json!([{ "def": VANILLA, "lane": 1 }, { "def": VANILLA, "lane": 2 }]);
    let root = holding(AESTHETIST, mine, json!([{ "def": VANILLA, "lane": 1 }]));
    let humans = [(AI, 1), (AI, 2), (PlayerId::P2, 1)];
    assert_all_sign_apart(
        &humans.map(|(player, lane)| aimed_at(&root, AESTHETIST, &unit_in(&root, player, lane))),
    );
}

#[test]
fn r8786000_violas_four_options_sign_apart() {
    let root = holding(VIOLA, json!([]), json!([]));
    let options = ["melodiousTune", "harmony", "discord", "powerBallad"];
    assert_all_sign_apart(&options.map(|option| in_mode(&root, VIOLA, option)));
}

#[test]
fn r8786000_yatess_flail_and_maw_sign_apart() {
    let root = holding(YATES, json!([]), json!([{ "def": VANILLA, "lane": 1 }]));
    assert_all_sign_apart(&["devastationFlail", "wolfsMaw"].map(|option| in_mode(&root, YATES, option)));
}

const REWIND: &str = "classic-054";

/// R8786000 (#8725): C #54 Rewind runs a fielded Yates's Cry again, which records no Heroic option, so the
/// Flail's ramp is all that tells its answer from the Maw's, which moves nothing here.
#[test]
fn r8786000_a_flail_from_a_triggered_cry_signs_apart_from_a_maw() {
    let wall = json!([{ "def": VANILLA, "lane": 1, "statsOverride": { "attack": 0, "health": 40 } }]);
    let root = holding(REWIND, json!([{ "def": YATES, "lane": 1 }]), wall);
    let yates = unit_in(&root, AI, 1);
    let wall = unit_in(&root, PlayerId::P2, 1);
    let asked = aimed_at(&root, REWIND, &yates);
    let answered_with = |option: &str| {
        let answer = legal_actions(&asked, AI)
            .into_iter()
            .find(|action| matches!(action, ActionBody::Answer { .. }) && action_key(action).contains(option))
            .unwrap_or_else(|| panic!("no {option} in {:?}", keys(&legal_actions(&asked, AI))));
        step(&asked, &answer, 2)
    };
    let children = ["devastationFlail", "wolfsMaw"].map(answered_with);
    let [flail, maw] = children
        .each_ref()
        .map(|state| find_instance(state, &yates).expect("Yates"));
    assert!(flail.attack_ramp.is_some());
    assert!(maw.attack_ramp.is_none());
    assert_eq!(flail.heroic, maw.heroic, "a triggered Cry records no option");

    let attacks_again = children.each_ref().map(|state| {
        let attack = |state: &GameState| {
            legal_actions(state, AI).into_iter().find(|action| {
                matches!(action, ActionBody::Attack { attacker_id, target_id, .. }
                    if *attacker_id == yates && *target_id == wall)
            })
        };
        let first = attack(state).expect("Yates can attack the wall");
        attack(&step(state, &first, 3)).is_some()
    });
    assert_eq!(attacks_again, [true, false], "only the ramp gives another attack");
    assert_all_sign_apart(&children);
}

#[test]
fn r8786000_silvernails_two_rows_sign_apart() {
    let root = holding(SILVERNAIL, json!([]), json!([]));
    assert_all_sign_apart(&["unit zones", "backrow zones"].map(|row| in_mode(&root, SILVERNAIL, row)));
}

#[test]
fn r8786000_lyras_sigil_in_two_lanes_signs_apart() {
    let root = holding(LYRA, json!([]), json!([]));
    let children = answered(&in_mode(&root, LYRA, "imperialSigil"));
    assert!(
        children
            .iter()
            .all(|state| state.players[AI].lane_sigils.is_some())
    );
    assert_all_sign_apart(&children);
}

#[test]
fn r8786000_two_slashed_lanes_sign_apart() {
    let root = holding(SLASHED_DREAM, json!([]), json!([]));
    let children = answered(&step(&root, &plays(&root, SLASHED_DREAM)[0], 1));
    assert!(children.iter().all(|state| state.slashed_lane.is_some()));
    assert_all_sign_apart(&children);
}

const SILENCE: &str = "classicplus-009";
const SHEEPISH: &str = "core-041";
const GAUNTLET: &str = "stinkyscape-157";
const BAUBLE: &str = "classicplus-061";

/// R8786000 (#8828): a Vanilla backrow card changes no Unit's view here, so its own part must say it.
#[test]
fn r8786000_a_radiant_silence_on_either_backrow_card_signs_apart() {
    register_cards();
    for (backrow, face_up) in [([SHEEPISH, PAWN], false), ([BAUBLE, GAUNTLET], true)] {
        let theirs: Vec<Value> = backrow
            .iter()
            .zip(1..)
            .map(|(def, lane)| json!({ "def": def, "faceUp": face_up, "lane": lane }))
            .collect();
        let root = scenario(json!({
            "seed": "r8786000-silence",
            "p1": { "hand": [{ "def": SILENCE, "radiant": true }, VANILLA], "library": LIBRARY, "mana": 10 },
            "p2": { "hand": [VANILLA], "backrow": theirs, "library": LIBRARY },
        }))
        .state()
        .clone();
        let children = [0, 1].map(|at| {
            let target = root.players[PlayerId::P2].backrow[at].as_ref().expect("set");
            let child = aimed_at(&root, SILENCE, &target.id);
            assert!(find_instance(&child, &target.id).is_some_and(|card| card.vanilla));
            child
        });
        assert_all_sign_apart(&children);
    }
}

/// R8786000: with each field held on the board, the human's hidden card, and the marks it carries of the same
/// fields, move neither the signature nor the decision.
#[test]
fn r8786000_what_the_seat_cannot_see_changes_no_decision() {
    let mine = json!([{ "def": VANILLA, "lane": 1 }]);
    let mut first = holding(CONTAINMENT, mine, json!([{ "def": SEVEN, "lane": 1 }]));
    first.slashed_lane = Some(3);
    let contained = json!({ "untilTurn": first.turn + 1 });
    for (player, lane) in [(AI, 1), (PlayerId::P2, 1)] {
        let id = unit_in(&first, player, lane);
        let unit = find_instance_mut(&mut first, &id).expect("on the field");
        unit.contained = Some(json_as(contained.clone()));
        unit.granted_tags = Some(json_as(json!(["Felinor"])));
        unit.grants = Some(json_as(json!([{ "grant": "core-001#death", "radiant": false }])));
        let side = &mut first.players[player];
        side.tripwires = Some(vec![Row::Backrow]);
        side.lane_sigils = Some(json_as(
            json!([{ "lane": 2, "damage": 4, "heal": 4, "turnsLeft": 2 }]),
        ));
    }
    let mut second = first.clone();
    let hidden = &mut second.players[PlayerId::P2].hand[0];
    hidden.def_id = YATES.to_string();
    hidden.heroic = Some(json_as(json!({ "unlucky": 2, "spelled": true })));
    hidden.granted_tags = Some(json_as(json!(["Felinor"])));
    assert_ne!(hash_state(&first), hash_state(&second));
    assert_eq!(search_signature(&first, AI), search_signature(&second, AI));
    let decide_on = |state: &GameState| {
        decide(state, AI, &mut AiOptions::new(create_rng("r8786000-hidden", 0))).expect("a decision")
    };
    assert_eq!(decide_on(&first), decide_on(&second));
}
