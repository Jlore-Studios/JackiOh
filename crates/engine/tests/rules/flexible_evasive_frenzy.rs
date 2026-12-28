//! Flexible, Evasive and Frenzy (#3543, R3543000–R3543003), on `fixtures/flexible_evasive_frenzy.rs`:
//! Flexible plays into either row, a normal Unit in the backrow, and Flying implies it; a Flexible Field
//! Spell lies on a unit zone, no Unit (R10014000, over R3828000 and R3543001); Evasive bars every attack and implies Can't Defend;
//! Frenzy's kill frees one more attack.

use jackioh_engine::effects::TuneDirection;
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

use super::fixtures::flexible_evasive_frenzy::*;
use super::fixtures::harness::{events_of_type, live, live_mut, run_effect, run_on_sink as run, tune};

/// p1's main phase, `p1` and `p2` as given, plain draws; no turn ends by itself, so each test ends its own.
fn board(seed: &str, p1: Value, p2: Value) -> Scenario {
    register_fef_fixtures();
    let mut p1 = p1;
    let mut p2 = p2;
    for side in [&mut p1, &mut p2] {
        if side.get("library").is_none() {
            side["library"] = json!([GRUNT, GRUNT, GRUNT, GRUNT]);
        }
    }
    let mut s = scenario(json!({ "seed": seed, "active": "p1", "p1": p1, "p2": p2 }));
    for player in [P1, P2] {
        s.state_mut().players[player].auto_end_turn = Some(false);
    }
    s
}

/// Every zone a play of `id` is offered, as (row, lane).
fn play_zones(s: &Scenario, id: &str) -> Vec<ZoneChoice> {
    plays_in(s.state(), P1, id)
        .into_iter()
        .filter_map(|action| match action {
            ActionBody::Play { zone, .. } => zone,
            _ => None,
        })
        .collect()
}

fn offers(s: &Scenario, player: PlayerId, attacker: &str, target_id: &str) -> bool {
    legal_actions(s.state(), player).iter().any(|action| {
        matches!(
            action,
            ActionBody::Attack { attacker_id, target_id: offered }
                if attacker_id == attacker && offered == target_id
        )
    })
}

/// Declare `attacker`'s attack on the unit `target`; the refusal's text, or `None`.
fn declare(state: &mut GameState, attacker: &str, target: &str) -> Option<String> {
    let attacker = live(state, attacker);
    let target = AttackTarget::Unit {
        instance: live(state, target),
    };
    run(state, |sink| {
        declare_attack(sink, &attacker, &target)
            .err()
            .map(|error| error.message)
    })
    .0
}

/// `force_attack` on the unit `target`, both read live.
fn force(state: &mut GameState, attacker: &str, target: &str) -> Vec<GameEvent> {
    let attacker = live(state, attacker);
    let target = AttackTarget::Unit {
        instance: live(state, target),
    };
    run(state, |sink| force_attack(sink, &attacker, &target)).1
}

/// The card's keyword kinds, tuning included.
fn kinds_of(s: &Scenario, id: &str) -> Vec<KeywordKind> {
    card_keywords(s.state(), s.card(id))
        .iter()
        .map(Keyword::kind)
        .collect()
}

fn damage_on(state: &GameState, id: &str) -> i32 {
    find_instance(state, id).map_or(0, |card| card.damage)
}

fn field_unit(def: &str, lane: i32) -> Value {
    json!({ "def": def, "lane": lane })
}

fn backrow_unit(def: &str, lane: i32) -> Value {
    json!({ "def": def, "lane": lane, "row": "backrow" })
}

mod r3543000_flexible {
    use super::*;

    #[test]
    fn r3543000_a_flexible_unit_is_offered_both_rows_and_plays_into_the_backrow() {
        let mut s = board("r3543000-offered", json!({ "hand": [FLEXER] }), json!({}));
        let id = s.card(FLEXER).id.clone();
        let zones = play_zones(&s, &id);
        for lane in 1..=5 {
            assert!(
                zones.contains(&ZoneChoice {
                    row: Row::Units,
                    lane,
                    player: None,
                }),
                "unit lane {lane} offered"
            );
            assert!(
                zones.contains(&ZoneChoice {
                    row: Row::Backrow,
                    lane,
                    player: None,
                }),
                "backrow lane {lane} offered"
            );
        }
        s.play(FLEXER, json!({ "zone": 2, "row": "backrow" }));
        let stood = s.card(id.as_str()).clone();
        assert!(
            matches!(
                stood.zone,
                Zone::Field {
                    row: Row::Backrow,
                    lane: 2,
                    ..
                }
            ),
            "the flexer stands in backrow lane 2"
        );
        let view = s.view(P1);
        let entry = view.you.backrow[1].as_ref().expect("a backrow entry in lane 2");
        let BackrowView::Public(entry) = entry else {
            panic!("the backrow flexer is public");
        };
        let unit = entry.unit.as_ref().expect("the entry carries its unit");
        assert_eq!(unit.instance_id, id);
    }

