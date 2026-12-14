//! R6554000: Lucky and Unlucky cancel each other out as they land, as +1/+1 and -1/-1 counters do (MTG CR
//! 704.5q), for good, wherever the card is; the controller's Luck (R987) stays a bonus added at roll time. On
//! `luck-cancel-` fixtures from 6554100 through `scenario()`; grants through `grantKeyword`, Nerfs and Buffs
//! through `tune_once` at many rng cursors.

use jackioh_engine::effects::{TuneDirection, destroy, grant_keyword, lose_keyword, tune_once};
use jackioh_engine::layers::{card_keywords, unit_view};
use jackioh_engine::query::{given_lucky_on, luck_of, lucky_on};
use jackioh_engine::testkit::PlayerId::P1;
use jackioh_engine::testkit::*;
use jackioh_engine::view_for::view_for;

use crate::rules::fixtures::harness::{both, by, live, run_effect, run_settled, setup_catalog};

/// A (0) 1/5 vanilla for libraries and hands.
const PLAIN: &str = "luck-cancel-plain";
/// 0/10 Units printing Lucky 1, 2 and 3.
const LUCKY_ONE: &str = "luck-cancel-lucky-1";
const LUCKY_TWO: &str = "luck-cancel-lucky-2";
const LUCKY_THREE: &str = "luck-cancel-lucky-3";
/// A 0/10 Unit printing Lucky 2 and Unlucky 1, as a fusion's summed face may.
const BOTH: &str = "luck-cancel-both";
/// A 0/10 Unit giving its controller Luck 1 (R987).
const CHARM: &str = "luck-cancel-charm";

const ONE: i32 = 1;
const TWO: i32 = 2;
const THREE: i32 = 3;
const WALL_HEALTH: i32 = 10;
/// The face of the roll the tests draw.
const ROLL_RANGE: i32 = 6;
/// How many rng cursors a Nerf or Buff is drawn at.
const SAMPLES: u32 = 120;

fn unit(index: u32, id: &str, keywords: Value) -> CardDef {
    let face =
        |scale: i32| json!({ "attack": 0, "health": WALL_HEALTH * scale, "keywords": keywords, "text": id });
    json_as(json!({
        "id": id,
        "index": index.to_string(),
        "name": format!("{id} (luck cancel fixture)"),
        "set": "Core",
        "type": "Unit",
        "tags": [],
        "rarity": "Common",
        "token": false,
        "cost": 0,
        "base": face(1),
        "radiant": face(2),
    }))
}

fn lucky(n: i32) -> Value {
    json!([{ "kind": "Lucky", "n": n }])
}

fn defs() -> Vec<CardDef> {
    vec![
        unit(6554100, PLAIN, json!([])),
        unit(6554101, LUCKY_ONE, lucky(ONE)),
        unit(6554102, LUCKY_TWO, lucky(TWO)),
        unit(6554103, LUCKY_THREE, lucky(THREE)),
        unit(
            6554104,
            BOTH,
            json!([{ "kind": "Lucky", "n": TWO }, { "kind": "Unlucky", "n": ONE }]),
        ),
        unit(6554105, CHARM, json!([])),
    ]
}

fn scripts() -> IndexMap<String, CardScripts> {
    let mut all: IndexMap<String, CardScripts> = IndexMap::new();
    for id in [PLAIN, LUCKY_ONE, LUCKY_TWO, LUCKY_THREE, BOTH] {
        all.insert(id.to_string(), both(Script::default()));
    }
    all.insert(
        CHARM.to_string(),
        both(Script {
            static_flags: Some(StaticFlags {
                luck: Some(ONE),
                ..StaticFlags::default()
            }),
            ..Script::default()
        }),
    );
    all
}

fn register() {
    setup_catalog();
    let mut catalog: CardDefs = registered_catalog().clone();
    for def in defs() {
        catalog.insert(def.id.clone(), def);
    }
    register_catalog(catalog);
    let mut merged: IndexMap<String, CardScripts> = registered_scripts().clone();
    merged.extend(scripts());
    register_scripts(merged);
}

