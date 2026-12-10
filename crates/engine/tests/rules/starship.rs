// R1852000–R1852007 (issue #1852): the Starship (SPEC §6.1 Starship Piece and Starship, §6.2 When launched,
// §6.3 Launch), on `fixtures/starship.rs`. A dying Piece fuses a copy into its owner's Dormant Starship,
// summoned if need be (`starship::fuse_dead_piece`); Activate: (4) launches it, firing its fused Cries then
// "When launched"; it remembers its pieces; a Stack card played onto it is exiled unresolved.

use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

use crate::rules::fixtures::harness::types_of;

use crate::rules::fixtures::combat::plain;
use crate::rules::fixtures::starship::*;

/// p1's or p2's turn 9, main phase, given hands and fields; plain draws, so no turn auto-ends (§2.5).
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
    register_starship_fixtures();
    let library = json!([plain.id, plain.id, plain.id, plain.id, plain.id, plain.id]);
    scenario(json!({
        "seed": "r1852000",
        "active": active,
        "p1": { "hand": p1_hand, "field": p1_field, "backrow": p1_backrow, "library": library },
        "p2": { "hand": p2_hand, "field": p2_field, "library": library },
    }))
}

fn id_at(s: &Scenario, player: PlayerId, lane: i32) -> String {
    s.unit(player, lane)
        .unwrap_or_else(|| panic!("no unit at {player:?}'s lane {lane}"))
        .id
}

/// R2249000: the id of the card in `player`'s backrow `lane`, a Dormant Starship first.
fn backrow_id(s: &Scenario, player: PlayerId, lane: i32) -> String {
    s.backrow(player, lane)
        .unwrap_or_else(|| panic!("nothing in {player:?}'s backrow lane {lane}"))
        .id
}

/// A countdown Trap in each backrow zone: none open for a Starship (R2249000).
fn full_backrow() -> Value {
    json!(
        (1..=BACKROW_ZONES)
            .map(|lane| json!({ "def": countdown.id, "lane": lane }))
            .collect::<Vec<_>>()
    )
}

/// R2249000: the Starship `id` on `side`'s view, as a Unit in a unit zone or in a backrow zone.
fn ship_unit<'a>(side: &'a SideView, id: &str) -> &'a jackioh_engine::wire::UnitView {
    side.units
        .iter()
        .flatten()
        .chain(side.backrow.iter().flatten().filter_map(|card| match card {
            BackrowView::Public(card) => card.unit.as_ref(),
            BackrowView::FaceDown(_) => None,
        }))
        .find(|unit| unit.instance_id == id)
        .unwrap_or_else(|| panic!("the view shows no Starship {id}"))
}