    #[test]
    fn r3543000_a_flexible_unit_in_the_backrow_attacks_is_attacked_and_defends() {
        let mut s = board(
            "r3543000-fights",
            json!({ "field": [backrow_unit(FLEXER, 2)] }),
            json!({ "field": [field_unit(FRAIL, 1), field_unit(FRAIL, 2)] }),
        );
        let flexer = s
            .backrow(P1, 2)
            .map(|unit| unit.id)
            .expect("no flexer in backrow lane 2");
        // The 3/4 kills the 1/1 and lives with 1 damage.
        let prey = s.unit(P2, 1).expect("no prey in lane 1").id;
        s.attack(flexer.as_str(), prey.as_str());
        assert!(s.unit(P2, 1).is_none(), "the frail died");
        assert_eq!(damage_on(s.state(), &flexer), 1);
        s.end_turn();
        s.end_turn();
        s.attack(flexer.as_str(), "hero");
        s.expect_health(P2, HERO_HEALTH - 3);
        // A grunt with no Flying may attack it there.
        s.end_turn();
        let hunter = s.unit(P2, 2).expect("no hunter in lane 2").id;
        assert!(
            offers(&s, P2, &hunter, &flexer),
            "a plain Unit may attack the backrow flexer"
        );
        s.attack(hunter.as_str(), flexer.as_str());
        assert_eq!(damage_on(s.state(), &flexer), 2);
        // It switches to Defense like a normal Unit.
        s.end_turn();
        s.switch_position(flexer.as_str());
        assert_eq!(
            s.card(flexer.as_str()).position,
            Some(Position::Def),
            "it defends"
        );
    }

    #[test]
    fn r3543000_a_summon_into_a_full_unit_row_stands_it_in_the_backrow() {
        let mut s = board(
            "r3543000-summon",
            json!({
                "field": [
                    field_unit(GRUNT, 1),
                    field_unit(GRUNT, 2),
                    field_unit(GRUNT, 3),
                    field_unit(GRUNT, 4),
                    field_unit(GRUNT, 5),
                ]
            }),
            json!({}),
        );
        let events = run_effect(
            s.state_mut(),
            effects::summon(json_as(json!({ "defId": FLEXER }))),
            P1,
        );
        let placed: Vec<(Row, i32)> = collect_events!(
            events,
            GameEvent::Summoned { row, lane, .. } => (*row, *lane),
        );
        assert_eq!(placed, vec![(Row::Backrow, 1)]);
        let flexer = s.backrow(P1, 1).expect("no card in backrow lane 1");
        assert_eq!(flexer.def_id, FLEXER);
        assert!(
            active_units_of(s.state(), P1)
                .iter()
                .any(|unit| unit.id == flexer.id),
            "a Unit for every rule"
        );
    }

