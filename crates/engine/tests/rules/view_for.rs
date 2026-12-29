//! `view_for`, a player's one window onto a match (SPEC §10.8, BUILD M3-T6).
//!
//! The centerpiece: p1's view of p2's full hand, library and face-down traps names none of them, by a
//! forbidden list taken from the state. The fixtures live here (BUILD §0).

use jackioh_engine::effects::steal::steal;
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

use crate::rules::fixtures::combat::plain;
use crate::rules::fixtures::harness::{
    in_hand, json_of, live, live_mut, matches_object, new_game, own_hand, put_at, set_library, slot, spread,
};

/// Each definition takes the next index.
const FIRST_INDEX: i32 = 1300;

fn def(next_index: &mut i32, name: &str, type_: &str, extra: Value) -> CardDef {
    *next_index += 1;
    let mut literal = json!({
        "id": format!("vf-{name}"),
        "index": (*next_index).to_string(),
        "name": name,
        "set": "Core",
        "type": type_,
        "tags": [],
        "rarity": "Common",
        "token": false,
        "cost": 1,
        "base": { "keywords": [], "text": name },
        "radiant": { "keywords": [], "text": name },
    });
    literal = spread(literal, extra);
    json_as(literal)
}

fn unit(next_index: &mut i32, name: &str, extra: Value) -> CardDef {
    let mut literal = json!({
        "base": { "attack": 2, "health": 3, "keywords": [], "text": name },
        "radiant": { "attack": 4, "health": 6, "keywords": [], "text": name },
    });
    literal = spread(literal, extra);
    def(next_index, name, "Unit", literal)
}

/// Two digits: no secret id prefixes another.
fn pad(n: i32) -> String {
    if n < 10 { format!("0{n}") } else { n.to_string() }
}

struct Defs {
    /// §9.1's hidden zones, own definitions each, so a leak names its zone.
    secret_hand: Vec<CardDef>,
    secret_library: Vec<CardDef>,
    /// The two backrow types §10.8 calls "unknown".
    secret_trap: CardDef,
    secret_field_trap: CardDef,
    /// Under a Stack: dormant (R13, §3.2), and read by both players (R10178000).
    buried_unit: CardDef,
    /// In the backrow, public by §10.8.
    public_field: CardDef,
    /// Buries the secret one (§3.2).
    stack_top: CardDef,
}

fn defs() -> Defs {
    let mut next_index = FIRST_INDEX;
    let secret_hand = (0..HAND_CAP)
        .map(|i| unit(&mut next_index, &format!("secret-hand-{}", pad(i)), json!({})))
        .collect();
    let secret_library = (0..12)
        .map(|i| {
            def(
                &mut next_index,
                &format!("secret-library-{}", pad(i)),
                "Spell",
                json!({}),
            )
        })
        .collect();
    let secret_trap = def(&mut next_index, "secret-trap", "Trap", json!({}));
    let secret_field_trap = def(&mut next_index, "secret-field-trap", "Field Trap", json!({}));
    let buried_unit = unit(
        &mut next_index,
        "buried-unit",
        json!({ "base": { "attack": 9, "health": 9, "keywords": [], "text": "buried" } }),
    );
    let public_field = def(&mut next_index, "public-field", "Field Spell", json!({}));
    let stack_top = unit(
        &mut next_index,
        "stack-top",
        json!({
            "base": { "attack": 1, "health": 1, "keywords": [{ "kind": "Stack" }], "text": "stack" },
            "radiant": { "attack": 2, "health": 2, "keywords": [{ "kind": "Stack" }], "text": "stack" },
        }),
    );
    Defs {
        secret_hand,
        secret_library,
        secret_trap,
        secret_field_trap,
        buried_unit,
        public_field,
        stack_top,
    }
}

impl Defs {
    fn all(&self) -> Vec<CardDef> {
        let mut all: Vec<CardDef> = Vec::new();
        all.extend(self.secret_hand.iter().cloned());
        all.extend(self.secret_library.iter().cloned());
        all.push(self.secret_trap.clone());
        all.push(self.secret_field_trap.clone());
        all.push(self.buried_unit.clone());
        all.push(self.public_field.clone());
        all.push(self.stack_top.clone());
        all
    }
}

/// p1's main phase, turn 3.
fn game(seed: &str) -> GameState {
    let mut state = new_game(seed, None);
    let mut catalog: CardDefs = registered_catalog().clone();
    for d in defs().all() {
        catalog.insert(d.id.clone(), d);
    }
    register_catalog(catalog);
    state.turn = 3;
    state.active = P1;
    state.phase = Phase::Main;
    state
}

