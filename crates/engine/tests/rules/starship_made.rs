//! R3539000–R3539004 (issue #3539), R8846001: card-made Starships, per-Starship launch prices, a random launch, a
//! whole-board exile and a Starship yard, on `fixtures/starship_made.rs`.
//!
//! Hulls arrive by `put`, a real arrival: one written straight into a zone starts no Dormant slumber or
//! memory, so a 0/0 hull dies in the setup check like any 0/0 Unit.

use jackioh_engine::effects::summon_starships;
use jackioh_engine::prelude::hull_def_of;
use jackioh_engine::subsystems::activate::abilities_of;
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

use crate::rules::fixtures::combat::plain;
use crate::rules::fixtures::harness::{put, put_at, sink_for, slot};
use crate::rules::fixtures::starship::*;
use crate::rules::fixtures::starship_made::*;

/// p1's or p2's main phase, the given hands and field cards, plain draws; no turn auto-ends, so a cast leaves
/// its caster in main.
fn board(active: &str, p1_hand: Value, p1_field: Value, p2_hand: Value, p2_field: Value) -> Scenario {
    board_with_backrow(active, p1_hand, p1_field, json!([]), p2_hand, p2_field)
}

/// `board`, p1's backrow as given.
fn board_with_backrow(
    active: &str,
    p1_hand: Value,
    p1_field: Value,
    p1_backrow: Value,
    p2_hand: Value,
    p2_field: Value,
) -> Scenario {
    register_starship_made_fixtures();
    let library = json!([plain.id, plain.id, plain.id, plain.id, plain.id, plain.id]);
    let mut s = scenario(json!({
        "seed": "r3539000",
        "active": active,
        "p1": { "hand": p1_hand, "field": p1_field, "backrow": p1_backrow, "library": library },
        "p2": { "hand": p2_hand, "field": p2_field, "library": library },
    }));
    for player in [P1, P2] {
        s.state_mut().players[player].auto_end_turn = Some(false);
    }
    s
}

/// A hull arriving in p1's lane, Dormant with memory, as a play or summon brings it.
fn moor(s: &mut Scenario, def_id: &str, lane: i32) -> String {
    put_at(s.state_mut(), def_id, slot(P1, Row::Units, lane)).id
}

/// `moor`, on the card's Radiant face.
fn moor_radiant(s: &mut Scenario, def_id: &str, lane: i32) -> String {
    put(
        s.state_mut(),
        def_id,
        slot(P1, Row::Units, lane),
        json!({ "radiant": true }),
    )
    .id
}

fn offers_activate(s: &Scenario, player: PlayerId, id: &str) -> bool {
    legal_actions(s.state(), player)
        .iter()
        .any(|action| matches!(action, ActionBody::Activate { instance_id, .. } if instance_id == id))
}

fn ship_of(s: &Scenario, player: PlayerId) -> CardInstance {
    dormant_starship_of(s.state(), player)
        .cloned()
        .unwrap_or_else(|| panic!("{player:?} has no Dormant Starship"))
}

fn piece_defs(card: &CardInstance) -> Vec<String> {
    starship_pieces_of(card)
        .into_iter()
        .map(|piece| piece.def_id)
        .collect()
}

/// One effect as `controller`'s, no card behind it.
fn apply(s: &mut Scenario, effect: Effect, controller: PlayerId) {
    let mut events: Vec<GameEvent> = Vec::new();
    let mut rng = Rng::new(&s.state().seed, s.state().rng_cursor);
    {
        let mut sink = EngineSink::new(s.state_mut(), &mut events, &mut rng);
        let mut ctx = make_context(
            &mut sink,
            None,
            HookOptions {
                controller: Some(controller),
                ..Default::default()
            },
        );
        (effect.apply)(&mut ctx);
    }
    s.state_mut().rng_cursor = rng.cursor();
}

#[test]
fn r3539000_a_hull_that_cant_be_launched_by_hand_offers_no_launch() {
    let mut s = board("p1", json!([]), json!([]), json!([]), json!([]));
    let id = moor(&mut s, &sealed.id, 1);
    assert!(is_dormant_starship(s.card(&id)));
    assert!(!offers_activate(&s, P1, &id));
    assert!(abilities_of(s.state(), s.card(&id)).is_empty());
    s.expect_refused_with(
        |s| s.activate(id.as_str(), json!({})),
        "that card has no Activate ability",
    );
}

