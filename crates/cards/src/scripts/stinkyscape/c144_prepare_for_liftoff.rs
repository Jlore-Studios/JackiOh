//! S #144 Prepare For Liftoff (SPEC §8.10 row 144; R1, R17, R64, R1838000, R1852000, R1852002,
//! R1852006, R1859012, R7373000, R767000).
//! Tradable (R1838000) and Flashback (§6.1) are catalog keywords. Set face-down, it reveals (R17) when a
//! piece of its controller's dies whose copy fuses into their Dormant Starship (R1852000, R1852002), one
//! that died on their side into their graveyard, a stolen one included (R1859012, R2618000). Then
//! `starship_launch_costs { cost: 0 }` (R1852006). Radiant first summons that piece out of the graveyard
//! into the leftmost open unit zone (R64), no Cry (R1), its copy staying fused. A card made to fuse, with no
//! death behind it, reveals nothing (R7373000); `history.rs` keeps the script that it revealed.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-144";

/// R1852006's "(0)": the next launch's price.
const LAUNCH_COST: i32 = 0;

/// The piece whose death fuses its copy into the controller's Starship, by id (R1859012); `made_too` takes
/// a card made to fuse as well, as before #7373 (R7373000).
fn fused_piece(ctx: &EffectContext<'_>, event: &GameEvent, made_too: bool) -> Option<String> {
    match event {
        GameEvent::StarshipFused { player, piece_id, fresh, .. } if *player == ctx.controller => {
            (made_too || fresh.is_none()).then(|| piece_id.clone())
        }
        _ => None,
    }
}