/// Its rng starts at the state's cursor; the cursor is not written back.
fn with_sink<T>(state: &mut GameState, f: impl FnOnce(&mut EngineSink<'_>) -> T) -> T {
    let (mut events, mut rng) = events_and_rng(state);
    let mut sink = EngineSink::new(state, &mut events, &mut rng);
    f(&mut sink)
}

fn run(state: &mut GameState, effect: &Effect, options: HookOptions) {
    let (mut events, mut rng) = events_and_rng(state);
    {
        let mut sink = EngineSink::new(state, &mut events, &mut rng);
        let options = HookOptions {
            controller: options.controller.or(Some(P1)),
            ..options
        };
        let mut ctx = make_context(&mut sink, None, options);
        (effect.apply)(&mut ctx);
    }
    state.rng_cursor = rng.cursor();
}

fn serialized(view: &PlayerView) -> String {
    serde_json::to_string(view).expect("a view serializes")
}

fn quoted(id: &str) -> String {
    format!("\"{id}\"")
}

fn expect_match(actual: &Value, expected: Value) {
    assert!(
        matches_object(actual, &expected),
        "expected {actual} to match {expected}"
    );
}

/// An absent field is an absent key.
fn keys_of(value: &Value) -> Vec<String> {
    value
        .as_object()
        .map(|object| object.keys().cloned().collect())
        .unwrap_or_default()
}

fn event(literal: Value) -> GameEvent {
    json_as(literal)
}

/// This viewer's own prompt (§10.6).
fn own_options(view: &PlayerView) -> PendingPromptView {
    match view
        .pending
        .as_ref()
        .expect("expected an open prompt in the view")
    {
        PendingView::ForYou(pending) => pending.clone(),
        PendingView::Elsewhere(_) => panic!("that prompt belongs to the other player"),
    }
}

/// Straight into `graveyard` or `exile`, both public (§10.8).
fn put_in_pile(state: &mut GameState, def_id: &str, player: PlayerId, pile: ZoneName) -> CardInstance {
    let zone = Zone::pile(pile, player).expect("a pile zone");
    let card = new_instance(state, def_id, player, zone);
    match pile {
        ZoneName::Graveyard => state.players[player].graveyard.push(card.clone()),
        ZoneName::Exile => state.players[player].exile.push(card.clone()),
        other => panic!("put_in_pile takes graveyard or exile, not {other}"),
    }
    card
}

/// Nothing services it: this file is about the view (§10.6).
fn inert_resume() -> Resume {
    Resume {
        def_id: String::new(),
        hook: "resume".to_string(),
        step: "none".to_string(),
        radiant: false,
        instance_id: None,
        data: IndexMap::new(),
    }
}

fn mode_option(option: &str) -> PromptOption {
    PromptOption {
        key: format!("mode:{option}"),
        label: option.to_string(),
        selection: Selection::Mode {
            option: option.to_string(),
        },
        cost: None,
        radiant: None,
    }
}

mod view_for_10_8_m3_t6 {
    use super::*;

    #[test]
    fn section_10_8_names_nothing_in_the_opponents_hand_library_or_face_down_backrow_derived_from_the_state()
    {
        let d = defs();
        let mut state = game("hidden-information");

        // p2 fills the zones §9.1 hides.
        let their_hand: Vec<CardInstance> = d
            .secret_hand
            .iter()
            .map(|def| in_hand(&mut state, &def.id, P2, 1).remove(0))
            .collect();
        let library_ids: Vec<String> = d.secret_library.iter().map(|def| def.id.clone()).collect();
        let their_library = set_library(&mut state, P2, &library_ids);
        let their_traps = [
            put_at(&mut state, &d.secret_trap.id, slot(P2, Row::Backrow, 1)),
            put_at(&mut state, &d.secret_field_trap.id, slot(P2, Row::Backrow, 2)),
        ];
        assert_eq!(their_hand.len(), HAND_CAP as usize);

        // Public cards too, or an empty view passes.
        let my_hand = in_hand(&mut state, &plain.id, P1, 3);
        let their_unit = put_at(&mut state, &plain.id, slot(P2, Row::Units, 1));
        let their_field = put_at(&mut state, &d.public_field.id, slot(P2, Row::Backrow, 3));

        // §10.3's events are filtered like the zones: a `drawn` of a card now in p2's hand hides it from p1
        // (§9.1, §10.8's "last N events").
        let drawn = their_hand[0].clone();
        state.applied = vec![AppliedAction {
            nonce: "hidden-1".to_string(),
            events: vec![event(json!({
                "type": "drawn", "player": "p2", "instanceId": drawn.id, "defId": drawn.def_id,
            }))],
            causes: Vec::new(),
        }];

        // Taken from the state, never a literal.
        let mut forbidden: IndexSet<String> = IndexSet::new();
        for card in state
            .players
            .p2
            .hand
            .iter()
            .chain(state.players.p2.library.iter())
        {
            forbidden.insert(card.id.clone());
            forbidden.insert(card.def_id.clone());
        }
        for card in state.players.p2.backrow.iter().flatten() {
            let type_ = def_of(Some(&state), &card.def_id).type_;
            if card.face_up == Some(true) || (type_ != CardType::Trap && type_ != CardType::FieldTrap) {
                continue;
            }
            forbidden.insert(card.id.clone());
            forbidden.insert(card.def_id.clone());
        }
        // The list is not quietly empty.
        assert_eq!(
            forbidden.len(),
            2 * (their_hand.len() + their_library.len() + their_traps.len())
        );

        let view = view_for(&state, P1);
        let text = serialized(&view);
        for id in &forbidden {
            assert!(!text.contains(&quoted(id)), "p1's view names {id}");
        }

        // §10.8's positive half.
        assert_eq!(
            own_hand(&view)
                .iter()
                .map(|card| card.instance_id.clone())
                .collect::<Vec<_>>(),
            my_hand.iter().map(|card| card.id.clone()).collect::<Vec<_>>()
        );
        assert_eq!(view.opponent.hand, HandView::Count { count: HAND_CAP });
        assert_eq!(view.you.library_count, state.players.p1.library.len() as i32);
        assert_eq!(view.opponent.library_count, their_library.len() as i32);
        // Units are public; traps are markers, the Field Spell is not.
        let v = json_of(&view);
        expect_match(
            &v["opponent"]["units"][0],
            json!({ "defId": their_unit.def_id, "attack": 3, "health": 3, "buried": 0 }),
        );
        assert_eq!(
            v["opponent"]["backrow"][0],
            json!({ "faceDown": true, "cost": 1 })
        );
        assert_eq!(
            v["opponent"]["backrow"][1],
            json!({ "faceDown": true, "cost": 1 })
        );
        expect_match(
            &v["opponent"]["backrow"][2],
            json!({
                "faceDown": false,
                "defId": d.public_field.id,
                "instanceId": their_field.id,
                "type": "Field Spell",
            }),
        );
        // The redacted event keeps its cue and place (§10.10).
        assert_eq!(view.events.len(), 1);
        assert_eq!(view.events[0].event_type(), GameEventType::Drawn);

        let their_view = view_for(&state, P2);
        assert_eq!(
            own_hand(&their_view)
                .iter()
                .map(|card| card.def_id.clone())
                .collect::<Vec<_>>(),
            their_hand
                .iter()
                .map(|card| card.def_id.clone())
                .collect::<Vec<_>>()
        );
        assert_eq!(
            their_view.opponent.hand,
            HandView::Count {
                count: my_hand.len() as i32
            }
        );
        expect_match(
            &json_of(&their_view)["you"]["backrow"][0],
            json!({ "faceDown": false, "defId": d.secret_trap.id }),
        );
    }

    #[test]
    fn section_10_8_the_viewers_own_hand_travels_in_full_and_in_order_and_the_opponents_as_a_count() {
        let d = defs();
        let mut state = game("hands");
        let mine = in_hand(&mut state, &plain.id, P1, 2);
        live_mut(&mut state, &mine[1].id).radiant = true;
        let theirs = in_hand(&mut state, &d.secret_trap.id, P2, 4);

        let view = view_for(&state, P1);
        expect_match(
            &json_of(own_hand(&view)),
            json!([
                { "instanceId": mine[0].id, "defId": plain.id, "radiant": false, "cost": 1 },
                { "instanceId": mine[1].id, "defId": plain.id, "radiant": true, "cost": 1 },
            ]),
        );
        assert_eq!(own_hand(&view).len(), mine.len());
        assert_eq!(
            view.opponent.hand,
            HandView::Count {
                count: theirs.len() as i32
            }
        );
        assert_eq!(keys_of(&json_of(&view.opponent.hand)), vec!["count".to_string()]);
    }

    #[test]
    fn section_9_1_sends_both_libraries_as_a_count_and_no_library_cards_instance_reaches_either_players_view()
    {
        let d = defs();
        let mut state = game("libraries");
        let library_ids: Vec<String> = d.secret_library.iter().map(|def| def.id.clone()).collect();
        let their_library = set_library(&mut state, P2, &library_ids);
        let my_library = state.players.p1.library.clone();
        assert!(!my_library.is_empty());

        let mine = serialized(&view_for(&state, P1));
        let theirs = serialized(&view_for(&state, P2));

        assert_eq!(view_for(&state, P1).you.library_count, my_library.len() as i32);
        assert_eq!(
            view_for(&state, P1).opponent.library_count,
            their_library.len() as i32
        );
        // Library order is hidden from both: the owner's library is an unordered list (R310); the opponent's
        // never ships.
        for card in &my_library {
            assert!(!mine.contains(&quoted(&card.id)));
            assert!(!theirs.contains(&quoted(&card.id)));
        }
        for card in &their_library {
            assert!(!mine.contains(&quoted(&card.id)));
            assert!(!mine.contains(&quoted(&card.def_id)));
            assert!(!theirs.contains(&quoted(&card.id)));
        }
    }

    #[test]
    fn section_10_8_sends_both_graveyards_and_both_exile_piles_in_full() {
        let d = defs();
        let mut state = game("graveyards");
        let my_grave = put_in_pile(&mut state, &d.secret_library[0].id, P1, ZoneName::Graveyard);
        let my_exile = put_in_pile(&mut state, &d.secret_library[1].id, P1, ZoneName::Exile);
        let their_grave = put_in_pile(&mut state, &d.secret_library[2].id, P2, ZoneName::Graveyard);
        let their_exile = put_in_pile(&mut state, &d.secret_library[3].id, P2, ZoneName::Exile);

        for viewer in [P1, P2] {
            let view = view_for(&state, viewer);
            let (own, other) = if viewer == P1 {
                (&view.you, &view.opponent)
            } else {
                (&view.opponent, &view.you)
            };
            expect_match(
                &json_of(&own.graveyard),
                json!([{ "instanceId": my_grave.id, "defId": my_grave.def_id, "radiant": false, "cost": 1 }]),
            );
            expect_match(
                &json_of(&own.exile),
                json!([{ "instanceId": my_exile.id, "defId": my_exile.def_id, "radiant": false, "cost": 1 }]),
            );
            assert_eq!(
                other
                    .graveyard
                    .iter()
                    .map(|card| card.def_id.clone())
                    .collect::<Vec<_>>(),
                vec![their_grave.def_id.clone()]
            );
            assert_eq!(
                other
                    .exile
                    .iter()
                    .map(|card| card.def_id.clone())
                    .collect::<Vec<_>>(),
                vec![their_exile.def_id.clone()]
            );
        }
    }

    #[test]
    fn r351_a_face_down_trap_shows_its_cost_to_both_players_and_its_controllers_view_marks_it_unrevealed() {
        let d = defs();
        let mut state = game("face-down-cost");
        let trap = put_at(&mut state, &d.secret_trap.id, slot(P2, Row::Backrow, 1));
        let field_trap = put_at(&mut state, &d.secret_field_trap.id, slot(P2, Row::Backrow, 2));
        let field = put_at(&mut state, &d.public_field.id, slot(P2, Row::Backrow, 3));

        let mine = json_of(view_for(&state, P1));
        let theirs = json_of(view_for(&state, P2));
        let cost = effective_cost(&state, &live(&state, &trap.id), Default::default());
        assert_eq!(
            mine["opponent"]["backrow"][0],
            json!({ "faceDown": true, "cost": cost })
        );
        expect_match(
            &theirs["you"]["backrow"][0],
            json!({ "faceDown": false, "cost": cost, "unrevealed": true }),
        );
        // The card's own number: a costMod moves it for both (R65).
        live_mut(&mut state, &trap.id).cost_mod = 2;
        let cost = effective_cost(&state, &live(&state, &trap.id), Default::default());
        assert_eq!(
            json_of(view_for(&state, P1))["opponent"]["backrow"][0],
            json!({ "faceDown": true, "cost": cost })
        );
        expect_match(
            &json_of(view_for(&state, P2))["you"]["backrow"][0],
            json!({ "cost": cost }),
        );

        // A fired Field Trap is public, read in full by both (R33).
        expect_match(&theirs["you"]["backrow"][1], json!({ "unrevealed": true }));
        live_mut(&mut state, &field_trap.id).face_up = Some(true);
        assert!(
            json_of(view_for(&state, P2))["you"]["backrow"][1]
                .get("unrevealed")
                .is_none()
        );
        expect_match(
            &json_of(view_for(&state, P1))["opponent"]["backrow"][1],
            json!({ "faceDown": false, "defId": d.secret_field_trap.id }),
        );
        // A Field Spell is never unrevealed.
        assert!(
            json_of(view_for(&state, P2))["you"]["backrow"][2]
                .get("unrevealed")
                .is_none()
        );
        assert!(!field.id.is_empty());
    }

    #[test]
    fn section_10_8_makes_a_backrow_field_spell_public_and_a_backrow_trap_unknown_to_the_opponent() {
        let d = defs();
        let mut state = game("backrow-types");
        let field = put_at(&mut state, &d.public_field.id, slot(P2, Row::Backrow, 1));
        let trap = put_at(&mut state, &d.secret_trap.id, slot(P2, Row::Backrow, 2));
        let field_trap = put_at(&mut state, &d.secret_field_trap.id, slot(P2, Row::Backrow, 3));
        live_mut(&mut state, &trap.id).counters.grade = Some(2);

        let mine = view_for(&state, P1);
        let mine_json = json_of(&mine);
        expect_match(
            &mine_json["opponent"]["backrow"][0],
            json!({
                "faceDown": false,
                "instanceId": field.id,
                "defId": d.public_field.id,
                "type": "Field Spell",
            }),
        );
        // Both trap types are "unknown": §10.8 grants the non-controller only that the zone is occupied and
        // its cost (R351).
        assert_eq!(
            mine_json["opponent"]["backrow"][1],
            json!({ "faceDown": true, "cost": 1 })
        );
        assert_eq!(
            mine_json["opponent"]["backrow"][2],
            json!({ "faceDown": true, "cost": 1 })
        );
        for marker in [
            &mine_json["opponent"]["backrow"][1],
            &mine_json["opponent"]["backrow"][2],
        ] {
            for field in ["instanceId", "defId", "type", "counters", "radiant"] {
                assert!(!keys_of(marker).contains(&field.to_string()));
            }
        }
        assert!(mine.opponent.backrow[3].is_none());

        // Their controller reads both, grade counter too (§10.1).
        let theirs = json_of(view_for(&state, P2));
        expect_match(
            &theirs["you"]["backrow"][1],
            json!({
                "faceDown": false,
                "instanceId": trap.id,
                "defId": d.secret_trap.id,
                "type": "Trap",
                "counters": { "grade": 2 },
            }),
        );
        expect_match(
            &theirs["you"]["backrow"][2],
            json!({
                "faceDown": false,
                "instanceId": field_trap.id,
                "defId": d.secret_field_trap.id,
                "type": "Field Trap",
            }),
        );
    }

    #[test]
    fn r33_a_stolen_trap_becomes_visible_to_its_thief_and_hidden_from_its_owner_though_ownership_is_unchanged()
     {
        let d = defs();
        let mut state = game("r33-steal");
        let hidden = put_at(&mut state, &d.secret_trap.id, slot(P2, Row::Backrow, 1));

        // Before the steal.
        expect_match(
            &json_of(view_for(&state, P2))["you"]["backrow"][0],
            json!({ "faceDown": false, "defId": d.secret_trap.id }),
        );
        assert_eq!(
            json_of(view_for(&state, P1))["opponent"]["backrow"][0],
            json!({ "faceDown": true, "cost": 1 })
        );
        assert!(!serialized(&view_for(&state, P1)).contains(&quoted(&d.secret_trap.id)));

        run(
            &mut state,
            &steal(json_as(json!({ "instanceId": hidden.id }))),
            HookOptions {
                controller: Some(P1),
                ..Default::default()
            },
        );

        // R33: control moved, ownership did not; the view follows control.
        let stolen = live(&state, &hidden.id);
        assert_eq!(stolen.controller, P1);
        assert_eq!(stolen.owner, P2);
        assert_eq!(stolen.face_up, None);
        expect_match(
            &json_of(view_for(&state, P1))["you"]["backrow"][0],
            json!({ "faceDown": false, "instanceId": hidden.id, "defId": d.secret_trap.id }),
        );
        assert_eq!(
            json_of(view_for(&state, P2))["opponent"]["backrow"][0],
            json!({ "faceDown": true, "cost": 1 })
        );
        // The old controller sees nothing.
        assert!(!serialized(&view_for(&state, P2)).contains(&quoted(&d.secret_trap.id)));
        assert!(!serialized(&view_for(&state, P2)).contains(&quoted(&hidden.id)));
    }

    #[test]
    fn r33_a_field_trap_that_has_fired_is_face_up_to_both_players() {
        let d = defs();
        let mut state = game("r33-fired");
        let fired = put_at(&mut state, &d.secret_field_trap.id, slot(P2, Row::Backrow, 2));
        assert_eq!(
            json_of(view_for(&state, P1))["opponent"]["backrow"][1],
            json!({ "faceDown": true, "cost": 1 })
        );

        // §10.1 reserves `faceUp` for a fired Field Trap (R33).
        live_mut(&mut state, &fired.id).face_up = Some(true);

        expect_match(
            &json_of(view_for(&state, P1))["opponent"]["backrow"][1],
            json!({
                "faceDown": false,
                "instanceId": fired.id,
                "defId": d.secret_field_trap.id,
                "type": "Field Trap",
            }),
        );
        expect_match(
            &json_of(view_for(&state, P2))["you"]["backrow"][1],
            json!({ "faceDown": false, "defId": d.secret_field_trap.id }),
        );
    }

    #[test]
    fn section_10_8_sends_a_prompts_options_to_its_own_player_only_the_revealed_library_card_included() {
        let mut state = game("prompt-options");
        // §10.8: a revealed library card is only its prompt's option: the opponent sees an open prompt.
        let revealed = state.players.p1.library[0].clone();
        let rest: Vec<CardInstance> = state.players.p1.library[1..].to_vec();
        let pending = with_sink(&mut state, |sink| {
            open_prompt(
                sink,
                OpenPromptArgs {
                    player: P1,
                    kind: PromptKind::Discover,
                    aim: None,
                    prompt: "Put a card from your library into your hand".to_string(),
                    options: vec![PromptOption {
                        key: format!("instance:{}", revealed.id),
                        label: "a card".to_string(),
                        selection: Selection::Instance {
                            instance_id: revealed.id.clone(),
                        },
                        cost: None,
                        radiant: None,
                    }],
                    min: Some(1),
                    max: Some(1),
                    budget: None,
                    owner: None,
                    resume: inert_resume(),
                },
            )
        })
        .expect("expected the discover prompt");

        let mine = view_for(&state, P1);
        let own_pending = own_options(&mine);
        assert_eq!(own_pending.choice_id, pending.id);
        assert_eq!(own_pending.kind, PromptKind::Discover);
        assert_eq!(own_pending.min, 1);
        assert_eq!(own_pending.max, 1);
        assert_eq!(own_pending.prompt, "Put a card from your library into your hand");
        assert_eq!(
            json_of(&own_pending.options),
            json!([{
                "key": format!("instance:{}", revealed.id),
                "label": "a card",
                "instanceId": revealed.id,
                "defId": revealed.def_id,
            }])
        );
        for card in &rest {
            assert!(!serialized(&mine).contains(&quoted(&card.id)));
        }

        // The opponent learns only that a prompt is open, and whose (§10.6, R81).
        let theirs = view_for(&state, P2);
        assert_eq!(
            json_of(&theirs.pending),
            json!({ "forYou": false, "pendingFor": "p1" })
        );
        let text = serialized(&theirs);
        assert!(!text.contains(&quoted(&revealed.id)));
        assert!(!text.contains("a card"));
        assert!(!text.contains("Put a card from your library into your hand"));
    }

    /// p2's pile in unit lane 1: `defs` bottom first, under a Stack Unit; returns the pile, top first.
    fn unit_pile(state: &mut GameState, def_ids: &[&str]) -> Vec<CardInstance> {
        let at = slot(P2, Row::Units, 1);
        let mut pile = vec![put_at(state, def_ids[0], at)];
        for def_id in &def_ids[1..] {
            let mut card = new_instance(state, def_id, P2, Zone::Hand { player: P2 });
            let options = PlaceOnFieldOptions { stack: Some(true) };
            assert!(place_on_field(state, &mut card, at, options));
            pile.insert(0, card);
        }
        pile
    }

    fn p2_unit_seen_by(state: &GameState, viewer: PlayerId) -> Value {
        let view = view_for(state, viewer);
        let side = if viewer == P2 { view.you } else { view.opponent };
        json_of(&side.units[0])
    }

    #[test]
    fn r13_section_3_2_a_stack_pile_acts_by_its_top_card_over_a_count_of_the_cards_beneath() {
        let d = defs();
        let mut state = game("stack");
        let pile = unit_pile(&mut state, &[&d.buried_unit.id, &d.stack_top.id]);
        for viewer in [P1, P2] {
            let seen = p2_unit_seen_by(&state, viewer);
            expect_match(
                &seen,
                json!({ "instanceId": pile[0].id, "defId": d.stack_top.id, "buried": 1, "attack": 1 }),
            );
            assert_eq!(seen["beneath"].as_array().map(Vec::len), Some(1));
        }
    }

    #[test]
    fn r10178000_a_unit_pile_shows_both_seats_every_card_beneath_in_order() {
        let d = defs();
        let mut state = game("stack-beneath");
        let pile = unit_pile(&mut state, &[&d.buried_unit.id, &plain.id, &d.stack_top.id]);
        let middle = live_mut(&mut state, &pile[1].id);
        middle.radiant = true;
        middle.damage = 1;
        middle.buffs.attack = 2;
        middle.buffs.health = 3;
        let shown = unit_view(&state, &live(&state, &pile[1].id));

        for viewer in [P1, P2] {
            let seen = p2_unit_seen_by(&state, viewer);
            assert_eq!(seen["buried"], json!(2), "{viewer}");
            let beneath = seen["beneath"].as_array().cloned().unwrap_or_default();
            assert_eq!(beneath.len(), 2, "{viewer}");
            expect_match(
                &beneath[0],
                json!({
                    "faceDown": false, "type": "Unit", "instanceId": pile[1].id, "defId": plain.id, "radiant": true,
                    "unit": {
                        "instanceId": pile[1].id, "radiant": true, "buried": 0,
                        "attack": shown.attack, "health": shown.health, "maxHealth": shown.max_health,
                    },
                }),
            );
            assert_eq!(shown.health, shown.max_health - 1);
            expect_match(
                &beneath[1],
                json!({
                    "faceDown": false, "instanceId": pile[2].id, "defId": d.buried_unit.id, "radiant": false,
                    "unit": { "attack": 9, "health": 9 },
                }),
            );
            // An entry lists no pile of its own.
            for entry in &beneath {
                assert!(entry.get("beneath").is_none() && entry.get("buried").is_none());
                assert!(entry["unit"].get("beneath").is_none());
            }
        }
        // A pile of one has no list.
        let mut alone = game("stack-alone");
        unit_pile(&mut alone, &[&d.stack_top.id]);
        assert!(p2_unit_seen_by(&alone, P1).get("beneath").is_none());
    }

    #[test]
    fn r10178000_a_card_beneath_carries_no_action_field() {
        let d = defs();
        let mut state = game("stack-no-action");
        state.active = P2;
        let pile = unit_pile(&mut state, &[&plain.id, &d.stack_top.id]);
        for card in &pile {
            live_mut(&mut state, &card.id).summoned_turn = Some(state.turn);
        }
        let top = p2_unit_seen_by(&state, P2);
        // On its controller's own turn the top says it is sick; the card beneath says nothing of acting.
        assert_eq!(top["sick"], json!(true));
        let entry = &top["beneath"][0];
        assert_eq!(entry["unit"]["canAct"], json!(false));
        for key in [
            "activations",
            "modeCards",
            "preview",
            "conditionActive",
            "conditionTargets",
            "attackReason",
            "switchReason",
            "attacks",
            "sick",
            "tallies",
            "auraChain",
            "spellDamage",
        ] {
            assert!(entry.get(key).is_none(), "{key} on the entry");
            assert!(entry["unit"].get(key).is_none(), "{key} on its unit");
        }
    }

    #[test]
    fn r10178000_a_secret_grant_beneath_keeps_its_disguise_for_the_other_seat() {
        let d = defs();
        let mut state = game("stack-secret-grant");
        let pile = unit_pile(&mut state, &[&d.buried_unit.id, &d.stack_top.id]);
        live_mut(&mut state, &pile[1].id).shown_to_opponent = Some(vec![Keyword::Fragile]);
        let fragile = json!([{ "kind": "Fragile" }]);
        assert_eq!(
            p2_unit_seen_by(&state, P1)["beneath"][0]["unit"]["keywords"],
            fragile
        );
        assert_eq!(
            p2_unit_seen_by(&state, P2)["beneath"][0]["unit"]["keywords"],
            json!([])
        );
    }

    #[test]
    fn r79_section_10_8_carries_mana_health_armor_locks_the_phase_the_result_and_the_servers_clock() {
        let mut state = game("scalars");
        state.players.p1.hero = HeroState { health: 12, armor: 3 };
        state.players.p1.mana = ManaState {
            current: 2,
            max: 4,
            next_turn_mod: -1,
            perm_mod: 1,
        };
        state.players.p2.hero = HeroState { health: 21, armor: 0 };
        state.players.p2.fatigue_count = 2;
        lock_zone(&mut state, slot(P2, Row::Backrow, 4));

        let view = view_for(&state, P1);
        assert_eq!(view.viewer, P1);
        assert_eq!(view.turn, 3);
        assert_eq!(view.active, P1);
        assert_eq!(view.phase, Phase::Main);
        expect_match(&json_of(&view.you.hero), json!({ "health": 12, "armor": 3 }));
        expect_match(&json_of(&view.opponent.hero), json!({ "health": 21, "armor": 0 }));
        // Mana is the pair a player spends (§2.3).
        assert_eq!(view.you.mana, ManaView { current: 2, max: 4 });
        assert_eq!(view.opponent.fatigue_count, 2);
        assert!(view.opponent.locks.backrow[3]);
        assert!(!view.opponent.locks.backrow[0]);
        assert!(view.result.is_none());

        // R79: the engine has no clock; the caller passes the server's.
        assert_eq!(
            view_for_with_clock(&state, P1, Some(75_000)).clock_ms,
            Some(75_000)
        );
        assert_eq!(view_for(&state, P1).clock_ms, None);

        state.result = Some(json_as(json!({ "winner": "p1", "reason": "hero-death" })));
        assert_eq!(
            json_of(view_for(&state, P1).result),
            json!({ "winner": "p1", "reason": "hero-death" })
        );
    }

    #[test]
    fn section_10_8_carries_the_last_n_events_for_animation_oldest_first() {
        let mut state = game("events");
        let total = VIEW_EVENT_LIMIT + 5;
        state.applied = (0..total)
            .map(|i| AppliedAction {
                nonce: format!("n{i}"),
                events: vec![event(
                    json!({ "type": "manaChanged", "player": "p1", "current": i, "max": 4 }),
                )],
                causes: Vec::new(),
            })
            .collect();

        let events = view_for(&state, P1).events;
        assert_eq!(events.len(), VIEW_EVENT_LIMIT);
        let current: Vec<i32> = events
            .iter()
            .map(|event| match event {
                GameEvent::ManaChanged { current, .. } => *current,
                _ => -1,
            })
            .collect();
        assert_eq!(
            current,
            (0..VIEW_EVENT_LIMIT)
                .map(|i| (total - VIEW_EVENT_LIMIT + i) as i32)
                .collect::<Vec<_>>()
        );

        // A short history travels whole; an empty one is `[]`.
        state.applied = vec![AppliedAction {
            nonce: "one".to_string(),
            events: vec![event(json!({ "type": "turnStarted", "player": "p2", "turn": 4 }))],
            causes: Vec::new(),
        }];
        assert_eq!(
            json_of(&view_for(&state, P1).events),
            json!([{ "type": "turnStarted", "player": "p2", "turn": 4 }])
        );
        state.applied = vec![];
        assert_eq!(json_of(&view_for(&state, P1).events), json!([]));
    }

    #[test]
    fn r168_section_10_8s_n_is_a_floor_one_actions_own_event_burst_is_never_truncated() {
        let mut state = game("burst");

        // §10.8's window is the client's only animation channel (BUILD M5-T4), so an action over
        // `VIEW_EVENT_LIMIT` keeps its front: #96 My Pawn's cancel plus the §10.7 AI turn is 38 events.
        let head: Vec<GameEvent> = vec![
            event(
                json!({ "type": "attackDeclared", "attackerId": "atk", "targetId": "hero-p2", "forced": false }),
            ),
            event(json!({
                "type": "attackCancelled", "attackerId": "atk", "targetId": "hero-p2", "byInstanceId": "trap",
            })),
        ];
        let tail: Vec<GameEvent> = (0..VIEW_EVENT_LIMIT + 4)
            .map(|i| event(json!({ "type": "manaChanged", "player": "p1", "current": i, "max": 4 })))
            .collect();
        let burst: Vec<GameEvent> = head.iter().chain(tail.iter()).cloned().collect();
        state.applied = vec![AppliedAction {
            nonce: "burst".to_string(),
            events: burst.clone(),
            causes: Vec::new(),
        }];

        let events = view_for(&state, P1).events;
        assert_eq!(events.len(), head.len() + tail.len());
        let types: Vec<GameEventType> = events.iter().map(GameEvent::event_type).collect();
        assert!(types.contains(&GameEventType::AttackDeclared));
        assert!(types.contains(&GameEventType::AttackCancelled));

        // Older actions are still trimmed (§9.3's `NONCE_HISTORY`).
        state.applied = vec![
            AppliedAction {
                nonce: "old".to_string(),
                events: vec![event(json!({ "type": "turnStarted", "player": "p2", "turn": 1 }))],
                causes: Vec::new(),
            },
            AppliedAction {
                nonce: "burst".to_string(),
                events: burst,
                causes: Vec::new(),
            },
        ];
        let with_history = view_for(&state, P1).events;
        assert_eq!(with_history.len(), head.len() + tail.len());
        assert!(
            !with_history
                .iter()
                .map(GameEvent::event_type)
                .any(|t| t == GameEventType::TurnStarted)
        );
    }

    fn drawn_for(state: &GameState, viewer: PlayerId, player: PlayerId) -> Value {
        let events = view_for(state, viewer).events;
        // Redacted, not dropped: both viewers see both draws.
        assert_eq!(events.len(), 2);
        let found = events
            .iter()
            .find(|event| matches!(event, GameEvent::Drawn { player: drawer, .. } if *drawer == player));
        match found {
            Some(found) => json_of(found),
            None => panic!("no {player} draw in {viewer}'s view"),
        }
    }

    #[test]
    fn r97_redacts_an_event_that_names_a_card_the_viewer_may_not_read_rather_than_dropping_it() {
        let mut state = game("r97-redaction");
        // §11 names the sentinel: the string is part of the ruling.
        assert_eq!(HIDDEN_ID, "hidden");

        let theirs = in_hand(&mut state, &plain.id, P2, 1).remove(0);
        let mine = in_hand(&mut state, &plain.id, P1, 1).remove(0);
        state.applied = vec![AppliedAction {
            nonce: "r97".to_string(),
            events: vec![
                event(
                    json!({ "type": "drawn", "player": "p2", "instanceId": theirs.id, "defId": theirs.def_id }),
                ),
                event(
                    json!({ "type": "drawn", "player": "p1", "instanceId": mine.id, "defId": mine.def_id }),
                ),
            ],
            causes: Vec::new(),
        }];

        assert_eq!(
            drawn_for(&state, P1, P2),
            json!({ "type": "drawn", "player": "p2", "instanceId": HIDDEN_ID, "defId": HIDDEN_ID })
        );
        // p1's own draw is never redacted.
        assert_eq!(
            drawn_for(&state, P1, P1),
            json!({ "type": "drawn", "player": "p1", "instanceId": mine.id, "defId": mine.def_id })
        );
        expect_match(
            &drawn_for(&state, P2, P2),
            json!({ "instanceId": theirs.id, "defId": theirs.def_id }),
        );

        // R97: readability follows where the card sits *now*.
        state.players.p2.hand.retain(|card| card.id != theirs.id);
        let mut played = theirs.clone();
        assert!(place_on_field(
            &mut state,
            &mut played,
            slot(P2, Row::Units, 1),
            Default::default(),
        ));
        assert_eq!(
            drawn_for(&state, P1, P2),
            json!({ "type": "drawn", "player": "p2", "instanceId": theirs.id, "defId": theirs.def_id })
        );

        // A unit bounced into the enemy hand stops reading.
        let mut bounced = state.players.p2.units[0]
            .take()
            .and_then(|mut pile| {
                if pile.is_empty() {
                    None
                } else {
                    Some(pile.remove(0))
                }
            })
            .expect("the unit p2 just placed");
        bounced.zone = Zone::Hand { player: P2 };
        state.players.p2.hand.push(bounced);
        state.applied = vec![AppliedAction {
            nonce: "r97-bounce".to_string(),
            events: vec![event(json!({
                "type": "bounced", "instanceId": theirs.id, "defId": theirs.def_id, "owner": "p2",
            }))],
            causes: Vec::new(),
        }];
        assert_eq!(
            json_of(&view_for(&state, P1).events[0]),
            json!({ "type": "bounced", "instanceId": HIDDEN_ID, "defId": HIDDEN_ID, "owner": "p2" })
        );
        expect_match(
            &json_of(&view_for(&state, P2).events[0]),
            json!({ "instanceId": theirs.id }),
        );
    }

    #[test]
    fn r97_never_reads_a_card_in_a_library_and_blanks_a_shuffled_in_cards_slot_for_both_players() {
        let mut state = game("r97-library");
        let in_library = state.players.p1.library[3].clone();
        state.applied = vec![AppliedAction {
            nonce: "r97-shuffle".to_string(),
            events: vec![event(json!({
                "type": "shuffledIn",
                "player": "p1",
                "instanceId": in_library.id,
                "defId": in_library.def_id,
                "position": 3,
            }))],
            causes: Vec::new(),
        }];

        // No event reads a library card, owner included (§9.1, R310).
        for viewer in [P1, P2] {
            let event = view_for(&state, viewer).events[0].clone();
            assert_eq!(event.event_type(), GameEventType::ShuffledIn);
            let GameEvent::ShuffledIn {
                instance_id,
                def_id,
                position,
                ..
            } = event
            else {
                continue;
            };
            assert_eq!(instance_id, HIDDEN_ID);
            assert_eq!(def_id, HIDDEN_ID);
            // §9.1 hides library order from every player.
            assert_ne!(position, 3);
        }
        let as_owner = json_of(&view_for(&state, P1).events[0]);
        let as_opponent = json_of(&view_for(&state, P2).events[0]);
        assert_eq!(as_owner, as_opponent);
    }

    #[test]
    fn section_10_6_tells_each_player_only_that_a_prompt_is_open_when_it_is_not_theirs() {
        let mut state = game("pending-for");
        with_sink(&mut state, |sink| {
            open_prompt(
                sink,
                OpenPromptArgs {
                    player: P2,
                    kind: PromptKind::Mode,
                    aim: None,
                    prompt: "Choose one".to_string(),
                    options: vec![mode_option("burn"), mode_option("freeze")],
                    min: None,
                    max: None,
                    budget: None,
                    owner: None,
                    resume: inert_resume(),
                },
            )
        });

        assert_eq!(
            json_of(&view_for(&state, P1).pending),
            json!({ "forYou": false, "pendingFor": "p2" })
        );
        assert_eq!(
            own_options(&view_for(&state, P2))
                .options
                .iter()
                .map(|option| option.key.clone())
                .collect::<Vec<_>>(),
            vec!["mode:burn".to_string(), "mode:freeze".to_string()]
        );
        let text = serialized(&view_for(&state, P1));
        assert!(!text.contains("burn"));
        assert!(!text.contains("freeze"));
    }
}

// R169: the player modifiers (§10.1 `mods`) in the view

mod r169_view_for_player_modifiers_10_1_10_3_modifier_changed {
    use super::*;

    /// As a card script installs it, so the id is the engine's.
    fn install(state: &mut GameState, player: PlayerId, literal: Value) -> PlayerModifier {
        let mut kind = literal;
        let expiry = kind
            .as_object_mut()
            .and_then(|object| object.remove("expiry"))
            .expect("a modifier literal has an expiry");
        let expiry: ModifierExpiry = json_as(expiry);
        let kind: ModifierKind = json_as(kind);
        with_sink(state, |sink| add_modifier(sink, player, expiry, kind))
    }

    #[test]
    fn r169_carries_both_seats_modifiers_as_id_label_in_order_and_nothing_else() {
        let mut state = game("modifiers-both-seats");
        // #77 Professor Curvature, live: discounts the controller's next turn (R48).
        let curvature = install(
            &mut state,
            P1,
            json!({
                "kind": "costDiscount",
                "amount": 1,
                "minCurrentCost": 4,
                "expiry": { "until": "nextTurnOf", "player": "p1", "fromTurn": 1 },
            }),
        );
        // #78 /fullsend's two turn-scoped riders, in Cry order.
        let turn = state.turn;
        let discount = install(
            &mut state,
            P1,
            json!({ "kind": "costDiscount", "amount": 1, "expiry": { "until": "thisTurn", "turn": turn } }),
        );
        let combo = install(
            &mut state,
            P1,
            json!({ "kind": "comboDraw", "amount": 1, "expiry": { "until": "thisTurn", "turn": turn } }),
        );
        // #79 Twinspell on the other seat.
        let echo = install(
            &mut state,
            P2,
            json!({ "kind": "echoNextSpell", "amount": 1, "expiry": { "until": "used" } }),
        );

        let view = view_for(&state, P1);

        assert_eq!(
            view.you
                .modifiers
                .iter()
                .map(|modifier| modifier.id.clone())
                .collect::<Vec<_>>(),
            vec![curvature.id.clone(), discount.id.clone(), combo.id.clone()]
        );
        assert_eq!(
            view.you.modifiers,
            vec![
                ModifierView {
                    id: curvature.id.clone(),
                    label: "(4)+ Cost cards cost (1) less".to_string()
                },
                ModifierView {
                    id: discount.id.clone(),
                    label: "Your cards cost 1 less".to_string()
                },
                ModifierView {
                    id: combo.id.clone(),
                    label: "Your cards gain \"Combo: draw 1\"".to_string()
                },
            ]
        );
        // §10.8: `modifierChanged` is public both ways, so the opponent's list travels too.
        assert_eq!(
            view.opponent.modifiers,
            vec![ModifierView {
                id: echo.id.clone(),
                label: "Next Spell gains Echo +1".to_string()
            }]
        );

        let theirs = view_for(&state, P2);
        assert_eq!(theirs.you.modifiers, view.opponent.modifiers);
        assert_eq!(theirs.opponent.modifiers, view.you.modifiers);

        for modifier in view.you.modifiers.iter().chain(view.opponent.modifiers.iter()) {
            let mut keys = keys_of(&json_of(modifier));
            keys.sort();
            assert_eq!(keys, vec!["id".to_string(), "label".to_string()]);
        }
    }

    #[test]
    fn r169_a_board_with_no_modifiers_carries_an_empty_list_on_both_seats() {
        let view = view_for(&game("modifiers-empty"), P1);
        assert_eq!(view.you.modifiers, Vec::<ModifierView>::new());
        assert_eq!(view.opponent.modifiers, Vec::<ModifierView>::new());
    }

    #[test]
    fn r169_r48_say_so_on_the_badge_while_the_modifier_is_installed_but_not_yet_live() {
        let mut state = game("modifiers-dormant");
        // #77's own turn: `modifier_is_live` is false, no discount yet.
        let turn = state.turn;
        install(
            &mut state,
            P1,
            json!({
                "kind": "costDiscount",
                "amount": 2,
                "minCurrentCost": 4,
                "expiry": { "until": "nextTurnOf", "player": "p1", "fromTurn": turn },
            }),
        );

        // #77's radiant face: 2.
        assert_eq!(
            view_for(&state, P1).you.modifiers[0].label,
            "(4)+ Cost cards cost (2) less (next turn)"
        );

        // p1's next turn: the discount bites.
        state.turn += 2;
        assert_eq!(
            view_for(&state, P1).you.modifiers[0].label,
            "(4)+ Cost cards cost (2) less"
        );
    }

    #[test]
    fn r169_labels_every_player_modifier_kind_from_the_modifier_alone() {
        let mut state = game("modifiers-labels");
        let turn = state.turn;
        install(
            &mut state,
            P1,
            json!({
                "kind": "costDiscount",
                "amount": 1,
                "onlyType": "Spell",
                "oncePerTurn": true,
                "expiry": { "until": "thisTurn", "turn": turn },
            }),
        );
        install(
            &mut state,
            P1,
            json!({ "kind": "radiantFirstCheapCard", "maxCost": 1, "expiry": { "until": "never" } }),
        );
        install(
            &mut state,
            P1,
            json!({ "kind": "quickstrikerDamage", "expiry": { "until": "never" } }),
        );

        assert_eq!(
            view_for(&state, P1)
                .you
                .modifiers
                .iter()
                .map(|modifier| modifier.label.clone())
                .collect::<Vec<_>>(),
            vec![
                // §8 #35 Lunar Eclipse.
                "Next Spell costs 1 less".to_string(),
                // §8 #64 Gifted Program.
                "First card costing 1 or less becomes Radiant".to_string(),
                // §8 #38 Quickstriker.
                "Your cards gain \"Combo X: X damage to the enemy hero\"".to_string(),
            ]
        );
    }

    #[test]
    fn r169_a_modifiers_source_id_never_travels_so_a_badge_cannot_name_a_face_down_card_9_1() {
        let d = defs();
        let mut state = game("modifiers-source");
        // #79 Twinspell keeps its installer's instance (R30): p2's face-down trap, so a leak shows.
        let trap = put_at(&mut state, &d.secret_trap.id, slot(P2, Row::Backrow, 1));
        install(
            &mut state,
            P2,
            json!({ "kind": "echoNextSpell", "amount": 2, "sourceId": trap.id, "expiry": { "until": "used" } }),
        );

        let view = view_for(&state, P1);
        assert_eq!(
            view.opponent.modifiers,
            vec![ModifierView {
                id: state.players.p2.mods[0].id.clone(),
                label: "Next Spell gains Echo +2".to_string(),
            }]
        );
        assert!(!serialized(&view).contains(&quoted(&trap.id)));
        assert!(!serialized(&view).contains(&trap.def_id));
    }
}

// R2646000: the card asking a prompt reaches its chooser only while the chooser may read it

mod r2646000_prompt_source {
    use super::*;

    /// A Choose one for `player`, asked by `resume`'s card.
    fn ask(state: &mut GameState, player: PlayerId, resume: Resume) {
        with_sink(state, |sink| {
            open_prompt(
                sink,
                OpenPromptArgs {
                    player,
                    kind: PromptKind::Mode,
                    aim: None,
                    prompt: "Choose one".to_string(),
                    options: vec![mode_option("burn"), mode_option("freeze")],
                    min: None,
                    max: None,
                    budget: None,
                    owner: None,
                    resume,
                },
            )
        });
    }

    /// `card` asking, Radiant face.
    fn asked_by(card: &CardInstance) -> Resume {
        Resume {
            def_id: card.def_id.clone(),
            instance_id: Some(card.id.clone()),
            radiant: true,
            ..inert_resume()
        }
    }

    #[test]
    fn r2646000_the_chooser_reads_a_visible_asking_card() {
        let d = defs();

        // A public card: the other seat's graveyard.
        let mut state = game("source-public");
        let card = put_in_pile(&mut state, &d.public_field.id, P2, ZoneName::Graveyard);
        ask(&mut state, P1, asked_by(&card));
        let own = own_options(&view_for(&state, P1));
        assert_eq!(own.source_def_id, Some(d.public_field.id.clone()));
        assert_eq!(own.source_radiant, Some(true));
        // The other seat learns only that a prompt is open (§10.6), not who asks.
        let other = serialized(&view_for(&state, P2));
        assert!(!other.contains("sourceDefId"));
        assert!(!other.contains("sourceRadiant"));

        // The chooser may read its own hand.
        let mut state = game("source-own-hand");
        let card = in_hand(&mut state, &d.secret_hand[0].id, P1, 1).remove(0);
        ask(&mut state, P1, asked_by(&card));
        assert_eq!(
            own_options(&view_for(&state, P1)).source_def_id,
            Some(d.secret_hand[0].id.clone())
        );
        let other = serialized(&view_for(&state, P2));
        assert!(!other.contains("sourceDefId"));
        assert!(!other.contains(&d.secret_hand[0].id));
    }

    #[test]
    fn r2646000_a_hidden_asking_card_is_not_named() {
        let d = defs();
        let mut state = game("source-hidden");
        // The asker is in the other seat's hand, hidden from the chooser (§9.1).
        let card = in_hand(&mut state, &d.secret_hand[0].id, P2, 1).remove(0);
        ask(&mut state, P1, asked_by(&card));
        let own = own_options(&view_for(&state, P1));
        assert_eq!(own.source_def_id, None);
        assert_eq!(own.source_radiant, None);
        let text = serialized(&view_for(&state, P1));
        assert!(!text.contains("sourceDefId"));
        assert!(!text.contains("sourceRadiant"));
        assert!(!text.contains(&d.secret_hand[0].id));
    }

    #[test]
    fn r2646000_no_card_no_source() {
        let d = defs();

        // A prompt no card opened.
        let mut state = game("source-none");
        ask(&mut state, P1, inert_resume());
        let own = own_options(&view_for(&state, P1));
        assert_eq!((own.source_def_id, own.source_radiant), (None, None));

        // A card the state no longer holds.
        let mut state = game("source-gone");
        let card = put_in_pile(&mut state, &d.public_field.id, P2, ZoneName::Graveyard);
        state.players[P2].graveyard.clear();
        ask(&mut state, P1, asked_by(&card));
        assert_eq!(own_options(&view_for(&state, P1)).source_def_id, None);

        // A card that has since changed definition.
        let mut state = game("source-changed");
        let card = put_in_pile(&mut state, &d.public_field.id, P2, ZoneName::Graveyard);
        let resume = Resume {
            def_id: d.stack_top.id.clone(),
            ..asked_by(&card)
        };
        ask(&mut state, P1, resume);
        assert_eq!(own_options(&view_for(&state, P1)).source_def_id, None);
    }
}

// R2739000: the other seat learns how many cards a card picker offers, never what, and only when the
// count hides nothing

mod r2739000_the_other_seats_option_count {
    use super::*;
    use jackioh_engine::config::PROMPT_CARD_OPTION_LIMIT;
    use jackioh_engine::prompts::ANSWER_STOP_KEY;

    /// A `kind` prompt for `player` from `resume`'s card, offering `options`.
    fn ask(
        state: &mut GameState,
        player: PlayerId,
        kind: PromptKind,
        options: Vec<PromptOption>,
        resume: Resume,
    ) {
        with_sink(state, |sink| {
            open_prompt(
                sink,
                OpenPromptArgs {
                    player,
                    kind,
                    aim: None,
                    prompt: "Choose one".to_string(),
                    options,
                    min: None,
                    max: None,
                    budget: None,
                    owner: None,
                    resume,
                },
            )
        });
    }

    /// `card` asking, base face.
    fn asked_by(card: &CardInstance) -> Resume {
        Resume {
            def_id: card.def_id.clone(),
            instance_id: Some(card.id.clone()),
            ..inert_resume()
        }
    }

    fn modes(names: &[&str]) -> Vec<PromptOption> {
        names.iter().map(|name| mode_option(name)).collect()
    }

    fn instance_option(card: &CardInstance) -> PromptOption {
        PromptOption {
            key: format!("instance:{}", card.id),
            label: card.def_id.clone(),
            selection: Selection::Instance {
                instance_id: card.id.clone(),
            },
            cost: None,
            radiant: None,
        }
    }

    /// p1's prompt as p2 sees it, as JSON.
    fn seen_by_p2(state: &GameState) -> Value {
        json_of(&view_for(state, P2).pending)
    }

    /// An asker both seats read: p2's own graveyard (§10.8).
    fn public_asker(state: &mut GameState, d: &Defs) -> CardInstance {
        put_in_pile(state, &d.public_field.id, P2, ZoneName::Graveyard)
    }

    #[test]
    fn r2739000_a_discover_shows_the_other_seat_its_count() {
        let d = defs();
        let mut state = game("count-discover");
        let card = public_asker(&mut state, &d);
        ask(
            &mut state,
            P1,
            PromptKind::Discover,
            modes(&["ember-lark", "frost-hare", "tide-owl"]),
            asked_by(&card),
        );
        assert_eq!(
            seen_by_p2(&state),
            json!({ "forYou": false, "pendingFor": "p1", "optionCount": 3 })
        );
        let text = serialized(&view_for(&state, P2));
        for option in ["ember-lark", "frost-hare", "tide-owl"] {
            assert!(!text.contains(option), "{option} reached the other seat");
        }
    }

    #[test]
    fn r2739000_a_short_choose_one_shows_its_count_a_long_one_none() {
        let d = defs();

        let mut state = game("count-mode-short");
        let card = public_asker(&mut state, &d);
        ask(
            &mut state,
            P1,
            PromptKind::Mode,
            modes(&["burn", "freeze"]),
            asked_by(&card),
        );
        assert_eq!(
            seen_by_p2(&state),
            json!({ "forYou": false, "pendingFor": "p1", "optionCount": 2 })
        );

        // A quest's rewards are a card picker like a Choose one (R404).
        let mut state = game("count-reward");
        let card = public_asker(&mut state, &d);
        ask(
            &mut state,
            P1,
            PromptKind::Reward,
            modes(&["a", "b", "c", "d"]),
            asked_by(&card),
        );
        assert_eq!(seen_by_p2(&state)["optionCount"], json!(4));

        // Past the limit, the other seat today's notice.
        let mut state = game("count-mode-long");
        let card = public_asker(&mut state, &d);
        let long: Vec<String> = (0..=PROMPT_CARD_OPTION_LIMIT)
            .map(|at| format!("mode-{at}"))
            .collect();
        let long: Vec<&str> = long.iter().map(String::as_str).collect();
        ask(&mut state, P1, PromptKind::Mode, modes(&long), asked_by(&card));
        assert_eq!(seen_by_p2(&state), json!({ "forYou": false, "pendingFor": "p1" }));
    }

    #[test]
    fn r2739000_a_hidden_asker_or_option_shows_no_count() {
        let d = defs();
        let bare = json!({ "forYou": false, "pendingFor": "p1" });

        // The asker is in the chooser's hand, hidden from the other seat (R81).
        let mut state = game("count-hidden-asker");
        let card = in_hand(&mut state, &d.secret_hand[0].id, P1, 1).remove(0);
        ask(
            &mut state,
            P1,
            PromptKind::Discover,
            modes(&["a", "b", "c"]),
            asked_by(&card),
        );
        assert_eq!(seen_by_p2(&state), bare);

        // A Discover from the chooser's library: the match count is secret (§10.8).
        let mut state = game("count-library");
        let card = public_asker(&mut state, &d);
        let ids: Vec<String> = d.secret_library[..2].iter().map(|def| def.id.clone()).collect();
        let library = set_library(&mut state, P1, &ids);
        ask(
            &mut state,
            P1,
            PromptKind::Discover,
            library.iter().map(instance_option).collect(),
            asked_by(&card),
        );
        assert_eq!(seen_by_p2(&state), bare);

        // A pick from the chooser's hand, as a `hand` prompt and a Discover.
        for kind in [PromptKind::Hand, PromptKind::Discover] {
            let mut state = game("count-hand");
            let card = public_asker(&mut state, &d);
            let hand = in_hand(&mut state, &d.secret_hand[1].id, P1, 2);
            ask(
                &mut state,
                P1,
                kind,
                hand.iter().map(instance_option).collect(),
                asked_by(&card),
            );
            assert_eq!(seen_by_p2(&state), bare, "{kind:?}");
        }

        // A prompt no card asked.
        let mut state = game("count-no-asker");
        ask(
            &mut state,
            P1,
            PromptKind::Discover,
            modes(&["a", "b", "c"]),
            inert_resume(),
        );
        assert_eq!(seen_by_p2(&state), bare);

        // A card since changed definition, as in R2646000.
        let mut state = game("count-changed-asker");
        let card = public_asker(&mut state, &d);
        let resume = Resume {
            def_id: d.stack_top.id.clone(),
            ..asked_by(&card)
        };
        ask(
            &mut state,
            P1,
            PromptKind::Discover,
            modes(&["a", "b", "c"]),
            resume,
        );
        assert_eq!(seen_by_p2(&state), bare);

        // A script reading options off a hidden zone says so; no count.
        let mut state = game("count-secret-script");
        let card = public_asker(&mut state, &d);
        let mut scripts = registered_scripts();
        scripts.insert(
            d.public_field.id.clone(),
            CardScripts {
                base: Script {
                    secret_option_counts: true,
                    ..Script::default()
                },
                radiant: Script::default(),
            },
        );
        register_scripts(scripts);
        ask(
            &mut state,
            P1,
            PromptKind::Mode,
            modes(&["a", "b"]),
            asked_by(&card),
        );
        assert_eq!(seen_by_p2(&state), bare);

        // Cards both seats read (the chooser's graveyard) show the count.
        let mut state = game("count-graveyard");
        let card = public_asker(&mut state, &d);
        let piles: Vec<CardInstance> = d.secret_library[..2]
            .iter()
            .map(|def| put_in_pile(&mut state, &def.id, P1, ZoneName::Graveyard))
            .collect();
        ask(
            &mut state,
            P1,
            PromptKind::Discover,
            piles.iter().map(instance_option).collect(),
            asked_by(&card),
        );
        assert_eq!(
            seen_by_p2(&state),
            json!({ "forYou": false, "pendingFor": "p1", "optionCount": 2 })
        );
    }

    #[test]
    fn r2739000_the_chooser_never_gets_option_count() {
        let d = defs();
        let mut state = game("count-chooser");
        let card = public_asker(&mut state, &d);
        ask(
            &mut state,
            P1,
            PromptKind::Discover,
            modes(&["a", "b", "c"]),
            asked_by(&card),
        );
        assert_eq!(own_options(&view_for(&state, P1)).options.len(), 3);
        assert!(!serialized(&view_for(&state, P1)).contains("optionCount"));
    }

    #[test]
    fn r2739000_an_answer_counts_its_letters_not_its_stop() {
        let d = defs();
        let mut state = game("count-answer");
        let card = public_asker(&mut state, &d);
        let mut options = modes(&["a", "b", "c"]);
        options.push(PromptOption {
            key: ANSWER_STOP_KEY.to_string(),
            label: "Stop".to_string(),
            selection: Selection::None,
            cost: None,
            radiant: None,
        });
        ask(&mut state, P1, PromptKind::Answer, options, asked_by(&card));
        assert_eq!(
            seen_by_p2(&state),
            json!({ "forYou": false, "pendingFor": "p1", "optionCount": 3 })
        );
    }

    /// R7962000: six options are still cards, so the other seat sees six backs; a seventh makes a list.
    #[test]
    fn r7962000_six_options_show_the_other_seat_six_and_seven_none() {
        let d = defs();
        let six = ["a", "b", "c", "d", "e", "f"];
        let seven = ["a", "b", "c", "d", "e", "f", "g"];
        let stop = PromptOption {
            key: ANSWER_STOP_KEY.to_string(),
            label: "Stop".to_string(),
            selection: Selection::None,
            cost: None,
            radiant: None,
        };
        for kind in [PromptKind::Mode, PromptKind::Reward, PromptKind::Answer] {
            for (names, count) in [(&six[..], Some(6)), (&seven[..], None)] {
                let mut state = game("count-six");
                let card = public_asker(&mut state, &d);
                let mut options = modes(names);
                if kind == PromptKind::Answer {
                    options.push(stop.clone());
                }
                ask(&mut state, P1, kind, options, asked_by(&card));
                let expected = match count {
                    Some(count) => json!({ "forYou": false, "pendingFor": "p1", "optionCount": count }),
                    None => json!({ "forYou": false, "pendingFor": "p1" }),
                };
                assert_eq!(seen_by_p2(&state), expected, "{kind:?} of {}", names.len());
            }
        }
        assert_eq!(PROMPT_CARD_OPTION_LIMIT, six.len());
    }
}