#[test]
fn r3539000_a_priced_hull_launches_for_its_price_or_a_lower_launch_cost() {
    let mut s = board("p1", json!([vagabond.id]), json!([]), json!([]), json!([]));
    s.play(vagabond.id.as_str(), json!({}));
    let ship = ship_of(&s, P1);
    let decls = abilities_of(s.state(), &ship);
    assert_eq!(decls.len(), 1);
    assert_eq!(decls[0].label, "Launch (3)");
    let mana = s.state().players.p1.mana.current;
    s.activate(ship.id.as_str(), json!({ "ability": STARSHIP_LAUNCH_ABILITY }));
    assert_eq!(s.state().players.p1.mana.current, mana - 3);
    assert!(is_launched_starship(s.card(&ship.id)));

    let mut s = board(
        "p1",
        json!([cheap.id, vagabond.id]),
        json!([]),
        json!([]),
        json!([]),
    );
    s.play(cheap.id.as_str(), json!({}));
    s.play(vagabond.id.as_str(), json!({}));
    let ship = ship_of(&s, P1);
    let decls = abilities_of(s.state(), &ship);
    assert_eq!(decls.len(), 1);
    assert_eq!(decls[0].label, "Launch (1)");
    let mana = s.state().players.p1.mana.current;
    s.activate(ship.id.as_str(), json!({ "ability": STARSHIP_LAUNCH_ABILITY }));
    assert_eq!(s.state().players.p1.mana.current, mana - 1);
    assert!(is_launched_starship(s.card(&ship.id)));
    assert!(
        !s.state()
            .players
            .p1
            .mods
            .iter()
            .any(|modifier| matches!(modifier.kind, ModifierKind::StarshipLaunchCost { .. })),
        "the launch spends the launch-cost modifier"
    );
}

#[test]
fn r3539000_a_hull_whose_text_names_its_activate_offers_that_one_alone() {
    let mut s = board("p1", json!([]), json!([]), json!([]), json!([]));
    let id = moor(&mut s, &yard.id, 1);
    let ids: Vec<String> = abilities_of(s.state(), s.card(&id))
        .into_iter()
        .map(|decl| decl.id)
        .collect();
    assert_eq!(ids, vec!["yard".to_string()]);
}

#[test]
fn r3539001_made_starships_stand_backrow_middle_first_holding_their_pieces() {
    let mut s = board("p1", json!([maker.id]), json!([]), json!([]), json!([]));
    s.play(maker.id.as_str(), json!({}));
    for lane in [3, 2] {
        let id = s
            .backrow(P1, lane)
            .unwrap_or_else(|| panic!("a made Starship stands in backrow lane {lane}"))
            .id;
        let ship = s.card(&id);
        assert!(is_dormant_starship(ship), "it is a Dormant Starship");
        assert_eq!(piece_defs(ship), vec![booster.id.clone(), gunner.id.clone()]);
        s.expect_stats(id.as_str(), json!({ "attack": 3, "health": 4 }));
    }
}

/// R1852000, R1852005, issue #3800 (fuzz seed 5912, S+ #155 The Far Vagabond then Classic+ #35 Rollback):
/// back in hand, a made Starship's fusions still name each piece's definition to both seats (a face-up
/// fusion's public memory), a card of it waiting in the library. The piece's own card was never in a pile.
#[test]
fn r1852000_a_made_starships_fusions_name_their_pieces_once_it_is_back_in_a_hand() {
    register_starship_made_fixtures();
    let mut s = scenario(json!({
        "seed": "r3539000",
        "active": "p1",
        "p1": { "hand": [maker.id], "library": [booster.id, plain.id, plain.id, plain.id] },
        "p2": { "library": [plain.id, plain.id, plain.id, plain.id] },
    }));
    s.state_mut().players[P1].auto_end_turn = Some(false);
    s.play(maker.id.as_str(), json!({}));
    for lane in [3, 2] {
        let ship = s.backrow(P1, lane).expect("a made Starship");
        let mut events: Vec<GameEvent> = Vec::new();
        let mut rng = Rng::new(&s.state().seed, s.state().rng_cursor);
        effects::bounce_card(&mut EngineSink::new(s.state_mut(), &mut events, &mut rng), &ship);
        assert_eq!(s.card(&ship.id).zone.z(), ZoneName::Hand);
    }
    let fused: Vec<Value> = s
        .view(P2)
        .events
        .iter()
        .filter(|event| event.event_type() == GameEventType::StarshipFused)
        .map(|event| serde_json::to_value(event).expect("an event serializes"))
        .collect();
    assert!(
        fused.iter().any(|event| event["defId"] == json!(booster.id)),
        "{fused:?}"
    );
    assert_eq!(
        create_invariant_monitor(s.state()).hidden(s.state()),
        Vec::<String>::new()
    );
}