    #[test]
    fn r3543000_flying_has_flexible_innately_and_shows_flying_alone() {
        let mut s = board(
            "r3543000-innate",
            json!({ "hand": [FLYER] }),
            json!({ "field": [field_unit(GRUNT, 1)] }),
        );
        let id = s.card(FLYER).id.clone();
        let zones = play_zones(&s, &id);
        for lane in 1..=5 {
            assert!(
                zones.contains(&ZoneChoice {
                    row: Row::Units,
                    lane,
                    player: None,
                }),
                "unit lane {lane} offered"
            );
            assert!(
                zones.contains(&ZoneChoice {
                    row: Row::Backrow,
                    lane,
                    player: None,
                }),
                "backrow lane {lane} offered"
            );
        }
        assert!(
            jackioh_engine::layers::is_flexible(s.state(), s.card(id.as_str())),
            "a Flying Unit is Flexible"
        );
        assert!(
            !jackioh_engine::layers::unit_has(s.state(), s.card(id.as_str()), KeywordKind::Flexible),
            "but Flexible is never added to its keywords"
        );
        s.play(FLYER, json!({ "zone": 1, "row": "backrow" }));
        let view = s.view(P1);
        let entry = view.you.backrow[0].as_ref().expect("a backrow entry in lane 1");
        let BackrowView::Public(entry) = entry else {
            panic!("the backrow flyer is public");
        };
        let kinds: Vec<KeywordKind> = entry
            .unit
            .as_ref()
            .expect("the entry carries its unit")
            .keywords
            .iter()
            .map(Keyword::kind)
            .collect();
        assert!(kinds.contains(&KeywordKind::Flying), "{kinds:?}");
        assert!(!kinds.contains(&KeywordKind::Flexible), "{kinds:?}");
        // A grunt still may not attack it there.
        let hunter = s.unit(P2, 1).expect("no hunter in lane 1").id;
        let refused = declare(s.state_mut(), &hunter, &id);
        assert!(
            refused.is_some_and(|refusal| refusal.contains("Flying or Ranged")),
            "a plain Unit cannot attack it"
        );
    }

    #[test]
    fn r3543000_a_nerf_may_take_a_printed_flexible_off() {
        let mut lost = false;
        for n in 0..200 {
            let mut s = board(
                &format!("r3543000-nerf-{n}"),
                json!({ "hand": [FLEXER] }),
                json!({}),
            );
            let id = s.card(FLEXER).id.clone();
            tune(&mut s, &id, TuneDirection::Degrade);
            if kinds_of(&s, &id).contains(&KeywordKind::Flexible) {
                continue;
            }
            lost = true;
            let zones = play_zones(&s, &id);
            assert!(!zones.is_empty(), "its unit row is still offered");
            assert!(
                zones.iter().all(|zone| zone.row == Row::Units),
                "no backrow zone is offered any more"
            );
            break;
        }
        assert!(lost, "some Nerf took the printed Flexible off");
    }
}

mod r10014000_flexible_field_spells {
    use jackioh_engine::zones::lies_on_unit_zone;

    use super::*;

    fn zone(row: Row, lane: i32) -> ZoneChoice {
        ZoneChoice {
            row,
            lane,
            player: None,
        }
    }

    /// The type counts of p1's plays this turn.
    fn plays_by_type(s: &Scenario, kind: CardType) -> i32 {
        let by_type = s
            .state()
            .players
            .p1
            .turn_log
            .played_by_type
            .clone()
            .unwrap_or_default();
        by_type.get(&kind).copied().unwrap_or_default()
    }

    #[test]
    fn r3543001_r10014000_it_is_offered_every_open_zone_of_its_side_with_stats_or_without() {
        for card in [FLEX_FIELD, BARE_FIELD] {
            let mut s = board(
                "r10014000-offer",
                json!({ "hand": [card], "field": [GRUNT] }),
                json!({}),
            );
            let id = s.card(card).id.clone();
            let zones = play_zones(&s, &id);
            let mut wanted: Vec<ZoneChoice> = (1..=5).map(|lane| zone(Row::Backrow, lane)).collect();
            wanted.extend((2..=5).map(|lane| zone(Row::Units, lane)));
            assert_eq!(zones, wanted, "{card}: the occupied unit zone 1 is not offered");
            s.expect_refused_with(
                |s| s.play(card, json!({ "zone": 1, "row": "units" })),
                "that units zone is not open",
            );
        }
    }

    /// Flying makes a Unit Flexible (R3543000), never a Field Spell.
    #[test]
    fn r10014000_without_flexible_it_keeps_to_its_backrow_flying_or_not() {
        for card in [PLAIN_FIELD, FLYING_FIELD] {
            let mut s = board("r10014000-plain", json!({ "hand": [card] }), json!({}));
            let id = s.card(card).id.clone();
            let zones = play_zones(&s, &id);
            assert!(
                !zones.is_empty() && zones.iter().all(|zone| zone.row == Row::Backrow),
                "{card}: {zones:?}"
            );
            s.expect_refused_with(
                |s| s.play(card, json!({ "zone": 1, "row": "units" })),
                "goes in the backrow row",
            );

            let full: Vec<Value> = (0..5).map(|_| json!(PLAIN_FIELD)).collect();
            let mut s = board("r10014000-plain-full", json!({ "backrow": full }), json!({}));
            let summoned = jackioh_engine::effects::summon(json_as(json!({ "defId": card })));
            run_effect(s.state_mut(), summoned, P1);
            assert!(
                s.unit(P1, 1).is_none(),
                "{card}: a full backrow leaves it nowhere to go"
            );
        }
    }

