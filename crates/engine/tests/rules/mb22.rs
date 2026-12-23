//! Meditative batch 22 (issue #538) on the `mb22` fixtures: R1200 (ME-RANDOMTARGETS), a Mayor's targets
//! drawn but hand picks, modes and Tributes chosen; R1201, Lucky rerolls; R1202, R831006 (ME-ATTACKSUMMON),
//! Windfast's substitute; R1203 (ME-ATTACKSUMMON), joiners first; R1204 (ME-LETHALGUARD), §4.4 step 4a's
//! guard; R4188001, no forecast of a drawn target.

use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

use super::fixtures::harness::{
    act, act_result, back_slot, both, in_hand, live_mut, put, put_at, set_library, sink_for, unit_slot,
};
use super::fixtures::mb22 as fx;
use super::fixtures::mb22::{playing, recorder, replays_to};
use super::fixtures::spell_verbs::{nono_x, register_spell_verb_fixtures};

fn says(error: &Option<String>, text: &str) -> bool {
    error.as_deref().is_some_and(|message| message.contains(text))
}

fn play_action(player: PlayerId, instance_id: &str) -> Value {
    json!({ "type": "play", "instanceId": instance_id, "playerId": player })
}

fn attack_action(player: PlayerId, attacker_id: &str, target_id: &str) -> Value {
    json!({ "type": "attack", "attackerId": attacker_id, "targetId": target_id, "playerId": player })
}

fn end_turn(player: PlayerId) -> Value {
    json!({ "type": "endTurn", "playerId": player })
}

fn declared_attacks(events: &[GameEvent]) -> Vec<(String, String, bool, Option<String>)> {
    collect_events!(
        events,
        GameEvent::AttackDeclared { attacker_id, target_id, forced, instead_of } => {
            (attacker_id.clone(), target_id.clone(), *forced, instead_of.clone())
        },
    )
}

fn damaged(events: &[GameEvent]) -> Vec<(String, i32)> {
    collect_events!(events, GameEvent::Damage { target_id, amount, .. } => (target_id.clone(), *amount))
}

fn redirected(events: &[GameEvent]) -> Vec<(String, String)> {
    collect_events!(events, GameEvent::Redirected { from_id, to_id, .. } => (from_id.clone(), to_id.clone()))
}

fn on_field(state: &GameState, id: &str) -> bool {
    find_instance(state, id).is_some_and(|card| card.zone.z() == ZoneName::Field)
}

// R1200: everything random while a Mayor acts

#[test]
fn r1200_legal_actions_offer_plays_and_attacks_without_targets() {
    let mut state = playing("mb22-offers");
    put_at(&mut state, &fx::mayor.id, unit_slot(P1, 1));
    let bolt = in_hand(&mut state, &fx::bolt.id, P1, 1).remove(0);
    let skirmisher = put_at(&mut state, &fx::skirmisher.id, unit_slot(P1, 2));
    put_at(&mut state, &fx::palisade.id, unit_slot(P2, 1));

    let actions = legal_actions(&state, P1);
    let plays: Vec<&ActionBody> = actions
        .iter()
        .filter(|action| is_play_of(action, &bolt.id))
        .collect();
    assert_eq!(plays.len(), 1, "one play, not one per target");
    assert!(
        matches!(plays[0], ActionBody::Play { targets: None, .. }),
        "the play carries no targets: {:?}",
        plays[0]
    );
    let attacks: Vec<&ActionBody> = actions
        .iter()
        .filter(|action| {
            matches!(action, ActionBody::Attack { attacker_id, .. } if attacker_id == &skirmisher.id)
        })
        .collect();
    assert_eq!(attacks.len(), 1, "one attack per attacker");
    assert!(
        matches!(attacks[0], ActionBody::Attack { target_id, .. } if target_id == RANDOM_ATTACK_TARGET),
        "the attack names the random sentinel: {:?}",
        attacks[0]
    );
}

#[test]
fn r4188001_the_forecast_carries_no_attack_whose_target_a_mayor_draws() {
    let mut state = playing("mb22-forecast");
    let mayor = put_at(&mut state, &fx::mayor.id, unit_slot(P1, 1));
    let skirmisher = put_at(&mut state, &fx::skirmisher.id, unit_slot(P1, 2));
    state.players[P2].hero.health = 1;

    let offered = legal_actions(&state, P1).into_iter().any(|action| {
        matches!(&action, ActionBody::Attack { attacker_id, target_id }
            if attacker_id == &skirmisher.id && target_id == RANDOM_ATTACK_TARGET)
    });
    assert!(offered, "the attack names the random sentinel");
    let forecast = combat_forecast(&state, P1);
    assert!(forecast.attacks.is_empty(), "{:?}", forecast.attacks);
    assert!(!forecast.lethal, "a drawn target is no lethal swing");

    // With the Mayor gone, its named attacks are forecast, the lethal one too.
    assert!(jackioh_engine::zones::remove_from_field(
        &mut state,
        &mayor,
        Default::default()
    ));
    let forecast = combat_forecast(&state, P1);
    assert!(
        forecast
            .attacks
            .iter()
            .any(|entry| entry.attacker_id == skirmisher.id && entry.target_id == "hero-p2"),
        "{:?}",
        forecast.attacks
    );
    assert!(forecast.lethal);
}

#[test]
fn r1200_a_declared_target_is_drawn_and_replays() {
    let mut state = playing("mb22-drawn");
    put_at(&mut state, &fx::mayor.id, unit_slot(P1, 1));
    let bolt = in_hand(&mut state, &fx::bolt.id, P1, 1).remove(0);
    put_at(&mut state, &fx::ally.id, unit_slot(P2, 1));
    let start = state.clone();

    let mut rec = recorder(&state);
    let result = rec.play(play_action(P1, &bolt.id));
    assert_eq!(damaged(&result.events).len(), 1);
    assert!(replays_to(&start, &rec.log, rec.state()));
}

#[test]
fn r1200_a_target_prompt_is_answered_at_once_for_either_player() {
    let mut state = playing("mb22-prompt");
    put_at(&mut state, &fx::mayor.id, unit_slot(P1, 1));
    let asker = in_hand(&mut state, &fx::asker.id, P1, 1).remove(0);
    state = act(&state, play_action(P1, &asker.id));
    assert!(state.pending.is_none(), "p1's target prompt was answered at once");
    assert!(on_field(&state, &asker.id));

    state = act(&state, end_turn(P1));
    let asker = in_hand(&mut state, &fx::asker.id, P2, 1).remove(0);
    state = act(&state, play_action(P2, &asker.id));
    assert!(state.pending.is_none(), "p2's target prompt was answered at once");
    assert!(on_field(&state, &asker.id));
}

#[test]
fn r1200_hand_picks_and_modes_stay_choices() {
    let mut state = playing("mb22-tricky");
    put_at(&mut state, &fx::mayor.id, unit_slot(P1, 1));
    // Hand: Tricky and the one card its pick can name.
    clear_hands(&mut state);
    let tricky = in_hand(&mut state, &fx::tricky.id, P1, 1).remove(0);
    let pick = in_hand(&mut state, &fx::ally.id, P1, 1).remove(0);

    let actions = legal_actions(&state, P1);
    let plays: Vec<&ActionBody> = actions
        .iter()
        .filter(|action| is_play_of(action, &tricky.id))
        .collect();
    assert_eq!(plays.len(), 2, "one play per mode, not per target");
    for play in &plays {
        match play {
            ActionBody::Play { targets, modes, .. } => {
                assert_eq!(
                    targets.as_ref().map(Vec::len),
                    Some(1),
                    "the hand pick stays: {play:?}"
                );
                assert!(modes.is_some(), "the mode stays: {play:?}");
            }
            _ => panic!("a play: {play:?}"),
        }
    }
    // Its hand pick stands; its declared target is drawn.
    state = act(
        &state,
        json!({
            "type": "play",
            "instanceId": tricky.id,
            "playerId": "p1",
            "targets": [{ "pick": "instance", "instanceId": pick.id }],
            "modes": ["red"],
        }),
    );
    assert!(find_instance(&state, &tricky.id).is_some_and(|card| card.zone.z() == ZoneName::Graveyard));
}

