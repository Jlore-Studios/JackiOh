//! #1347: a Zephyrs that a step casts without playing it, from the graveyard (Spell Tyrant) or at
//! random (Call to Chaos, Jogg's Box), ranks every shipped card as a played one does (§10.7, R29),
//! and the step pays for it once it has run (`announced_surcharge_nodes`): its `cardAnnounced` says
//! what nothing in the action did. A played Zephyrs pays up front instead (`surcharge_nodes`), once.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, register_cards, scenario};

const TYRANT: &str = "classic-056";
const ZEPHYRS: &str = "core-097";
/// (1) Spell: draw 2, heal your hero 2. A cast that ranks nothing.
const STOCKPILE: &str = "core-005";
const DECK: [&str; 4] = [STOCKPILE, STOCKPILE, STOCKPILE, STOCKPILE];

/// The AI's Spell Tyrant asks which Spells of its graveyard to cast: a Zephyrs and a Stockpile.
fn tyrant_asking() -> Scenario {
    register_cards();
    let mut s = scenario(json!({
        "seed": "ai-scorer-casts",
        "p1": { "hand": [TYRANT], "graveyard": [ZEPHYRS, STOCKPILE], "library": DECK, "mana": 5 },
        "p2": { "hand": [STOCKPILE], "library": DECK },
    }));
    s.play(TYRANT, json!({}));
    assert_eq!(
        s.state().pending.as_ref().map(|pending| pending.player_id),
        Some(AI),
        "Spell Tyrant asks"
    );
    s
}

/// The listed answer that casts exactly `def_id`'s card from the graveyard.
fn casting(s: &Scenario, def_id: &str) -> ActionBody {
    let id = s.card(def_id).id.clone();
    legal_actions(s.state(), AI)
        .into_iter()
        .find(|action| {
            matches!(action, ActionBody::Answer { selection, .. }
                if serde_json::to_value(selection).ok() == Some(json!([{ "pick": "instance", "instanceId": id }])))
        })
        .expect("the answer is listed")
}

/// The nodes `simulate` takes for `action` on `state`.
fn nodes_for(state: &GameState, action: &ActionBody) -> usize {
    let counter = create_node_counter(AI_BUDGET.nodes, None);
    simulate(state, AI, action, &counter, Prices::NONE)
        .expect("the counter gives the step a node")
        .expect("the step is accepted");
    counter.used()
}

#[test]
fn a_zephyrs_cast_from_the_graveyard_pays_what_a_played_one_does() {
    let s = tyrant_asking();
    let answer = casting(&s, ZEPHYRS);
    assert_eq!(
        surcharge_nodes(s.state(), AI, &answer),
        0,
        "nothing in the answer says so up front"
    );
    let stepped = reduce_unpiloted(s.state(), &Action::new(answer.clone(), AI, "charge".to_string()));
    assert!(stepped.error.is_none());
    let expensive = AI_SEARCH.expensive_def_nodes as usize;
    assert_eq!(announced_surcharge_nodes(s.state(), &answer, &stepped), expensive);
    assert_eq!(
        nodes_for(s.state(), &answer),
        1 + expensive,
        "the step's node and the ranking's"
    );
}

#[test]
fn a_cast_that_ranks_nothing_pays_its_one_node() {
    let s = tyrant_asking();
    let answer = casting(&s, STOCKPILE);
    let stepped = reduce_unpiloted(s.state(), &Action::new(answer.clone(), AI, "charge".to_string()));
    assert!(stepped.error.is_none());
    assert_eq!(announced_surcharge_nodes(s.state(), &answer, &stepped), 0);
    assert_eq!(nodes_for(s.state(), &answer), 1);
}

#[test]
fn a_played_zephyrs_pays_up_front_and_only_once() {
    register_cards();
    let s = scenario(json!({
        "seed": "ai-scorer-played",
        "p1": { "hand": [ZEPHYRS], "library": DECK, "mana": 5 },
        "p2": { "hand": [STOCKPILE], "library": DECK },
    }));
    let id = s.card(ZEPHYRS).id.clone();
    let play = legal_actions(s.state(), AI)
        .into_iter()
        .find(|action| matches!(action, ActionBody::Play { instance_id, .. } if *instance_id == id))
        .expect("Zephyrs can be played");
    let expensive = AI_SEARCH.expensive_def_nodes as usize;
    assert_eq!(surcharge_nodes(s.state(), AI, &play), expensive);
    let stepped = reduce_unpiloted(s.state(), &Action::new(play.clone(), AI, "charge".to_string()));
    assert_eq!(
        announced_surcharge_nodes(s.state(), &play, &stepped),
        0,
        "the up-front charge paid for it"
    );
    assert_eq!(nodes_for(s.state(), &play), 1 + expensive);
}