    #[test]
    fn r10014000_on_a_unit_zone_it_lies_a_field_spell_and_no_unit() {
        let mut s = board(
            "r10014000-lies",
            json!({ "hand": [FLEX_FIELD] }),
            json!({ "field": [GRUNT] }),
        );
        let id = s.card(FLEX_FIELD).id.clone();
        s.play(FLEX_FIELD, json!({ "zone": 2, "row": "units" }));
        let lying = s.card(id.as_str()).clone();
        assert!(
            matches!(
                lying.zone,
                Zone::Field {
                    row: Row::Units,
                    lane: 2,
                    ..
                }
            ),
            "{:?}",
            lying.zone
        );
        assert!(lies_on_unit_zone(s.state(), &lying));
        assert_eq!(
            jackioh_engine::faces::card_type_of(s.state(), &lying),
            CardType::FieldSpell
        );
        assert!(active_units_of(s.state(), P1).is_empty(), "no Unit of its side's");
        assert_eq!(
            (
                plays_by_type(&s, CardType::FieldSpell),
                plays_by_type(&s, CardType::Unit)
            ),
            (1, 0)
        );
        assert!(
            s.last_events()
                .iter()
                .all(|event| enemy_unit_arrival(s.state(), P2, event).is_none()),
            "no Unit arrived"
        );
        // Its text acts there: the end of turn's 1 damage.
        let health = s.state().players.p2.hero.health;
        s.end_turn();
        assert_eq!(s.state().players.p2.hero.health, health - 1);
        // p2's Unit is offered no attack on it, and the hero stands open behind it.
        let grunt = s.unit_at(P2, 1).id;
        assert!(!offers(&s, P2, &grunt, &id));
        assert!(
            declare(s.state_mut(), &grunt, &id).is_some(),
            "an attack on it is refused"
        );
    }

    #[test]
    fn r10014000_lying_it_is_walked_after_its_sides_backrow_cards() {
        let mut s = board(
            "r10014000-walk",
            json!({ "hand": [FLEX_FIELD], "backrow": [PLAIN_FIELD] }),
            json!({}),
        );
        let id = s.card(FLEX_FIELD).id.clone();
        s.play(FLEX_FIELD, json!({ "zone": 1, "row": "units" }));
        let walked: Vec<String> = jackioh_engine::zones::backrow_and_lying_of(s.state(), P1)
            .into_iter()
            .map(|card| card.def_id.clone())
            .collect();
        assert_eq!(walked, [PLAIN_FIELD, FLEX_FIELD]);
        assert!(jackioh_engine::freeze::acts_in_backrow(
            s.state(),
            s.card(id.as_str())
        ));
    }

    #[test]
    fn r10014000_naming_no_zone_it_takes_the_backrow_then_a_unit_zone() {
        let mut s = board("r10014000-default", json!({ "hand": [FLEX_FIELD] }), json!({}));
        s.play(FLEX_FIELD, json!({}));
        assert!(s.backrow(P1, 1).is_some_and(|card| card.def_id == FLEX_FIELD));

        let full: Vec<Value> = (0..5).map(|_| json!(PLAIN_FIELD)).collect();
        let mut s = board(
            "r10014000-default-full",
            json!({ "hand": [FLEX_FIELD], "backrow": full, "field": [GRUNT] }),
            json!({}),
        );
        s.play(FLEX_FIELD, json!({}));
        assert!(s.unit(P1, 2).is_some_and(|card| card.def_id == FLEX_FIELD));
    }

