//! R979000 (issue #979): an unplayable card in the viewer's own hand says why (`CardView.play_reason`,
//! §10.8), as a unit that cannot attack does (`UnitView.attackReason`, R849000): the first refusal in a fixed
//! order (ban, price, zone, Tribute, choices), in the engine's words, read off what `legal_actions` and §10.5
//! step 1 call. The client works nothing out (CLAUDE.md rule 7).
//!
//! Fixtures are `pr-`, from 4700 (BUILD §0); the ban, price, zone and Tribute cases reuse pipeline B's
//! (docs/classic-sets.md B5), the required-target case has its own (`required`, R703). R2975000 (issue #2975)
//! ends the order with the choices' own costs: `pr-pair` (4701) and pipeline A's Ghost.

use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

use crate::rules::fixtures::harness::{in_hand, put, put_at, slot};
use crate::rules::fixtures::play_pipeline_b::{
    five_unit, grave_spell, grave_unit, lobbyist, pb_playing, three_spell, titan, titan_two,
};

/// A Spell with one needed unit pick (R703): unanswerable on an empty board.
fn needed() -> CardDef {
    json_as(json!({
        "id": "pr-needed",
        "index": "4700",
        "name": "needed (playReason)",
        "set": "Core",
        "type": "Spell",
        "tags": [],
        "rarity": "Common",
        "token": false,
        "cost": 1,
        "base": { "keywords": [], "text": "needed" },
        "radiant": { "keywords": [], "text": "needed" },
    }))
}

/// R2975000: a Spell with two needed enemy unit picks (R703), two Ghosts' discards owed at once.
fn pair() -> CardDef {
    json_as(json!({
        "id": "pr-pair",
        "index": "4701",
        "name": "pair (playReason)",
        "set": "Core",
        "type": "Spell",
        "tags": [],
        "rarity": "Common",
        "token": false,
        "cost": 1,
        "base": { "keywords": [], "text": "pair" },
        "radiant": { "keywords": [], "text": "pair" },
    }))
}

fn pair_face() -> Script {
    Script {
        targets: json_as(json!([
            { "kind": "target", "min": 2, "max": 2, "filter": { "side": "enemy", "of": ["unit"] }, "required": true },
        ])),
        cry: Some(hook(|_ctx| {
            vec![effects::damage(json_as(
                json!({ "to": { "of": "chosen" }, "amount": 1 }),
            ))]
        })),
        ..Script::default()
    }
}

/// #7334: a (1) 1/1 Stack Unit (§6.2), which may be played onto an occupied units zone.
fn stacker() -> CardDef {
    stack_unit("pr-stack", "4702", "stack (playReason)")
}

/// #7334: the same Stack Unit with one needed enemy unit pick (R703).
fn stack_needed() -> CardDef {
    stack_unit("pr-stack-needed", "4703", "stack-needed (playReason)")
}

fn stack_unit(id: &str, index: &str, name: &str) -> CardDef {
    json_as(json!({
        "id": id,
        "index": index,
        "name": name,
        "set": "Core",
        "type": "Unit",
        "tags": [],
        "rarity": "Common",
        "token": false,
        "cost": 1,
        "base": { "attack": 1, "health": 1, "keywords": [{ "kind": "Stack" }], "text": "Stack" },
        "radiant": { "attack": 2, "health": 2, "keywords": [{ "kind": "Stack" }], "text": "Stack" },
    }))
}

fn stack_needed_face() -> Script {
    Script {
        targets: json_as(json!([
            { "kind": "target", "min": 1, "max": 1, "filter": { "side": "enemy", "of": ["unit"] }, "required": true },
        ])),
        cry: Some(hook(|_ctx| {
            vec![effects::damage(json_as(
                json!({ "to": { "of": "chosen" }, "amount": 1 }),
            ))]
        })),
        ..Script::default()
    }
}

/// A Spell with two modes (R81) and nothing to target.
fn modal() -> CardDef {
    json_as(json!({
        "id": "pr-modal",
        "index": "4705",
        "name": "modal (playReason)",
        "set": "Core",
        "type": "Spell",
        "tags": [],
        "rarity": "Common",
        "token": false,
        "cost": 1,
        "base": { "keywords": [], "text": "modal" },
        "radiant": { "keywords": [], "text": "modal" },
    }))
}