#[test]
fn r3539001_made_starships_never_repeat_until_every_blueprint_is_out() {
    let mut s = board("p1", json!([]), json!([]), json!([]), json!([]));
    let cursor = s.state().rng_cursor;
    apply(
        &mut s,
        summon_starships(json_as(json!({
            "blueprints": [
                { "defId": sealed.id, "pieces": [booster.id] },
                { "defId": yard.id, "pieces": [cell_a.id] },
            ],
            "count": 3,
        }))),
        P1,
    );
    assert_ne!(s.state().rng_cursor, cursor, "the picks draw");
    // Summons land in backrow lanes 3, 2, 4, in order.
    let holding = |s: &Scenario, lane: i32| -> Vec<String> {
        let id = s
            .backrow(P1, lane)
            .unwrap_or_else(|| panic!("a made Starship stands in backrow lane {lane}"))
            .id;
        piece_defs(s.card(&id))
    };
    let (first, second, third) = (holding(&s, 3), holding(&s, 2), holding(&s, 4));
    assert_ne!(first, second, "no blueprint repeats until every one is out");
    assert!(third == first || third == second, "the third repeats the round");
}

/// Two hulls summoned with `lighter` of them on their lighter loadout: (its hull, its pieces) in the order
/// they landed. `yard_full` is the yard's full loadout; both hulls' lighter one is a cell A alone.
fn lightened(yard_full: &[&str], lighter: i32) -> [(String, Vec<String>); 2] {
    let mut s = board("p1", json!([]), json!([]), json!([]), json!([]));
    apply(
        &mut s,
        summon_starships(json_as(json!({
            "blueprints": [
                { "defId": sealed.id, "pieces": [cell_a.id, cell_b.id], "lighter": [cell_a.id] },
                { "defId": yard.id, "pieces": yard_full, "lighter": [cell_a.id] },
            ],
            "count": 2,
            "lighter": lighter,
        }))),
        P1,
    );
    [3, 2].map(|lane| {
        let ship = s
            .backrow(P1, lane)
            .unwrap_or_else(|| panic!("a made Starship stands in backrow lane {lane}"));
        (hull_def_of(s.state(), &ship.def_id), piece_defs(&ship))
    })
}

#[test]
fn r8846001_only_the_weakest_made_starships_come_on_their_lighter_loadout() {
    let full = [cell_b.id.as_str(), cell_b.id.as_str(), cell_a.id.as_str()];
    for (made, pieces) in lightened(&full, 1) {
        let wanted = if made == sealed.id { 1 } else { full.len() };
        assert_eq!(pieces.len(), wanted, "{made}: (2) of pieces is weaker than (3)");
    }
    assert!(
        lightened(&full, 0).iter().all(|(_, pieces)| pieces.len() > 1),
        "none asked for, none lighter"
    );
    assert!(
        lightened(&full, 5).iter().all(|(_, pieces)| pieces.len() == 1),
        "more asked for than there are: every one"
    );
}

#[test]
fn r8846001_a_tie_for_weakest_goes_to_the_starship_summoned_first() {
    let [first, second] = lightened(&[cell_b.id.as_str(), cell_a.id.as_str()], 1);
    assert_eq!((first.1.len(), second.1.len()), (1, 2));
}

#[test]
fn r3539001_no_open_zone_summons_nothing_and_draws_nothing() {
    let units: Vec<Value> = (1..=5)
        .map(|lane| json!({ "def": plain.id, "lane": lane }))
        .collect();
    let backrow: Vec<Value> = (1..=5)
        .map(|lane| json!({ "def": countdown.id, "lane": lane }))
        .collect();
    let mut s = board_with_backrow(
        "p1",
        json!([]),
        json!(units),
        json!(backrow),
        json!([]),
        json!([]),
    );
    let cursor = s.state().rng_cursor;
    apply(
        &mut s,
        summon_starships(json_as(json!({
            "blueprints": [{ "defId": sealed.id, "pieces": [booster.id] }],
            "count": 1,
        }))),
        P1,
    );
    assert_eq!(s.state().rng_cursor, cursor, "no zone, no draw");
    assert!(dormant_starships_of(s.state(), P1).is_empty());
}

