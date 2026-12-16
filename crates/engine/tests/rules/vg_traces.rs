//! VG Traces (E13; R7767000 to R7767002) on `vg-trace-` fixtures.

use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

use crate::rules::fixtures::harness::{both, setup_catalog};

/// (X) Spell, Mythic, can't be played as itself: "End of turn: Transform this into a random Mythic card".
const TRACE: &str = "vg-trace-mythic";
/// (2) 2/2 Unit, Mythic: a card a Trace may become.
const BRUTE: &str = "vg-trace-brute";
/// (1) Spell, Mythic: a card a Trace may become.
const SPARK: &str = "vg-trace-spark";
/// (1) Spell, Mythic token: never what a Trace becomes (§5.1).
const TOKEN: &str = "vg-trace-token";
/// (0) Spell, Common, for the libraries.
const BLANK: &str = "vg-trace-blank";

const MANA: i32 = 10;
/// The seeds each test rolls the transform on.
const SEEDS: [&str; 6] = ["a", "b", "c", "d", "e", "f"];

fn card(index: u32, id: &str, type_: &str, rarity: &str, cost: Value, token: bool) -> CardDef {
    let face = if type_ == "Unit" {
        json!({ "attack": 2, "health": 2, "keywords": [], "text": id })
    } else {
        json!({ "keywords": [], "text": id })
    };
    json_as(json!({
        "id": id,
        "index": index.to_string(),
        "name": format!("{id} (VG Trace fixture)"),
        "set": "Core",
        "type": type_,
        "tags": [],
        "rarity": rarity,
        "token": token,
        "cost": cost,
        "base": face.clone(),
        "radiant": face,
    }))
}

fn register() {
    setup_catalog();
    let mut catalog: CardDefs = registered_catalog().clone();
    for def in [
        card(7767000, TRACE, "Spell", "Mythic", json!("X"), false),
        card(7767001, BRUTE, "Unit", "Mythic", json!(2), false),
        card(7767002, SPARK, "Spell", "Mythic", json!(1), false),
        card(7767003, TOKEN, "Spell", "Mythic", json!(1), true),
        card(7767004, BLANK, "Spell", "Common", json!(0), false),
    ] {
        catalog.insert(def.id.clone(), def);
    }
    register_catalog(catalog);
    let mut scripts: IndexMap<String, CardScripts> = registered_scripts().clone();
    scripts.insert(
        TRACE.to_string(),
        both(Script {
            static_flags: Some(json_as(json!({ "unplayable": true }))),
            hand_triggers: vec![trace_trigger()],
            ..Script::default()
        }),
    );
    for id in [BRUTE, SPARK, TOKEN, BLANK] {
        scripts.insert(id.to_string(), both(Script::default()));
    }
    register_scripts(scripts);
}

/// p1's main phase holding `hand`, both libraries holding spares.
fn board(seed: &str, hand: Value) -> Scenario {
    register();
    let mut s = scenario(json!({
        "seed": format!("vg-trace-{seed}"),
        "p1": { "hand": hand, "library": [BLANK, BLANK, BLANK], "mana": MANA },
        "p2": { "hand": [], "library": [BLANK, BLANK, BLANK], "mana": MANA },
    }));
    for player in [P1, P2] {
        s.state_mut().players[player].auto_end_turn = Some(false);
    }
    s
}

fn first(s: &Scenario) -> CardInstance {
    s.hand(P1).into_iter().next().expect("p1 holds a card")
}

/// Every non-token Mythic of the registered catalog that can be played as itself: the Trace's pool.
fn pool() -> Vec<String> {
    register();
    let wanted: CatalogQueryArgs = json_as(json!({ "rarity": "Mythic", "token": false }));
    query(&wanted)
        .iter()
        .map(|def| def.id.clone())
        .filter(|id| !never_played_def(id))
        .collect()
}

mod r7767000_unplayable {
    use super::*;

    /// R7767000: no play of a Trace is offered or taken, whatever X.
    #[test]
    fn r7767000_a_trace_is_never_played_as_itself() {
        let mut s = board("a", json!([TRACE]));
        let trace = first(&s).id;
        assert!(!s.can_play(trace.as_str()), "no play is offered");
        s.expect_refused_with(|s| s.play(trace.as_str(), json!({ "x": 1 })), "played as itself");
        let HandView::Cards(hand) = s.view(P1).you.hand else {
            panic!("p1 reads their own hand");
        };
        let reason = hand
            .iter()
            .find(|card| card.instance_id == trace)
            .and_then(|card| card.play_reason.clone());
        assert_eq!(reason.as_deref(), Some("this card can't be played as itself"));
    }
}

