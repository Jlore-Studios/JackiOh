//! Stinkyscape++ E1 (#5681; docs/stinkyscape-plus-plus-set.md SPP2, SPP3) on fixture scripts and stand-ins,
//! as the engine never imports `crates/cards`: Dormant over a scope (R5681000), a Resource Discover
//! (R5681001), a Bounce's capped raise (R5681002), what a summon arrives with (R5681003) and a die kept by its
//! highest face (R5681004). Ids are `sppv-`.

use jackioh_engine::effects;
use jackioh_engine::prelude::*;
use jackioh_engine::resolve::{HookOptions, make_context};
use jackioh_engine::resources::roll_resource_unique;
use jackioh_engine::slumber::{is_slumbering, slumber_turns_of};
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;
use jackioh_engine::zones::is_locked;

use crate::rules::fixtures::harness::{apply_now, live, run_effect, run_on_sink, setup_catalog, slot};
use crate::rules::fixtures::resources::{RESOURCE_SCRIPTS, RESOURCES, resources_catalog};

/// A plain Unit on either side.
const UNIT: &str = "stand-in (1) 2/2";
const FIELD_SPELL: &str = "stand-in (2) Field Spell";
const TRAP: &str = "stand-in (1) Trap";
const FIELD_TRAP: &str = "stand-in (1) Field Trap";
/// What every library holds, so no turn ends itself or fatigues.
const FILLER: &str = "stand-in (9) 1/1";

/// p1's turn 9 main phase over the fixture catalog and its Resources; sides as given, fillers to draw.
fn board(seed: &str, p1: Value, p2: Value) -> Scenario {
    register();
    let mut p1 = p1;
    let mut p2 = p2;
    for side in [&mut p1, &mut p2] {
        if side.get("library").is_none() {
            side["library"] = json!([FILLER, FILLER, FILLER, FILLER]);
        }
    }
    let mut s = scenario(json!({ "seed": seed, "p1": p1, "p2": p2 }));
    for player in [P1, P2] {
        s.state_mut().players[player].auto_end_turn = Some(false);
    }
    s
}

/// The fixture catalog with the six fixture Resources and `DISCOVER`.
fn register() {
    setup_catalog();
    let mut catalog = resources_catalog(registered_catalog().clone());
    let discover: CardDef = json_as(json!({
        "id": discover::DISCOVER,
        "index": "568100",
        "name": "Fixture Resource Discover",
        "set": "Core",
        "type": "Spell",
        "tags": [],
        "rarity": "Common",
        "token": false,
        "cost": 0,
        "base": { "keywords": [], "text": "Discover a Resource." },
        "radiant": { "keywords": [], "text": "Discover a Resource." },
    }));
    catalog.insert(discover.id.clone(), discover);
    register_catalog(catalog);
    let mut scripts = registered_scripts().clone();
    scripts.extend(RESOURCE_SCRIPTS.clone());
    scripts.insert(discover::DISCOVER.to_string(), discover::script());
    register_scripts(scripts);
}

/// The top card of `player`'s backrow zone `lane`.
fn backrow_card(s: &Scenario, player: PlayerId, lane: i32) -> CardInstance {
    must(
        card_at(s.state(), slot(player, Row::Backrow, lane)).cloned(),
        "a backrow card",
    )
}

mod r5681000_dormant_all {
    use super::*;

    fn dormant_all(scope: Value) -> Effect {
        effects::dormant_all(json_as(scope))
    }

    /// p1: a Unit and a Field Spell; p2: a Unit, a Unit Dormant for 1 already, a Field Spell, a set Trap and a
    /// fired (face-up) Field Trap.
    fn crowded(seed: &str) -> Scenario {
        board(
            seed,
            json!({ "field": [UNIT], "backrow": [FIELD_SPELL] }),
            json!({
                "field": [UNIT, { "def": UNIT, "slumber": { "turns": 1 } }],
                "backrow": [FIELD_SPELL, TRAP, { "def": FIELD_TRAP, "faceUp": true }],
            }),
        )
    }

