//! #5359's numbered keywords in fusions and grants (§6.1, §6.3 Fuse and Tribute X, R77, R102): a fusion sums
//! each of Armor, Lucky, Unlucky and Durability (R5359002) and Tribute X (R5359003); a granted Durability
//! adds to the card's (R5359004). Fixtures `fuse-num-` from 5359100; Tribute X is `staticFlags.tribute`
//! (R391).

use jackioh_engine::effects::grant_keyword;
use jackioh_engine::float::TRIBUTE_LOWERED_KEY;
use jackioh_engine::play_choices::tribute_cost_of;
use jackioh_engine::query::lucky_on;
use jackioh_engine::subsystems::activate::durability_left;
use jackioh_engine::subsystems::fuse::{FuseArgs, fuse};
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;
use jackioh_engine::view_for::view_for;

use crate::rules::fixtures::harness::{both, live, live_mut, run_effect, run_on_sink, setup_catalog};

/// A (0) 1/5 vanilla: libraries and the field's Tributes.
const PLAIN: &str = "fuse-num-plain";
/// A (0) 1/5 Unit with Lucky 1.
const LUCKY: &str = "fuse-num-lucky";
/// A (0) 1/5 Unit with Durability 1.
const DURABLE: &str = "fuse-num-durable";
/// A (0) 1/5 Unit with Armor 1.
const ARMORED: &str = "fuse-num-armored";
/// A (0) 1/5 Unit with Lucky 1, Armor 1 and Durability 1.
const MIXED: &str = "fuse-num-mixed";
/// A (0) 1/5 Unit with Lucky 2.
const LUCKY_TWO: &str = "fuse-num-lucky-2";
/// A (0) 1/5 Unit with Unlucky 1.
const UNLUCKY: &str = "fuse-num-unlucky";
/// A (0) 3/3 Unit with Tribute 1.
const TRIBUTE_ONE: &str = "fuse-num-tribute-1";
/// A (0) 3/3 Unit with Tribute 2.
const TRIBUTE_TWO: &str = "fuse-num-tribute-2";

/// Each fixture keyword's number, and two fused.
const ONE: i32 = 1;
const TWO: i32 = 2;
const THREE: i32 = 3;