mod r7767001_transform {
    use super::*;

    /// R7767001: at its holder's turn end the Trace becomes a random non-token card of its rarity, never one
    /// that can't be played as itself, and the card carries the Trace's text.
    #[test]
    fn r7767001_a_trace_becomes_a_random_card_of_its_rarity_at_its_holders_turn_end() {
        let allowed = pool();
        assert!(allowed.contains(&BRUTE.to_string()) && allowed.contains(&SPARK.to_string()));
        assert!(!allowed.contains(&TRACE.to_string()) && !allowed.contains(&TOKEN.to_string()));
        for seed in SEEDS {
            let mut s = board(seed, json!([TRACE]));
            s.end_turn();
            let became = first(&s);
            assert!(
                allowed.contains(&became.def_id),
                "{seed}: {} is in the pool",
                became.def_id
            );
            assert_eq!(
                trace_of(&became),
                Some((Rarity::Mythic, None)),
                "{seed}: it carries the Trace's text"
            );
        }
    }

    /// R7767001: the card it became transforms again at each of its holder's turn ends, never at the
    /// opponent's.
    #[test]
    fn r7767001_the_card_it_became_transforms_again_only_at_its_holders_turn_end() {
        let mut s = board("a", json!([TRACE]));
        s.end_turn();
        let once = first(&s);
        s.end_turn();
        assert_eq!(first(&s).id, once.id, "the opponent's turn end leaves it");
        s.end_turn();
        let twice = first(&s);
        assert_ne!(twice.id, once.id, "a new card each time (R35)");
        assert!(trace_of(&twice).is_some());
    }

    /// R7767001: a Radiant Trace becomes a Radiant card, and stays Radiant through each transform.
    #[test]
    fn r7767001_a_radiant_trace_makes_radiant_cards() {
        let mut s = board("a", json!([{ "defId": TRACE, "radiant": true }]));
        s.end_turn();
        assert!(first(&s).radiant);
        s.end_turn().end_turn();
        assert!(first(&s).radiant);
    }

    /// R7767001: once played, the card keeps no Trace.
    #[test]
    fn r7767001_the_text_ends_when_the_card_is_played() {
        let seed = (0..SEED_SEARCH_BOUND)
            .map(|n| n.to_string())
            .find(|seed| {
                let mut s = board(seed, json!([TRACE]));
                s.end_turn();
                first(&s).def_id == BRUTE
            })
            .expect("a seed where the Trace becomes the Unit");
        let mut s = board(&seed, json!([TRACE]));
        s.end_turn().end_turn();
        let brute = first(&s).id;
        s.play(brute.as_str(), json!({ "zone": 1 }));
        let landed = s.card(brute.as_str()).clone();
        assert_eq!(landed.zone.z(), ZoneName::Field);
        assert_eq!(trace_of(&landed), None);
    }
}

mod r7767002_kept_cost {
    use super::*;

    /// R7767002: a Trace given a set cost passes it to every card it becomes.
    #[test]
    fn r7767002_a_traces_set_cost_is_kept_through_each_transform() {
        let mut s = board("a", json!([{ "def": TRACE, "costOverride": 0 }]));
        s.end_turn();
        let once = first(&s);
        assert_eq!(
            (once.cost_override, trace_of(&once)),
            (Some(0), Some((Rarity::Mythic, Some(0))))
        );
        s.end_turn().end_turn();
        let twice = first(&s);
        assert_eq!(
            (twice.cost_override, trace_of(&twice)),
            (Some(0), Some((Rarity::Mythic, Some(0))))
        );
        s.end_turn();
        let before = s.state().players[P1].mana.current;
        let zone = (twice.def_id == BRUTE).then_some(1);
        s.play(twice.id.as_str(), json!({ "zone": zone }));
        assert_eq!(s.state().players[P1].mana.current, before, "played for (0)");
    }

    /// R7767002: a Trace without one keeps none; the card it became costs its own price.
    #[test]
    fn r7767002_a_trace_without_a_set_cost_keeps_none() {
        let mut s = board("a", json!([TRACE]));
        s.end_turn();
        assert_eq!(first(&s).cost_override, None);
    }
}