    #[test]
    fn r10014000_a_summon_takes_the_named_row_and_lies_on_a_unit_zone_once_the_backrow_is_full() {
        let mut s = board("r10014000-summon", json!({}), json!({}));
        let into = |s: &mut Scenario, args: Value| {
            run_effect(s.state_mut(), jackioh_engine::effects::summon(json_as(args)), P1);
        };
        into(
            &mut s,
            json!({ "defId": BARE_FIELD, "lane": 4, "backrow": false }),
        );
        into(&mut s, json!({ "defId": BARE_FIELD, "lane": 3, "backrow": true }));
        assert!(
            s.unit(P1, 4)
                .is_some_and(|card| lies_on_unit_zone(s.state(), &card))
        );
        assert!(s.backrow(P1, 3).is_some_and(|card| card.def_id == BARE_FIELD));
        for _ in 0..5 {
            into(&mut s, json!({ "defId": BARE_FIELD }));
        }
        assert!((1..=5).all(|lane| s.backrow(P1, lane).is_some()));
        assert!(
            s.unit(P1, 1)
                .is_some_and(|card| lies_on_unit_zone(s.state(), &card))
        );
        // One without Flexible reads no unit row.
        into(
            &mut s,
            json!({ "defId": PLAIN_FIELD, "lane": 5, "backrow": false }),
        );
        assert!(s.unit(P1, 5).is_none());
    }

    #[test]
    fn r10014000_flickered_it_lies_there_again() {
        let mut s = board(
            "r10014000-flicker",
            json!({ "field": [{ "def": BARE_FIELD, "row": "units", "lane": 3 }] }),
            json!({}),
        );
        let lying = s.unit(P1, 3).expect("laid by the preset board");
        assert!(lies_on_unit_zone(s.state(), &lying));
        assert!(jackioh_engine::zones::flicker_in_place(s.state_mut(), &lying));
        let back = s.unit(P1, 3).expect("back in its zone");
        assert!(lies_on_unit_zone(s.state(), &back), "{:?}", back.position);
    }
}

mod r3828000_flexible_is_a_unit_keyword {
    use super::*;

    #[test]
    fn r3828000_a_flexible_unit_played_into_the_backrow_is_a_played_unit() {
        let mut s = board("r3828000-arrival", json!({ "hand": [FLEXER] }), json!({}));
        let id = s.card(FLEXER).id.clone();
        s.play(FLEXER, json!({ "zone": 2, "row": "backrow" }));
        let stood = s.card(id.as_str()).clone();
        assert!(
            matches!(
                stood.zone,
                Zone::Field {
                    row: Row::Backrow,
                    lane: 2,
                    ..
                }
            ),
            "the flexer stands in backrow lane 2"
        );
        assert_eq!(
            jackioh_engine::faces::card_type_of(s.state(), &stood),
            CardType::Unit,
            "a Unit in the backrow"
        );
        // The opponent's arrival reader (Foreshadow's, Ripple's) answers once, on resolving.
        let arrivals: Vec<String> = s
            .last_events()
            .iter()
            .filter_map(|event| enemy_unit_arrival(s.state(), P2, event))
            .collect();
        assert_eq!(
            arrivals,
            vec![id.clone()],
            "the backrow play is an enemy Unit's arrival"
        );
        assert!(
            s.last_events()
                .iter()
                .all(|event| enemy_unit_arrival(s.state(), P1, event).is_none()),
            "no arrival for its controller"
        );
        // Counted as a Unit play.
        let by_type = s
            .state()
            .players
            .p1
            .turn_log
            .played_by_type
            .clone()
            .unwrap_or_default();
        assert_eq!(
            by_type.get(&CardType::Unit).copied().unwrap_or(0),
            1,
            "one Unit play"
        );
    }
}

mod r3543002_evasive {
    use super::*;

    #[test]
    fn r3543002_no_attack_may_target_an_evasive_unit_declared_or_forced() {
        let mut s = board(
            "r3543002-target",
            json!({ "field": [field_unit(GRUNT, 1)] }),
            json!({ "field": [field_unit(EVADER, 1)] }),
        );
        let hunter = s.unit(P1, 1).expect("no hunter in lane 1").id;
        let evader = s.unit(P2, 1).expect("no evader in lane 1").id;
        let refused = declare(s.state_mut(), &hunter, &evader);
        assert!(
            refused.is_some_and(|refusal| refusal.contains("cannot be attacked")),
            "declared attacks are refused"
        );
        assert!(!offers(&s, P1, &hunter, &evader), "no attack on it is offered");
        let events = force(s.state_mut(), &hunter, &evader);
        assert!(
            events_of_type(&events, GameEventType::AttackDeclared).is_empty(),
            "a forced attack on it does not happen"
        );
        assert_eq!(damage_on(s.state(), &evader), 0, "it takes nothing");
        // A Spell's damage still hits it: Evasive is no immunity.
        run_effect(
            s.state_mut(),
            effects::damage(json_as(
                json!({ "to": { "of": "instance", "instanceId": evader }, "amount": 2 }),
            )),
            P1,
        );
        assert_eq!(damage_on(s.state(), &evader), 2, "a Spell's hit lands");
    }