/// p1's main phase, setup as given, plain libraries and no self-ending turn.
fn board(seed: &str, p1: Value) -> Scenario {
    register();
    let mut p1 = p1;
    if p1.get("library").is_none() {
        p1["library"] = json!([PLAIN, PLAIN, PLAIN, PLAIN]);
    }
    let p2 = json!({ "library": [PLAIN, PLAIN, PLAIN, PLAIN] });
    let mut s = scenario(json!({ "seed": seed, "active": "p1", "p1": p1, "p2": p2 }));
    for player in [PlayerId::P1, PlayerId::P2] {
        s.state_mut().players[player].auto_end_turn = Some(false);
    }
    s
}

/// The `kind` total in `keywords`, 0 if none.
fn count(keywords: &[Keyword], kind: KeywordKind) -> i32 {
    keywords
        .iter()
        .filter(|keyword| keyword.kind() == kind)
        .filter_map(Keyword::n)
        .sum()
}

/// `(Lucky, Unlucky)` in the card's keywords (§10.4 layers 1 to 4).
fn luck_on(state: &GameState, id: &str) -> (i32, i32) {
    let keywords = card_keywords(state, &live(state, id));
    (
        count(&keywords, KeywordKind::Lucky),
        count(&keywords, KeywordKind::Unlucky),
    )
}

/// Give `id` `keyword` as `grantKeyword` does (§10.4), wherever it is.
fn give(state: &mut GameState, id: &str, keyword: Keyword) {
    run_effect(
        state,
        grant_keyword(json_as(json!({
            "target": { "of": "instance", "instanceId": id },
            "keyword": keyword,
        }))),
        P1,
    );
}

/// The draws a roll of `id`'s net luck plus its controller's Luck takes (`Rng::lucky`, R987).
fn roll_draws(state: &mut GameState, id: &str) -> u32 {
    let id = id.to_string();
    let before = state.rng_cursor;
    run_effect(
        state,
        Effect::new("luckCancelRoll", move |ctx| {
            let me = find_instance(&*ctx.state, &id).cloned();
            let luck = me.map_or(0, |me| lucky_on(&*ctx.state, &me)) + luck_of(&*ctx.state, ctx.controller);
            let _ = ctx.rng.lucky(luck, |rng| rng.int(ROLL_RANGE), Ord::max);
        }),
        P1,
    );
    state.rng_cursor - before
}

/// One Nerf or Buff of `id` at rng `cursor`; its events.
fn tuned_at(state: &mut GameState, id: &str, direction: TuneDirection, cursor: u32) -> Vec<GameEvent> {
    state.rng_cursor = cursor;
    let target = live(state, id);
    let (mut events, mut rng) = events_and_rng(state);
    {
        let mut sink = EngineSink::new(state, &mut events, &mut rng);
        let mut ctx = make_context(&mut sink, None, by(P1));
        tune_once(&mut ctx, &target, direction, true);
    }
    state.rng_cursor = rng.cursor();
    events
}

/// The first cursor's Nerf that gave `id` Unlucky (its X row's only live number on a Lucky 1 card), from
/// `state`.
fn nerfed_with_unlucky(state: &GameState, id: &str) -> GameState {
    (0..SAMPLES)
        .find_map(|cursor| {
            let mut after = state.clone();
            let events = tuned_at(&mut after, id, TuneDirection::Degrade, cursor);
            events
                .iter()
                .any(|event| {
                    matches!(
                        event,
                        GameEvent::Degraded { change: TuningChange::X { key, .. }, .. } if key == "Unlucky"
                    )
                })
                .then_some(after)
        })
        .expect("some Nerf adds Unlucky")
}

/// `id` destroyed and §4.5's check run: in its owner's graveyard.
fn destroyed(s: &mut Scenario, id: &str) {
    run_settled(
        s.state_mut(),
        &[destroy(json_as(
            json!({ "target": { "of": "instance", "instanceId": id } }),
        ))],
        P1,
    );
}