#[test]
fn r1200_an_attack_target_is_drawn_and_taunt_holds() {
    let mut state = playing("mb22-taunt");
    put_at(&mut state, &fx::mayor.id, unit_slot(P1, 1));
    let skirmisher = put_at(&mut state, &fx::skirmisher.id, unit_slot(P1, 2));
    let palisade = put_at(&mut state, &fx::palisade.id, unit_slot(P2, 1));
    put_at(&mut state, &fx::ally.id, unit_slot(P2, 2));

    let result = act_result(&state, attack_action(P1, &skirmisher.id, "random"));
    assert!(result.error.is_none(), "{:?}", result.error);
    let declared = declared_attacks(&result.events);
    assert_eq!(declared.len(), 1);
    assert_eq!(declared[0].1, palisade.id, "Taunt holds the draw");
    assert_eq!(
        damaged(&result.events),
        vec![(palisade.id.clone(), 3), (skirmisher.id.clone(), 2)],
        "the combat struck and struck back"
    );
}

#[test]
fn r1200_a_named_target_is_refused_and_the_view_flags_it() {
    let mut state = playing("mb22-named");
    put_at(&mut state, &fx::mayor.id, unit_slot(P1, 1));
    let skirmisher = put_at(&mut state, &fx::skirmisher.id, unit_slot(P1, 2));

    let result = act_result(&state, attack_action(P1, &skirmisher.id, "hero-p2"));
    assert_eq!(
        result.error,
        Some("targets are drawn at random while a Mayor acts".to_string())
    );
    assert_eq!(view_for(&state, P1).random_targets, Some(true));
    assert_eq!(view_for(&state, P2).random_targets, Some(true));

    // The sentinel with no Mayor is refused the other way round.
    let mut bare = playing("mb22-bare");
    let skirmisher = put_at(&mut bare, &fx::skirmisher.id, unit_slot(P1, 1));
    let result = act_result(&bare, attack_action(P1, &skirmisher.id, RANDOM_ATTACK_TARGET));
    assert_eq!(result.error, Some("no target random".to_string()));
}

#[test]
fn r1200_choices_return_once_the_mayor_leaves() {
    let mut state = playing("mb22-leaves");
    let mayor = put_at(&mut state, &fx::mayor.id, unit_slot(P1, 1));
    let bolt = in_hand(&mut state, &fx::bolt.id, P1, 1).remove(0);
    put_at(&mut state, &fx::ally.id, unit_slot(P2, 1));
    assert_eq!(view_for(&state, P1).random_targets, Some(true));

    assert!(jackioh_engine::zones::remove_from_field(
        &mut state,
        &mayor,
        Default::default()
    ));
    let mut gone = mayor.clone();
    gone.zone = Zone::Graveyard { player: P1 };
    state.players[P1].graveyard.push(gone);
    assert_eq!(view_for(&state, P1).random_targets, None);
    let plays = plays_in(&state, P1, &bolt.id).len();
    assert_eq!(plays, 3, "bolt at either hero and the ally again");
}

#[test]
fn r1200_r1044_a_face_down_play_under_a_mayor_draws_no_target() {
    // An aura Cloaks p1's Spells (R1044): a face-down play declares nothing for the Mayor to draw.
    use super::fixtures::keywords_783::{cloak_spells, register_keywords_783};
    let mut state = playing("mb22-face-down");
    register_keywords_783();
    put_at(&mut state, &fx::mayor.id, unit_slot(P1, 1));
    put_at(&mut state, &cloak_spells().id, back_slot(P1, 1));
    let spell = in_hand(&mut state, &fx::bolt.id, P1, 1).remove(0);

    let sets: Vec<ActionBody> = plays_in(&state, P1, &spell.id)
        .into_iter()
        .filter(|action| {
            matches!(
                action,
                ActionBody::Play {
                    face_down: Some(_),
                    ..
                }
            )
        })
        .collect();
    assert!(!sets.is_empty(), "the face-down plays are offered");
    for set in sets {
        assert!(
            matches!(
                &set,
                ActionBody::Play {
                    targets: None,
                    modes: None,
                    ..
                }
            ),
            "{set:?}"
        );
        let mut body = serde_json::to_value(&set).expect("a play serializes");
        body["playerId"] = json!("p1");
        let result = act_result(&state, body);
        assert!(result.error.is_none(), "{set:?}: {:?}", result.error);
    }
}

// R1200, R348: an X above spendable mana is refused before the Mayor's draw, so no script reads it unbounded
// (S #99's check multiplies by it).
#[test]
fn r1200_r348_huge_x_is_refused_before_the_draw() {
    let mut state = playing("mb22-huge-x");
    register_spell_verb_fixtures();
    // Put back mb22's cards, which the verbs' register reset.
    fx::register();
    put_at(&mut state, &fx::mayor.id, unit_slot(P1, 1));
    let ally = put_at(&mut state, &fx::ally.id, unit_slot(P2, 1));
    let hunter = in_hand(&mut state, &nono_x.id, P1, 1).remove(0);
    state.players.p1.mana.current = 4;
    let before = state.clone();

    // Without R348's pre-check in `validate_play`, the draw's `belowFourX` check panics on `4 * i32::MAX`.
    let result = act_result(
        &state,
        json!({ "type": "play", "instanceId": hunter.id, "playerId": "p1", "x": i32::MAX }),
    );
    assert!(
        says(&result.error, "X is above your current mana"),
        "{:?}",
        result.error
    );
    assert!(result.events.is_empty());
    assert_eq!(result.state, before, "a refusal returns the input state");
    assert!(on_field(&result.state, &ally.id), "nothing resolved");
}

// R1200, R348: a legal X still draws its target under a Mayor.
#[test]
fn r1200_r348_a_legal_x_still_draws_under_a_mayor() {
    // Both Units are legal (limit 4 × 2 = 8 > each Attack): over seeds the draw reaches each.
    let (mut drew_ally, mut drew_mayor) = (false, false);
    for n in 0..12 {
        let mut state = playing(&format!("mb22-legal-x-{n}"));
        register_spell_verb_fixtures();
        fx::register();
        let mayor = put_at(&mut state, &fx::mayor.id, unit_slot(P1, 1));
        let ally = put_at(&mut state, &fx::ally.id, unit_slot(P2, 1));
        let hunter = in_hand(&mut state, &nono_x.id, P1, 1).remove(0);
        state.players.p1.mana.current = 4;

        let result = act_result(
            &state,
            json!({ "type": "play", "instanceId": hunter.id, "playerId": "p1", "x": 2 }),
        );
        assert!(result.error.is_none(), "{n}: {:?}", result.error);
        match (
            on_field(&result.state, &ally.id),
            on_field(&result.state, &mayor.id),
        ) {
            (false, true) => drew_ally = true,
            (true, false) => drew_mayor = true,
            (ally, mayor) => {
                panic!(
                    "{n}: the draw destroys exactly one Unit, ally on field: {ally}, mayor on field: {mayor}"
                )
            }
        }
    }
    assert!(drew_ally && drew_mayor, "the draw reaches each candidate");
}

// R1201: Lucky rolls its controller's draws again

/// One Bolt under a Mayor: the rng draws taken, and whether it hit the caster's enemy side.
fn bolt_under_mayor(seed: &str, radiant: bool, caster: PlayerId) -> (u32, bool) {
    bolt_under_mayor_with(seed, radiant, caster, 0)
}

/// R5414000: the Unlucky a Nerf's X row leaves on a card (R5236021), `unlucky` tuning steps of it.
fn nerf_unlucky(state: &mut GameState, card: &str, unlucky: i32) {
    if unlucky > 0 {
        live_mut(state, card).tuning = Some(json_as(json!({ "x": { "Unlucky": unlucky } })));
    }
}

/// `bolt_under_mayor` with the Mayor carrying a Nerf's `unlucky` (R5414000).
fn bolt_under_mayor_with(seed: &str, radiant: bool, caster: PlayerId, unlucky: i32) -> (u32, bool) {
    let mut state = playing(seed);
    let mayor = put(
        &mut state,
        &fx::mayor.id,
        unit_slot(P1, 1),
        json!({ "radiant": radiant }),
    );
    nerf_unlucky(&mut state, &mayor.id, unlucky);
    let ally = put_at(&mut state, &fx::ally.id, unit_slot(P2, 1));
    if caster == P2 {
        state = act(&state, end_turn(P1));
    }
    let bolt = in_hand(&mut state, &fx::bolt.id, caster, 1).remove(0);
    let before = state.rng_cursor;
    let result = act_result(&state, play_action(caster, &bolt.id));
    assert!(result.error.is_none(), "{:?}", result.error);
    let hit = damaged(&result.events);
    assert_eq!(hit.len(), 1, "{hit:?}");
    let enemy = if caster == P1 {
        [String::from("hero-p2"), ally.id]
    } else {
        [String::from("hero-p1"), mayor.id]
    };
    (result.state.rng_cursor - before, enemy.contains(&hit[0].0))
}