    #[test]
    fn r5721000_an_evasive_unit_still_cant_be_attacked() {
        // R5721000 restates R3543002's proof: Evasive is the only printed term for it, so an Evasive
        // unit still can't be attacked, declared or forced.
        let mut s = board(
            "r5721000-evasive",
            json!({ "field": [field_unit(GRUNT, 1)] }),
            json!({ "field": [field_unit(EVADER, 1)] }),
        );
        let hunter = s.unit(P1, 1).expect("no hunter in lane 1").id;
        let evader = s.unit(P2, 1).expect("no evader in lane 1").id;
        let refused = declare(s.state_mut(), &hunter, &evader);
        assert!(
            refused.is_some_and(|refusal| refusal.contains("cannot be attacked")),
            "declared attacks are refused"
        );
        assert!(!offers(&s, P1, &hunter, &evader), "no attack on it is offered");
        let events = force(s.state_mut(), &hunter, &evader);
        assert!(
            events_of_type(&events, GameEventType::AttackDeclared).is_empty(),
            "a forced attack on it does not happen"
        );
    }

    #[test]
    fn r3543002_an_evasive_taunt_binds_no_attacker() {
        let s = board(
            "r3543002-taunt",
            json!({ "field": [field_unit(GRUNT, 1)] }),
            json!({ "field": [field_unit(EVASIVE_TAUNT, 1), field_unit(GRUNT, 2)] }),
        );
        let hunter = s.unit(P1, 1).expect("no hunter in lane 1").id;
        let plain = s.unit(P2, 2).expect("no plain unit in lane 2").id;
        assert!(offers(&s, P1, &hunter, &plain), "the Evasive Taunt binds nobody");
    }

    #[test]
    fn r3543002_an_evasive_taunt_is_no_wall_for_obeys_taunt_wall() {
        let mut s = board(
            "r3543002-obeys-wall",
            json!({}),
            json!({ "field": [field_unit(EVASIVE_TAUNT, 1), field_unit(GRUNT, 2), field_unit(GRUNT, 3)] }),
        );
        let evader = s.unit(P2, 1).expect("no Evasive Taunt in lane 1").id;
        let plain = s.unit(P2, 2).expect("no plain unit in lane 2").id;
        let taunter = s.unit(P2, 3).expect("no unit in lane 3").id;
        let obeys = |s: &Scenario, id: &str| {
            jackioh_engine::combat::obeys_taunt_wall(s.state(), P2, &live(s.state(), id))
        };
        assert!(obeys(&s, &plain), "the Evasive Taunt alone walls nothing");
        assert!(obeys(&s, &evader), "nor does it wall itself in");
        live_mut(s.state_mut(), taunter.as_str())
            .granted_keywords
            .push(Keyword::Taunt);
        assert!(obeys(&s, &taunter), "the plain Taunt walls");
        assert!(
            !obeys(&s, &plain),
            "a plain unit beside a plain Taunt may not be named"
        );
        assert!(
            !obeys(&s, &evader),
            "the Evasive Taunt drops out of the wall, the plain Taunt stays"
        );
    }

    #[test]
    fn r3543002_an_evasive_unit_is_never_in_defense_position() {
        let mut s = board(
            "r3543002-defense",
            json!({ "field": [field_unit(EVADER, 1)] }),
            json!({}),
        );
        let id = s.unit(P1, 1).expect("no evader in lane 1").id;
        let switches: Vec<String> = legal_actions(s.state(), P1)
            .into_iter()
            .filter_map(|action| match action {
                ActionBody::SwitchPosition { instance_id, .. } => Some(instance_id),
                _ => None,
            })
            .collect();
        assert!(!switches.contains(&id), "no switch to Defense is offered");
        s.expect_refused_with(|s| s.switch_position(id.as_str()), "Defense Position");
        // Set to Defense, the state check switches it back.
        if let Some(card) = find_instance_mut(s.state_mut(), &id) {
            card.position = Some(Position::Def);
        }
        s.end_turn();
        assert_eq!(
            s.card(id.as_str()).position,
            Some(Position::Atk),
            "the check switches it back"
        );
        // The view lists Evasive alone, no added Can't Defend.
        let kinds: Vec<KeywordKind> = card_keywords(s.state(), s.card(id.as_str()))
            .iter()
            .map(Keyword::kind)
            .collect();
        assert!(kinds.contains(&KeywordKind::Evasive), "{kinds:?}");
        assert!(!kinds.contains(&KeywordKind::CantDefend), "{kinds:?}");
    }