    #[test]
    fn r5681000_every_unit_and_face_up_permanent_in_scope_goes_dormant_and_a_face_down_card_is_passed_by() {
        let mut s = crowded("r5681000-all");
        apply_now(
            s.state_mut(),
            dormant_all(json!({ "side": "any", "rows": ["units", "backrow"], "turns": 3 })),
        );
        for (card, what) in [
            (s.unit_at(P1, 1), "p1's Unit"),
            (backrow_card(&s, P1, 1), "p1's Field Spell"),
            (s.unit_at(P2, 1), "p2's Unit"),
            (backrow_card(&s, P2, 1), "p2's Field Spell"),
            (backrow_card(&s, P2, 3), "p2's face-up Field Trap"),
        ] {
            assert_eq!(slumber_turns_of(&card), Some(3), "{what} is Dormant for 3");
        }
        let trap = backrow_card(&s, P2, 2);
        assert!(!is_slumbering(&trap), "a set Trap is face-down, so passed by");
        assert_eq!(
            slumber_turns_of(&s.unit_at(P2, 2)),
            Some(1),
            "a Dormant card keeps its countdown (R1839000)"
        );
    }

    #[test]
    fn r5681000_a_side_scope_leaves_the_other_side_awake() {
        let mut s = crowded("r5681000-enemy");
        apply_now(
            s.state_mut(),
            dormant_all(json!({ "side": "enemy", "rows": ["units", "backrow"], "turns": 3 })),
        );
        assert!(!is_slumbering(&s.unit_at(P1, 1)));
        assert!(!is_slumbering(&backrow_card(&s, P1, 1)));
        assert_eq!(slumber_turns_of(&s.unit_at(P2, 1)), Some(3));
        assert_eq!(slumber_turns_of(&backrow_card(&s, P2, 1)), Some(3));
    }

    #[test]
    fn r5681000_the_rows_default_to_the_unit_row_and_a_countdown_below_one_does_nothing() {
        let mut s = crowded("r5681000-rows");
        apply_now(s.state_mut(), dormant_all(json!({ "turns": 2 })));
        assert_eq!(slumber_turns_of(&s.unit_at(P1, 1)), Some(2));
        assert_eq!(slumber_turns_of(&s.unit_at(P2, 1)), Some(2));
        assert!(
            !is_slumbering(&backrow_card(&s, P2, 1)),
            "no backrow card with no rows named"
        );

        let mut s = crowded("r5681000-zero");
        for turns in [0, -1] {
            apply_now(
                s.state_mut(),
                dormant_all(json!({ "rows": ["units", "backrow"], "turns": turns })),
            );
        }
        assert!(!is_slumbering(&s.unit_at(P1, 1)));
        assert!(!is_slumbering(&backrow_card(&s, P2, 1)));
    }

    #[test]
    fn r5681000_a_dormant_field_spell_counts_down_and_awakens_at_its_controllers_turn_start() {
        let mut s = crowded("r5681000-wake");
        apply_now(
            s.state_mut(),
            dormant_all(json!({ "side": "enemy", "rows": ["units", "backrow"], "turns": 1 })),
        );
        let field_spell = backrow_card(&s, P2, 1).id;
        assert!(is_slumbering(&live(s.state(), field_spell.as_str())));
        s.end_turn();
        let woke = live(s.state(), field_spell.as_str());
        assert!(!is_slumbering(&woke), "it awakened at p2's turn start (R1839001)");
        assert_eq!(woke.awakened, Some(true));
    }
}

/// The Resource Discover fixture: its Cry discovers, its `picked` step gains the pick by a one-id pool.
mod discover {
    use super::*;

    pub const DISCOVER: &str = "sppv-discover-resource";
    const PICKED_STEP: &str = "picked";

    pub fn script() -> CardScripts {
        let script = Script {
            cry: Some(hook(|_ctx| {
                vec![effects::discover_resource(DiscoverResourceArgs {
                    step: PICKED_STEP.to_string(),
                    count: None,
                    prompt: None,
                    data: None,
                    radiant: None,
                })]
            })),
            resume: IndexMap::from([(
                PICKED_STEP,
                hook(|ctx| match discovered_card(ctx) {
                    Some(id) => vec![effects::gain_resources(json_as(
                        json!({ "count": 1, "pool": [id] }),
                    ))],
                    None => vec![],
                }),
            )]),
            ..Script::default()
        };
        CardScripts {
            base: script.clone(),
            radiant: script,
        }
    }
}

mod r5681001_discover_resource {
    use super::*;

    fn is_fixture_resource(id: &str) -> bool {
        RESOURCES.iter().any(|(resource, _)| *resource == id)
    }