#[test]
fn r5380001_a_made_starship_lands_in_a_locked_zone_once_no_open_one_is_left() {
    let units: Vec<Value> = (1..=5)
        .map(|lane| json!({ "def": plain.id, "lane": lane }))
        .collect();
    let backrow: Vec<Value> = [1, 2, 4, 5]
        .into_iter()
        .map(|lane| json!({ "def": countdown.id, "lane": lane }))
        .collect();
    let mut s = board_with_backrow(
        "p1",
        json!([]),
        json!(units),
        json!(backrow),
        json!([]),
        json!([]),
    );
    let middle = slot(P1, Row::Backrow, 3);
    lock_zone(s.state_mut(), middle);
    apply(
        &mut s,
        summon_starships(json_as(json!({
            "blueprints": [{ "defId": sealed.id, "pieces": [booster.id] }],
            "count": 1,
        }))),
        P1,
    );
    let made = card_at(s.state(), middle).expect("a Starship in the Locked zone");
    assert!(is_dormant_starship(made));
    assert_eq!(piece_defs(made), vec![booster.id.clone()]);
    assert!(is_locked(s.state(), middle), "the Lock outlasts the summon");
}

#[test]
fn r3539002_exile_board_takes_dormant_cards_and_whole_piles_but_spares_an_immune_card() {
    let mut s = board(
        "p1",
        json!([wipe.id]),
        json!([
            { "def": plain.id, "lane": 2 },
            { "def": lander.id, "lane": 2, "stack": true },
            { "def": shield.id, "lane": 3 },
        ]),
        json!([]),
        json!([]),
    );
    let sealed_id = moor(&mut s, &sealed.id, 1);
    s.play(wipe.id.as_str(), json!({}));
    assert!(s.unit(P1, 1).is_none(), "the Dormant card goes too");
    assert!(s.unit(P1, 2).is_none(), "the whole pile goes");
    assert!(s.unit(P1, 3).is_some(), "the immune card stays");
    let exile: Vec<String> = s.pile(P1, "exile").into_iter().map(|card| card.id).collect();
    assert!(exile.contains(&sealed_id), "the Dormant card reaches exile");
    assert_eq!(exile.len(), 3, "sealed, plain and lander, nothing else");
}

#[test]
fn r3539002_launch_random_starship_launches_only_a_named_hull() {
    let mut s = board("p1", json!([voyage.id]), json!([]), json!([]), json!([]));
    let sealed_id = moor(&mut s, &sealed.id, 1);
    let hull_id = moor(&mut s, &hull.id, 2);
    // A launched pieceless hull dies at 0/0, awake and judged as any Unit (R3539003 judges only Dormant
    // cards): fuse a piece into it first.
    {
        let mut sink = sink_for(s.state_mut());
        fuse_fresh_piece_into(&mut sink, &sealed_id, &cell_a.id, false, false);
    }
    s.play(voyage.id.as_str(), json!({}));
    assert!(
        is_launched_starship(s.card(&sealed_id)),
        "the named hull launches"
    );
    assert!(
        is_dormant_starship(s.card(&hull_id)),
        "the other Dormant Starship stays Dormant"
    );
}

#[test]
fn r3539003_a_dormant_0_0_card_survives_the_state_check() {
    let mut s = board("p1", json!([]), json!([]), json!([]), json!([]));
    let id = moor(&mut s, &yard.id, 1);
    s.end_turn();
    assert_eq!(s.card(&id).zone.z(), ZoneName::Field, "no health judges it");
}

#[test]
fn r3539004_a_yard_fuses_one_random_piece_at_each_start_of_its_controllers_turn() {
    let mut s = board("p1", json!([]), json!([]), json!([]), json!([]));
    let id = moor_radiant(&mut s, &yard.id, 1);
    assert!(piece_defs(s.card(&id)).is_empty());
    s.end_turn();
    s.end_turn();
    let first = piece_defs(s.card(&id));
    assert_eq!(first.len(), 1, "one random piece at the first start of turn");
    assert!([cell_a.id.clone(), cell_b.id.clone()].contains(&first[0]));
    let records = starship_pieces_of(s.card(&id));
    assert_eq!(records[0].radiant, Some(true), "a Radiant yard fuses Radiant");
    s.end_turn();
    s.end_turn();
    assert_eq!(
        piece_defs(s.card(&id)).len(),
        2,
        "another at the next start of turn"
    );
}

#[test]
fn r3539004_the_yards_activate_exiles_it_and_launches_a_fresh_starship_holding_its_pieces() {
    let mut s = board("p1", json!([]), json!([]), json!([]), json!([]));
    let id = moor(&mut s, &yard.id, 1);
    s.end_turn();
    s.end_turn();
    let held = piece_defs(s.card(&id));
    assert_eq!(held.len(), 1);
    let mana = s.state().players.p1.mana.current;
    s.activate(id.as_str(), json!({ "ability": "yard" }));
    assert_eq!(s.state().players.p1.mana.current, mana, "the launch is free");
    assert_eq!(s.card(&id).zone.z(), ZoneName::Exile, "the shipyard is exiled");
    let launched = launched_starship_of(s.state(), P1)
        .cloned()
        .expect("a fresh Starship launched");
    assert_eq!(hull_def_of(s.state(), &launched.def_id), DORMANT_STARSHIP_DEF_ID);
    assert_eq!(s.unit(P1, 1).map(|unit| unit.id), Some(launched.id.clone()));
    assert_eq!(piece_defs(&launched), held, "holding its pieces, oldest first");
    assert!(is_launched_starship(&launched));
}