    #[test]
    fn r3543002_a_nerf_may_take_evasive_off_and_with_it_the_implied_cant_defend() {
        let mut lost = false;
        for n in 0..200 {
            let mut s = board(
                &format!("r3543002-nerf-{n}"),
                json!({ "field": [field_unit(EVADER, 1)] }),
                json!({}),
            );
            let id = s.unit(P1, 1).expect("no evader in lane 1").id;
            tune(&mut s, &id, TuneDirection::Degrade);
            if kinds_of(&s, &id).contains(&KeywordKind::Evasive) {
                continue;
            }
            lost = true;
            s.switch_position(id.as_str());
            assert_eq!(
                s.card(id.as_str()).position,
                Some(Position::Def),
                "with Evasive gone it defends again"
            );
            break;
        }
        assert!(lost, "some Nerf took Evasive off");
    }
}

mod r3543003_frenzy {
    use super::*;

    #[test]
    fn r3543003_a_frenzied_unit_that_kills_the_unit_it_attacked_may_attack_again() {
        let mut s = board(
            "r3543003-chain",
            json!({ "field": [field_unit(FRENZIED, 1)] }),
            json!({ "field": [field_unit(FRAIL, 1), field_unit(FRAIL, 2), field_unit(FRAIL, 3)] }),
        );
        let frenzied = s.unit(P1, 1).expect("no frenzied in lane 1").id;
        let first = s.unit(P2, 1).expect("no first frail").id;
        s.attack(frenzied.as_str(), first.as_str());
        assert!(s.unit(P2, 1).is_none(), "the first frail died");
        assert!(
            !s.card(frenzied.as_str()).exertion.attacked,
            "the kill frees a second attack"
        );
        let second = s.unit(P2, 2).expect("no second frail").id;
        assert!(offers(&s, P1, &frenzied, &second), "it is offered again");
        s.attack(frenzied.as_str(), second.as_str());
        assert!(s.unit(P2, 2).is_none(), "the second frail died");
        assert!(
            !s.card(frenzied.as_str()).exertion.attacked,
            "another kill frees a third"
        );
        let third = s.unit(P2, 3).expect("no third frail").id;
        s.attack(frenzied.as_str(), third.as_str());
        assert!(s.unit(P2, 3).is_none(), "the third frail died");
    }

    #[test]
    fn r3543003_no_kill_a_hero_hit_or_a_cleave_kill_gives_no_second_attack() {
        // The wall survives: no kill, no second attack.
        let mut s = board(
            "r3543003-wall",
            json!({ "field": [field_unit(FRENZIED, 1)] }),
            json!({ "field": [field_unit(WALL, 1)] }),
        );
        let frenzied = s.unit(P1, 1).expect("no frenzied in lane 1").id;
        let wall = s.unit(P2, 1).expect("no wall in lane 1").id;
        s.attack(frenzied.as_str(), wall.as_str());
        assert!(s.unit(P2, 1).is_some(), "the wall stands");
        assert!(
            s.card(frenzied.as_str()).exertion.attacked,
            "no kill frees nothing"
        );
        // A hero hit is no kill either.
        let mut hero = board(
            "r3543003-hero",
            json!({ "field": [field_unit(FRENZIED, 1)] }),
            json!({}),
        );
        let striker = hero.unit(P1, 1).expect("no striker in lane 1").id;
        hero.attack(striker.as_str(), "hero");
        assert!(
            hero.card(striker.as_str()).exertion.attacked,
            "a hero hit frees nothing"
        );
        // Cleave's neighbour kill is not the attacked Unit's death.
        let mut cleave = board(
            "r3543003-cleave",
            json!({ "field": [field_unit(FRENZIED_CLEAVER, 1)] }),
            json!({ "field": [field_unit(FRAIL, 1), field_unit(WALL, 2)] }),
        );
        let cleaver = cleave.unit(P1, 1).expect("no cleaver in lane 1").id;
        let target = cleave.unit(P2, 2).expect("no wall in lane 2").id;
        cleave.attack(cleaver.as_str(), target.as_str());
        assert!(cleave.unit(P2, 1).is_none(), "the neighbouring frail died");
        assert!(cleave.unit(P2, 2).is_some(), "the attacked wall stands");
        assert!(
            cleave.card(cleaver.as_str()).exertion.attacked,
            "a Cleave kill frees nothing"
        );
    }