fn modal_face() -> Script {
    Script {
        modes: vec![ModeDecl {
            kind: PromptKind::Mode,
            options: vec!["red".to_string(), "blue".to_string()],
        }],
        ..Script::default()
    }
}

fn scripts() -> IndexMap<String, CardScripts> {
    IndexMap::from([(
        needed().id.clone(),
        CardScripts {
            base: Script {
                targets: json_as(json!([
                    { "kind": "target", "min": 1, "max": 1, "filter": { "side": "any", "of": ["unit"] }, "required": true },
                ])),
                cry: Some(hook(|_ctx| {
                    vec![effects::damage(json_as(
                        json!({ "to": { "of": "chosen" }, "amount": 1 }),
                    ))]
                })),
                ..Script::default()
            },
            radiant: Script {
                targets: json_as(json!([
                    { "kind": "target", "min": 1, "max": 1, "filter": { "side": "any", "of": ["unit"] }, "required": true },
                ])),
                cry: Some(hook(|_ctx| {
                    vec![effects::damage(json_as(
                        json!({ "to": { "of": "chosen" }, "amount": 1 }),
                    ))]
                })),
                ..Script::default()
            },
        },
    )])
}

/// Past the mulligans, p1's main phase at 4 mana, pipeline B's and this file's fixtures registered.
fn playing(seed: &str) -> GameState {
    let state = pb_playing(seed);
    let mut catalog = registered_catalog().clone();
    catalog.insert(needed().id.clone(), needed());
    catalog.insert(pair().id.clone(), pair());
    catalog.insert(modal().id.clone(), modal());
    catalog.insert(stacker().id.clone(), stacker());
    catalog.insert(stack_needed().id.clone(), stack_needed());
    register_catalog(catalog);
    let mut all = registered_scripts().clone();
    all.extend(scripts());
    all.insert(
        pair().id.clone(),
        CardScripts {
            base: pair_face(),
            radiant: pair_face(),
        },
    );
    all.insert(
        stack_needed().id.clone(),
        CardScripts {
            base: stack_needed_face(),
            radiant: stack_needed_face(),
        },
    );
    all.insert(
        modal().id.clone(),
        CardScripts {
            base: modal_face(),
            radiant: modal_face(),
        },
    );
    register_scripts(all);
    state
}

fn only<T: Clone>(items: &[T]) -> T {
    items.first().cloned().expect("expected at least one item")
}

fn hand_card(state: &mut GameState, def_id: &str, player: PlayerId) -> CardInstance {
    only(&in_hand(state, def_id, player, 1))
}

/// What `viewer` reads as this hand card's `playReason`.
fn reason_of(state: &GameState, viewer: PlayerId, instance_id: &str) -> Option<String> {
    let HandView::Cards(hand) = view_for(state, viewer).you.hand else {
        panic!("{viewer:?} reads its own hand as cards");
    };
    hand.iter()
        .find(|card| card.instance_id == instance_id)
        .unwrap_or_else(|| panic!("{viewer:?} holds no card {instance_id}"))
        .play_reason
        .clone()
}

fn has_no_plays(state: &GameState, player: PlayerId, instance_id: &str) -> bool {
    plays_in(state, player, instance_id).is_empty()
}

mod r979000_an_unplayable_hand_card_says_why {
    use super::*;

    #[test]
    fn r979000_banned_card_says_the_ban() {
        let mut state = playing("r979000-ban");
        put(
            &mut state,
            &lobbyist().id,
            slot(P2, Row::Units, 1),
            json_as(json!({ "radiant": true })),
        );
        let three = hand_card(&mut state, &three_spell().id, P1);

        assert!(has_no_plays(&state, P1, &three.id));
        assert_eq!(
            reason_of(&state, P1, &three.id),
            Some("you can't play (3)+ Cost cards now".to_string())
        );
    }