#[test]
fn r1201_lucky_keeps_the_aimed_side_the_opponent_rolls_once() {
    // Four targets, two a side: Lucky 1's second roll is kept only when it lands on the enemy side and the
    // first did not.
    let (mut plain_hits, mut lucky_hits) = (0, 0);
    for n in 0..40 {
        let seed = format!("mb22-lucky-{n}");
        let (plain_draws, plain_enemy) = bolt_under_mayor(&seed, false, P1);
        let (lucky_draws, lucky_enemy) = bolt_under_mayor(&seed, true, P1);
        assert!(lucky_draws > plain_draws, "{seed}: Lucky rolls again");
        assert!(!plain_enemy || lucky_enemy, "{seed}: a kept roll is never worse");
        plain_hits += i32::from(plain_enemy);
        lucky_hits += i32::from(lucky_enemy);

        // The opponent's draw rolls once: Lucky is its controller's alone.
        let (theirs_plain, _) = bolt_under_mayor(&seed, false, P2);
        let (theirs_lucky, _) = bolt_under_mayor(&seed, true, P2);
        assert_eq!(theirs_lucky, theirs_plain, "{seed}: the opponent rolls once");
    }
    assert!(
        lucky_hits > plain_hits,
        "Lucky {lucky_hits} vs plain {plain_hits} of 40"
    );
}

// R5414000: a Nerf's Unlucky counts against each acting Mayor's Lucky

/// P1's Mayors on `seed` from lane 1, each `(radiant, unlucky)`, with their ids.
fn nerfed_mayors(seed: &str, mayors: &[(bool, i32)]) -> (GameState, Vec<String>) {
    let mut state = playing(seed);
    let mut ids = Vec::new();
    for (lane, (radiant, unlucky)) in (1..).zip(mayors) {
        let mayor = put(
            &mut state,
            &fx::mayor.id,
            unit_slot(P1, lane),
            json!({ "radiant": radiant }),
        );
        nerf_unlucky(&mut state, &mayor.id, *unlucky);
        ids.push(mayor.id);
    }
    (state, ids)
}

#[test]
fn r5414000_a_mayors_net_luck_is_its_lucky_less_its_unlucky_with_no_floor() {
    let cases: [(&[(bool, i32)], i32); 6] = [
        (&[(false, 0)], 0),
        (&[(false, 1)], -1),
        (&[(true, 0)], 1),
        (&[(true, 1)], 0),
        (&[(true, 2)], -1),
        // Radiant Lucky 1 and the Nerfed base Mayor's Unlucky 1 cancel (a floor at 0 would make it 1).
        (&[(true, 0), (false, 1)], 0),
    ];
    for (mayors, net) in cases {
        let (state, ids) = nerfed_mayors("mb22-net-luck", mayors);
        for (id, (_, unlucky)) in ids.iter().zip(mayors) {
            if *unlucky > 0 {
                let mayor = find_instance(&state, id).expect("the Mayor");
                let keywords = jackioh_engine::layers::unit_view(&state, mayor).keywords;
                assert!(
                    keywords.contains(&Keyword::Unlucky { n: *unlucky }),
                    "{mayors:?}: {keywords:?}"
                );
            }
        }
        assert_eq!(
            jackioh_engine::random_targets::mayor_luck(&state, P1),
            net,
            "{mayors:?}"
        );
        assert_eq!(
            jackioh_engine::random_targets::mayor_luck(&state, P2),
            0,
            "{mayors:?}: the opponent's rolls take none"
        );
    }
}

#[test]
fn r5414000_an_unlucky_mayor_draws_worst_of_and_the_opponent_rolls_once() {
    // R1201's Bolt under a Nerf's Unlucky 1 keeps the later roll unless the first has more enemy-side
    // picks. Radiant Lucky 1 and Unlucky 1 net one roll; the opponent's rolls once (R1201).
    let (mut plain_hits, mut unlucky_hits) = (0, 0);
    for n in 0..40 {
        let seed = format!("mb22-unlucky-{n}");
        let (plain_draws, plain_enemy) = bolt_under_mayor(&seed, false, P1);
        let (unlucky_draws, unlucky_enemy) = bolt_under_mayor_with(&seed, false, P1, 1);
        assert!(unlucky_draws > plain_draws, "{seed}: Unlucky rolls again");
        assert!(
            !unlucky_enemy || plain_enemy,
            "{seed}: a kept roll is never better"
        );
        plain_hits += i32::from(plain_enemy);
        unlucky_hits += i32::from(unlucky_enemy);

        assert_eq!(
            bolt_under_mayor_with(&seed, true, P1, 1),
            (plain_draws, plain_enemy),
            "{seed}: a net of 0 rolls once"
        );
        assert_eq!(
            bolt_under_mayor_with(&seed, false, P2, 1),
            bolt_under_mayor(&seed, false, P2),
            "{seed}: the opponent rolls once"
        );
    }
    assert!(
        unlucky_hits < plain_hits,
        "Unlucky {unlucky_hits} vs plain {plain_hits} of 40"
    );
}

// R1202: a Unit from hand makes the attack

/// Hands set to exactly these Units (vanilla hands hold Units of their own).
fn clear_hands(state: &mut GameState) {
    state.players[P1].hand.clear();
    state.players[P2].hand.clear();
}

#[test]
fn r1202_a_unit_from_hand_makes_the_attack_and_is_bounced() {
    let mut state = playing("mb22-sub");
    let windfast = put_at(&mut state, &fx::windfast.id, unit_slot(P1, 1));
    clear_hands(&mut state);
    let offered = in_hand(&mut state, &fx::ally.id, P1, 1).remove(0);

    let result = act_result(&state, attack_action(P1, &windfast.id, "hero-p2"));
    assert!(result.error.is_none(), "{:?}", result.error);
    assert!(result.state.pending.is_none());
    let declared = declared_attacks(&result.events);
    assert_eq!(declared.len(), 1);
    assert_eq!(declared[0].0, offered.id, "the summoned Unit fought");
    assert!(!declared[0].2, "declared, not forced");
    assert_eq!(
        declared[0].3.as_deref(),
        Some(windfast.id.as_str()),
        "instead of Windfast"
    );
    assert_eq!(result.state.players[P2].hero.health, HERO_HEALTH - 1);
    assert!(
        result.state.players[P1]
            .hand
            .iter()
            .any(|card| card.id == offered.id),
        "bounced"
    );
    assert!(
        find_instance(&result.state, &windfast.id)
            .expect("Windfast")
            .exertion
            .attacked
    );
}

/// A face-up Field Spell of p1's: its first attack each turn deals `RIDER_DAMAGE` more.
fn put_rider(state: &mut GameState) {
    let id = "mb22-rider";
    let mut def = fx::ally.clone();
    def.id = id.to_string();
    def.index = "8819008".to_string();
    def.type_ = CardType::FieldSpell;
    let mut catalog = registered_catalog().clone();
    catalog.insert(id.to_string(), def);
    register_catalog(catalog);
    let mut scripts = registered_scripts().clone();
    scripts.insert(
        id.to_string(),
        both(Script {
            static_flags: Some(json_as(json!({ "firstAttackRider": { "damage": RIDER_DAMAGE } }))),
            ..Script::default()
        }),
    );
    register_scripts(scripts);
    put_at(state, id, back_slot(P1, 1));
}

const RIDER_DAMAGE: i32 = 5;