    #[test]
    fn r3543003_a_forced_attack_s_kill_counts_and_a_dead_attacker_gets_nothing() {
        // A forced attack's kill counts too.
        let mut s = board(
            "r3543003-forced",
            json!({ "field": [field_unit(FRENZIED, 1)] }),
            json!({ "field": [field_unit(FRAIL, 1)] }),
        );
        let frenzied = s.unit(P1, 1).expect("no frenzied in lane 1").id;
        let frail = s.unit(P2, 1).expect("no frail in lane 1").id;
        force(s.state_mut(), &frenzied, &frail);
        assert!(s.unit(P2, 1).is_none(), "the frail died");
        assert!(
            !s.card(frenzied.as_str()).exertion.attacked,
            "the forced kill frees another attack"
        );
        // An attacker dying with its target gets nothing.
        let mut last = board(
            "r3543003-mutual",
            json!({ "field": [field_unit(FRENZIED, 1)] }),
            json!({ "field": [field_unit(GRUNT, 1)] }),
        );
        let doomed = last.unit(P1, 1).expect("no doomed in lane 1").id;
        let slayer = last.unit(P2, 1).expect("no slayer in lane 1").id;
        if let Some(card) = find_instance_mut(last.state_mut(), &slayer) {
            card.buffs = AttackHealth { attack: 3, health: 0 };
        }
        last.attack(doomed.as_str(), slayer.as_str());
        assert!(last.unit(P2, 1).is_none(), "the 6-attack grunt died");
        assert!(last.unit(P1, 1).is_none(), "the frenzied died striking back");
    }

    #[test]
    fn r3543003_a_unit_that_entered_this_turn_stays_sick() {
        let mut s = board(
            "r3543003-sick",
            json!({ "hand": [FRENZIED] }),
            json!({ "field": [field_unit(FRAIL, 1), field_unit(FRAIL, 2)] }),
        );
        s.play(FRENZIED, json!({ "zone": 1 }));
        let striker = s.unit(P1, 1).expect("no striker in lane 1").id;
        if let Some(card) = find_instance_mut(s.state_mut(), &striker) {
            card.granted_keywords.push(Keyword::Rush);
        }
        let first = s.unit(P2, 1).expect("no first frail").id;
        s.attack(striker.as_str(), first.as_str());
        assert!(s.unit(P2, 1).is_none(), "the first frail died");
        assert_eq!(
            s.card(striker.as_str()).summoned_turn,
            Some(s.state().turn),
            "still summoning sick"
        );
        let second = s.unit(P2, 2).expect("no second frail").id;
        assert!(
            offers(&s, P1, &striker, &second),
            "Rush still lets it attack a Unit"
        );
        assert!(
            !offers(&s, P1, &striker, "hero-p2"),
            "never the hero on its summon turn"
        );
    }

    #[test]
    fn r3543003_a_nerf_may_take_frenzy_off() {
        let mut lost = false;
        for n in 0..200 {
            let mut s = board(
                &format!("r3543003-nerf-{n}"),
                json!({ "field": [field_unit(FRENZIED, 1)] }),
                json!({ "field": [field_unit(FRAIL, 1)] }),
            );
            let id = s.unit(P1, 1).expect("no frenzied in lane 1").id;
            tune(&mut s, &id, TuneDirection::Degrade);
            if kinds_of(&s, &id).contains(&KeywordKind::Frenzy) {
                continue;
            }
            lost = true;
            let frail = s.unit(P2, 1).expect("no frail in lane 1").id;
            s.attack(id.as_str(), frail.as_str());
            assert!(s.unit(P2, 1).is_none(), "the frail died");
            assert!(
                s.card(id.as_str()).exertion.attacked,
                "without Frenzy the kill frees nothing"
            );
            break;
        }
        assert!(lost, "some Nerf took Frenzy off");
    }
}