    #[test]
    fn r979000_unaffordable_card_says_its_price() {
        let mut state = playing("r979000-price");
        state.players.p1.mana.current = 0;
        let five = hand_card(&mut state, &five_unit().id, P1);

        assert!(has_no_plays(&state, P1, &five.id));
        assert_eq!(
            reason_of(&state, P1, &five.id),
            Some("five-unit (pipeline B) costs 5, more than your mana".to_string())
        );
    }

    #[test]
    fn r979000_full_row_says_no_free_zone() {
        let mut state = playing("r979000-zone");
        for lane in 1..=5 {
            put_at(&mut state, &grave_unit().id, slot(P1, Row::Units, lane));
        }
        let sixth = hand_card(&mut state, &grave_unit().id, P1);

        assert!(has_no_plays(&state, P1, &sixth.id));
        assert_eq!(
            reason_of(&state, P1, &sixth.id),
            Some("no free units zone".to_string())
        );
    }

    #[test]
    fn r979000_tribute_shortfall_says_the_tribute() {
        let mut state = playing("r979000-tribute");
        put_at(&mut state, &grave_unit().id, slot(P1, Row::Units, 1));
        let big = hand_card(&mut state, &titan_two().id, P1);

        assert!(has_no_plays(&state, P1, &big.id));
        assert_eq!(
            reason_of(&state, P1, &big.id),
            Some("titan-two (pipeline B) needs Tribute 2".to_string())
        );
    }

    #[test]
    fn r979000_required_target_missing_says_so() {
        let mut state = playing("r979000-target");
        let zap = hand_card(&mut state, &needed().id, P1);

        assert!(has_no_plays(&state, P1, &zap.id));
        assert_eq!(
            reason_of(&state, P1, &zap.id),
            Some("needed (playReason) cannot be played without 1 legal target".to_string())
        );
    }

    #[test]
    fn r979000_the_first_refusal_in_the_order_is_said() {
        // A banned card the purse cannot meet says the ban, not its price.
        let mut state = playing("r979000-order-ban");
        put(
            &mut state,
            &lobbyist().id,
            slot(P2, Row::Units, 1),
            json_as(json!({ "radiant": true })),
        );
        state.players.p1.mana.current = 0;
        let three = hand_card(&mut state, &three_spell().id, P1);

        assert!(has_no_plays(&state, P1, &three.id));
        assert_eq!(
            reason_of(&state, P1, &three.id),
            Some("you can't play (3)+ Cost cards now".to_string())
        );

        // A unit the purse cannot meet on a full row says its price, not the row.
        let mut state = playing("r979000-order-price");
        for lane in 1..=5 {
            put_at(&mut state, &grave_unit().id, slot(P1, Row::Units, lane));
        }
        state.players.p1.mana.current = 1;
        let sixth = hand_card(&mut state, &grave_unit().id, P1);

        assert!(has_no_plays(&state, P1, &sixth.id));
        assert_eq!(
            reason_of(&state, P1, &sixth.id),
            Some("grave-unit (pipeline B) costs 2, more than your mana".to_string())
        );
    }

    #[test]
    fn r979000_playable_opponent_and_inactive_hands_carry_no_reason() {
        let mut state = playing("r979000-absent");
        put(
            &mut state,
            &lobbyist().id,
            slot(P2, Row::Units, 1),
            json_as(json!({ "radiant": true })),
        );
        let three = hand_card(&mut state, &three_spell().id, P1);
        let cantrip = hand_card(&mut state, &grave_spell().id, P1);

        // A playable card says nothing beside a banned neighbour.
        assert!(!has_no_plays(&state, P1, &cantrip.id));
        assert_eq!(reason_of(&state, P1, &cantrip.id), None);
        assert_eq!(
            reason_of(&state, P1, &three.id),
            Some("you can't play (3)+ Cost cards now".to_string())
        );

        // The opponent's hand is a bare count (R97).
        assert_eq!(
            view_for(&state, P1).opponent.hand,
            HandView::Count {
                count: state.players.p2.hand.len() as i32
            }
        );

        // Its own hand on the other player's turn says nothing.
        state.active = P2;
        assert_eq!(reason_of(&state, P1, &three.id), None);

        // Post-game hands, revealed to both (R434), say nothing either.
        state.active = P1;
        state.result = Some(GameResult {
            winner: Winner::P1,
            reason: GameOverReason::HeroDeath,
        });
        let HandView::Cards(their) = view_for(&state, P2).opponent.hand else {
            panic!("p2 reads p1's revealed hand as cards");
        };
        assert!(
            their.iter().all(|card| card.play_reason.is_none()),
            "a revealed hand carries no playReason"
        );
    }
}