    #[test]
    fn r5681001_offers_three_different_resources_each_rolled_by_the_rarity_odds_never_repeating() {
        let mut s = board("r5681001-offer", json!({}), json!({}));
        let cursor = s.state().rng_cursor;
        let seed = s.state().seed.clone();
        run_effect(
            s.state_mut(),
            effects::discover_resource(DiscoverResourceArgs {
                step: "picked".to_string(),
                count: None,
                prompt: None,
                data: None,
                radiant: None,
            }),
            P1,
        );
        let options = s.prompt_modes();
        assert_eq!(options.len(), DISCOVER_OPTIONS as usize, "{options:?}");
        assert!(options.iter().all(|id| is_fixture_resource(id)), "{options:?}");
        let distinct: IndexSet<&String> = options.iter().collect();
        assert_eq!(distinct.len(), options.len(), "no Resource offered twice");
        // R1840002: each is the roll a gain would make over the Resources not offered yet.
        let mut rng = Rng::new(&seed, cursor);
        let mut tally = DrawTally::new();
        let rolled: Vec<String> = (0..DISCOVER_OPTIONS)
            .map(|_| {
                must(
                    roll_resource_unique(s.state(), &mut rng, None, &mut tally),
                    "a Resource",
                )
            })
            .collect();
        assert_eq!(options, rolled);
        let pending = must(s.state().pending.as_ref(), "the Discover's prompt");
        assert_eq!(pending.kind, PromptKind::Discover);
        assert_eq!(pending.player_id, P1);
    }

    #[test]
    fn r9722000_a_radiant_resource_discover_marks_every_option() {
        let offer = |radiant: Option<bool>| {
            let mut s = board("r9722000-resource", json!({}), json!({}));
            run_effect(
                s.state_mut(),
                effects::discover_resource(DiscoverResourceArgs {
                    step: "picked".to_string(),
                    radiant,
                    ..DiscoverResourceArgs::default()
                }),
                P1,
            );
            let pending = must(s.state().pending.as_ref(), "the Discover's prompt");
            let marks: Vec<Option<bool>> = pending.options.iter().map(|option| option.radiant).collect();
            (s.prompt_modes(), marks)
        };
        let (normal, unmarked) = offer(None);
        let (radiant, marked) = offer(Some(true));
        assert_eq!(radiant, normal, "the same Resources in the same order");
        assert_eq!(unmarked, vec![None; DISCOVER_OPTIONS as usize]);
        assert_eq!(marked, vec![Some(true); DISCOVER_OPTIONS as usize]);
        assert_eq!(offer(Some(false)).1, unmarked, "absent, never `Some(false)`");
    }

    #[test]
    fn r5681001_a_count_past_the_resources_that_roll_offers_each_once() {
        let mut s = board("r5681001-dry", json!({}), json!({}));
        run_effect(
            s.state_mut(),
            effects::discover_resource(json_as(json!({ "step": "picked", "count": 9 }))),
            P1,
        );
        let mut options = s.prompt_modes();
        options.sort();
        let mut every: Vec<String> = RESOURCES.iter().map(|(id, _)| id.to_string()).collect();
        every.sort();
        assert_eq!(options, every, "all six, once each");

        let mut s = board("r5681001-none", json!({}), json!({}));
        run_effect(
            s.state_mut(),
            effects::discover_resource(json_as(json!({ "step": "picked", "count": 0 }))),
            P1,
        );
        assert!(s.state().pending.is_none(), "no option, no prompt");
    }

    #[test]
    fn r5681001_the_pick_is_read_back_and_gained_into_the_hand() {
        let mut s = board(
            "r5681001-pick",
            json!({ "hand": [discover::DISCOVER] }),
            json!({}),
        );
        s.play(discover::DISCOVER, json!({}));
        let options = s.prompt_modes();
        let picked = must(options.last().cloned(), "an option");
        s.answer(pick::mode(&picked));
        let gained: Vec<String> = resources_in_hand_of(s.state(), P1)
            .into_iter()
            .map(|card| card.def_id)
            .collect();
        assert_eq!(gained, vec![picked]);
    }
}

mod r5681002_bounce_cost_mod_up_to {
    use super::*;

    /// p1's Units costing (2) to (5), lanes 1 to 4.
    fn priced(seed: &str) -> Scenario {
        board(
            seed,
            json!({ "field": ["stand-in (2) 2/2", "stand-in (3) 3/3", "stand-in (4) 4/4", "stand-in (5) 5/5"] }),
            json!({}),
        )
    }

    /// The `costMod` lane `lane`'s Unit takes in p1's hand from a Bounce with `extra` riders.
    fn bounced(s: &mut Scenario, lane: i32, extra: Value) -> i32 {
        let id = s.unit_at(P1, lane).id;
        let mut args = json!({ "target": { "of": "instance", "instanceId": id } });
        for (key, value) in extra.as_object().cloned().unwrap_or_default() {
            args[key] = value;
        }
        apply_now(s.state_mut(), effects::bounce(json_as(args)));
        let card = live(s.state(), id.as_str());
        assert_eq!(card.zone, Zone::Hand { player: P1 }, "lane {lane} bounced");
        card.cost_mod
    }