/// R4595004: a face-down Zephyrs revealed (`activate` "reveal") runs the ranking a played one does,
/// so it pays the same up front, and only once (the sweep's `sweep2:easy:infiniteassault-048:3`, whose
/// every reveal took a second for one node).
#[test]
fn r4595004_a_face_down_zephyrs_revealed_pays_up_front_and_only_once() {
    register_cards();
    let s = scenario(json!({
        "seed": "r4595004", "turn": 9,
        "p1": { "hand": [ZEPHYRS], "library": DECK, "mana": 5 },
        "p2": { "hand": [STOCKPILE], "library": DECK },
    }));
    // A Spell is never placed on the field by a scenario (§3.2): the hand's Zephyrs is moved to the
    // backrow as a Cloaked set (R783009) leaves it, set two turns ago.
    let mut value = serde_json::to_value(s.state()).expect("the state serializes");
    let mut card = value["players"]["p1"]["hand"][0].take();
    value["players"]["p1"]["hand"] = json!([]);
    card["zone"] = json!({ "z": "field", "player": "p1", "row": "backrow", "lane": 1 });
    card["setAs"] = json!({ "reveal": "cloaked", "setTurn": 7 });
    card["tuning"] = json!({ "addKeywords": [{ "kind": "Cloaked" }] });
    card["summonedTurn"] = json!(7);
    value["players"]["p1"]["backrow"][0] = card;
    let state: GameState = serde_json::from_value(value).expect("the state deserializes");
    let id = s.card(ZEPHYRS).id.clone();
    let reveal = legal_actions(&state, AI)
        .into_iter()
        .find(|action| {
            matches!(action, ActionBody::Activate { instance_id, ability, .. }
                if *instance_id == id && ability.as_deref() == Some("reveal"))
        })
        .expect("the face-down Zephyrs can be revealed");
    let expensive = AI_SEARCH.expensive_def_nodes as usize;
    assert_eq!(surcharge_nodes(&state, AI, &reveal), expensive);
    let stepped = reduce_unpiloted(&state, &Action::new(reveal.clone(), AI, "charge".to_string()));
    assert!(stepped.error.is_none());
    assert_eq!(
        announced_surcharge_nodes(&state, &reveal, &stepped),
        0,
        "the up-front charge paid for it"
    );
    assert_eq!(
        nodes_for(&state, &reveal),
        1 + expensive + event_surcharge_nodes(&stepped)
    );
}

/// R5679000: S #147.2 Wardrum Blob's Start of turn ranks every shipped card for its controller (the
/// helpful cast, R1844002), as a Zephyrs does, so a step that starts the turn of a player whose field
/// holds one pays for that ranking once the step has run.
mod r5679000 {
    use super::*;

    const BLOB: &str = "stinkyscape-147-2";

    /// The AI's turn, a Wardrum Blob face-up in `blob_side`'s backrow.
    fn under_blob(blob_side: &str) -> Scenario {
        register_cards();
        let blob = json!([{ "def": BLOB, "faceUp": true }]);
        let mut setup = json!({
            "seed": "ai-r5679000",
            "p1": { "hand": [STOCKPILE], "library": DECK },
            "p2": { "hand": [STOCKPILE], "library": DECK },
        });
        setup[blob_side]["backrow"] = blob;
        scenario(setup)
    }

    /// The expensive cards the step announced, each paid as a cast (#1347) beside the turn's ranking.
    fn announced_expensive(stepped: &ReduceResult) -> usize {
        stepped
            .events
            .iter()
            .filter(|event| {
                matches!(event, GameEvent::CardAnnounced { def_id, .. }
                    if AI_SEARCH.expensive_def_ids.contains(&def_id.as_str()))
            })
            .count()
    }

    #[test]
    fn r5679000_ending_the_turn_into_an_enemy_wardrum_blobs_start_of_turn_pays_for_its_ranking() {
        let s = under_blob("p2");
        let end = ActionBody::EndTurn;
        assert_eq!(
            surcharge_nodes(s.state(), AI, &end),
            0,
            "nothing in End turn says so up front"
        );
        let stepped = reduce_unpiloted(s.state(), &Action::new(end.clone(), AI, "charge".to_string()));
        assert!(stepped.error.is_none());
        assert!(
            stepped.events.iter().any(|event| matches!(
                event,
                GameEvent::TurnStarted {
                    player: PlayerId::P2,
                    ..
                }
            )),
            "the step starts the Blob's controller's turn"
        );
        let expensive = AI_SEARCH.expensive_def_nodes as usize;
        let charged = announced_surcharge_nodes(s.state(), &end, &stepped);
        assert_eq!(charged, expensive * (1 + announced_expensive(&stepped)));
        assert!(
            nodes_for(s.state(), &end) > charged,
            "the step's node beside the ranking's"
        );
    }

    #[test]
    fn r5679000_a_wardrum_blob_whose_turn_the_step_does_not_start_costs_nothing() {
        let s = under_blob("p1");
        let end = ActionBody::EndTurn;
        let stepped = reduce_unpiloted(s.state(), &Action::new(end.clone(), AI, "charge".to_string()));
        assert!(stepped.error.is_none());
        assert_eq!(announced_surcharge_nodes(s.state(), &end, &stepped), 0);
    }
}