mod r979000_r2975000_every_listed_choice_refused_says_why {
    use super::*;
    use crate::rules::fixtures::play_pipeline_a::{PA, register_play_a};

    /// p1 holds `def_id` and `others` beside it; the only units are `ghosts` enemy Ghosts (Classic #89's, 2
    /// discards to target, R450).
    fn ghosts_and(
        seed: &str,
        def_id: &str,
        ghosts: i32,
        others: i32,
    ) -> (GameState, CardInstance, Vec<CardInstance>) {
        let mut state = playing(seed);
        register_play_a();
        state.players.p1.hand.clear();
        let placed = (1..=ghosts)
            .map(|lane| put_at(&mut state, &PA.ghost.id, slot(P2, Row::Units, lane)))
            .collect();
        let card = hand_card(&mut state, def_id, P1);
        in_hand(&mut state, &grave_spell().id, P1, others);
        (state, card, placed)
    }

    fn set_reason(view: &mut PlayerView, instance_id: &str, reason: Option<&str>) {
        let HandView::Cards(cards) = &mut view.you.hand else {
            panic!("p1 reads its own hand as cards")
        };
        for card in cards.iter_mut().filter(|card| card.instance_id == instance_id) {
            card.play_reason = reason.map(str::to_string);
        }
    }

    #[test]
    fn r979000_r2975000_two_ghosts_too_dear_together_say_the_discard_as_the_reducer_does() {
        let (state, pair_card, ghosts) = ghosts_and("r2975000-pair", &pair().id, 2, 3);
        let said = "targeting that costs 4 discards, and you hold 3 cards";
        assert!(has_no_plays(&state, P1, &pair_card.id));
        assert_eq!(reason_of(&state, P1, &pair_card.id), Some(said.to_string()));
        let targets: Vec<Value> = ghosts
            .iter()
            .map(|ghost| json!({ "pick": "instance", "instanceId": ghost.id }))
            .collect();
        let body = json!({ "type": "play", "instanceId": pair_card.id, "targets": targets });
        let refused = reduce(
            &state,
            &Action::new(json_as(body), P1, "r2975000-pair-play".to_string()),
        );
        assert_eq!(refused.error.as_deref(), Some(said));
    }

    #[test]
    fn r979000_r2975000_one_ghost_too_few_cards_pay_for_is_no_legal_target() {
        // R450: the Ghost is no legal target: step 1 refuses the missing target, not the cost.
        let (state, zap, _) = ghosts_and("r2975000-one", &needed().id, 1, 1);
        assert!(has_no_plays(&state, P1, &zap.id));
        assert_eq!(
            reason_of(&state, P1, &zap.id),
            Some("needed (playReason) cannot be played without 1 legal target".to_string())
        );
    }

    #[test]
    fn r2975000_ghosts_the_hand_can_pay_for_list_the_play_and_say_nothing() {
        let (state, pair_card, _) = ghosts_and("r2975000-paid", &pair().id, 2, 4);
        assert!(!has_no_plays(&state, P1, &pair_card.id));
        assert_eq!(reason_of(&state, P1, &pair_card.id), None);
    }