#[test]
fn r5865217_windfast_keeps_no_bonus_when_a_substitute_attacks() {
    let mut state = playing("mb22-rider");
    put_rider(&mut state);
    let windfast = put_at(&mut state, &fx::windfast.id, unit_slot(P1, 1));
    clear_hands(&mut state);
    let offered = in_hand(&mut state, &fx::ally.id, P1, 1).remove(0);

    let mut state = act(&state, attack_action(P1, &windfast.id, "hero-p2"));
    assert_eq!(
        state.players[P2].hero.health,
        HERO_HEALTH - 1,
        "the substitute strikes without it"
    );
    for id in [&windfast.id, &offered.id] {
        assert_eq!(find_instance(&state, id).expect("it is held").attack_rider, None);
    }

    // With no Unit in hand its second attack is its own, and plain.
    clear_hands(&mut state);
    let state = act(&state, attack_action(P1, &windfast.id, "hero-p2"));
    assert_eq!(state.players[P2].hero.health, HERO_HEALTH - 2);

    // An attack Windfast makes itself takes it.
    let mut state = playing("mb22-rider-own");
    put_rider(&mut state);
    let windfast = put_at(&mut state, &fx::windfast.id, unit_slot(P1, 1));
    clear_hands(&mut state);
    let state = act(&state, attack_action(P1, &windfast.id, "hero-p2"));
    assert_eq!(state.players[P2].hero.health, HERO_HEALTH - 1 - RIDER_DAMAGE);
}

#[test]
fn r1202_r831006_several_units_ask_nothing_a_random_one_makes_the_attack_and_seeds_reach_each() {
    // The Unit is the match rng's, not the controller's pick (R831006).
    let mut seen: Vec<String> = Vec::new();
    for n in 0..12 {
        let mut state = playing(&format!("mb22-pick-{n}"));
        let windfast = put_at(&mut state, &fx::windfast.id, unit_slot(P1, 1));
        clear_hands(&mut state);
        let ally = in_hand(&mut state, &fx::ally.id, P1, 1).remove(0);
        let wall = in_hand(&mut state, &fx::wall.id, P1, 1).remove(0);

        let result = act_result(&state, attack_action(P1, &windfast.id, "hero-p2"));
        assert!(result.error.is_none(), "{:?}", result.error);
        assert!(result.state.pending.is_none(), "no hand pick opens");
        let declared = declared_attacks(&result.events);
        assert_eq!(declared.len(), 1);
        assert!([ally.id.as_str(), wall.id.as_str()].contains(&declared[0].0.as_str()));
        assert_eq!(result.state.players[P2].hero.health, HERO_HEALTH - 1);
        let name = if declared[0].0 == ally.id { "ally" } else { "wall" };
        if !seen.iter().any(|already| already == name) {
            seen.push(name.to_string());
        }
    }
    seen.sort();
    assert_eq!(seen, vec!["ally".to_string(), "wall".to_string()]);

    // One Unit is no prompt and draws no random number (R129).
    let mut state = playing("mb22-no-pick");
    let windfast = put_at(&mut state, &fx::windfast.id, unit_slot(P1, 1));
    clear_hands(&mut state);
    in_hand(&mut state, &fx::ally.id, P1, 1);
    let result = act_result(&state, attack_action(P1, &windfast.id, "hero-p2"));
    assert!(result.error.is_none(), "{:?}", result.error);
    assert!(result.state.pending.is_none());
    assert_eq!(declared_attacks(&result.events).len(), 1);
}

#[test]
fn r1202_no_unit_or_zone_attacks_itself() {
    // No Unit in hand: Windfast attacks itself.
    let mut state = playing("mb22-self");
    let windfast = put_at(&mut state, &fx::windfast.id, unit_slot(P1, 1));
    clear_hands(&mut state);
    in_hand(&mut state, &fx::bolt.id, P1, 1);
    let result = act_result(&state, attack_action(P1, &windfast.id, "hero-p2"));
    assert!(result.error.is_none(), "{:?}", result.error);
    let declared = declared_attacks(&result.events);
    assert_eq!(declared.len(), 1);
    assert_eq!(declared[0].0, windfast.id);
    assert_eq!(declared[0].3, None);
    assert_eq!(result.state.players[P2].hero.health, HERO_HEALTH - 1);

    // No open zone: Windfast attacks itself too.
    let mut state = playing("mb22-full");
    let windfast = put_at(&mut state, &fx::windfast.id, unit_slot(P1, 1));
    for lane in 2..=5 {
        put_at(&mut state, &fx::ally.id, unit_slot(P1, lane));
    }
    clear_hands(&mut state);
    in_hand(&mut state, &fx::ally.id, P1, 1);
    let result = act_result(&state, attack_action(P1, &windfast.id, "hero-p2"));
    assert!(result.error.is_none(), "{:?}", result.error);
    let declared = declared_attacks(&result.events);
    assert_eq!(declared.len(), 1);
    assert_eq!(declared[0].0, windfast.id);
    assert_eq!(result.state.players[P2].hero.health, HERO_HEALTH - 1);
}

#[test]
fn r1202_a_forced_attack_is_replaced_on_the_opponents_turn() {
    let mut state = playing("mb22-forced");
    clear_hands(&mut state);
    let windfast = put_at(&mut state, &fx::windfast.id, unit_slot(P2, 1));
    let offered = in_hand(&mut state, &fx::ally.id, P2, 1).remove(0);

    // p1's turn: an effect forces p2's Windfast to attack; p2's one hand Unit makes it.
    let mut sink = sink_for(&mut state);
    force_attack(&mut sink, &windfast, &AttackTarget::Hero { player: P1 });
    let declared = declared_attacks(sink.events);
    assert_eq!(declared.len(), 1);
    assert_eq!(declared[0].0, offered.id, "the summoned Unit fought");
    assert!(declared[0].2, "forced, as Windfast's was");
    assert_eq!(declared[0].3.as_deref(), Some(windfast.id.as_str()));
    assert_eq!(sink.state.players[P1].hero.health, HERO_HEALTH - 1);
    assert!(
        sink.state.players[P2]
            .hand
            .iter()
            .any(|card| card.id == offered.id),
        "bounced"
    );
}

#[test]
fn r1202_windfury_summons_twice_and_the_invariant_monitor_is_clean() {
    let mut state = playing("mb22-fury");
    let windfast = put_at(&mut state, &fx::windfast.id, unit_slot(P1, 1));
    clear_hands(&mut state);
    let offered = in_hand(&mut state, &fx::ally.id, P1, 1).remove(0);

    let mut monitor = create_invariant_monitor(&state);
    let mut fought: Vec<String> = Vec::new();
    for _ in 0..2 {
        let action = ActionBody::Attack {
            attacker_id: windfast.id.clone(),
            target_id: "hero-p2".to_string(),
        };
        // I3 names `put` cards placed with no entry event; nothing else may be found.
        let found: Vec<String> = monitor
            .before(&state, P1, &action)
            .into_iter()
            .filter(|finding| !finding.starts_with("I3"))
            .collect();
        assert_eq!(found, Vec::<String>::new());
        let result = act_result(&state, attack_action(P1, &windfast.id, "hero-p2"));
        assert!(result.error.is_none(), "{:?}", result.error);
        assert_eq!(monitor.after(&result.events, &result.state), Vec::<String>::new());
        fought.extend(
            declared_attacks(&result.events)
                .into_iter()
                .map(|declared| declared.0),
        );
        state = result.state;
    }
    assert_eq!(fought, vec![offered.id.clone(), offered.id.clone()]);
    assert_eq!(state.players[P2].hero.health, HERO_HEALTH - 2);
    assert!(state.players[P1].hand.iter().any(|card| card.id == offered.id));
}

/// R5646000, R1202: the run record holds Windfast's allowance, judged before its substitute arrives.
#[test]
fn r5646000_r1202_a_windfast_substitute_s_attack_records_windfast_s_allowance() {
    let mut state = playing("mb22-fury");
    let windfast = put_at(&mut state, &fx::windfast.id, unit_slot(P1, 1));
    clear_hands(&mut state);
    let offered = in_hand(&mut state, &fx::ally.id, P1, 1).remove(0);

    start_run_record();
    let result = act_result(&state, attack_action(P1, &windfast.id, "hero-p2"));
    let record = take_run_record().expect("the record was open");
    assert!(result.error.is_none(), "{:?}", result.error);
    let declared_at = result
        .events
        .iter()
        .position(|event| {
            matches!(
                event,
                GameEvent::AttackDeclared {
                    instead_of: Some(_),
                    ..
                }
            )
        })
        .expect("the substitute declared for Windfast");
    let log = record.log_for(&state.seed, &result.events);
    assert_eq!(
        log.allowance_for(&windfast.id, declared_at),
        Some(jackioh_engine::config::WINDFURY_ATTACKS)
    );
    assert_eq!(log.allowance_for(&offered.id, declared_at), None);
    assert_eq!(log.allowances.len(), 1, "{:?}", log.allowances);
}

