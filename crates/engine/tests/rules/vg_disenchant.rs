//! Disenchant (R7760020, R7760021) on `vg-dis-` fixtures: a free main-phase action dragging a card with
//! Disenchant from hand to its owner's graveyard, where it stays; no play, cast or discard.

use jackioh_engine::effects;
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

use crate::rules::fixtures::harness::{both, setup_catalog};

/// (2) Spell, Disenchant; When Disenchanted: `DUST_HIT` to the enemy hero.
const DUST: &str = "vg-dis-dust";
/// (1) Spell, Disenchant, Cast on Discard: `ECHO_HIT` to the enemy hero as it resolves.
const ECHO: &str = "vg-dis-echo";
/// (1) Spell with no text.
const PLAIN: &str = "vg-dis-plain";
/// (1) Field Spell: its controller's hand cards have Disenchant; when they Disenchant a card, `BUTTON_HIT` to
/// the enemy hero.
const BUTTON: &str = "vg-dis-button";
/// (1) 1/1 Unit token with Disenchant.
const SPRITE: &str = "vg-dis-sprite";
/// (0) Spell: discard your hand.
const DUMP: &str = "vg-dis-dump";

const DUST_HIT: i32 = 3;
const ECHO_HIT: i32 = 1;
const BUTTON_HIT: i32 = 1;
const MANA: i32 = 4;

fn def(index: u32, id: &str, type_: &str, cost: i32, keywords: Value, token: bool) -> CardDef {
    let face = if type_ == "Unit" {
        json!({ "attack": 1, "health": 1, "keywords": keywords, "text": id })
    } else {
        json!({ "keywords": keywords, "text": id })
    };
    json_as(json!({
        "id": id,
        "index": index.to_string(),
        "name": format!("{id} (Disenchant fixture)"),
        "set": "Core",
        "type": type_,
        "tags": if token { json!(["Token"]) } else { json!([]) },
        "rarity": if token { "Token" } else { "Common" },
        "token": token,
        "cost": cost,
        "base": face.clone(),
        "radiant": face,
    }))
}

fn defs() -> Vec<CardDef> {
    let disenchant = json!([{ "kind": "Disenchant" }]);
    vec![
        def(7760020, DUST, "Spell", 2, disenchant.clone(), false),
        def(7760021, ECHO, "Spell", 1, disenchant.clone(), false),
        def(7760022, PLAIN, "Spell", 1, json!([]), false),
        def(7760023, BUTTON, "Field Spell", 1, json!([]), false),
        def(7760024, SPRITE, "Unit", 1, disenchant, true),
        def(7760025, DUMP, "Spell", 0, json!([]), false),
    ]
}

fn hit_enemy_hero(amount: i32) -> Effect {
    effects::damage(json_as(json!({ "to": { "of": "enemyHero" }, "amount": amount })))
}