#[test]
fn r6554000_printed_lucky_2_given_unlucky_1_is_lucky_1() {
    let mut s = board(
        "r6554000-two-one",
        json!({ "field": [LUCKY_TWO], "hand": [LUCKY_TWO] }),
    );
    let on_field = s.unit_at(P1, 1).id;
    let in_hand = s.hand(P1)[0].id.clone();
    for id in [&on_field, &in_hand] {
        give(s.state_mut(), id, Keyword::Unlucky { n: ONE });
        assert_eq!(luck_on(s.state(), id), (ONE, 0), "{id}: Lucky 1, no Unlucky");
        assert_eq!(lucky_on(s.state(), &live(s.state(), id)), ONE);
    }
    let unit = unit_view(s.state(), &live(s.state(), &on_field));
    assert_eq!(
        (
            count(&unit.keywords, KeywordKind::Lucky),
            count(&unit.keywords, KeywordKind::Unlucky)
        ),
        (ONE, 0)
    );
    let view = view_for(s.state(), P1);
    let shown = view.you.units[0].as_ref().expect("the Unit in lane 1");
    assert_eq!(count(&shown.keywords, KeywordKind::Lucky), ONE);
    assert_eq!(count(&shown.keywords, KeywordKind::Unlucky), 0);
    let HandView::Cards(hand) = &view.you.hand else {
        panic!("own hand is a list")
    };
    let held = hand
        .iter()
        .find(|card| card.instance_id == in_hand)
        .and_then(|card| card.keywords.clone())
        .expect("the hand card shows its changed keywords (B5 E38)");
    assert_eq!(
        (
            count(&held, KeywordKind::Lucky),
            count(&held, KeywordKind::Unlucky)
        ),
        (ONE, 0)
    );
    assert_eq!(roll_draws(s.state_mut(), &on_field), 2, "Lucky 1: two draws");
}

#[test]
fn r6554000_lucky_1_and_unlucky_1_leave_neither_and_roll_once() {
    let mut s = board("r6554000-one-one", json!({ "field": [LUCKY_ONE] }));
    let id = s.unit_at(P1, 1).id;
    give(s.state_mut(), &id, Keyword::Unlucky { n: ONE });
    assert_eq!(luck_on(s.state(), &id), (0, 0));
    assert_eq!(roll_draws(s.state_mut(), &id), 1, "one plain draw");
}

#[test]
fn r6554000_a_buff_after_a_nerf_brings_no_lucky_back() {
    let s = board("r6554000-buff-after-nerf", json!({ "field": [LUCKY_ONE] }));
    let id = s.unit_at(P1, 1).id;
    let nerfed = nerfed_with_unlucky(s.state(), &id);
    assert_eq!(
        luck_on(&nerfed, &id),
        (0, 0),
        "the Nerf's Unlucky 1 cancelled Lucky 1"
    );
    for cursor in 0..SAMPLES {
        let mut buffed = nerfed.clone();
        tuned_at(&mut buffed, &id, TuneDirection::Upgrade, cursor);
        assert_eq!(luck_on(&buffed, &id), (0, 0), "cursor {cursor}");
    }
}

#[test]
fn r6554000_a_nerf_never_takes_shown_lucky_below_its_floor() {
    let lowers_lucky = |events: &[GameEvent]| {
        events.iter().any(|event| {
            matches!(
                event,
                GameEvent::Degraded { change: TuningChange::X { key, .. }, .. } if key == "Lucky"
            )
        })
    };
    // Lucky 2 less a given Unlucky 1: the Lucky 1 left is at the floor.
    let mut s = board("r6554000-floor", json!({ "field": [LUCKY_TWO, LUCKY_THREE] }));
    let at_floor = s.unit_at(P1, 1).id;
    let above = s.unit_at(P1, 2).id;
    for id in [&at_floor, &above] {
        give(s.state_mut(), id, Keyword::Unlucky { n: ONE });
    }
    assert_eq!(luck_on(s.state(), &at_floor), (ONE, 0));
    assert_eq!(luck_on(s.state(), &above), (TWO, 0));
    let mut lowered_above = false;
    for cursor in 0..SAMPLES {
        let mut state = s.state().clone();
        let events = tuned_at(&mut state, &at_floor, TuneDirection::Degrade, cursor);
        assert!(!lowers_lucky(&events), "cursor {cursor}: {events:?}");
        let mut state = s.state().clone();
        let events = tuned_at(&mut state, &above, TuneDirection::Degrade, cursor);
        if lowers_lucky(&events) {
            lowered_above = true;
            assert_eq!(luck_on(&state, &above), (ONE, 0), "cursor {cursor}");
        }
    }
    assert!(lowered_above, "no Nerf lowered the Lucky 2 left");
}