    #[test]
    fn r2975000_i13_reports_a_card_that_says_nothing_and_passes_one_that_says_why() {
        let (state, pair_card, _) = ghosts_and("r2975000-i13", &pair().id, 2, 3);
        let view = view_for(&state, P1);
        let legal = legal_actions(&state, P1);
        assert_eq!(
            play_reason_violations(&state, P1, &view, &legal),
            Vec::<String>::new()
        );
        // `hidden` runs I13 beside I6 (a hand-built state may trip I6, so filter).
        let i13: Vec<String> = create_invariant_monitor(&state)
            .hidden(&state)
            .into_iter()
            .filter(|finding| finding.starts_with("I13"))
            .collect();
        assert_eq!(i13, Vec::<String>::new());

        let mut silent = view.clone();
        set_reason(&mut silent, &pair_card.id, None);
        let found = play_reason_violations(&state, P1, &silent, &legal);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0].starts_with("I13 silent card")
                && found[0].contains(&pair_card.id)
                && found[0].contains("R979000"),
            "{found:?}"
        );

        let filler = state
            .players
            .p1
            .hand
            .iter()
            .find(|card| card.def_id == grave_spell().id)
            .expect("a filler")
            .clone();
        let mut stray = view.clone();
        set_reason(&mut stray, &filler.id, Some("stray"));
        let found = play_reason_violations(&state, P1, &stray, &legal);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0].starts_with("I13 stray reason") && found[0].contains(&filler.id),
            "{found:?}"
        );

        // Off the viewer's turn nothing is asked (R979000's window).
        let mut theirs = state.clone();
        theirs.active = P2;
        assert_eq!(
            play_reason_violations(&theirs, P1, &silent, &legal_actions(&theirs, P1)),
            Vec::<String>::new()
        );
    }
}

/// #7334: on a full units row a Stack Unit still has its Stack zones (§6.2), so R979000's reason probes one of
/// them, as the listing offers it, rather than saying the row is full.
mod r979000_a_stack_unit_on_a_full_row_probes_its_stack_zone {
    use super::*;

    fn full_row(seed: &str) -> GameState {
        let mut state = playing(seed);
        for lane in 1..=5 {
            put_at(&mut state, &grave_unit().id, slot(P1, Row::Units, lane));
        }
        state
    }

    #[test]
    fn r979000_a_playable_stack_unit_on_a_full_row_says_nothing() {
        let mut state = full_row("r979000-stack-playable");
        let stack = hand_card(&mut state, &stacker().id, P1);

        assert!(!has_no_plays(&state, P1, &stack.id));
        assert_eq!(
            jackioh_engine::why_hand_card_unplayable(&state, P1, &stack),
            None,
            "a Stack unit with a Stack zone open is not refused for want of a units zone"
        );
        assert_eq!(reason_of(&state, P1, &stack.id), None);
    }

    #[test]
    fn r979000_an_unplayable_stack_unit_on_a_full_row_says_the_reason_that_holds() {
        let mut state = full_row("r979000-stack-target");
        let stack = hand_card(&mut state, &stack_needed().id, P1);
        let said = "stack-needed (playReason) cannot be played without 1 legal target";

        assert!(has_no_plays(&state, P1, &stack.id));
        assert_eq!(
            jackioh_engine::why_hand_card_unplayable(&state, P1, &stack),
            Some(said.to_string())
        );
        assert_eq!(reason_of(&state, P1, &stack.id), Some(said.to_string()));
    }
}

/// R979000: `why_hand_card_unplayable` says nothing for a card a play lists, whatever step of the order it
/// passes on the way: a paid Tribute (§6.3), a chosen mode (R81).
mod r979000_a_playable_card_says_nothing {
    use super::*;
    use jackioh_engine::play_choices::why_hand_card_unplayable;

    #[test]
    fn r979000_a_tribute_unit_with_a_unit_to_tribute_says_nothing() {
        let mut state = playing("r979000-tribute-paid");
        put_at(&mut state, &grave_unit().id, slot(P1, Row::Units, 1));
        let card = hand_card(&mut state, &titan().id, P1);
        assert!(!has_no_plays(&state, P1, &card.id));
        assert_eq!(why_hand_card_unplayable(&state, P1, &card), None);
    }

    #[test]
    fn r979000_a_modal_spell_says_nothing() {
        let mut state = playing("r979000-modal");
        let card = hand_card(&mut state, &modal().id, P1);
        assert!(!has_no_plays(&state, P1, &card.id));
        assert_eq!(why_hand_card_unplayable(&state, P1, &card), None);
    }
}