    #[test]
    fn r5681002_a_raise_lifts_the_price_to_the_cap_at_most() {
        let mut s = priced("r5681002-cap");
        let raises: Vec<i32> = (1..=4)
            .map(|lane| bounced(&mut s, lane, json!({ "costMod": 1, "costModUpTo": 4 })))
            .collect();
        assert_eq!(
            raises,
            vec![1, 1, 0, 0],
            "(2) and (3) rise; (4) and (5) take none"
        );

        let mut s = priced("r5681002-cut");
        assert_eq!(
            bounced(&mut s, 1, json!({ "costMod": 3, "costModUpTo": 4 })),
            2,
            "(2) rises to (4), not (5)"
        );
    }

    #[test]
    fn r5681002_with_no_cap_every_bounced_card_takes_the_whole_raise() {
        let mut s = priced("r5681002-uncapped");
        let raises: Vec<i32> = (1..=4)
            .map(|lane| bounced(&mut s, lane, json!({ "costMod": 1 })))
            .collect();
        assert_eq!(raises, vec![1, 1, 1, 1]);
    }
}

mod r5681003_summon_arrives_with {
    use super::*;

    fn locked_zones(events: &[GameEvent]) -> Vec<ZoneSlot> {
        events
            .iter()
            .filter_map(|event| match event {
                GameEvent::Locked { player, row, lane } => Some(slot(*player, *row, *lane)),
                _ => None,
            })
            .collect()
    }

    fn summon_of(def_id: &str, giga: Option<bool>, arrives_with: Option<Vec<Keyword>>) -> Effect {
        effects::summon(SummonArgs {
            def_id: Some(def_id.to_string()),
            giga,
            arrives_with,
            ..SummonArgs::default()
        })
    }

    #[test]
    fn r5681003_a_field_spell_summoned_giga_with_crater_takes_four_zones_and_locks_them_as_it_lands() {
        let mut s = board("r5681003-datacenter", json!({}), json!({}));
        let events = run_effect(
            s.state_mut(),
            summon_of(FIELD_SPELL, Some(true), Some(vec![Keyword::Crater])),
            P1,
        );
        let landed = backrow_card(&s, P1, 1);
        assert_eq!(landed.def_id, FIELD_SPELL);
        assert_eq!(landed.giga, Some(true), "it takes its four zones (R3546000)");
        let span = [
            slot(P1, Row::Backrow, 1),
            slot(P1, Row::Units, 1),
            slot(P1, Row::Backrow, 2),
            slot(P1, Row::Units, 2),
        ];
        let mut locked = locked_zones(&events);
        locked.sort_by_key(|at| (at.lane, at.row == Row::Backrow));
        let mut want = span.to_vec();
        want.sort_by_key(|at| (at.lane, at.row == Row::Backrow));
        assert_eq!(locked, want, "its Crater Locks all four as it lands (R4693000)");
        assert!(span.iter().all(|at| is_locked(s.state(), *at)));
    }

    #[test]
    fn r5681003_a_keyword_granted_once_landed_is_too_late_for_crater() {
        let mut s = board("r5681003-late", json!({}), json!({}));
        let events = run_effect(
            s.state_mut(),
            effects::summon(json_as(
                json!({ "defId": UNIT, "keywords": [{ "kind": "Crater" }] }),
            )),
            P1,
        );
        assert!(
            locked_zones(&events).is_empty(),
            "`keywords` comes after the arrival"
        );

        let events = run_effect(
            s.state_mut(),
            summon_of(UNIT, None, Some(vec![Keyword::Crater])),
            P1,
        );
        assert_eq!(locked_zones(&events), vec![slot(P1, Row::Units, 2)]);
        assert!(has_keyword(
            &unit_view(s.state(), &s.unit_at(P1, 2)).keywords,
            KeywordKind::Crater
        ));
    }