fn scripts() -> IndexMap<String, CardScripts> {
    let mut all: IndexMap<String, CardScripts> = IndexMap::new();
    all.insert(
        DUST.to_string(),
        both(Script {
            graveyard_triggers: vec![TriggerDef::new(
                "vg-dis-dust-disenchanted",
                &[GameEventType::Disenchanted],
                |ctx, event| {
                    let own = disenchanted_card(event)
                        .is_some_and(|(_, id)| ctx.self_.as_ref().is_some_and(|card| card.id == id));
                    if own {
                        vec![hit_enemy_hero(DUST_HIT)]
                    } else {
                        Vec::new()
                    }
                },
            )],
            ..Script::default()
        }),
    );
    all.insert(
        ECHO.to_string(),
        both(Script {
            cry: Some(hook(|_ctx| vec![hit_enemy_hero(ECHO_HIT)])),
            static_flags: Some(json_as(json!({ "castOnDiscard": true }))),
            ..Script::default()
        }),
    );
    all.insert(PLAIN.to_string(), both(Script::default()));
    all.insert(SPRITE.to_string(), both(Script::default()));
    all.insert(
        BUTTON.to_string(),
        both(Script {
            aura: Some(disenchant_hand_aura()),
            triggers: vec![
                TriggerDef::new("vg-dis-button", &[GameEventType::Disenchanted], |_ctx, _event| {
                    vec![hit_enemy_hero(BUTTON_HIT)]
                })
                .with_when(|ctx, event| {
                    disenchanted_card(event).is_some_and(|(player, _)| player == ctx.controller)
                }),
            ],
            ..Script::default()
        }),
    );
    all.insert(
        DUMP.to_string(),
        both(Script {
            cry: Some(hook(|_ctx| {
                vec![effects::discard_hand(json_as(json!({ "player": "self" })))]
            })),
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

/// p1's main phase with `MANA` mana, holding `hand` with `backrow` behind it; p2 holding a Plain.
fn board(hand: Value, backrow: Value) -> Scenario {
    register();
    let mut s = scenario(json!({
        "seed": "vg-dis",
        "p1": { "hand": hand, "backrow": backrow, "library": [PLAIN, PLAIN], "mana": MANA },
        "p2": { "hand": [PLAIN], "library": [PLAIN, PLAIN] },
    }));
    for player in [P1, P2] {
        s.state_mut().players[player].auto_end_turn = Some(false);
    }
    s
}

fn id_of(s: &Scenario, player: PlayerId, def: &str) -> String {
    s.hand(player)
        .iter()
        .find(|card| card.def_id == def)
        .map(|card| card.id.clone())
        .unwrap_or_else(|| panic!("{def} in {player:?}'s hand"))
}

fn disenchants_listed(s: &Scenario, player: PlayerId) -> Vec<String> {
    legal_actions(s.state(), player)
        .into_iter()
        .filter_map(|action| match action {
            ActionBody::Disenchant { instance_id } => Some(instance_id),
            _ => None,
        })
        .collect()
}

fn in_graveyard(s: &Scenario, player: PlayerId, def: &str) -> usize {
    s.pile(player, "graveyard")
        .iter()
        .filter(|card| card.def_id == def)
        .count()
}

fn hero_health(s: &Scenario, player: PlayerId) -> i32 {
    s.state().players[player].hero.health
}

fn own_hand_view(s: &Scenario, id: &str) -> CardView {
    let HandView::Cards(cards) = s.view(P1).you.hand else {
        panic!("the viewer's own hand is a list");
    };
    cards
        .into_iter()
        .find(|card| card.instance_id == id)
        .unwrap_or_else(|| panic!("{id} in the viewer's hand"))
}

/// R7760020: listed, free, and the card stays in the graveyard, its own "When Disenchanted" answering.
#[test]
fn r7760020_a_disenchant_is_free_and_leaves_the_card_in_the_graveyard_for_its_effect() {
    let mut s = board(json!([DUST, PLAIN]), json!([]));
    let dust = id_of(&s, P1, DUST);
    assert_eq!(
        disenchants_listed(&s, P1),
        vec![dust.clone()],
        "only the card with Disenchant"
    );
    let health = hero_health(&s, P2);
    s.disenchant(dust.as_str());
    assert_eq!(s.state().players[P1].mana.current, MANA, "it costs nothing");
    assert_eq!(in_graveyard(&s, P1, DUST), 1, "it stays in the graveyard");
    assert_eq!(hero_health(&s, P2), health - DUST_HIT, "When Disenchanted ran");
    assert_eq!(s.events_of("disenchanted").len(), 1);
    assert_eq!(s.state().players[P1].turn_log.cards_played, 0, "no play");
}

/// R7760020: only the owner's own card with Disenchant, in their own main phase.
#[test]
fn r7760020_only_a_card_with_disenchant_on_its_owners_turn() {
    let mut s = board(json!([DUST, PLAIN]), json!([]));
    let plain = id_of(&s, P1, PLAIN);
    let dust = id_of(&s, P1, DUST);
    s.expect_refused_with(|s| s.disenchant(plain.as_str()), "does not have Disenchant");
    assert!(disenchants_listed(&s, P2).is_empty());
    let refused = reduce(
        s.state(),
        &Action::new(
            ActionBody::Disenchant {
                instance_id: dust.clone(),
            },
            P2,
            "p2-dis",
        ),
    );
    assert!(refused.error.is_some(), "not p2's card nor turn");
    s.end_turn();
    assert!(
        disenchants_listed(&s, P1).is_empty(),
        "not on the opponent's turn"
    );
}

/// R7760020: no limit a turn.
#[test]
fn r7760020_any_number_a_turn() {
    let mut s = board(json!([DUST, DUST]), json!([]));
    let health = hero_health(&s, P2);
    for _ in 0..2 {
        let dust = id_of(&s, P1, DUST);
        s.disenchant(dust.as_str());
    }
    assert_eq!(in_graveyard(&s, P1, DUST), 2);
    assert_eq!(hero_health(&s, P2), health - 2 * DUST_HIT);
}

/// R7760020: a hand aura lends Disenchant, and "When you Disenchant a card" answers any of its controller's.
#[test]
fn r7760020_a_hand_aura_lends_it_and_a_watcher_answers() {
    let mut s = board(json!([PLAIN]), json!([{ "def": BUTTON, "faceUp": true }]));
    let plain = id_of(&s, P1, PLAIN);
    assert_eq!(disenchants_listed(&s, P1), vec![plain.clone()]);
    let health = hero_health(&s, P2);
    s.disenchant(plain.as_str());
    assert_eq!(in_graveyard(&s, P1, PLAIN), 1);
    assert_eq!(hero_health(&s, P2), health - BUTTON_HIT);
}

/// R7760021: no discard, so Cast on Discard does not cast it; no cast or play either.
#[test]
fn r7760021_a_disenchant_is_no_discard_play_or_cast() {
    let mut s = board(json!([ECHO]), json!([]));
    let echo = id_of(&s, P1, ECHO);
    let health = hero_health(&s, P2);
    s.disenchant(echo.as_str());
    assert!(s.events_of("discarded").is_empty(), "no discard");
    assert!(s.events_of("cardPlayed").is_empty(), "no cast");
    assert_eq!(hero_health(&s, P2), health);
    assert_eq!(in_graveyard(&s, P1, ECHO), 1);
}

/// R7760021: a discard of a card with Disenchant is a discard, not a Disenchant.
#[test]
fn r7760021_a_discarded_card_with_disenchant_is_not_disenchanted() {
    let mut s = board(json!([DUMP, DUST]), json!([]));
    let health = hero_health(&s, P2);
    let dump = id_of(&s, P1, DUMP);
    s.play(dump.as_str(), json!({}));
    assert_eq!(in_graveyard(&s, P1, DUST), 1);
    assert!(s.events_of("disenchanted").is_empty());
    assert_eq!(hero_health(&s, P2), health, "When Disenchanted did not run");
}

/// R7760021: a unit token would cease instead of staying in the graveyard (R11), so it is refused.
#[test]
fn r7760021_a_unit_token_is_refused() {
    let mut s = board(json!([SPRITE]), json!([]));
    let sprite = id_of(&s, P1, SPRITE);
    assert!(disenchants_listed(&s, P1).is_empty());
    s.expect_refused_with(|s| s.disenchant(sprite.as_str()), "Unit token");
    let view = own_hand_view(&s, &sprite);
    assert_eq!(view.disenchantable, Some(true));
    assert!(
        view.disenchant_reason
            .as_deref()
            .is_some_and(|why| why.contains("Unit token"))
    );
}

/// R7760020, §10.8: the own hand card's view says it has Disenchant, with no reason while it may go.
#[test]
fn r7760020_the_view_marks_an_own_card_with_disenchant() {
    let s = board(json!([DUST, PLAIN]), json!([]));
    let dust = own_hand_view(&s, &id_of(&s, P1, DUST));
    assert_eq!(dust.disenchantable, Some(true));
    assert_eq!(dust.disenchant_reason, None);
    let plain = own_hand_view(&s, &id_of(&s, P1, PLAIN));
    assert_eq!(plain.disenchantable, None);
}