#[test]
fn r1202_a_substitute_barred_from_its_lane_spends_with_no_declaration_and_the_monitor_is_clean() {
    // Fuzz seed 2550 (#1216): the declarer attacks from the lane-locked target's lane, the substitute lands
    // leftmost open, the exertion stays spent, undeclared (R44, R220).
    let mut state = playing("mb22-fizzle");
    let windfast = in_hand(&mut state, &fx::windfast.id, P1, 1).remove(0);
    let offered = in_hand(&mut state, &fx::ally.id, P1, 1).remove(0);
    let target = in_hand(&mut state, &fx::lane_locked.id, P2, 1).remove(0);
    let mut monitor = create_invariant_monitor(&state);
    let drive = |monitor: &mut InvariantMonitor, state: &GameState, player: PlayerId, body: Value| {
        let action: ActionBody = json_as(body.clone());
        assert_eq!(monitor.before(state, player, &action), Vec::<String>::new());
        let result = act_result(state, body);
        assert!(result.error.is_none(), "{:?}", result.error);
        assert_eq!(monitor.after(&result.events, &result.state), Vec::<String>::new());
        result.state
    };
    let play = |player: PlayerId, id: &str, lane: i32| json!({ "type": "play", "playerId": player, "instanceId": id, "zone": { "row": "units", "lane": lane } });
    state = drive(&mut monitor, &state, P1, play(P1, &windfast.id, 2));
    state = drive(
        &mut monitor,
        &state,
        P1,
        json!({ "type": "endTurn", "playerId": "p1" }),
    );
    state = drive(&mut monitor, &state, P2, play(P2, &target.id, 2));
    state = drive(
        &mut monitor,
        &state,
        P2,
        json!({ "type": "endTurn", "playerId": "p2" }),
    );
    let action: ActionBody = json_as(attack_action(P1, &windfast.id, &target.id));
    assert_eq!(monitor.before(&state, P1, &action), Vec::<String>::new());
    let result = act_result(&state, attack_action(P1, &windfast.id, &target.id));
    assert!(result.error.is_none(), "{:?}", result.error);
    assert_eq!(
        declared_attacks(&result.events).len(),
        0,
        "no declaration follows the spend"
    );
    let spent = find_instance(&result.state, &windfast.id).expect("Windfast still on the field");
    assert!(spent.exertion.attacked, "the declarer's exertion stays spent");
    assert_eq!(
        result.state.players[P1]
            .hand
            .iter()
            .filter(|card| card.id == offered.id)
            .count(),
        1,
        "the substitute went home"
    );
    assert_eq!(monitor.after(&result.events, &result.state), Vec::<String>::new());
}

/// `id`'s `summoned` lane and `bounced` count: where a substitute landed, and whether it went home.
fn summoned_and_bounced(events: &[GameEvent], id: &str) -> (Option<i32>, usize) {
    let lane = events.iter().find_map(|event| match event {
        GameEvent::Summoned {
            instance_id, lane, ..
        } if instance_id == id => Some(*lane),
        _ => None,
    });
    let bounced = events
        .iter()
        .filter(|event| matches!(event, GameEvent::Bounced { instance_id, .. } if instance_id == id))
        .count();
    (lane, bounced)
}

#[test]
fn r1202_a_forced_substitute_barred_from_its_lane_declares_nothing_and_goes_home() {
    // R1849005, E35: Windfast in the lure's lane may be forced at it, but its substitute lands in lane 1, out
    // of reach: no attack, home it goes.
    let mut state = playing("mb22-forced-lane");
    state = act(&state, end_turn(P1));
    clear_hands(&mut state);
    let windfast = put_at(&mut state, &fx::windfast.id, unit_slot(P2, 2));
    let lure = put_at(&mut state, &fx::lane_lure.id, unit_slot(P1, 2));
    let offered = in_hand(&mut state, &fx::ally.id, P2, 1).remove(0);

    let mut monitor = create_invariant_monitor(&state);
    let found: Vec<String> = monitor
        .before(&state, P2, &json_as(end_turn(P2)))
        .into_iter()
        .filter(|finding| !finding.starts_with("I3"))
        .collect();
    assert_eq!(found, Vec::<String>::new());
    let result = act_result(&state, end_turn(P2));
    assert!(result.error.is_none(), "{:?}", result.error);
    assert_eq!(
        summoned_and_bounced(&result.events, &offered.id),
        (Some(1), 1),
        "the substitute was summoned into lane 1 and bounced"
    );
    assert_eq!(
        declared_attacks(&result.events),
        Vec::new(),
        "no attack is declared"
    );
    let struck: Vec<(String, i32)> = damaged(&result.events)
        .into_iter()
        .filter(|(id, _)| [&lure.id, &offered.id, &windfast.id].contains(&id))
        .collect();
    assert_eq!(struck, Vec::new(), "no combat is fought");
    assert!(!on_field(&result.state, &offered.id));
    assert!(
        result.state.players[P2]
            .hand
            .iter()
            .any(|card| card.id == offered.id),
        "the base face bounced the substitute"
    );
    assert_eq!(monitor.after(&result.events, &result.state), Vec::<String>::new());
}

#[test]
fn r1202_a_declared_substitute_barred_from_its_lane_goes_home_on_the_base_face() {
    // The base face bounces its substitute "whether or not it fought", barred from the target's lane too.
    let mut state = playing("mb22-declared-lane");
    clear_hands(&mut state);
    let windfast = put_at(&mut state, &fx::windfast.id, unit_slot(P1, 2));
    let target = put_at(&mut state, &fx::lane_locked.id, unit_slot(P2, 2));
    let offered = in_hand(&mut state, &fx::ally.id, P1, 1).remove(0);

    let mut monitor = create_invariant_monitor(&state);
    let action = attack_action(P1, &windfast.id, &target.id);
    let found: Vec<String> = monitor
        .before(&state, P1, &json_as(action.clone()))
        .into_iter()
        .filter(|finding| !finding.starts_with("I3"))
        .collect();
    assert_eq!(found, Vec::<String>::new());
    let result = act_result(&state, action);
    assert!(result.error.is_none(), "{:?}", result.error);
    assert_eq!(
        summoned_and_bounced(&result.events, &offered.id),
        (Some(1), 1),
        "the substitute was summoned into lane 1 and bounced"
    );
    assert_eq!(
        declared_attacks(&result.events),
        Vec::new(),
        "no attack is declared"
    );
    assert!(!on_field(&result.state, &offered.id));
    assert!(
        result.state.players[P1]
            .hand
            .iter()
            .any(|card| card.id == offered.id),
        "the base face bounced the substitute"
    );
    let spent = find_instance(&result.state, &windfast.id).expect("Windfast still on the field");
    assert!(spent.exertion.attacked, "Windfast's attack is spent");
    assert_eq!(monitor.after(&result.events, &result.state), Vec::<String>::new());
}

#[test]
fn r1202_r2248000_a_flying_unit_in_hand_makes_the_attack_from_the_backrow_of_a_full_unit_row() {
    let mut state = playing("mb22-flier");
    let windfast = put_at(&mut state, &fx::windfast.id, unit_slot(P1, 1));
    for lane in 2..=5 {
        put_at(&mut state, &fx::ally.id, unit_slot(P1, lane));
    }
    clear_hands(&mut state);
    let flier = in_hand(&mut state, &fx::flier.id, P1, 1).remove(0);

    let result = act_result(&state, attack_action(P1, &windfast.id, "hero-p2"));
    assert!(result.error.is_none(), "{:?}", result.error);
    let declared = declared_attacks(&result.events);
    assert_eq!(declared.len(), 1);
    assert_eq!(
        declared[0].0, flier.id,
        "the flier fought, summoned into the backrow"
    );
    let summoned: Vec<(Row, i32)> = collect_events!(
        result.events,
        GameEvent::Summoned { instance_id, row, lane, .. } if *instance_id == flier.id => (*row, *lane),
    );
    assert_eq!(summoned, vec![(Row::Backrow, 1)]);
    assert_eq!(result.state.players[P2].hero.health, HERO_HEALTH - 1);
}

// R1203: joiners attack first