fn card(index: u32, id: &str, stats: (i32, i32), keywords: Vec<Keyword>) -> CardDef {
    let face = |scale: i32| {
        json!({
            "attack": stats.0 * scale,
            "health": stats.1 * scale,
            "keywords": keywords.clone(),
            "text": id,
        })
    };
    json_as(json!({
        "id": id,
        "index": index.to_string(),
        "name": format!("{id} (fused numbers fixture)"),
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

fn defs() -> Vec<CardDef> {
    let unit = (1, 5);
    let tribute_unit = (3, 3);
    vec![
        card(5359100, PLAIN, unit, vec![]),
        card(5359101, LUCKY, unit, vec![Keyword::Lucky { n: ONE }]),
        card(5359102, DURABLE, unit, vec![Keyword::Durability { n: ONE }]),
        card(5359103, ARMORED, unit, vec![Keyword::Armor { n: ONE }]),
        card(
            5359104,
            MIXED,
            unit,
            vec![
                Keyword::Lucky { n: ONE },
                Keyword::Armor { n: ONE },
                Keyword::Durability { n: ONE },
            ],
        ),
        card(5359105, TRIBUTE_ONE, tribute_unit, vec![]),
        card(5359106, TRIBUTE_TWO, tribute_unit, vec![]),
        card(5359107, LUCKY_TWO, unit, vec![Keyword::Lucky { n: TWO }]),
        card(5359108, UNLUCKY, unit, vec![Keyword::Unlucky { n: ONE }]),
    ]
}

/// "Tribute N" (R391) from `staticFlags.tribute`.
fn tribute(n: i32) -> CardScripts {
    both(Script {
        static_flags: Some(StaticFlags {
            tribute: Some(n),
            ..StaticFlags::default()
        }),
        ..Script::default()
    })
}

fn scripts() -> IndexMap<String, CardScripts> {
    let mut all: IndexMap<String, CardScripts> = IndexMap::new();
    for id in [PLAIN, LUCKY, DURABLE, ARMORED, MIXED, LUCKY_TWO, UNLUCKY] {
        all.insert(id.to_string(), both(Script::default()));
    }
    all.insert(TRIBUTE_ONE.to_string(), tribute(ONE));
    all.insert(TRIBUTE_TWO.to_string(), tribute(TWO));
    all
}

/// The fixture catalog (`harness::setup_catalog`) plus this file's cards.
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

/// p1's main phase; setup as given, plain draws, no self-ending turn.
fn board(seed: &str, p1: Value) -> Scenario {
    register();
    let mut p1 = p1;
    if p1.get("library").is_none() {
        p1["library"] = json!([PLAIN, PLAIN, PLAIN, PLAIN]);
    }
    let p2 = json!({ "library": [PLAIN, PLAIN, PLAIN, PLAIN] });
    let mut s = scenario(json!({ "seed": seed, "active": "p1", "p1": p1, "p2": p2 }));
    for player in [P1, P2] {
        s.state_mut().players[player].auto_end_turn = Some(false);
    }
    s
}

/// Two `def` Units in p1's lanes 1 and 2.
fn pair_on_field(seed: &str, def: &str) -> (Scenario, String, String) {
    let s = board(
        seed,
        json!({ "field": [{ "def": def, "lane": 1 }, { "def": def, "lane": 2 }] }),
    );
    let kept = s.unit(P1, 1).expect("no Unit in lane 1").id.clone();
    let other = s.unit(P1, 2).expect("no Unit in lane 2").id.clone();
    (s, kept, other)
}

/// Fuse `ingredient` into `kept`, on the field (`target`, R77) or in hand (`into`, R470): the kept card
/// after.
fn fuse_into(state: &mut GameState, ingredient: &str, kept: &str) -> CardInstance {
    let ingredient = live(state, ingredient);
    let kept = live(state, kept);
    let on_field = kept.zone.z() == ZoneName::Field;
    let (result, _) = run_on_sink(state, |sink| {
        fuse(
            sink,
            FuseArgs {
                ingredients: vec![ingredient],
                target: on_field.then(|| kept.clone()),
                into: (!on_field).then(|| kept.clone()),
                ..FuseArgs::default()
            },
        )
    });
    result.expect("the fusion is made")
}

/// The card's fused definition.
fn fused_def(state: &GameState, card: &CardInstance) -> CardDef {
    catalog::def_of(Some(state), &card.def_id).clone()
}

/// `keywords`' `kind` entries.
fn of_kind(keywords: &[Keyword], kind: KeywordKind) -> Vec<Keyword> {
    keywords
        .iter()
        .filter(|keyword| keyword.kind() == kind)
        .cloned()
        .collect()
}

/// Give `id` `keyword` (R21, §10.4).
fn give(s: &mut Scenario, id: &str, keyword: Value) {
    run_effect(
        s.state_mut(),
        grant_keyword(json_as(
            json!({ "target": { "of": "instance", "instanceId": id }, "keyword": keyword }),
        )),
        P1,
    );
}

mod r5359002_a_fusion_sums_its_numbered_keywords {
    use super::*;

    #[test]
    fn r5359002_lucky_1_fused_with_lucky_1_rolls_lucky_2() {
        let (mut s, kept, other) = pair_on_field("r5359002-lucky", LUCKY);
        let fused = fuse_into(s.state_mut(), &other, &kept);
        let state = s.state();
        assert_eq!(lucky_on(state, &fused), TWO, "Lucky 1 + Lucky 1");
        let def = fused_def(state, &fused);
        assert_eq!(
            def.base.keywords,
            vec![Keyword::Lucky { n: TWO }],
            "one summed entry"
        );
        assert_eq!(def.radiant.keywords, vec![Keyword::Lucky { n: TWO }]);
    }

    #[test]
    fn r5359002_durability_1_fused_with_durability_1_has_2_left_and_a_spent_use_stays_spent() {
        let (mut s, kept, other) = pair_on_field("r5359002-durability", DURABLE);
        let fused = fuse_into(s.state_mut(), &other, &kept);
        assert_eq!(durability_left(s.state(), &fused), Some(TWO));
        assert_eq!(
            fused_def(s.state(), &fused).base.keywords,
            vec![Keyword::Durability { n: TWO }]
        );

        // R5236000: spent Durability stays spent.
        let (mut s, kept, other) = pair_on_field("r5359002-durability-spent", DURABLE);
        live_mut(s.state_mut(), &kept).durability_spent = Some(ONE);
        assert_eq!(
            durability_left(s.state(), &live(s.state(), &kept)),
            Some(0),
            "PREMISE: its one use is spent"
        );
        let fused = fuse_into(s.state_mut(), &other, &kept);
        assert_eq!(fused.durability_spent, Some(ONE));
        assert_eq!(durability_left(s.state(), &fused), Some(ONE));
    }

    #[test]
    fn r5359002_armor_1_fused_with_armor_1_still_has_armor_2() {
        let (mut s, kept, other) = pair_on_field("r5359002-armor", ARMORED);
        let fused = fuse_into(s.state_mut(), &other, &kept);
        let state = s.state();
        assert_eq!(layers::unit_view(state, &fused).armor, TWO);
        assert_eq!(
            fused_def(state, &fused).base.keywords,
            vec![Keyword::Armor { n: TWO }],
            "one summed entry, no longer one per ingredient"
        );
    }

    #[test]
    fn r5359002_r77_granted_lucky_on_two_ingredients_sums_on_the_kept_card() {
        let (mut s, kept, other) = pair_on_field("r5359002-granted", PLAIN);
        for id in [&kept, &other] {
            give(&mut s, id, json!({ "kind": "Lucky", "n": ONE }));
        }
        let fused = fuse_into(s.state_mut(), &other, &kept);
        assert_eq!(fused.granted_keywords, vec![Keyword::Lucky { n: TWO }]);
        assert_eq!(lucky_on(s.state(), &fused), TWO);
    }

    #[test]
    fn r5359002_the_fused_cards_view_prints_one_summed_keyword_each() {
        let (mut s, kept, other) = pair_on_field("r5359002-view", MIXED);
        let fused = fuse_into(s.state_mut(), &other, &kept);
        let view = view_for(s.state(), P1);
        let printed = view
            .defs
            .as_ref()
            .and_then(|defs| defs.get(&fused.def_id))
            .expect("the view carries the fused definition (R243)");
        for keyword in [
            Keyword::Lucky { n: TWO },
            Keyword::Armor { n: TWO },
            Keyword::Durability { n: TWO },
        ] {
            assert_eq!(
                of_kind(&printed.base.keywords, keyword.kind()),
                vec![keyword.clone()],
                "the face prints one {keyword:?}"
            );
        }
        let unit = view.you.units[0].as_ref().expect("the fused Unit in lane 1");
        for keyword in [Keyword::Lucky { n: TWO }, Keyword::Durability { n: TWO }] {
            assert_eq!(
                of_kind(&unit.keywords, keyword.kind()),
                vec![keyword.clone()],
                "the Unit shows one {keyword:?}"
            );
        }
        assert_eq!(unit.armor, TWO);
    }
}

/// R6554000: the fused face still sums both (R5359002); the instance reads their difference.
#[test]
fn r6554000_a_fusion_of_lucky_2_and_unlucky_1_is_lucky_1() {
    let s = board(
        "r6554000-fusion",
        json!({ "field": [{ "def": LUCKY_TWO, "lane": 1 }, { "def": UNLUCKY, "lane": 2 }] }),
    );
    let kept = s.unit(P1, 1).expect("no Unit in lane 1").id.clone();
    let other = s.unit(P1, 2).expect("no Unit in lane 2").id.clone();
    let mut s = s;
    let fused = fuse_into(s.state_mut(), &other, &kept);
    let state = s.state();
    let keywords = layers::card_keywords(state, &fused);
    assert_eq!(
        of_kind(&keywords, KeywordKind::Lucky),
        vec![Keyword::Lucky { n: ONE }]
    );
    assert!(
        of_kind(&keywords, KeywordKind::Unlucky).is_empty(),
        "{keywords:?}"
    );
    assert_eq!(lucky_on(state, &fused), ONE);
    let def = fused_def(state, &fused);
    assert_eq!(
        of_kind(&def.base.keywords, KeywordKind::Unlucky),
        vec![Keyword::Unlucky { n: ONE }]
    );
}

mod r5359003_a_fusions_tribute_x_sums {
    use super::*;

    /// p1 holds `first` and `second`, with three plain field Units to Tribute.
    fn hand_pair(seed: &str, first: &str, second: &str) -> (Scenario, String, String) {
        let s = board(
            seed,
            json!({
                "mana": 4,
                "hand": [first, second],
                "field": [{ "def": PLAIN, "lane": 1 }, { "def": PLAIN, "lane": 2 }, { "def": PLAIN, "lane": 3 }],
            }),
        );
        let hand = s.hand(P1);
        let kept = hand
            .iter()
            .find(|card| card.def_id == first)
            .expect("the first card in hand")
            .id
            .clone();
        let other = hand
            .iter()
            .find(|card| card.def_id == second && card.id != kept)
            .expect("the second card in hand")
            .id
            .clone();
        (s, kept, other)
    }

    fn tribute_counts(s: &Scenario, id: &str) -> Vec<usize> {
        s.plays_of(id)
            .into_iter()
            .filter_map(|action| match action {
                ActionBody::Play { tributes, .. } => Some(tributes.map_or(0, |picked| picked.len())),
                _ => None,
            })
            .collect()
    }

    fn asks(seed: &str, first: &str, second: &str, want: i32) {
        let (mut s, kept, other) = hand_pair(seed, first, second);
        let fused = fuse_into(s.state_mut(), &other, &kept);
        assert_eq!(
            fused.zone,
            Zone::Hand { player: P1 },
            "PREMISE: it stays in the hand"
        );
        assert_eq!(tribute_cost_of(s.state(), &fused), want, "{first} + {second}");
        let counts = tribute_counts(&s, &kept);
        assert!(!counts.is_empty(), "PREMISE: it may be played");
        assert!(
            counts.iter().all(|count| *count == want as usize),
            "every play Tributes {want}: {counts:?}"
        );
        let HandView::Cards(hand) = s.view(P1).you.hand else {
            panic!("p1 reads its own hand");
        };
        let shown = hand
            .into_iter()
            .find(|card| card.instance_id == kept)
            .expect("p1's view lists the card");
        assert_eq!(shown.tribute, Some(want), "the hand card says Tribute {want}");
    }

    #[test]
    fn r5359003_tribute_1_with_1_asks_2_and_2_with_1_asks_3() {
        asks("r5359003-one-one", TRIBUTE_ONE, TRIBUTE_ONE, TWO);
        asks("r5359003-two-one", TRIBUTE_TWO, TRIBUTE_ONE, THREE);
    }

    #[test]
    fn r5359003_r1841003_a_float_still_takes_1_off() {
        let (mut s, kept, other) = hand_pair("r5359003-float", TRIBUTE_ONE, TRIBUTE_ONE);
        fuse_into(s.state_mut(), &other, &kept);
        live_mut(s.state_mut(), &kept)
            .memory
            .insert(TRIBUTE_LOWERED_KEY.to_string(), json!(ONE));
        assert_eq!(tribute_cost_of(s.state(), &live(s.state(), &kept)), TWO - ONE);
    }
}

mod r5359004_a_granted_durability_adds_up {
    use super::*;

    #[test]
    fn r5359004_a_durability_1_card_given_durability_1_twice_has_durability_3() {
        let mut s = board(
            "r5359004-given",
            json!({ "field": [{ "def": DURABLE, "lane": 1 }] }),
        );
        let id = s.unit(P1, 1).expect("no Unit in lane 1").id.clone();
        for _ in 0..TWO {
            give(&mut s, &id, json!({ "kind": "Durability", "n": ONE }));
        }
        let card = live(s.state(), &id);
        assert_eq!(
            card.granted_keywords,
            vec![Keyword::Durability { n: ONE }, Keyword::Durability { n: ONE }],
            "the second grant is kept"
        );
        assert_eq!(durability_left(s.state(), &card), Some(THREE));
        let view = view_for(s.state(), P1);
        let unit = view.you.units[0].as_ref().expect("the Unit in lane 1");
        assert_eq!(
            of_kind(&unit.keywords, KeywordKind::Durability),
            vec![Keyword::Durability { n: THREE }],
            "the view shows one Durability 3"
        );
    }
}