#[test]
fn r6554000_losing_lucky_never_brings_cancelled_unlucky_back() {
    let mut s = board("r6554000-lose", json!({ "field": [LUCKY_TWO] }));
    let id = s.unit_at(P1, 1).id;
    give(s.state_mut(), &id, Keyword::Unlucky { n: ONE });
    assert_eq!(luck_on(s.state(), &id), (ONE, 0));
    run_effect(
        s.state_mut(),
        lose_keyword(json_as(json!({
            "target": { "of": "instance", "instanceId": id },
            "kind": "Lucky",
        }))),
        P1,
    );
    assert_eq!(
        luck_on(s.state(), &id),
        (0, 0),
        "the cancelled Unlucky stays gone"
    );
}

#[test]
fn r6554000_a_card_given_lucky_in_a_hand_shows_only_the_difference() {
    let mut s = board("r6554000-hand", json!({ "hand": [PLAIN] }));
    let id = s.hand(P1)[0].id.clone();
    give(s.state_mut(), &id, Keyword::Unlucky { n: ONE });
    give(s.state_mut(), &id, Keyword::Lucky { n: THREE });
    assert_eq!(luck_on(s.state(), &id), (TWO, 0));
    let card = live(s.state(), &id);
    assert_eq!(card.granted_keywords, vec![Keyword::Lucky { n: TWO }]);
    assert_eq!(given_lucky_on(&card), TWO, "the given Lucky left (R1438)");
}

#[test]
fn r6554000_luck_adds_at_roll_time_and_is_never_cancelled() {
    let mut s = board("r6554000-luck", json!({ "field": [LUCKY_ONE, CHARM] }));
    let id = s.unit_at(P1, 1).id;
    assert_eq!(luck_of(s.state(), P1), ONE, "PREMISE: Luck 1");
    give(s.state_mut(), &id, Keyword::Unlucky { n: ONE });
    assert_eq!(luck_on(s.state(), &id), (0, 0));
    assert_eq!(luck_of(s.state(), P1), ONE, "Luck stays");
    give(s.state_mut(), &id, Keyword::Unlucky { n: ONE });
    assert_eq!(luck_on(s.state(), &id), (0, ONE));
    assert_eq!(luck_of(s.state(), P1), ONE, "nor does Unlucky cancel Luck");
    assert_eq!(
        roll_draws(s.state_mut(), &id),
        1,
        "Unlucky 1 and Luck 1 net 0 at the roll"
    );
}

#[test]
fn r6554000_leaving_the_field_resets_what_a_given_keyword_cancelled() {
    let mut s = board("r6554000-reset-given", json!({ "field": [LUCKY_TWO] }));
    let id = s.unit_at(P1, 1).id;
    give(s.state_mut(), &id, Keyword::Unlucky { n: ONE });
    assert_eq!(luck_on(s.state(), &id), (ONE, 0));
    destroyed(&mut s, &id);
    assert!(
        matches!(live(s.state(), &id).zone, Zone::Graveyard { .. }),
        "PREMISE: in the graveyard"
    );
    assert_eq!(
        luck_on(s.state(), &id),
        (TWO, 0),
        "R78: its printed Lucky 2 again"
    );
    assert_eq!(live(s.state(), &id).given_luck_cancelled, None);
}

#[test]
fn r6554000_a_nerfs_cancellation_outlasts_leaving_the_field() {
    let s = board("r6554000-reset-nerf", json!({ "field": [LUCKY_ONE] }));
    let id = s.unit_at(P1, 1).id;
    let mut s = s;
    *s.state_mut() = nerfed_with_unlucky(s.state(), &id);
    assert_eq!(luck_on(s.state(), &id), (0, 0));
    destroyed(&mut s, &id);
    assert!(
        matches!(live(s.state(), &id).zone, Zone::Graveyard { .. }),
        "PREMISE: in the graveyard"
    );
    assert_eq!(
        luck_on(s.state(), &id),
        (0, 0),
        "R78 keeps tuning, and what it cancelled with it"
    );
}

#[test]
fn r6554000_a_face_printing_both_reads_as_their_difference() {
    let s = board("r6554000-both", json!({ "field": [BOTH] }));
    let card = s.unit_at(P1, 1);
    assert_eq!(luck_on(s.state(), &card.id), (ONE, 0));
    assert_eq!(lucky_on(s.state(), &card), ONE);
    assert_eq!(card.tuning, None, "the print nets on read, with nothing written");
    let def = catalog::def_of(Some(s.state()), BOTH);
    assert_eq!(
        count(&def.base.keywords, KeywordKind::Unlucky),
        ONE,
        "the shared definition keeps its print"
    );
}