#[test]
fn r1203_joiners_attack_first_in_lane_order() {
    let mut state = playing("mb22-join");
    let prime = put_at(&mut state, &fx::prime.id, unit_slot(P1, 3));
    clear_hands(&mut state);
    in_hand(&mut state, &fx::ally.id, P1, 1);
    in_hand(&mut state, &fx::wall.id, P1, 1);
    set_library(&mut state, P1, &[] as &[&str]);

    let result = act_result(&state, attack_action(P1, &prime.id, "hero-p2"));
    assert!(result.error.is_none(), "{:?}", result.error);
    let declared = declared_attacks(&result.events);
    // Joiners attack before the Prime's combat (R1203), in lane order.
    assert_eq!(declared.len(), 3, "the Prime, then its two joiners: {declared:?}");
    assert!(!declared[0].2, "the Prime's own attack is declared");
    assert_eq!(declared[0].0, prime.id);
    assert!(declared[1].2 && declared[2].2, "the joiners are forced");
    let lanes: Vec<i32> = declared[1..]
        .iter()
        .map(|joiner| {
            slot_of(
                &result.state,
                find_instance(&result.state, &joiner.0).expect("joiner"),
            )
            .expect("a slot")
            .lane
        })
        .collect();
    assert!(lanes[0] < lanes[1], "lane order: {lanes:?}");
    assert_eq!(result.state.players[P2].hero.health, HERO_HEALTH - 7);
    assert_eq!(
        result.state.players[P1].units.iter().flatten().count(),
        3,
        "the Prime and its two joiners hold the field"
    );
}

#[test]
fn r1203_a_fallen_target_cancels_the_attack_exertion_spent() {
    let mut state = playing("mb22-fallen");
    let prime = put_at(&mut state, &fx::prime.id, unit_slot(P1, 1));
    let ally = put_at(&mut state, &fx::ally.id, unit_slot(P2, 1));
    put_at(&mut state, &fx::snapper.id, back_slot(P2, 1));
    clear_hands(&mut state);
    in_hand(&mut state, &fx::wall.id, P1, 1);

    let result = act_result(&state, attack_action(P1, &prime.id, &ally.id));
    assert!(result.error.is_none(), "{:?}", result.error);
    let canceled: Vec<&GameEvent> = result
        .events
        .iter()
        .filter(|event| matches!(event, GameEvent::AttackCancelled { .. }))
        .collect();
    assert_eq!(canceled.len(), 1, "attackCancelled is emitted");
    match &canceled[0] {
        GameEvent::AttackCancelled {
            attacker_id,
            by_instance_id,
            ..
        } => {
            assert_eq!(attacker_id, &prime.id);
            assert_eq!(by_instance_id, &prime.id);
        }
        _ => unreachable!(),
    }
    assert!(damaged(&result.events).is_empty(), "no combat resolved");
    assert!(
        find_instance(&result.state, &prime.id)
            .expect("the Prime")
            .exertion
            .attacked
    );
    assert_eq!(result.state.players[P1].hand.len(), 1);
}

#[test]
fn r1203_fewer_zones_fewer_joiners_no_pool_no_draw() {
    // One open zone, three Units waiting: one joiner.
    let mut state = playing("mb22-room");
    let prime = put_at(&mut state, &fx::prime.id, unit_slot(P1, 1));
    for lane in 2..=4 {
        put_at(&mut state, &fx::ally.id, unit_slot(P1, lane));
    }
    clear_hands(&mut state);
    in_hand(&mut state, &fx::wall.id, P1, 1);
    in_hand(&mut state, &fx::skirmisher.id, P1, 1);
    set_library(&mut state, P1, &["mb22-ally"]);
    let result = act_result(&state, attack_action(P1, &prime.id, "hero-p2"));
    assert!(result.error.is_none(), "{:?}", result.error);
    let declared = declared_attacks(&result.events);
    assert_eq!(declared.len(), 2, "the Prime, then its one joiner: {declared:?}");
    assert!(!declared[0].2 && declared[1].2, "the joiner's attack is forced");

    let mut state = playing("mb22-deck");
    let prime = put_at(&mut state, &fx::prime.id, unit_slot(P1, 1));
    clear_hands(&mut state);
    set_library(&mut state, P1, &["mb22-ally", "mb22-wall"]);
    let result = act_result(&state, attack_action(P1, &prime.id, "hero-p2"));
    assert!(result.error.is_none(), "{:?}", result.error);
    assert_eq!(declared_attacks(&result.events).len(), 3);

    // No pool: the Prime fights alone; the rng cursor stays.
    let mut state = playing("mb22-empty");
    let prime = put_at(&mut state, &fx::prime.id, unit_slot(P1, 1));
    clear_hands(&mut state);
    set_library(&mut state, P1, &[] as &[&str]);
    let before = state.rng_cursor;
    let result = act_result(&state, attack_action(P1, &prime.id, "hero-p2"));
    assert!(result.error.is_none(), "{:?}", result.error);
    assert_eq!(declared_attacks(&result.events).len(), 1);
    assert_eq!(result.state.rng_cursor, before, "no pool, no draw");
    assert_eq!(result.state.players[P2].hero.health, HERO_HEALTH - 5);
}

#[test]
fn r1203_r2248000_a_flying_joiner_musters_into_the_backrow_of_a_full_unit_row() {
    let mut state = playing("mb22-flying-joiner");
    let prime = put_at(&mut state, &fx::prime.id, unit_slot(P1, 1));
    for lane in 2..=5 {
        put_at(&mut state, &fx::ally.id, unit_slot(P1, lane));
    }
    clear_hands(&mut state);
    let flier = in_hand(&mut state, &fx::flier.id, P1, 1).remove(0);
    set_library(&mut state, P1, &[] as &[&str]);

    let result = act_result(&state, attack_action(P1, &prime.id, "hero-p2"));
    assert!(result.error.is_none(), "{:?}", result.error);
    let declared = declared_attacks(&result.events);
    assert_eq!(
        declared.len(),
        2,
        "the Prime, then its flying joiner: {declared:?}"
    );
    assert_eq!(declared[1].0, flier.id);
    let joined = find_instance(&result.state, &flier.id).expect("the flier");
    assert_eq!(
        joined.zone,
        Zone::Field {
            player: P1,
            row: Row::Backrow,
            lane: 1
        }
    );
    assert_eq!(result.state.players[P2].hero.health, HERO_HEALTH - 6);
}

// R1204: the lethal guard

#[test]
fn r1204_a_lethal_hit_reaches_the_guard_through_its_armor() {
    let mut state = playing("mb22-catch");
    let guard = put_at(&mut state, &fx::guard.id, unit_slot(P1, 1));
    let ally = put_at(&mut state, &fx::ally.id, unit_slot(P1, 2));
    let bolt = in_hand(&mut state, &fx::bolt.id, P2, 1).remove(0);

    state = act(&state, end_turn(P1));
    let result = act_result(
        &state,
        json!({
            "type": "play",
            "instanceId": bolt.id,
            "playerId": "p2",
            "targets": [{ "pick": "instance", "instanceId": ally.id }],
        }),
    );
    assert!(result.error.is_none(), "{:?}", result.error);
    // 10 aimed at the 4-health ally reached the guard as 7, through Armor 3.
    assert_eq!(
        find_instance(&result.state, &ally.id).expect("the ally").damage,
        0,
        "the ally is untouched"
    );
    assert_eq!(
        damaged(&result.events),
        vec![(guard.id.clone(), 7)],
        "the guard took 7"
    );
    assert_eq!(
        redirected(&result.events),
        vec![(ally.id.clone(), guard.id.clone())]
    );
}