fn bolt_at(s: &mut Scenario, id: &str) {
    s.play(bolt.id.as_str(), pick::targets(pick::id(id)));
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

fn count_of(events: &[GameEvent], kind: GameEventType) -> usize {
    events.iter().filter(|event| event.event_type() == kind).count()
}

fn keywords_of(s: &Scenario, id: &str) -> Vec<KeywordKind> {
    s.stats(id).keywords.iter().map(Keyword::kind).collect()
}

fn health_of(s: &Scenario, player: PlayerId) -> i32 {
    s.state().players[player].hero.health
}

fn launch_action(id: &str) -> ActionBody {
    ActionBody::Activate {
        instance_id: id.to_string(),
        ability: Some(STARSHIP_LAUNCH_ABILITY.to_string()),
        targets: None,
        modes: None,
        tributes: None,
    }
}

fn offers_launch(s: &Scenario, player: PlayerId, id: &str) -> bool {
    legal_actions(s.state(), player)
        .iter()
        .any(|action| *action == launch_action(id))
}

fn launch(s: &mut Scenario, id: &str) {
    s.activate(id, json!({ "ability": STARSHIP_LAUNCH_ABILITY }));
}

/// p1's Dormant Starship (lane 1) holds the booster (lane-1 piece, bolted) and gunner (lane-2, killed by a
/// quake nicking p2's plain).
fn built_ship(p1_hand: Value, mana: Option<i32>) -> Scenario {
    built_ship_with(p1_hand, mana, json!([]))
}

/// `built_ship`, p2's backrow as given (face-down).
fn built_ship_with(p1_hand: Value, mana: Option<i32>, p2_backrow: Value) -> Scenario {
    register_starship_fixtures();
    let library = json!([plain.id, plain.id, plain.id, plain.id, plain.id, plain.id]);
    let mut hand = vec![json!(bolt.id), json!(quake.id)];
    hand.extend(p1_hand.as_array().cloned().unwrap_or_default());
    let mut p1 = json!({
        "hand": hand,
        "field": [{ "def": booster.id, "lane": 1 }, { "def": gunner.id, "lane": 2 }],
        "library": library,
    });
    if let Some(mana) = mana {
        p1["mana"] = json!(mana);
    }
    let mut s = scenario(json!({
        "seed": "r1852003",
        "active": "p1",
        "p1": p1,
        "p2": {
            "hand": [plain.id],
            "field": [{ "def": plain.id, "lane": 1 }],
            "backrow": p2_backrow,
            "library": library,
        },
    }));
    let booster_id = id_at(&s, P1, 1);
    bolt_at(&mut s, &booster_id);
    s.play(quake.id.as_str(), json!({}));
    s
}

/// `id` from p1's graveyard to hand (`ZoneName::Hand`) or library, as a return or shuffle takes it: R97
/// judges a card where it is.
fn out_of_the_graveyard(s: &mut Scenario, id: &str, to: ZoneName) {
    let side = &mut s.state_mut().players.p1;
    let at = side
        .graveyard
        .iter()
        .position(|card| card.id == id)
        .unwrap_or_else(|| panic!("{id} is not in p1's graveyard"));
    let mut card = side.graveyard.remove(at);
    if to == ZoneName::Hand {
        card.zone = Zone::Hand { player: P1 };
        side.hand.push(card);
    } else {
        card.zone = Zone::Library { player: P1 };
        side.library.push(card);
    }
}

/// The `starshipFused` and `starshipLaunched` events on `viewer`'s wire view.
fn starship_events(s: &Scenario, viewer: PlayerId) -> Vec<Value> {
    s.view(viewer)
        .events
        .iter()
        .filter(|event| {
            matches!(
                event.event_type(),
                GameEventType::StarshipFused | GameEventType::StarshipLaunched
            )
        })
        .map(|event| serde_json::to_value(event).expect("an event serializes"))
        .collect()
}

mod r1852000_a_piece_that_dies_fuses_into_its_owners_dormant_starship {
    use super::*;

    #[test]
    fn r1852000_r2249000_a_dying_piece_summons_a_dormant_starship_into_the_middle_of_the_backrow_and_fuses_into_it()
     {
        let mut s = board(
            "p1",
            json!([bolt.id]),
            json!([{ "def": plain.id, "lane": 1 }, { "def": booster.id, "lane": 2 }]),
            json!([plain.id]),
            json!([]),
        );
        let piece = id_at(&s, P1, 2);
        assert!(!building_a_ship(s.state(), P1));
        bolt_at(&mut s, &piece);
        assert_eq!(s.card(&piece).zone.z(), ZoneName::Graveyard);
        // The Starship stands mid-backrow (R2249000), Dormant, holding the piece.
        let ship = ship_of(&s, P1);
        assert_eq!(backrow_id(&s, P1, STARSHIP_LANE_ORDER[0]), ship.id);
        assert_eq!(
            ship.slumber,
            Some(Slumber { turns: None }),
            "the Starship is Dormant"
        );
        assert_eq!(piece_defs(&ship), vec![booster.id.clone()]);
        assert!(building_a_ship(s.state(), P1));
        assert!(!building_a_ship(s.state(), P2));
        // 0/0 at first, so the stats are the piece's; it holds its tag, not its keyword.
        s.expect_stats(ship.id.as_str(), json!({ "attack": 2, "health": 3 }));
        assert!(!keywords_of(&s, &ship.id).contains(&KeywordKind::StarshipPiece));
        assert!(tags_of(s.state(), &ship).contains(&Tag::Human));
        // No Unit to rules reading Units (R1839000).
        assert!(
            active_units_of(s.state(), P1)
                .iter()
                .all(|unit| unit.id != ship.id)
        );
        // Reported in order: death, graveyard, summon, Fuse, fusion.
        let events = types_of(s.last_events());
        let at = |kind: GameEventType| {
            events
                .iter()
                .position(|each| *each == kind)
                .unwrap_or_else(|| panic!("no {kind:?} in {events:?}"))
        };
        assert!(at(GameEventType::Destroyed) < at(GameEventType::EnteredGraveyard));
        assert!(at(GameEventType::EnteredGraveyard) < at(GameEventType::Summoned));
        assert!(at(GameEventType::Summoned) < at(GameEventType::Fused));
        assert!(at(GameEventType::Fused) < at(GameEventType::StarshipFused));
        // Both seats see the Starship and its fusions.
        for viewer in [P1, P2] {
            let view = s.view(viewer);
            let side = if viewer == P1 { &view.you } else { &view.opponent };
            let unit = ship_unit(side, &ship.id);
            let memory = unit
                .starship
                .as_ref()
                .expect("the Starship's memory is on the view");
            assert_eq!(memory.pieces.len(), 1, "{viewer:?}");
            assert_eq!(memory.pieces[0].def_id, booster.id, "{viewer:?}");
            assert_eq!(memory.name, None, "{viewer:?}");
        }
    }

    #[test]
    fn r1852000_two_pieces_dying_at_once_fuse_into_one_starship_in_lane_order() {
        let mut s = board(
            "p1",
            json!([quake.id]),
            json!([{ "def": gunner.id, "lane": 1 }, { "def": plain.id, "lane": 2 }, { "def": gunner.id, "lane": 3 }]),
            json!([plain.id]),
            json!([]),
        );
        s.play(quake.id.as_str(), json!({}));
        let ship = ship_of(&s, P1);
        assert_eq!(
            backrow_id(&s, P1, STARSHIP_LANE_ORDER[0]),
            ship.id,
            "the middle of the backrow (R2249000)"
        );
        assert!(s.unit(P1, 3).is_none(), "one Starship, not two");
        assert_eq!(piece_defs(&ship), vec![gunner.id.clone(), gunner.id.clone()]);
        s.expect_stats(ship.id.as_str(), json!({ "attack": 2, "health": 2 }));
        assert_eq!(count_of(s.last_events(), GameEventType::StarshipFused), 2);
        let summoned_ships = s
            .last_events()
            .iter()
            .filter(|event| matches!(event, GameEvent::Summoned { def_id, .. } if def_id == DORMANT_STARSHIP_DEF_ID))
            .count();
        assert_eq!(summoned_ships, 1);
    }

    #[test]
    fn r1852000_r2249000_a_piece_killed_while_both_its_owners_rows_are_full_stacks_the_starship_onto_lane_3_locked_or_not()
     {
        let mut s = board_with_backrow(
            "p1",
            json!([bolt.id]),
            json!([
                { "def": plain.id, "lane": 1 },
                { "def": plain.id, "lane": 2 },
                { "def": plain.id, "lane": 3 },
                { "def": plain.id, "lane": 4 },
                { "def": phoenix.id, "lane": 5 },
            ]),
            full_backrow(),
            json!([plain.id]),
            json!([]),
        );
        let beneath = id_at(&s, P1, 3);
        let slot = ZoneSlot {
            player: P1,
            row: Row::Units,
            lane: STARSHIP_FULL_ROW_LANE,
        };
        lock_zone(s.state_mut(), slot);
        let phoenix_id = id_at(&s, P1, 5);
        bolt_at(&mut s, &phoenix_id);
        // Reborn returned the piece to its zone first, refilling the row.
        assert_eq!(id_at(&s, P1, 5), phoenix_id);
        // The Starship tops lane 3, Locked, over the plain.
        let ship = ship_of(&s, P1);
        assert_eq!(id_at(&s, P1, STARSHIP_FULL_ROW_LANE), ship.id);
        assert!(is_locked(s.state(), slot));
        let pile = pile_at(s.state(), slot).expect("lane 3's pile").clone();
        assert_eq!(pile.len(), 2);
        assert_eq!(pile[1].id, beneath, "the plain lies beneath the Starship");
        assert_eq!(piece_defs(&ship), vec![phoenix.id.clone()]);
        s.expect_stats(ship.id.as_str(), json!({ "attack": 1, "health": 1 }));
    }

    #[test]
    fn r1852000_a_discard_fuses_nothing() {
        let mut s = board(
            "p1",
            json!([dump.id, booster.id, gunner.id]),
            json!([]),
            json!([plain.id]),
            json!([]),
        );
        s.play(dump.id.as_str(), json!({}));
        let graveyard: Vec<String> = s
            .pile(P1, "graveyard")
            .into_iter()
            .map(|card| card.def_id)
            .collect();
        assert!(graveyard.contains(&booster.id) && graveyard.contains(&gunner.id));
        assert!(!building_a_ship(s.state(), P1), "no piece died, so no Starship");
        assert_eq!(count_of(s.last_events(), GameEventType::StarshipFused), 0);
        assert!((1..=5).all(|lane| s.unit(P1, lane).is_none()));
    }

    #[test]
    fn r1852000_one_starship_at_a_time_it_is_no_token_and_after_a_launch_the_next_piece_starts_a_new_one() {
        // The launch, then a booster at (1).
        let mut s = built_ship(
            json!([bolt.id, bolt.id, booster.id]),
            Some(STARSHIP_LAUNCH_COST + 1),
        );
        let first = ship_of(&s, P1);
        assert_eq!(piece_defs(&first), vec![booster.id.clone(), gunner.id.clone()]);
        assert!(s.unit(P1, 2).is_none(), "the gunner fused into the one Starship");
        launch(&mut s, &first.id);
        let enemy = id_at(&s, P2, 1);
        s.answer(json!([{ "pick": "instance", "instanceId": enemy }]));
        // Launched, it is awake; the next dying piece starts another.
        s.play(booster.id.as_str(), json!({ "zone": 2 }));
        let piece = id_at(&s, P1, 2);
        bolt_at(&mut s, &piece);
        let second = ship_of(&s, P1);
        assert_ne!(second.id, first.id);
        assert_eq!(piece_defs(&second), vec![booster.id.clone()]);
        assert!(is_launched_starship(s.card(&first.id)));
        // Launched, it is no token: killed, it goes to the graveyard.
        bolt_at(&mut s, &first.id);
        assert_eq!(s.card(&first.id).zone.z(), ZoneName::Graveyard);
    }

    #[test]
    fn r1852000_a_piece_returned_to_a_hand_is_hidden_on_its_starship_fused_event() {
        let mut s = board(
            "p1",
            json!([bolt.id]),
            json!([{ "def": booster.id, "lane": 1 }]),
            json!([plain.id]),
            json!([]),
        );
        let piece = id_at(&s, P1, 1);
        bolt_at(&mut s, &piece);
        let ship = ship_of(&s, P1);
        out_of_the_graveyard(&mut s, &piece, ZoneName::Hand);
        // The other seat reads fusion, Starship and count, not the piece in hand.
        assert_eq!(
            starship_events(&s, P2)[0],
            json!({
                "type": "starshipFused",
                "player": "p1",
                "instanceId": ship.id,
                "pieceId": HIDDEN_ID,
                "defId": HIDDEN_ID,
                "pieces": 1,
            })
        );
        // Its owner reads its own hand.
        let own = &starship_events(&s, P1)[0];
        assert_eq!(own["pieceId"], json!(piece));
        assert_eq!(own["defId"], json!(booster.id));
        assert_eq!(
            create_invariant_monitor(s.state()).hidden(s.state()),
            Vec::<String>::new()
        );
    }

    #[test]
    fn r1852005_a_piece_shuffled_into_a_library_is_still_named_by_the_starships_memory() {
        let mut s = board(
            "p1",
            json!([bolt.id]),
            json!([{ "def": booster.id, "lane": 1 }]),
            json!([plain.id]),
            json!([]),
        );
        let piece = id_at(&s, P1, 1);
        bolt_at(&mut s, &piece);
        let ship = ship_of(&s, P1);
        out_of_the_graveyard(&mut s, &piece, ZoneName::Library);
        // The log keeps NONCE_HISTORY actions (`reduce::remember_nonce`); past that only the Starship's
        // memory names the piece's definition.
        s.state_mut().applied.clear();
        let view = s.view(P2);
        let unit = ship_unit(&view.opponent, &ship.id);
        assert_eq!(unit.instance_id, ship.id);
        let memory = unit
            .starship
            .as_ref()
            .expect("the Starship's memory is on the view");
        assert_eq!(memory.pieces[0].def_id, booster.id);
        // The piece died face-up: its definition is no secret wherever it went.
        assert_eq!(
            create_invariant_monitor(s.state()).hidden(s.state()),
            Vec::<String>::new()
        );
    }
}

mod r1852001_equip_does_not_pass_the_keyword_on {
    use super::*;

    #[test]
    fn r1852001_a_piece_equipped_onto_a_unit_that_is_no_piece_leaves_it_no_piece() {
        let mut s = board(
            "p1",
            json!([plate.id, bolt.id]),
            json!([{ "def": plain.id, "lane": 1 }]),
            json!([plain.id]),
            json!([]),
        );
        let host = id_at(&s, P1, 1);
        s.play(plate.id.as_str(), json!({ "zone": 1, "equip": true }));
        assert_eq!(id_at(&s, P1, 1), host, "the host is the kept card");
        assert!(keywords_of(&s, &host).contains(&KeywordKind::Equip));
        assert!(
            !keywords_of(&s, &host).contains(&KeywordKind::StarshipPiece),
            "Equip does not pass Starship Piece on"
        );
        s.expect_stats(host.as_str(), json!({ "attack": 4, "health": 5 }));
        bolt_at(&mut s, &host);
        assert_eq!(s.card(&host).zone.z(), ZoneName::Graveyard);
        assert!(!building_a_ship(s.state(), P1), "it died as no piece");
    }

    #[test]
    fn r1852001_a_unit_equipped_onto_a_piece_keeps_it_a_piece() {
        let mut s = board(
            "p1",
            json!([clamp.id, bolt.id]),
            json!([{ "def": booster.id, "lane": 1 }]),
            json!([plain.id]),
            json!([]),
        );
        let host = id_at(&s, P1, 1);
        s.play(clamp.id.as_str(), json!({ "zone": 1, "equip": true }));
        assert!(keywords_of(&s, &host).contains(&KeywordKind::StarshipPiece));
        bolt_at(&mut s, &host);
        // R2521000: the booster's base version alone fuses, never the clamp on it.
        let ship = ship_of(&s, P1);
        s.expect_stats(ship.id.as_str(), json!({ "attack": 2, "health": 3 }));
        assert!(!keywords_of(&s, &ship.id).contains(&KeywordKind::StarshipPiece));
    }
}

/// R1878001: an Embiggened version's lent Starship Piece follows R1852001 through a Fuse: the kept card keeps
/// its lend as a grant; an ingredient's reaches no card.
mod r1878001_a_lent_piece_through_a_fuse {
    use super::*;

    #[test]
    fn r1878001_a_lent_piece_equipped_onto_a_host_played_embiggened_leaves_it_no_piece() {
        let mut s = board(
            "p1",
            json!([brute.id, lender.id, bolt.id]),
            json!([]),
            json!([plain.id]),
            json!([]),
        );
        s.play(brute.id.as_str(), json!({ "zone": 1, "embiggen": true }));
        let host = id_at(&s, P1, 1);
        assert!(!keywords_of(&s, &host).contains(&KeywordKind::StarshipPiece));
        s.play(
            lender.id.as_str(),
            json!({ "zone": 1, "equip": true, "embiggen": true }),
        );
        assert_eq!(id_at(&s, P1, 1), host, "the host is the kept card");
        assert!(
            !keywords_of(&s, &host).contains(&KeywordKind::StarshipPiece),
            "the lend does not reach the host, though it too was played Embiggened"
        );
        bolt_at(&mut s, &host);
        assert!(!building_a_ship(s.state(), P1), "it died as no piece");
    }

    #[test]
    fn r1878001_a_card_that_lent_itself_the_piece_keeps_it_as_a_grant_when_a_card_is_equipped_onto_it() {
        let mut s = board(
            "p1",
            json!([lender.id, clamp.id, bolt.id]),
            json!([]),
            json!([plain.id]),
            json!([]),
        );
        s.play(lender.id.as_str(), json!({ "zone": 1, "embiggen": true }));
        let host = id_at(&s, P1, 1);
        assert!(keywords_of(&s, &host).contains(&KeywordKind::StarshipPiece));
        s.play(clamp.id.as_str(), json!({ "zone": 1, "equip": true }));
        assert_eq!(id_at(&s, P1, 1), host, "the lender is the kept card");
        assert!(keywords_of(&s, &host).contains(&KeywordKind::StarshipPiece));
        assert!(s.card(&host).granted_keywords.contains(&Keyword::StarshipPiece));
        bolt_at(&mut s, &host);
        assert_eq!(piece_defs(&ship_of(&s, P1)).len(), 1, "it died as a piece");
    }
}

mod r1852002_a_stolen_piece {
    use super::*;

    #[test]
    fn r1852002_r2618000_a_stolen_piece_that_dies_fuses_into_its_controllers_starship_not_its_owners() {
        let mut s = board(
            "p2",
            json!([plain.id]),
            json!([{ "def": booster.id, "lane": 1 }]),
            json!([grab.id, bolt.id]),
            json!([]),
        );
        let piece = id_at(&s, P1, 1);
        s.play(grab.id.as_str(), json!({}));
        assert_eq!(s.card(&piece).controller, P2);
        assert_eq!(s.card(&piece).owner, P1);
        s.play(bolt.id.as_str(), pick::targets(pick::id(&piece)));
        // R2618000: it died on p2's side, into p2's graveyard as p2's.
        assert_eq!(s.card(&piece).zone, Zone::Graveyard { player: P2 });
        assert_eq!(s.card(&piece).owner, P2);
        assert!(!building_a_ship(s.state(), P1), "its old owner builds no ship");
        let ship = ship_of(&s, P2);
        assert_eq!(
            backrow_id(&s, P2, STARSHIP_LANE_ORDER[0]),
            ship.id,
            "its controller's, on its controller's side"
        );
        assert_eq!(ship.controller, P2);
        assert_eq!(piece_defs(&ship), vec![booster.id.clone()]);
        assert!(s.last_events().iter().any(|event| matches!(
            event,
            GameEvent::StarshipFused { player: P2, piece_id, .. } if *piece_id == piece
        )));
    }
}

mod r1852003_the_launch {
    use super::*;

    #[test]
    fn r1852003_only_a_launched_starship_reads_as_launched() {
        let mut s = built_ship(json!([ignition.id]), None);
        let ship = ship_of(&s, P1);
        assert!(!is_launched_starship(s.card(&ship.id)));
        assert!(!is_launched_starship(s.card(id_at(&s, P2, 1))));
        s.play(ignition.id.as_str(), json!({}));
        assert!(is_launched_starship(s.card(&ship.id)));
    }

    #[test]
    fn r1852003_activate_4_launches_it_its_cries_fire_with_their_prompts_then_its_when_launched() {
        let mut s = built_ship(json!([]), None);
        let ship = ship_of(&s, P1);
        let enemy = id_at(&s, P2, 1);
        assert!(offers_launch(&s, P1, &ship.id));
        let view = s.view(P1);
        let unit = ship_unit(&view.you, &ship.id);
        let abilities = unit.activations.clone().expect("the launch is on the view");
        assert_eq!(abilities.len(), 1);
        assert_eq!(abilities[0].ability, STARSHIP_LAUNCH_ABILITY);
        assert_eq!(abilities[0].label, format!("Launch ({STARSHIP_LAUNCH_COST})"));
        assert!(abilities[0].usable);
        let mana = s.state().players.p1.mana.current;
        let health = health_of(&s, P2);
        launch(&mut s, &ship.id);
        assert_eq!(s.state().players.p1.mana.current, mana - STARSHIP_LAUNCH_COST);
        // Awake, it has a name and its tag's Flying and Ranged (no keyword: R3038000, R3038001); the launch
        // follows the awakening.
        let types = types_of(s.last_events());
        let awakened = types
            .iter()
            .position(|kind| *kind == GameEventType::Awakened)
            .expect("awakened");
        let launched = types
            .iter()
            .position(|kind| *kind == GameEventType::StarshipLaunched)
            .expect("starshipLaunched");
        assert!(awakened < launched);
        let card = s.card(&ship.id).clone();
        assert_eq!(card.slumber, None);
        let kinds = keywords_of(&s, &ship.id);
        assert!(kinds.contains(&KeywordKind::Flying));
        assert!(kinds.contains(&KeywordKind::Ranged));
        assert!(!kinds.contains(&KeywordKind::Starship));
        assert!(
            card.starship
                .as_ref()
                .and_then(|memory| memory.name.clone())
                .is_some()
        );
        // The gunner's fused Cry asks for its target; When launched waits.
        let pending = s.state().pending.clone().expect("the Cry's target prompt");
        assert_eq!(pending.player_id, P1);
        assert_eq!(pending.kind, PromptKind::Target);
        assert_eq!(health_of(&s, P2), health, "the When launched has not run yet");
        let damage_before = s.card(&enemy).damage;
        s.answer(json!([{ "pick": "instance", "instanceId": enemy }]));
        assert_eq!(s.card(&enemy).damage, damage_before + CRY_DAMAGE);
        assert_eq!(
            health_of(&s, P2),
            health - LAUNCHED_DAMAGE,
            "then the When launched"
        );
        let answer_events = types_of(s.last_events());
        let cry_hit = answer_events
            .iter()
            .position(|kind| *kind == GameEventType::Damage)
            .expect("the Cry's hit");
        assert!(
            answer_events
                .iter()
                .rposition(|kind| *kind == GameEventType::Damage)
                .is_some_and(|last| last > cry_hit),
            "the When launched hits after the Cry: {answer_events:?}"
        );
        assert!(!offers_launch(&s, P1, &ship.id));
        assert!(
            active_units_of(s.state(), P1)
                .iter()
                .any(|unit| unit.id == ship.id)
        );
    }

    #[test]
    fn r1852003_legal_actions_the_refusal_and_the_view_agree_on_a_launch_it_cannot_pay_for() {
        // A plain in hand keeps p1's turn from auto-ending (R82) once the launch is out of reach.
        let s = built_ship(json!([plain.id]), Some(2));
        let ship = ship_of(&s, P1);
        let mana = s.state().players.p1.mana.current;
        assert!(mana < STARSHIP_LAUNCH_COST, "{mana}");
        assert!(!offers_launch(&s, P1, &ship.id));
        let reason = format!("that ability costs {STARSHIP_LAUNCH_COST}, more than your mana");
        let result = reduce(
            s.state(),
            &ActionInput {
                body: launch_action(&ship.id),
                player_id: P1,
            }
            .with_nonce("too-dear"),
        );
        assert_eq!(result.error.as_deref(), Some(reason.as_str()));
        let view = s.view(P1);
        let unit = ship_unit(&view.you, &ship.id);
        let ability = &unit.activations.as_ref().expect("the launch is on the view")[0];
        assert!(!ability.usable);
        assert_eq!(ability.reason.as_deref(), Some(reason.as_str()));
        assert!(!offers_launch(&s, P2, &ship.id));
    }

    #[test]
    fn r1852003_an_effect_that_awakens_it_launches_it_for_nothing() {
        let mut s = built_ship(json!([ignition.id]), None);
        let ship = ship_of(&s, P1);
        let mana = s.state().players.p1.mana.current;
        s.play(ignition.id.as_str(), json!({}));
        assert_eq!(s.state().players.p1.mana.current, mana);
        assert!(is_launched_starship(s.card(&ship.id)));
        assert_eq!(count_of(s.last_events(), GameEventType::StarshipLaunched), 1);
        assert!(
            s.state().pending.is_some(),
            "its Cry asks as it would after the Activate"
        );
    }

    #[test]
    fn r1852003_the_timeout_and_the_random_policy_answer_a_launchs_prompt() {
        let mut s = built_ship(json!([]), None);
        let ship = ship_of(&s, P1);
        launch(&mut s, &ship.id);
        let paused = s.state().clone();
        assert!(paused.pending.is_some());
        // The random policy answers it with a legal action.
        let mut rng = create_rng("r1852003-policy", 0);
        let action = subsystems::ai_policy::choose_action(&paused, P1, &mut rng).expect("an answer");
        assert!(matches!(action, ActionBody::Answer { .. }), "{action:?}");
        let answered = reduce(
            &paused,
            &ActionInput {
                body: action,
                player_id: P1,
            }
            .with_nonce("policy"),
        );
        assert_eq!(answered.error, None);
        assert!(answered.state.pending.is_none());
        // So does the timeout, then it ends the turn.
        let timed_out = reduce(
            &paused,
            &ActionInput {
                body: ActionBody::Timeout,
                player_id: P1,
            }
            .with_nonce("timeout"),
        );
        assert_eq!(timed_out.error, None);
        assert!(timed_out.state.pending.is_none());
        assert!(
            timed_out
                .events
                .iter()
                .any(|event| event.event_type() == GameEventType::Damage),
            "the Cry ran with the drawn target"
        );
    }

    #[test]
    fn r1852003_a_piece_on_the_field_and_a_launched_starship_do_nothing_when_another_starship_launches() {
        // Each side's booster dies into a Starship; p1 has a live booster too.
        let mut s = board(
            "p1",
            json!([bolt.id, booster.id]),
            json!([{ "def": booster.id, "lane": 1 }]),
            json!([bolt.id]),
            json!([{ "def": booster.id, "lane": 1 }]),
        );
        let mine = id_at(&s, P1, 1);
        bolt_at(&mut s, &mine);
        s.play(booster.id.as_str(), json!({ "zone": 2 }));
        // The booster's (1) leaves p1 short of the launch, so p1 refills.
        s.state_mut().players.p1.mana.current = STARSHIP_LAUNCH_COST;
        let p2_health = health_of(&s, P2);
        let ship = ship_of(&s, P1);
        launch(&mut s, &ship.id);
        assert_eq!(
            health_of(&s, P2),
            p2_health - LAUNCHED_DAMAGE,
            "only the booster fused into the Starship answers its launch"
        );
        // p2 launches: p1's live booster and launched Starship answer nothing.
        s.end_turn();
        let theirs = id_at(&s, P2, 1);
        bolt_at(&mut s, &theirs);
        let p1_health = health_of(&s, P1);
        let p2_health = health_of(&s, P2);
        let ship = ship_of(&s, P2);
        launch(&mut s, &ship.id);
        assert_eq!(health_of(&s, P1), p1_health - LAUNCHED_DAMAGE);
        assert_eq!(
            health_of(&s, P2),
            p2_health,
            "no card of p1's answered p2's launch"
        );
    }

    #[test]
    fn r1852003_a_trap_reveals_when_either_player_launches_a_starship() {
        let mut s = built_ship_with(json!([]), None, json!([{ "def": countdown.id, "lane": 1 }]));
        let ship = ship_of(&s, P1);
        let health = health_of(&s, P1);
        let before = count_of(s.events(), GameEventType::TrapFired);
        launch(&mut s, &ship.id);
        if s.state().pending.is_some() {
            let enemy = id_at(&s, P2, 1);
            s.answer(json!([{ "pick": "instance", "instanceId": enemy }]));
        }
        assert_eq!(
            count_of(s.events(), GameEventType::TrapFired),
            before + 1,
            "the opponent's launch trap fired"
        );
        assert_eq!(health_of(&s, P1), health - TRAP_DAMAGE);
    }

    #[test]
    fn r1852003_r2259000_a_starship_summoned_and_launched_in_one_turn_is_sick_and_the_monitor_agrees() {
        let mut s = board(
            "p1",
            json!([bolt.id]),
            json!([{ "def": booster.id, "lane": 1 }]),
            json!([plain.id]),
            json!([]),
        );
        let mut monitor = create_invariant_monitor(s.state());
        let piece = id_at(&s, P1, 1);
        let from = s.events().len();
        bolt_at(&mut s, &piece);
        let ship = ship_of(&s, P1);
        assert_eq!(s.card(&ship.id).summoned_turn, Some(s.state().turn));
        assert_eq!(
            monitor.after(&s.events()[from..], s.state()),
            Vec::<String>::new()
        );
        let from = s.events().len();
        launch(&mut s, &ship.id);
        // R2259000: awakening makes it sick for the turn, as the monitor's shadow reads (I4).
        assert_eq!(s.card(&ship.id).summoned_turn, Some(s.state().turn));
        assert_eq!(
            monitor.after(&s.events()[from..], s.state()),
            Vec::<String>::new()
        );
        let attack = ActionBody::Attack {
            attacker_id: ship.id.clone(),
            target_id: "hero-p2".to_string(),
        };
        assert!(!legal_actions(s.state(), P1).contains(&attack));
        // I1 agrees no attack of it is offered; I3 reports the scenario's own eventless arrivals.
        let found: Vec<String> = monitor
            .before(s.state(), P1, &ActionBody::EndTurn)
            .into_iter()
            .filter(|finding| !finding.starts_with("I3"))
            .collect();
        assert_eq!(found, Vec::<String>::new());
    }

    #[test]
    fn r1852003_a_starship_bounced_into_a_hand_is_hidden_on_its_fused_and_launched_events() {
        let mut s = board(
            "p1",
            json!([bolt.id, recall.id]),
            json!([{ "def": booster.id, "lane": 1 }]),
            json!([plain.id]),
            json!([]),
        );
        let piece = id_at(&s, P1, 1);
        bolt_at(&mut s, &piece);
        let ship = ship_of(&s, P1);
        launch(&mut s, &ship.id);
        s.play(recall.id.as_str(), json!({}));
        assert_eq!(s.card(&ship.id).zone.z(), ZoneName::Hand);
        // The other seat reads both events, not the Starship now in p1's hand.
        let theirs = starship_events(&s, P2);
        assert_eq!(theirs.len(), 2, "{theirs:?}");
        assert!(
            theirs.iter().all(|event| event["instanceId"] == json!(HIDDEN_ID)),
            "{theirs:?}"
        );
        assert_eq!(theirs[1]["defId"], json!(HIDDEN_ID));
        assert!(
            starship_events(&s, P1)
                .iter()
                .all(|event| event["instanceId"] == json!(ship.id))
        );
        assert_eq!(
            create_invariant_monitor(s.state()).hidden(s.state()),
            Vec::<String>::new()
        );
    }

    #[test]
    fn r1852003_a_launch_names_its_pieces_after_the_starship_died_and_its_piece_went_back_to_a_library() {
        let mut s = board(
            "p1",
            json!([bolt.id, bolt.id]),
            json!([{ "def": booster.id, "lane": 1 }]),
            json!([plain.id]),
            json!([]),
        );
        let piece = id_at(&s, P1, 1);
        bolt_at(&mut s, &piece);
        let ship = ship_of(&s, P1);
        launch(&mut s, &ship.id);
        let launched_at = s.state().applied.len() - 1;
        bolt_at(&mut s, &ship.id);
        assert_eq!(s.card(&ship.id).zone.z(), ZoneName::Graveyard);
        assert!(
            s.card(&ship.id).starship.is_none(),
            "R78 takes the memory off with the card"
        );
        out_of_the_graveyard(&mut s, &piece, ZoneName::Library);
        // The log keeps NONCE_HISTORY actions (`reduce::remember_nonce`); past that only the launch names the
        // piece's definition.
        s.state_mut().applied.drain(..launched_at);
        let launched: Vec<Value> = starship_events(&s, P2)
            .into_iter()
            .filter(|event| event["type"] == json!("starshipLaunched"))
            .collect();
        assert_eq!(launched.len(), 1, "{launched:?}");
        assert_eq!(launched[0]["pieces"], json!([booster.id]));
        assert_eq!(
            create_invariant_monitor(s.state()).hidden(s.state()),
            Vec::<String>::new()
        );
    }
}

mod r1852004_the_name {
    use super::*;

    #[test]
    fn r1852004_a_tagged_name_needs_its_tag_and_is_preferred_and_the_others_suit_any_ship() {
        assert_eq!(launch_names(&[Tag::Human]), vec!["Frontier's Promise"]);
        assert_eq!(
            launch_names(&[Tag::Felinor, Tag::Human]),
            vec!["The Ninth Life", "Frontier's Promise"]
        );
        assert_eq!(launch_names(&[]), vec!["Ember of Departure", "The Silent Choir"]);
        assert_eq!(
            launch_names(&[Tag::Fruit]),
            vec!["Ember of Departure", "The Silent Choir"],
            "a tag no name has is any ship's"
        );
        // The booster is Human, so its Starship launches as Frontier's Promise.
        let mut s = built_ship(json!([]), None);
        let ship = ship_of(&s, P1);
        launch(&mut s, &ship.id);
        let name = s
            .card(&ship.id)
            .starship
            .as_ref()
            .and_then(|memory| memory.name.clone());
        assert_eq!(name.as_deref(), Some("Frontier's Promise"));
        assert!(s.last_events().iter().any(|event| matches!(
            event,
            GameEvent::StarshipLaunched { name, .. } if name == "Frontier's Promise"
        )));
    }

    #[test]
    fn r1852004_a_starship_with_no_tagged_piece_takes_a_name_for_any_ship() {
        let mut s = board(
            "p1",
            json!([quake.id]),
            json!([{ "def": gunner.id, "lane": 1 }]),
            json!([plain.id]),
            json!([]),
        );
        s.play(quake.id.as_str(), json!({}));
        let ship = ship_of(&s, P1);
        launch(&mut s, &ship.id);
        let name = s
            .card(&ship.id)
            .starship
            .as_ref()
            .and_then(|memory| memory.name.clone());
        assert!(
            matches!(name.as_deref(), Some("Ember of Departure" | "The Silent Choir")),
            "{name:?}"
        );
    }
}

/// R3038000–R3038001 (issue #3038): Starship is a tag giving Flying and Ranged through the layers; the launch
/// grants none.
mod r3038000_the_starship_tag {
    use super::*;

    fn view_kinds(s: &Scenario, viewer: PlayerId, id: &str) -> Vec<KeywordKind> {
        let view = s.view(viewer);
        let side = if viewer == P1 { &view.you } else { &view.opponent };
        ship_unit(side, id).keywords.iter().map(Keyword::kind).collect()
    }

    #[test]
    fn r3038000_starship_parses_as_written_follows_faction_and_names_no_tribe() {
        let at = |tag: Tag| Tag::ALL.iter().position(|each| *each == tag);
        assert_eq!(Tag::Starship.as_str(), "Starship");
        assert_eq!(json_as::<Tag>(json!("Starship")), Tag::Starship);
        assert_eq!(at(Tag::Starship), at(Tag::Faction).map(|at| at + 1));
        assert_eq!(at(Tag::Token), Some(Tag::ALL.len() - 1));
        assert!(!TRIBAL_TAGS.contains(&Tag::Starship));
        assert!(!POOL_TOKEN_TAGS.contains(&Tag::Starship));
    }

    #[test]
    fn r3038000_a_dormant_and_a_launched_starship_both_carry_the_tag_and_are_found() {
        let mut s = built_ship(json!([]), None);
        let ship = ship_of(&s, P1);
        assert!(
            tags_of(s.state(), s.card(&ship.id)).contains(&Tag::Starship),
            "the Dormant Starship carries the tag"
        );
        assert_eq!(
            dormant_starship_of(s.state(), P1).map(|card| card.id.clone()),
            Some(ship.id.clone())
        );
        assert!(building_a_ship(s.state(), P1));
        launch(&mut s, &ship.id);
        let launched = s.card(&ship.id).clone();
        assert!(
            tags_of(s.state(), &launched).contains(&Tag::Starship),
            "the launched Starship keeps the tag"
        );
        assert_eq!(
            launched_starship_of(s.state(), P1).map(|card| card.id.clone()),
            Some(ship.id.clone())
        );
        // Both seats' views list the tag's Flying and Ranged.
        for viewer in [P1, P2] {
            let kinds = view_kinds(&s, viewer, &ship.id);
            assert!(kinds.contains(&KeywordKind::Flying), "{viewer:?}");
            assert!(kinds.contains(&KeywordKind::Ranged), "{viewer:?}");
        }
    }

    #[test]
    fn r3038000_the_tag_alone_gives_flying_and_ranged_through_the_layers() {
        // A plain Unit prints neither; tagged, both seats' views list both.
        let mut s = board(
            "p1",
            json!([]),
            json!([{ "def": plain.id, "lane": 1 }]),
            json!([]),
            json!([]),
        );
        let unit = id_at(&s, P1, 1);
        let kinds = keywords_of(&s, &unit);
        assert!(!kinds.contains(&KeywordKind::Flying) && !kinds.contains(&KeywordKind::Ranged));
        s.card_mut(&unit).granted_tags = Some(vec![Tag::Starship]);
        let kinds = keywords_of(&s, &unit);
        assert!(kinds.contains(&KeywordKind::Flying), "{kinds:?}");
        assert!(kinds.contains(&KeywordKind::Ranged), "{kinds:?}");
        for viewer in [P1, P2] {
            let kinds = view_kinds(&s, viewer, &unit);
            assert!(kinds.contains(&KeywordKind::Flying), "{viewer:?}");
            assert!(kinds.contains(&KeywordKind::Ranged), "{viewer:?}");
        }
        // Each is listed once: the hull's printed pair folds into the tag's.
        let s = built_ship(json!([]), None);
        let ship = ship_of(&s, P1);
        let listed = s.stats(&ship.id).keywords;
        for kind in [KeywordKind::Flying, KeywordKind::Ranged] {
            assert_eq!(listed.iter().filter(|keyword| keyword.kind() == kind).count(), 1);
        }
    }

    #[test]
    fn r3038001_the_launch_grants_no_starship_keyword() {
        let mut s = built_ship(json!([]), None);
        let ship = ship_of(&s, P1);
        launch(&mut s, &ship.id);
        let kinds = keywords_of(&s, &ship.id);
        assert!(!kinds.contains(&KeywordKind::Starship));
        assert!(kinds.contains(&KeywordKind::Flying));
        assert!(kinds.contains(&KeywordKind::Ranged));
        assert!(s.card(&ship.id).granted_keywords.is_empty());
    }

    #[test]
    fn r3038000_a_starship_holding_human_and_starship_draws_frontiers_promise() {
        assert_eq!(
            launch_names(&[Tag::Human, Tag::Starship]),
            vec!["Frontier's Promise"]
        );
    }

    #[test]
    fn r3038000_a_starship_holding_starship_alone_draws_an_untagged_name() {
        assert_eq!(
            launch_names(&[Tag::Starship]),
            vec!["Ember of Departure", "The Silent Choir"]
        );
    }
}

mod r1852005_the_memory_and_building_a_ship {
    use super::*;

    #[test]
    fn r1852005_a_hull_starts_an_empty_memory_only_arriving_from_off_the_field_as_a_unit_and_keeps_one_it_holds()
     {
        let mut s = board("p1", json!([]), json!([]), json!([]), json!([]));
        let at = Zone::Field {
            player: P1,
            row: Row::Units,
            lane: 1,
        };
        let arriving = new_instance(s.state_mut(), &hull.id, P1, at);
        let started = |card: &CardInstance, from_off_field: bool, as_unit: bool| {
            let mut card = card.clone();
            start_starship_on_field(s.state(), &mut card, from_off_field, as_unit);
            card.starship
        };
        assert_eq!(started(&arriving, true, true), Some(StarshipMemory::default()));
        // R638: a move within the field starts none, nor does an arrival as anything but a Unit.
        assert_eq!(started(&arriving, false, true), None);
        assert_eq!(started(&arriving, true, false), None);
        let memory = StarshipMemory {
            pieces: vec![StarshipPieceRecord {
                def_id: booster.id.clone(),
                radiant: None,
            }],
            ..StarshipMemory::default()
        };
        let mut holding = arriving.clone();
        holding.starship = Some(memory.clone());
        assert_eq!(started(&holding, true, true), Some(memory));
    }

    #[test]
    fn r1852005_the_starship_remembers_its_pieces_and_a_card_reads_them_after_the_launch() {
        let mut s = built_ship(json!([salvage.id]), None);
        let ship = ship_of(&s, P1);
        assert!(building_a_ship(s.state(), P1));
        launch(&mut s, &ship.id);
        let enemy = id_at(&s, P2, 1);
        s.answer(json!([{ "pick": "instance", "instanceId": enemy }]));
        assert!(
            !building_a_ship(s.state(), P1),
            "a launched Starship is no ship being built"
        );
        assert_eq!(
            launched_starship_of(s.state(), P1).map(|card| card.id.clone()),
            Some(ship.id.clone())
        );
        let held_before = s.hand(P1).len();
        s.play(salvage.id.as_str(), json!({}));
        let hand: Vec<String> = s.hand(P1).into_iter().map(|card| card.def_id).collect();
        assert_eq!(hand.len(), held_before - 1 + 2);
        assert!(hand.contains(&booster.id) && hand.contains(&gunner.id));
        // Both seats read the memory and name.
        for viewer in [P1, P2] {
            let view = s.view(viewer);
            let side = if viewer == P1 { &view.you } else { &view.opponent };
            let unit = ship_unit(side, &ship.id);
            let memory = unit.starship.as_ref().expect("its memory");
            assert_eq!(memory.pieces.len(), 2, "{viewer:?}");
            assert!(memory.name.is_some(), "{viewer:?}");
        }
    }

    /// R4816000: a Transform's new card arrives (S+ #103 making S+ #157 Phantom Shipyard): its hull is
    /// Dormant, memory empty, judged by no health, so 0/0.
    #[test]
    fn r4816000_a_unit_a_transform_turns_into_a_dormant_starship_is_dormant_starts_its_memory_and_stays_at_0_0()
     {
        use crate::rules::fixtures::harness::apply_now;

        let mut s = board(
            "p1",
            json!([plain.id]),
            json!([{ "def": plain.id, "lane": 1 }]),
            json!([plain.id]),
            json!([]),
        );
        let old = id_at(&s, P1, 1);
        apply_now(
            s.state_mut(),
            jackioh_engine::effects::transform(json_as(json!({ "instanceId": old, "defId": hull.id }))),
        );
        let id = id_at(&s, P1, 1);
        assert_ne!(id, old, "a new card stands in the lane");
        let card = s.card(&id).clone();
        assert_eq!(card.def_id, hull.id);
        assert!(card.slumber.is_some(), "its printed Dormant starts");
        assert!(card.starship.is_some(), "its hull's memory starts");
        assert!(piece_defs(&card).is_empty(), "with no piece in it");
        assert_eq!(ship_of(&s, P1).id, id, "it is p1's Dormant Starship");
    }
}

mod r1852006_the_launch_price {
    use super::*;

    #[test]
    fn r1852006_your_starship_launch_costs_0_prices_the_next_launch_and_is_spent_by_it() {
        let mut s = built_ship(json!([liftoff.id, booster.id, bolt.id]), None);
        let ship = ship_of(&s, P1);
        s.play(liftoff.id.as_str(), json!({}));
        assert_eq!(launch_cost(s.state(), P1), 0);
        let view = s.view(P1);
        assert!(
            view.you
                .modifiers
                .iter()
                .any(|badge| badge.label == "Your Starship launch costs (0)")
        );
        let unit = ship_unit(&view.you, &ship.id);
        assert_eq!(
            unit.activations.as_ref().expect("the launch")[0].label,
            "Launch (0)"
        );
        let mana = s.state().players.p1.mana.current;
        launch(&mut s, &ship.id);
        assert_eq!(s.state().players.p1.mana.current, mana, "the launch cost nothing");
        assert_eq!(
            launch_cost(s.state(), P1),
            STARSHIP_LAUNCH_COST,
            "and spent the price"
        );
        assert!(
            !s.state()
                .players
                .p1
                .mods
                .iter()
                .any(|modifier| matches!(modifier.kind, ModifierKind::StarshipLaunchCost { .. }))
        );
    }

    #[test]
    fn r1852006_a_launch_by_an_effect_spends_no_price() {
        let mut s = built_ship(json!([liftoff.id, ignition.id]), None);
        s.play(liftoff.id.as_str(), json!({}));
        s.play(ignition.id.as_str(), json!({}));
        assert_eq!(launch_cost(s.state(), P1), 0, "still held for the next launch");
    }
}

mod r1852007_a_stack_card_onto_the_dormant_starship {
    use super::*;

    #[test]
    fn r1852007_a_stack_card_played_onto_a_dormant_starship_is_exiled_before_it_resolves() {
        // A full backrow puts the Starship mid unit row (R2249000), where a Stack card lands.
        let mut s = board_with_backrow(
            "p1",
            json!([bolt.id, lander.id]),
            json!([{ "def": booster.id, "lane": 1 }]),
            full_backrow(),
            json!([plain.id]),
            json!([]),
        );
        let lane = STARSHIP_LANE_ORDER[0];
        let piece = id_at(&s, P1, 1);
        bolt_at(&mut s, &piece);
        let ship = ship_of(&s, P1);
        let health = health_of(&s, P2);
        assert_eq!(id_at(&s, P1, lane), ship.id);
        s.play(lander.id.as_str(), json!({ "zone": lane }));
        assert!(
            s.last_events()
                .iter()
                .any(|event| event.event_type() == GameEventType::CardPlayed)
        );
        assert!(
            s.last_events()
                .iter()
                .any(|event| event.event_type() == GameEventType::Exiled)
        );
        let lander_card = s
            .pile(P1, "exile")
            .into_iter()
            .find(|card| card.def_id == lander.id)
            .expect("the lander is in exile");
        assert_eq!(lander_card.zone.z(), ZoneName::Exile);
        assert_eq!(health_of(&s, P2), health, "its Cry never resolved");
        assert_eq!(id_at(&s, P1, lane), ship.id);
        assert!(is_dormant_starship(s.card(&ship.id)));
    }
}

/// R1857001: the Dormant Starship is a card, not a token (R1852000), yet in no pool or deck, as R674 keeps
/// Glitch out: only a Piece's death summons it, though a pool naming its id reaches it. On this file's hull,
/// a Core card under the engine's id.
mod r1857001_the_dormant_starship_is_in_no_pool_and_no_deck {
    use super::*;

    fn pool(args: Value) -> Vec<String> {
        query(&json_as(args)).iter().map(|def| def.id.clone()).collect()
    }

    #[test]
    fn r1857001_the_dormant_starship_is_in_no_pool_and_no_deck() {
        register_starship_fixtures();
        assert_eq!(hull.id, DORMANT_STARSHIP_DEF_ID);
        assert!(!hull.is_token(), "it is no token (R1852000)");
        for args in [
            json!({}),
            json!({ "type": "Unit" }),
            json!({ "set": "Core", "type": "Unit" }),
            json!({ "cost": 3 }),
            json!({ "withTokens": true }),
            json!({ "everySet": true }),
            json!({ "excludeDefId": booster.id }),
        ] {
            assert!(!pool(args.clone()).contains(&hull.id), "{args}");
        }
        assert!(pool(json!({ "type": "Unit" })).contains(&booster.id));
        assert_eq!(pool(json!({ "defId": [hull.id] })), vec![hull.id.clone()]);
        assert!(made_by_a_rule(&hull));
        assert!(!made_by_a_rule(&booster));
        assert!(!deckable(&hull));
        assert!(deckable(&booster));
    }
}

mod r2249000_a_dormant_starship_arrives_in_the_middle_of_the_backrow {
    use super::*;

    /// p1's Dormant Starship's zone, and whether it tops a pile.
    fn ship_zone(s: &Scenario) -> (Row, i32) {
        let ship = ship_of(s, P1);
        match ship.zone {
            Zone::Field { row, lane, .. } => (row, lane),
            other => panic!("the Starship is not on the field: {other:?}"),
        }
    }

    /// p1's booster in unit lane 1, `units` plain Units and `backrow` countdown Traps; the bolted booster
    /// summons a Starship.
    fn summoned_with(units: &[i32], backrow: &[i32]) -> Scenario {
        let mut field = vec![json!({ "def": booster.id, "lane": 1 })];
        field.extend(units.iter().map(|lane| json!({ "def": plain.id, "lane": lane })));
        let traps: Vec<Value> = backrow
            .iter()
            .map(|lane| json!({ "def": countdown.id, "lane": lane }))
            .collect();
        register_starship_fixtures();
        let library = json!([plain.id, plain.id, plain.id, plain.id, plain.id, plain.id]);
        let mut s = scenario(json!({
            "seed": "r2249000",
            "active": "p1",
            "p1": { "hand": [bolt.id], "field": field, "backrow": traps, "library": library },
            "p2": { "hand": [plain.id], "library": library },
        }));
        let piece = id_at(&s, P1, 1);
        bolt_at(&mut s, &piece);
        s
    }

    #[test]
    fn r2249000_it_stands_in_backrow_lane_3_first_then_2_4_1_5() {
        let s = summoned_with(&[], &[]);
        assert_eq!(ship_zone(&s), (Row::Backrow, 3));
        assert_eq!(STARSHIP_LANE_ORDER, [3, 2, 4, 1, 5]);
        for (taken, expected) in [
            (vec![3], 2),
            (vec![3, 2], 4),
            (vec![3, 2, 4], 1),
            (vec![3, 2, 4, 1], 5),
        ] {
            let s = summoned_with(&[], &taken);
            assert_eq!(ship_zone(&s), (Row::Backrow, expected), "{taken:?} taken");
        }
    }

    #[test]
    fn r2249000_r1081000_standing_in_the_backrow_it_is_its_owners_dormant_starship_and_launches() {
        let mut s = summoned_with(&[], &[]);
        let ship = ship_of(&s, P1);
        assert!(stands_in_backrow(s.state(), &ship));
        assert!(building_a_ship(s.state(), P1));
        assert_eq!(piece_defs(&ship), vec![booster.id.clone()]);
        // Both seats see it, in that backrow zone, with its pieces.
        for viewer in [P1, P2] {
            let view = s.view(viewer);
            let side = if viewer == P1 { &view.you } else { &view.opponent };
            let unit = side.backrow[2]
                .as_ref()
                .and_then(|card| match card {
                    BackrowView::Public(card) => card.unit.clone(),
                    _ => None,
                })
                .expect("backrow lane 3 shows the Starship");
            assert_eq!(unit.starship.expect("its memory").pieces.len(), 1, "{viewer:?}");
        }
        assert!(offers_launch(&s, P1, &ship.id));
        launch(&mut s, &ship.id);
        assert!(is_launched_starship(s.card(&ship.id)));
        assert!(
            active_units_of(s.state(), P1)
                .iter()
                .any(|unit| unit.id == ship.id),
            "launched, it is a Unit for every rule"
        );
    }

    #[test]
    fn r2249000_with_the_backrow_full_it_takes_the_unit_row_middle_first_and_with_both_full_tops_lane_3() {
        let backrow = [1, 2, 3, 4, 5];
        let s = summoned_with(&[], &backrow);
        assert_eq!(ship_zone(&s), (Row::Units, 3));
        let s = summoned_with(&[3], &backrow);
        assert_eq!(ship_zone(&s), (Row::Units, 2));
        let s = summoned_with(&[2, 3, 4, 5], &backrow);
        assert_eq!(ship_zone(&s), (Row::Units, 1));
    }
}

mod r6300000_a_dormant_starship_never_enters_the_black_holes_lane {
    use super::*;
    use jackioh_engine::geometry::BlackHole;

    /// p1's turn 9 under a Black Hole in lane 3: plains in unit lanes 1, 2 and 4, the Reborn piece phoenix in 5,
    /// countdown Traps in `backrow`, lane 3 empty in both rows and lane 2's backrow zone Locked; phoenix is
    /// bolted and is back before it fuses (R1852000), so no zone outside the hole's lane is open.
    fn hull_under_the_hole(backrow: &[i32]) -> Scenario {
        let traps: Vec<Value> = backrow
            .iter()
            .map(|lane| json!({ "def": countdown.id, "lane": lane }))
            .collect();
        let mut s = board_with_backrow(
            "p1",
            json!([bolt.id]),
            json!([
                { "def": plain.id, "lane": 1 },
                { "def": plain.id, "lane": 2 },
                { "def": plain.id, "lane": 4 },
                { "def": phoenix.id, "lane": 5 },
            ]),
            json!(traps),
            json!([plain.id]),
            json!([]),
        );
        s.state_mut().black_hole = Some(BlackHole::new(BLACK_HOLE_LANE, None));
        lock_zone(
            s.state_mut(),
            ZoneSlot {
                player: P1,
                row: Row::Backrow,
                lane: 2,
            },
        );
        let phoenix_id = id_at(&s, P1, 5);
        bolt_at(&mut s, &phoenix_id);
        assert_eq!(id_at(&s, P1, 5), phoenix_id, "Reborn refilled lane 5");
        s
    }

    /// The card's zone, on the field.
    fn zone_of(s: &Scenario, id: &str) -> (Row, i32) {
        match s.card(id).zone.clone() {
            Zone::Field { row, lane, .. } => (row, lane),
            other => panic!("{id} is not on the field: {other:?}"),
        }
    }

    /// Nothing of p1's stands in the hole's lane, in either row.
    fn hole_lane_empty(s: &Scenario) {
        assert!(s.unit(P1, BLACK_HOLE_LANE).is_none(), "unit lane 3 is empty");
        assert!(
            s.backrow(P1, BLACK_HOLE_LANE).is_none(),
            "backrow lane 3 is empty"
        );
    }

    /// Launches p1's hull and asserts it is a launched Starship, still in `zone` after the state check.
    fn launched_and_kept(s: &mut Scenario, id: &str, zone: (Row, i32)) {
        launch(s, id);
        assert!(s.state().black_hole.is_some(), "the hole still stands");
        assert!(is_launched_starship(s.card(id)), "the hull launched");
        assert_eq!(zone_of(s, id), zone, "the hole did not swallow it");
        hole_lane_empty(s);
    }

    #[test]
    fn r6300000_with_only_a_locked_zone_left_outside_the_black_holes_lane_the_hull_takes_it_and_survives_its_launch()
     {
        let mut s = hull_under_the_hole(&[1, 4, 5]);
        let ship = ship_of(&s, P1);
        assert_eq!(zone_of(&s, &ship.id), (Row::Backrow, 2));
        assert!(is_locked(
            s.state(),
            ZoneSlot {
                player: P1,
                row: Row::Backrow,
                lane: 2,
            }
        ));
        assert_eq!(piece_defs(&ship), vec![phoenix.id.clone()]);
        hole_lane_empty(&s);
        launched_and_kept(&mut s, &ship.id, (Row::Backrow, 2));
    }

    #[test]
    fn r6300000_with_every_zone_outside_the_black_holes_lane_taken_the_hull_stacks_on_lane_2_and_survives_its_launch()
     {
        let mut s = hull_under_the_hole(&[1, 2, 4, 5]);
        let beneath = s
            .state()
            .players
            .p1
            .units
            .iter()
            .flatten()
            .flatten()
            .find(|card| card.def_id == plain.id && matches!(card.zone, Zone::Field { lane: 2, .. }))
            .map(|card| card.id.clone())
            .expect("lane 2's plain");
        let ship = ship_of(&s, P1);
        assert_eq!(zone_of(&s, &ship.id), (Row::Units, 2));
        assert_eq!(id_at(&s, P1, 2), ship.id, "the Starship tops lane 2");
        let slot = ZoneSlot {
            player: P1,
            row: Row::Units,
            lane: 2,
        };
        let pile = pile_at(s.state(), slot).expect("lane 2's pile").clone();
        assert_eq!(pile.len(), 2);
        assert_eq!(pile[1].id, beneath, "the plain lies beneath the Starship");
        hole_lane_empty(&s);
        launched_and_kept(&mut s, &ship.id, (Row::Units, 2));
    }
}