pub(crate) fn liftoff(radiant: bool, made_too: bool) -> Script {
    let reveal = TriggerDef::new("prepare-for-liftoff", &[GameEventType::StarshipFused], move |ctx, event| {
        let Some(piece) = fused_piece(ctx, event, made_too) else {
            return vec![];
        };
        let mut effects = Vec::new();
        let in_graveyard = find_instance(&*ctx.state, &piece)
            .is_some_and(|card| card.zone.z() == ZoneName::Graveyard && card.owner == ctx.controller);
        if radiant && in_graveyard {
            effects.push(summon(json_as(json!({
                "instance": { "of": "instance", "instanceId": piece },
            }))));
        }
        effects.push(starship_launch_costs(StarshipLaunchCostArgs { cost: param_or(&*ctx, "setCost", LAUNCH_COST) }));
        effects
    })
    .with_when(move |ctx, event| fused_piece(ctx, event, made_too).is_some());
    Script {
        triggers: vec![reveal],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: liftoff(false, false),
        radiant: liftoff(true, false),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use jackioh_engine::prelude::{STARSHIP_LAUNCH_COST, dormant_starship_of, launch_cost, starship_pieces_of};
    use crate::testing::*;
    use jackioh_engine::{is_tradable, trades_left};

    const FEELINGS: &str = "classic-032"; // Felinor Feelings: steals an enemy Unit
    const COMMANDER: &str = "stinkyscape-137"; // Starfleet Commander: launches the Starship
    const SHIPYARD: &str = "stinkyscapeplus-157"; // Phantom Shipyard: fuses a fresh piece at each turn start

    /// p1's Prepare For Liftoff set in backrow lane 1, an AP Rounds of p1's in lane 2 and of p2's in lane 1.
    fn setup(seed: &str, radiant: bool) -> Scenario {
        board(seed, radiant, "p1", json!({}), json!({}))
    }

    fn board(seed: &str, radiant: bool, active: &str, p1: Value, p2: Value) -> Scenario {
        let mut s = crate::scenario(json!({
            "seed": seed,
            "active": active,
            "p1": crate::merged(json!({
                "hand": [HIT_JOB, HIT_JOB],
                "field": [{ "def": AP_ROUNDS, "lane": 2 }],
                "backrow": [{ "def": ID, "lane": 1, "faceUp": false, "radiant": radiant }],
                "mana": 10,
                "library": crate::filler(4),
            }), p1),
            "p2": crate::merged(json!({
                "hand": crate::filler(1),
                "field": [{ "def": AP_ROUNDS, "lane": 1 }],
                "mana": 10,
                "library": crate::filler(4),
            }), p2),
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s
    }

    /// `player` steals the enemy Unit in `lane` with Felinor Feelings: the stolen card's id.
    fn steal(s: &mut Scenario, player: PlayerId, lane: i32) -> String {
        let id = s.unit_at(opponent_of(player), lane).id;
        s.play(FEELINGS, json!({ "targets": pick::id(&id) }));
        assert_eq!(s.card(id.as_str()).controller, player, "stolen");
        id
    }

    fn set_from_graveyard(s: &mut Scenario) {
        let trap = s.card(ID).id.clone();
        s.act(
            ActionBody::Play {
                instance_id: trap,
                zone: Some(ZoneChoice {
                    row: Row::Backrow,
                    lane: 1,
                    player: None,
                    place: None,
                }),
                x: None,
                embiggen: None,
                equip: None,
                tributes: None,
                targets: None,
                modes: None,
                plague: None,
                face_down: None,
            },
            P1,
            "set Prepare For Liftoff from the graveyard",
        );
    }

    fn hit(s: &mut Scenario, player: PlayerId, lane: i32) -> String {
        let id = s.unit_at(player, lane).id;
        s.play(HIT_JOB, json!({ "targets": pick::id(&id) }));
        id
    }

    fn trap_fired(s: &Scenario) -> bool {
        s.last_events()
            .iter()
            .any(|event| event.event_type() == GameEventType::TrapFired)
    }

    #[test]
    fn r1859012_its_controllers_piece_dying_into_their_starship_makes_their_next_launch_free() {
        let mut s = setup("r1859012-base", false);
        assert_eq!(launch_cost(s.state(), P1), STARSHIP_LAUNCH_COST);
        let piece = hit(&mut s, P1, 2);
        assert!(trap_fired(&s));
        s.expect_in_zone(ID, "graveyard");
        assert_eq!(launch_cost(s.state(), P1), 0);
        s.expect_in_zone(piece.as_str(), "graveyard");
        let ship = dormant_starship_of(s.state(), P1).expect("p1's Starship").id.clone();
        s.state_mut().players.p1.mana.current = 0;
        launch_starship(&mut s, &ship);
        assert!(s.card(ship.as_str()).starship.as_ref().is_some_and(|memory| memory.launched.is_some()));
        assert_eq!(launch_cost(s.state(), P1), STARSHIP_LAUNCH_COST, "the launch spent it");
    }

    #[test]
    fn r1859012_an_enemy_piece_dying_leaves_it_set() {
        let mut s = setup("r1859012-enemy", false);
        hit(&mut s, P2, 1);
        assert!(dormant_starship_of(s.state(), P2).is_some(), "p2's piece fused into p2's Starship");
        assert!(!trap_fired(&s));
        let trap = s.card(ID);
        assert!(matches!(trap.zone, Zone::Field { row: Row::Backrow, .. }) && trap.face_up != Some(true));
        assert_eq!(launch_cost(s.state(), P1), STARSHIP_LAUNCH_COST);
    }

    #[test]
    fn r1859012_radiant_the_piece_comes_back_from_the_graveyard_its_copy_staying_fused() {
        let mut s = setup("r1859012-radiant", true);
        let piece = hit(&mut s, P1, 2);
        assert!(trap_fired(&s));
        let back = s.card(piece.as_str()).clone();
        assert!(matches!(back.zone, Zone::Field { player: P1, row: Row::Units, .. }), "{:?}", back.zone);
        let ship = dormant_starship_of(s.state(), P1).expect("p1's Starship");
        assert_eq!(starship_pieces_of(ship).len(), 1);
        assert_eq!(launch_cost(s.state(), P1), 0);
        let Zone::Field { lane, .. } = back.zone else {
            panic!("the piece is on the field");
        };
        hit(&mut s, P1, lane);
        let ship = dormant_starship_of(s.state(), P1).expect("p1's Starship");
        assert_eq!(starship_pieces_of(ship).len(), 2);
    }

    #[test]
    fn r1859012_r2618000_a_piece_it_owns_dying_under_the_enemy_leaves_it_set() {
        // p2 steals p1's AP Rounds and destroys it: it dies into p2's graveyard as p2's own card (R2618000)
        // and its copy fuses into p2's Starship (R1852002), so it is not one of p1's pieces.
        let mut s = board(
            "r1859012-stolen-own",
            false,
            "p2",
            json!({ "hand": [] }),
            json!({ "hand": [FEELINGS, HIT_JOB], "field": [{ "def": AP_ROUNDS, "lane": 2 }] }),
        );
        let piece = steal(&mut s, P2, 2);
        s.play(HIT_JOB, json!({ "targets": pick::id(&piece) }));
        assert_eq!(s.card(piece.as_str()).zone, Zone::Graveyard { player: P2 });
        assert!(dormant_starship_of(s.state(), P2).is_some(), "the copy fused into p2's Starship");
        assert!(dormant_starship_of(s.state(), P1).is_none());
        assert!(!trap_fired(&s));
        let trap = s.card(ID);
        assert!(matches!(trap.zone, Zone::Field { row: Row::Backrow, .. }) && trap.face_up != Some(true));
        assert_eq!(launch_cost(s.state(), P1), STARSHIP_LAUNCH_COST);
    }

    #[test]
    fn r1859012_r2618000_an_enemy_piece_dying_under_its_controller_fuses_into_its_starship_and_reveals_it() {
        // p1 steals p2's AP Rounds and destroys it: it dies into p1's graveyard as p1's own card (R2618000),
        // and its copy fuses into p1's Starship, so it is one of p1's pieces.
        let mut s = board(
            "r1859012-stolen-enemy",
            false,
            "p1",
            json!({ "hand": [FEELINGS, HIT_JOB] }),
            json!({ "field": [{ "def": AP_ROUNDS, "lane": 2 }] }),
        );
        let piece = steal(&mut s, P1, 2);
        s.play(HIT_JOB, json!({ "targets": pick::id(&piece) }));
        assert_eq!(s.card(piece.as_str()).zone, Zone::Graveyard { player: P1 });
        assert!(dormant_starship_of(s.state(), P1).is_some(), "the copy fused into p1's Starship");
        assert!(dormant_starship_of(s.state(), P2).is_none());
        assert!(trap_fired(&s));
        s.expect_in_zone(ID, "graveyard");
        assert_eq!(launch_cost(s.state(), P1), 0);
    }

    #[test]
    fn r1859012_a_launch_by_an_effect_leaves_the_free_launch_held() {
        let mut s = board(
            "r1859012-effect-launch",
            false,
            "p1",
            json!({ "hand": [HIT_JOB, COMMANDER] }),
            json!({}),
        );
        hit(&mut s, P1, 2);
        assert_eq!(launch_cost(s.state(), P1), 0);
        let ship = dormant_starship_of(s.state(), P1).expect("p1's Starship").id.clone();
        // Starfleet Commander's Cry awakens the Starship, a launch that spends no price (R1852006).
        s.play(COMMANDER, json!({ "zone": 4 }));
        assert!(s.card(ship.as_str()).starship.as_ref().is_some_and(|memory| memory.launched.is_some()));
        assert_eq!(launch_cost(s.state(), P1), 0, "still held for the next launch by the Activate");
    }

    /// p1's Phantom Shipyard in unit lane 3, then p1's next turn start, where it fuses a fresh piece.
    fn yard_fused(seed: &str) -> Scenario {
        let mut s = board(seed, false, "p1", json!({ "hand": [SHIPYARD] }), json!({}));
        s.play(SHIPYARD, json!({ "zone": 3 }));
        let yard = s.unit_at(P1, 3).id;
        s.end_turn();
        s.end_turn();
        assert_eq!(starship_pieces_of(s.card(yard.as_str())).len(), 1, "the yard fused a fresh piece");
        s
    }

    #[test]
    fn r7373000_r1859012_a_fresh_piece_fused_by_phantom_shipyard_leaves_it_set() {
        let s = yard_fused("r7373000-yard");
        let trap = s.card(ID);
        assert!(matches!(trap.zone, Zone::Field { row: Row::Backrow, .. }) && trap.face_up != Some(true));
        assert_eq!(launch_cost(s.state(), P1), STARSHIP_LAUNCH_COST);
    }

    #[test]
    fn r7373000_r767000_the_kept_script_reveals_on_a_fresh_piece_too() {
        crate::under_kept(ID, crate::history::prepare_for_liftoff_before_7373(), || {
            let mut s = yard_fused("r7373000-kept");
            s.expect_in_zone(ID, "graveyard");
            assert_eq!(launch_cost(s.state(), P1), 0);
        });
    }

    #[test]
    fn both_faces_trade_from_the_hand_for_a_draw_once_a_turn() {
        for radiant in [false, true] {
            let mut s = board(
                "r1838000-liftoff-trade",
                radiant,
                "p1",
                json!({ "hand": [card_spec(ID, radiant)], "backrow": [] }),
                json!({}),
            );
            let trap = s.card(ID).clone();
            assert!(is_tradable(s.state(), &trap), "radiant {radiant}: the face prints Tradable");
            let (hand, deck) = (s.hand("p1").len(), s.pile("p1", "library").len());
            s.trade(&trap.id);
            s.expect_events(json!(["traded", "shuffledIn", "drawn"]));
            assert_eq!(s.hand("p1").len(), hand);
            assert_eq!(s.pile("p1", "library").len(), deck);
            assert_eq!(trades_left(s.state(), P1), 0, "the turn's one Trade is made");
        }
    }

    #[test]
    fn flashback_sets_it_again_once_from_the_graveyard_where_it_reveals_again() {
        let mut s = board(
            "liftoff-flashback",
            false,
            "p1",
            json!({ "field": [{ "def": AP_ROUNDS, "lane": 2 }, { "def": AP_ROUNDS, "lane": 3 }] }),
            json!({}),
        );
        hit(&mut s, P1, 2);
        assert!(trap_fired(&s));
        s.expect_in_zone(ID, "graveyard");
        assert!(s.can_play(ID), "Flashback offers it from the graveyard");

        set_from_graveyard(&mut s);
        let trap = s.card(ID).clone();
        assert!(matches!(trap.zone, Zone::Field { player: P1, row: Row::Backrow, lane: 1 }), "{:?}", trap.zone);
        assert!(trap.face_up != Some(true), "set face-down");
        assert_eq!(trap.flashback_spent, Some(true));

        hit(&mut s, P1, 3);
        assert!(trap_fired(&s));
        s.expect_in_zone(ID, "graveyard");
        assert!(!s.can_play(ID), "not again");
    }
}