#[test]
fn r1204_shield_indestructible_and_survivable_hits_are_not_caught() {
    // A Divine Shield takes the hit first: no window opens.
    let mut state = playing("mb22-screen");
    let guard = put_at(&mut state, &fx::guard.id, unit_slot(P1, 1));
    let screen = put_at(&mut state, &fx::screen.id, unit_slot(P1, 2));
    let bolt = in_hand(&mut state, &fx::bolt.id, P2, 1).remove(0);
    state = act(&state, end_turn(P1));
    let result = act_result(
        &state,
        json!({
            "type": "play",
            "instanceId": bolt.id,
            "playerId": "p2",
            "targets": [{ "pick": "instance", "instanceId": screen.id }],
        }),
    );
    assert!(result.error.is_none(), "{:?}", result.error);
    assert_eq!(
        find_instance(&result.state, &screen.id)
            .expect("the screen")
            .damage,
        0
    );
    assert!(redirected(&result.events).is_empty());
    assert_eq!(
        find_instance(&result.state, &guard.id).expect("the guard").damage,
        0
    );

    // An Indestructible unit takes nothing: no window opens.
    let mut state = playing("mb22-bastion");
    let guard = put_at(&mut state, &fx::guard.id, unit_slot(P1, 1));
    let bastion = put_at(&mut state, &fx::bastion.id, unit_slot(P1, 2));
    let bolt = in_hand(&mut state, &fx::bolt.id, P2, 1).remove(0);
    state = act(&state, end_turn(P1));
    let result = act_result(
        &state,
        json!({
            "type": "play",
            "instanceId": bolt.id,
            "playerId": "p2",
            "targets": [{ "pick": "instance", "instanceId": bastion.id }],
        }),
    );
    assert!(result.error.is_none(), "{:?}", result.error);
    assert!(redirected(&result.events).is_empty());
    assert!(
        !damaged(&result.events).iter().any(|(id, _)| id == &guard.id),
        "the guard took nothing"
    );

    // A survivable hit is not caught.
    let mut state = playing("mb22-whole");
    let guard = put_at(&mut state, &fx::guard.id, unit_slot(P1, 1));
    let wall = put_at(&mut state, &fx::wall.id, unit_slot(P1, 2));
    let bolt = in_hand(&mut state, &fx::bolt.id, P2, 1).remove(0);
    state = act(&state, end_turn(P1));
    let result = act_result(
        &state,
        json!({
            "type": "play",
            "instanceId": bolt.id,
            "playerId": "p2",
            "targets": [{ "pick": "instance", "instanceId": wall.id }],
        }),
    );
    assert!(result.error.is_none(), "{:?}", result.error);
    assert_eq!(
        find_instance(&result.state, &wall.id).expect("the wall").damage,
        10
    );
    assert!(redirected(&result.events).is_empty());
    assert!(
        !damaged(&result.events).iter().any(|(id, _)| id == &guard.id),
        "the guard took nothing"
    );
}

#[test]
fn r1204_a_second_guard_catches_what_kills_the_first() {
    let mut state = playing("mb22-second");
    let guard = put_at(&mut state, &fx::guard.id, unit_slot(P1, 1));
    let guard2 = put_at(&mut state, &fx::guard2.id, unit_slot(P1, 2));
    let ally = put_at(&mut state, &fx::ally.id, unit_slot(P1, 3));
    let bolt = in_hand(&mut state, &fx::bolt.id, P2, 1).remove(0);
    state = act(&state, end_turn(P1));

    let result = act_result(
        &state,
        json!({
            "type": "play",
            "instanceId": bolt.id,
            "playerId": "p2",
            "targets": [{ "pick": "instance", "instanceId": ally.id }],
        }),
    );
    assert!(result.error.is_none(), "{:?}", result.error);
    // The 10 kills the first guard through its armor too; the second catches it, the ally takes none.
    assert_eq!(
        redirected(&result.events),
        vec![
            (ally.id.clone(), guard.id.clone()),
            (guard.id.clone(), guard2.id.clone())
        ]
    );
    assert_eq!(
        find_instance(&result.state, &ally.id).expect("the ally").damage,
        0
    );
    assert!(on_field(&result.state, &guard.id), "the first guard stands");
    // The second guard takes 7 through Armor 3 on 5 health, no one to catch it: it dies (damage reset as it
    // leaves, R78).
    assert!(damaged(&result.events).contains(&(guard2.id.clone(), 7)));
    assert!(
        !on_field(&result.state, &guard2.id),
        "the second guard died of the 7"
    );
}

#[test]
fn r1204_the_hero_is_guarded_enemy_units_are_not() {
    // 30 on the hero is lethal: the guard takes it through Armor 3.
    let mut state = playing("mb22-hero");
    let guard = put_at(&mut state, &fx::guard.id, unit_slot(P1, 1));
    let smite = in_hand(&mut state, &fx::smite.id, P2, 1).remove(0);
    state = act(&state, end_turn(P1));
    let result = act_result(
        &state,
        json!({
            "type": "play",
            "instanceId": smite.id,
            "playerId": "p2",
            "targets": [{ "pick": "hero", "player": "p1" }],
        }),
    );
    assert!(result.error.is_none(), "{:?}", result.error);
    assert_eq!(result.state.players[P1].hero.health, HERO_HEALTH);
    assert_eq!(
        damaged(&result.events),
        vec![(guard.id.clone(), 27)],
        "30 through Armor 3"
    );

    // A lethal hit on an enemy unit: nothing answers.
    let mut state = playing("mb22-foe");
    let guard = put_at(&mut state, &fx::guard.id, unit_slot(P1, 1));
    let ally = put_at(&mut state, &fx::ally.id, unit_slot(P2, 1));
    let bolt = in_hand(&mut state, &fx::bolt.id, P1, 1).remove(0);
    let result = act_result(
        &state,
        json!({
            "type": "play",
            "instanceId": bolt.id,
            "playerId": "p1",
            "targets": [{ "pick": "instance", "instanceId": ally.id }],
        }),
    );
    assert!(result.error.is_none(), "{:?}", result.error);
    assert!(redirected(&result.events).is_empty());
    assert!(
        find_instance(&result.state, &ally.id).is_some_and(|card| card.zone.z() == ZoneName::Graveyard),
        "the enemy ally died unguarded"
    );
    assert_eq!(
        find_instance(&result.state, &guard.id).expect("the guard").damage,
        0
    );
}

#[test]
fn r1204_trample_into_the_guard_tramples_into_its_hero() {
    let mut state = playing("mb22-trample");
    let guard = put_at(&mut state, &fx::guard.id, unit_slot(P1, 1));
    let ally = put_at(&mut state, &fx::ally.id, unit_slot(P1, 2));
    state = act(&state, end_turn(P1));
    let ram = put_at(&mut state, &fx::ram.id, unit_slot(P2, 1));

    let result = act_result(&state, attack_action(P2, &ram.id, &ally.id));
    assert!(result.error.is_none(), "{:?}", result.error);
    // The guard caught the 10: Armor 3 takes 3, its 5 health caps the hit at 5 (R63), and 2 trample to its
    // controller's hero as the guard's hit (§4.4 step 9).
    assert_eq!(
        find_instance(&result.state, &ally.id).expect("the ally").damage,
        0
    );
    assert_eq!(
        redirected(&result.events),
        vec![(ally.id.clone(), guard.id.clone())]
    );
    assert_eq!(result.state.players[P1].hero.health, HERO_HEALTH - 2);
    assert!(!on_field(&result.state, &guard.id), "the guard died of its 5");
}

#[test]
fn r4599005_a_guard_immune_to_spells_never_takes_a_spell_s_hit_and_still_catches_a_unit_s() {
    let immune = |state: &mut GameState, id: &str| {
        find_instance_mut(state, id)
            .expect("the guard")
            .granted_keywords
            .push(Keyword::ImmuneToSpells);
    };
    // A Spell's lethal hit on the ally stays there: the guard takes nothing (§6.1, R4453000).
    let mut state = playing("r4599005-spell");
    let guard = put_at(&mut state, &fx::guard.id, unit_slot(P1, 1));
    immune(&mut state, &guard.id);
    let ally = put_at(&mut state, &fx::ally.id, unit_slot(P1, 2));
    let bolt = in_hand(&mut state, &fx::bolt.id, P2, 1).remove(0);
    state = act(&state, end_turn(P1));
    let result = act_result(
        &state,
        json!({
            "type": "play",
            "instanceId": bolt.id,
            "playerId": "p2",
            "targets": [{ "pick": "instance", "instanceId": ally.id }],
        }),
    );
    assert!(result.error.is_none(), "{:?}", result.error);
    assert!(redirected(&result.events).is_empty());
    assert_eq!(damaged(&result.events), vec![(ally.id.clone(), 10)]);
    assert!(!on_field(&result.state, &ally.id), "the ally died of the 10");
    assert_eq!(
        find_instance(&result.state, &guard.id).expect("the guard").damage,
        0
    );
    // A Spell's lethal hit on the hero stays too.
    let mut state = playing("r4599005-hero");
    let guard = put_at(&mut state, &fx::guard.id, unit_slot(P1, 1));
    immune(&mut state, &guard.id);
    let smite = in_hand(&mut state, &fx::smite.id, P2, 1).remove(0);
    state = act(&state, end_turn(P1));
    let result = act_result(
        &state,
        json!({
            "type": "play",
            "instanceId": smite.id,
            "playerId": "p2",
            "targets": [{ "pick": "hero", "player": "p1" }],
        }),
    );
    assert!(result.error.is_none(), "{:?}", result.error);
    assert!(redirected(&result.events).is_empty());
    assert!(result.state.players[P1].hero.health <= 0);
    // A Unit's lethal attack is still the guard's to catch.
    let mut state = playing("r4599005-unit");
    let guard = put_at(&mut state, &fx::guard.id, unit_slot(P1, 1));
    immune(&mut state, &guard.id);
    let ally = put_at(&mut state, &fx::ally.id, unit_slot(P1, 2));
    state = act(&state, end_turn(P1));
    let ram = put_at(&mut state, &fx::ram.id, unit_slot(P2, 1));
    let result = act_result(&state, attack_action(P2, &ram.id, &ally.id));
    assert!(result.error.is_none(), "{:?}", result.error);
    assert_eq!(
        redirected(&result.events),
        vec![(ally.id.clone(), guard.id.clone())]
    );
}