#[test]
fn r5380001_the_yards_launch_lands_in_its_own_locked_zone_with_every_other_zone_taken() {
    let units: Vec<Value> = (2..=5)
        .map(|lane| json!({ "def": plain.id, "lane": lane }))
        .collect();
    let backrow: Vec<Value> = (1..=5)
        .map(|lane| json!({ "def": countdown.id, "lane": lane }))
        .collect();
    let mut s = board_with_backrow(
        "p1",
        json!([]),
        json!(units),
        json!(backrow),
        json!([]),
        json!([]),
    );
    let id = moor(&mut s, &yard.id, 1);
    s.end_turn();
    s.end_turn();
    let held = piece_defs(s.card(&id));
    assert_eq!(held.len(), 1);
    let home = slot(P1, Row::Units, 1);
    lock_zone(s.state_mut(), home);
    s.activate(id.as_str(), json!({ "ability": "yard" }));
    assert_eq!(s.card(&id).zone.z(), ZoneName::Exile, "the shipyard is exiled");
    let launched = launched_starship_of(s.state(), P1)
        .cloned()
        .expect("a fresh Starship launched, not lost to the Lock");
    assert_eq!(s.unit(P1, 1).map(|unit| unit.id), Some(launched.id.clone()));
    assert_eq!(piece_defs(&launched), held, "holding its pieces");
    assert!(is_locked(s.state(), home), "the Lock outlasts the launch");
}

#[test]
fn r3539004_the_yards_activate_is_refused_while_it_holds_no_piece() {
    let mut s = board("p1", json!([]), json!([]), json!([]), json!([]));
    let id = moor(&mut s, &yard.id, 1);
    s.expect_refused_with(
        |s| s.activate(id.as_str(), json!({ "ability": "yard" })),
        "that ability can't be activated now",
    );
}

/// R5344000 (FvH #24 drawing S #177 first): a summon's Starship takes every blueprint piece though the first
/// made it Immutable; R23 refuses a later dead piece's Fuse.
#[test]
fn r5344000_a_made_starship_takes_a_second_piece_after_an_immutable_first() {
    let mut s = board("p1", json!([]), json!([]), json!([]), json!([]));
    apply(
        &mut s,
        summon_starships(json_as(json!({
            "blueprints": [{ "defId": sealed.id, "pieces": [cell_immutable.id, cell_a.id] }],
            "count": 1,
        }))),
        P1,
    );
    let ship = ship_of(&s, P1);
    assert_eq!(
        piece_defs(&ship),
        vec![cell_immutable.id.clone(), cell_a.id.clone()],
        "both pieces, in order"
    );
    assert!(
        is_immutable(s.state(), &ship),
        "the Immutable piece made the hull Immutable"
    );
    {
        let mut sink = sink_for(s.state_mut());
        fuse_fresh_piece(&mut sink, P1, &cell_b.id);
    }
    assert_eq!(
        piece_defs(s.card(&ship.id)),
        vec![cell_immutable.id.clone(), cell_a.id.clone()],
        "a dead piece's later Fuse is refused (R23)"
    );
}

/// R5344000: a launch makes its hull too, so it holds every shipyard piece, an Immutable first included. The
/// memory is set by hand: a shipyard with the Immutable first refuses later draws (R23).
#[test]
fn r5344000_a_launch_takes_back_every_piece_an_immutable_one_first_included() {
    let mut s = board("p1", json!([]), json!([]), json!([]), json!([]));
    let id = moor(&mut s, &yard.id, 1);
    let held = vec![cell_immutable.id.clone(), cell_a.id.clone()];
    s.card_mut(id.as_str())
        .starship
        .get_or_insert_with(StarshipMemory::default)
        .pieces = held
        .iter()
        .map(|def_id| StarshipPieceRecord {
            def_id: def_id.clone(),
            radiant: None,
            stats: None,
        })
        .collect();
    s.activate(id.as_str(), json!({ "ability": "yard" }));
    let launched = launched_starship_of(s.state(), P1)
        .cloned()
        .expect("a fresh Starship launched");
    assert_eq!(piece_defs(&launched), held, "every piece, oldest first");
}