    #[test]
    fn r5681003_a_giga_summon_takes_the_leftmost_four_zone_fit_and_a_card_moved_from_hand_arrives_too() {
        let mut s = board(
            "r5681003-fit",
            json!({ "field": [UNIT], "hand": [UNIT] }),
            json!({}),
        );
        run_effect(s.state_mut(), summon_of(UNIT, Some(true), None), P1);
        let giga = s.unit_at(P1, 2);
        assert_eq!(giga.giga, Some(true), "lane 1 is taken, so it anchors at 2");

        let held = must(
            s.hand(P1).into_iter().find(|card| card.def_id == UNIT),
            "the hand Unit",
        );
        let events = run_effect(
            s.state_mut(),
            effects::summon(SummonArgs {
                instance: Some(TargetSpec::Instance {
                    instance_id: held.id.clone(),
                }),
                arrives_with: Some(vec![Keyword::Crater]),
                ..SummonArgs::default()
            }),
            P1,
        );
        assert_eq!(locked_zones(&events), vec![slot(P1, Row::Units, 4)]);
    }

    #[test]
    fn r5681003_with_neither_rider_a_summon_lands_as_before() {
        let mut s = board("r5681003-plain", json!({}), json!({}));
        let events = run_effect(s.state_mut(), summon_of(FIELD_SPELL, None, None), P1);
        let landed = backrow_card(&s, P1, 1);
        assert_eq!(landed.giga, None);
        assert!(landed.granted_keywords.is_empty());
        assert!(locked_zones(&events).is_empty());
    }
}

mod r5681004_roll_die_highest {
    use super::*;

    /// `roll_die_highest` at the scenario's rng `cursor`.
    fn roll_at(s: &mut Scenario, cursor: u32, sides: i32, lucky: i32) -> RollResult {
        s.state_mut().rng_cursor = cursor;
        let (rolled, _) = run_on_sink(s.state_mut(), |sink| {
            let mut ctx = make_context(
                sink,
                None,
                HookOptions {
                    controller: Some(P1),
                    ..Default::default()
                },
            );
            effects::roll_die_highest(&mut ctx, sides, lucky)
        });
        rolled
    }

    /// The faces `rolls` draws of a d`sides` at `cursor`.
    fn faces_at(seed: &str, cursor: u32, sides: i32, rolls: u32) -> Vec<i32> {
        let mut rng = Rng::new(seed, cursor);
        (0..rolls).map(|_| rng.int(sides) + 1).collect()
    }

    #[test]
    fn r5681004_lucky_keeps_the_highest_face_unlucky_the_lowest_each_the_first_of_a_tie() {
        const SIDES: i32 = 12;
        let mut s = board("r5681004-d12", json!({}), json!({}));
        let seed = s.state().seed.clone();
        for cursor in 0..40 {
            let plain = roll_at(&mut s, cursor, SIDES, 0);
            assert_eq!(plain.faces, faces_at(&seed, cursor, SIDES, 1));
            assert_eq!(plain.kept, 0);

            let lucky = roll_at(&mut s, cursor, SIDES, 2);
            assert_eq!(
                lucky.faces,
                faces_at(&seed, cursor, SIDES, 3),
                "one roll and 2 more"
            );
            let best = must(lucky.faces.iter().copied().max(), "a face");
            assert_eq!(lucky.kept_face(), best);
            assert_eq!(
                lucky.kept as usize,
                must(lucky.faces.iter().position(|f| *f == best), "best")
            );

            let unlucky = roll_at(&mut s, cursor, SIDES, -2);
            assert_eq!(unlucky.faces, lucky.faces, "the same draws (R5236020)");
            let worst = must(unlucky.faces.iter().copied().min(), "a face");
            assert_eq!(unlucky.kept_face(), worst);
            assert_eq!(
                unlucky.kept as usize,
                must(unlucky.faces.iter().position(|f| *f == worst), "worst")
            );
        }
        // A d2 at Lucky 3 ties often: the first of the highest is kept.
        for cursor in 0..20 {
            let tied = roll_at(&mut s, cursor, 2, 3);
            let best = must(tied.faces.iter().copied().max(), "a face");
            assert_eq!(
                tied.kept as usize,
                must(tied.faces.iter().position(|f| *f == best), "best")
            );
        }
    }

    #[test]
    fn r5681004_the_roll_is_reported_as_a_die_with_every_face() {
        let mut s = board("r5681004-report", json!({}), json!({}));
        let rolled = roll_at(&mut s, 0, 12, 1);
        let events = run_effect(
            s.state_mut(),
            effects::report_rolls(RollKind::Die, 12, vec![rolled.clone()]),
            P1,
        );
        let reported: Vec<(RollKind, i32, Vec<RollResult>)> = events
            .into_iter()
            .filter_map(|event| match event {
                GameEvent::Rolled {
                    kind, sides, rolls, ..
                } => Some((kind, sides, rolls)),
                _ => None,
            })
            .collect();
        assert_eq!(reported, vec![(RollKind::Die, 12, vec![rolled])]);
    }
}