// R113 (ME-ATTACKSUMMON): a question mid-attack owes the rest of the replacement or rider until answered.
mod r113_a_question_mid_attack_summon_owes_the_rest {
    use super::*;
    use crate::rules::fixtures::damage_combat::{self as dc, ally_noter, death_asker};

    /// damage_combat's game with its note log, plus this file's cards.
    fn noting(seed: &str) -> GameState {
        let state = dc::playing(seed);
        fx::register();
        state
    }

    /// R1202, R113, R5710000: an asking Death holds the bounce until its drawn answer.
    #[test]
    fn r1202_r113_r5710000_a_question_in_the_substitutes_combat_owes_its_bounce() {
        let mut state = noting("mb22-bounce-owed");
        let windfast = put_at(&mut state, &fx::windfast.id, unit_slot(P1, 1));
        clear_hands(&mut state);
        let offered = in_hand(&mut state, &fx::ally.id, P1, 1).remove(0);
        let doomed = put_at(&mut state, &death_asker.id, unit_slot(P2, 1));
        let result = act_result(&state, attack_action(P1, &windfast.id, &doomed.id));
        assert!(result.error.is_none(), "{:?}", result.error);
        let order: Vec<&str> = result
            .events
            .iter()
            .map(|event| event.event_type().as_str())
            .collect();
        let answered = order.iter().position(|kind| *kind == "promptAnswered");
        let bounced = order.iter().rposition(|kind| *kind == "bounced");
        assert!(
            answered.is_some() && answered < bounced,
            "the bounce waits for the answer: {order:?}"
        );
        let resumed = result.state;
        assert!(resumed.pending.is_none());
        assert!(
            resumed.players[P1].hand.iter().any(|card| card.id == offered.id),
            "bounced once answered"
        );
        assert!(resumed.work.is_empty());
    }

    /// R1203, R113: a joiner's Death asks mid-run; the Prime's own combat waits for the answer.
    #[test]
    fn r1203_r113_a_joiners_death_question_owes_the_primes_combat() {
        let mut state = noting("mb22-combat-owed");
        let prime = put_at(&mut state, &fx::prime.id, unit_slot(P1, 1));
        clear_hands(&mut state);
        set_library(&mut state, P1, &[] as &[&str]);
        in_hand(&mut state, &death_asker.id, P1, 1);
        let wall = put_at(&mut state, &fx::wall.id, unit_slot(P2, 1));
        let paused = act_result(&state, attack_action(P1, &prime.id, &wall.id));
        assert!(paused.error.is_none(), "{:?}", paused.error);
        assert!(paused.state.pending.is_some(), "the joiner's Death asks");
        let damage = |state: &GameState| find_instance(state, &wall.id).expect("the wall").damage;
        assert_eq!(damage(&paused.state), 1, "the joiner's hit; the Prime's waits");
        let resumed = dc::answer(&paused.state).state;
        assert_eq!(damage(&resumed), 6, "the joiner's 1 and the Prime's 5");
        assert!(resumed.work.is_empty());
    }

    /// R5865217: the target fell to a joiner whose Death asked, so the parked combat never strikes.
    #[test]
    fn r5865217_a_primes_parked_attack_with_its_target_gone_leaves_no_bonus() {
        let mut state = noting("mb22-rider-parked");
        put_rider(&mut state);
        let prime = put_at(&mut state, &fx::prime.id, unit_slot(P1, 1));
        clear_hands(&mut state);
        set_library(&mut state, P1, &[] as &[&str]);
        in_hand(&mut state, &death_asker.id, P1, 1);
        let wall = put_at(&mut state, &fx::wall.id, unit_slot(P2, 1));
        let health = layers::unit_view(&state, &wall).health;
        live_mut(&mut state, &wall.id).damage = health - 1;
        let paused = act_result(&state, attack_action(P1, &prime.id, &wall.id));
        assert!(paused.error.is_none(), "{:?}", paused.error);
        assert!(paused.state.pending.is_some(), "the joiner's Death asks");
        let rider_of = |state: &GameState| {
            find_instance(state, &prime.id)
                .expect("the Prime")
                .attack_rider
                .clone()
        };
        assert!(rider_of(&paused.state).is_some(), "its combat still waits");
        let resumed = dc::answer(&paused.state).state;
        assert!(!on_field(&resumed, &wall.id));
        assert_eq!(rider_of(&resumed), None);
    }

    /// R1202: a Field Spell would land in the backrow, so Windfast attacks itself.
    #[test]
    fn r1202_a_field_spell_in_hand_is_no_substitute() {
        let mut state = noting("mb22-field-spell");
        let windfast = put_at(&mut state, &fx::windfast.id, unit_slot(P1, 1));
        clear_hands(&mut state);
        let spell = in_hand(&mut state, &ally_noter.id, P1, 1).remove(0);
        let result = act_result(&state, attack_action(P1, &windfast.id, "hero-p2"));
        assert!(result.error.is_none(), "{:?}", result.error);
        let declared = declared_attacks(&result.events);
        assert_eq!(declared.len(), 1);
        assert_eq!(declared[0].0, windfast.id);
        assert!(
            result.state.players[P1]
                .hand
                .iter()
                .any(|card| card.id == spell.id)
        );
    }
}

/// R1200: a Mayor's rebuilt play draws its last `target` within that declaration's bounds.
#[test]
fn r1200_the_last_target_declaration_draws_from_its_min_up_to_its_max() {
    let mut state = playing("mb22-tricky");
    put_at(&mut state, &fx::mayor.id, unit_slot(P1, 1));
    clear_hands(&mut state);
    let tricky = in_hand(&mut state, &fx::tricky.id, P1, 1).remove(0);
    let decls = [TargetDecl::target(1, 3, json!({ "of": ["unit", "hero"] }))];
    let counts: IndexSet<usize> = (0..40)
        .map(|seed| {
            let mut rng = create_rng(&format!("r1200-last-{seed}"), 0);
            jackioh_engine::play_choices::with_drawn_target_picks(
                &state,
                &mut rng,
                P1,
                &tricky,
                &decls,
                &[],
                &[],
            )
            .expect("drawn")
            .len()
        })
        .collect();
    assert!(counts.iter().all(|count| (1..=3).contains(count)), "{counts:?}");
    assert!(
        counts.iter().any(|count| *count > 1),
        "never above its min: {counts:?}"
    );
}

/// R1200: a hand pick before a drawn `target` keeps its slice; the draw follows it.
#[test]
fn r1200_a_given_pick_before_a_drawn_target_keeps_its_slice() {
    let mut state = playing("mb22-tricky");
    put_at(&mut state, &fx::mayor.id, unit_slot(P1, 1));
    clear_hands(&mut state);
    let tricky = in_hand(&mut state, &fx::tricky.id, P1, 1).remove(0);
    let pick = in_hand(&mut state, &fx::ally.id, P1, 1).remove(0);
    let decls = [
        TargetDecl::hand(1, 1, json!({ "of": ["hand"] })),
        TargetDecl::target(1, 1, json!({ "of": ["unit", "hero"] })),
    ];
    let given = [Selection::Instance {
        instance_id: pick.id.clone(),
    }];
    let mut rng = create_rng("r1200-given-first", 0);
    let drawn = jackioh_engine::play_choices::with_drawn_target_picks(
        &state,
        &mut rng,
        P1,
        &tricky,
        &decls,
        &given,
        &[],
    )
    .expect("the given pick and one drawn");
    assert_eq!(drawn.len(), 2);
    assert_eq!(drawn[0], given[0]);
}
