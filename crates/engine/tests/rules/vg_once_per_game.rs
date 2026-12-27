//! Once Per Game (R7760000) on `vg-opg-` fixtures: one mark per player per card, kept on the player; the card
//! still plays, its marked effect skipped once the mark is set.

use jackioh_engine::effects;
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

use crate::rules::fixtures::harness::{both, setup_catalog};

/// (1) Spell: Once Per Game: `WISH_HIT` to the enemy hero. Then `TAIL_HIT` to it.
const WISH: &str = "vg-opg-wish";
/// (1) Spell with no text.
const PLAIN: &str = "vg-opg-plain";

const WISH_HIT: i32 = 5;
const TAIL_HIT: i32 = 1;
const MANA: i32 = 6;

fn def(index: u32, id: &str) -> CardDef {
    let face = json!({ "keywords": [], "text": id });
    json_as(json!({
        "id": id,
        "index": index.to_string(),
        "name": format!("{id} (Once Per Game fixture)"),
        "set": "Core",
        "type": "Spell",
        "tags": [],
        "rarity": "Common",
        "token": false,
        "cost": 1,
        "base": face.clone(),
        "radiant": face,
    }))
}

fn hit_enemy_hero(amount: i32) -> Effect {
    effects::damage(json_as(json!({ "to": { "of": "enemyHero" }, "amount": amount })))
}

fn register() {
    setup_catalog();
    let mut catalog: CardDefs = registered_catalog().clone();
    for entry in [def(7760000, WISH), def(7760001, PLAIN)] {
        catalog.insert(entry.id.clone(), entry);
    }
    register_catalog(catalog);
    let mut scripts: IndexMap<String, CardScripts> = registered_scripts().clone();
    scripts.insert(
        WISH.to_string(),
        both(Script {
            cry: Some(hook(|ctx| {
                let mut effects = once_per_game(ctx, WISH, vec![hit_enemy_hero(WISH_HIT)]);
                effects.push(hit_enemy_hero(TAIL_HIT));
                effects
            })),
            ..Script::default()
        }),
    );
    scripts.insert(PLAIN.to_string(), both(Script::default()));
    register_scripts(scripts);
}

fn board(p1_hand: Value, p2_hand: Value) -> Scenario {
    register();
    let mut s = scenario(json!({
        "seed": "vg-opg",
        "p1": { "hand": p1_hand, "library": [PLAIN, PLAIN], "mana": MANA },
        "p2": { "hand": p2_hand, "library": [PLAIN, PLAIN], "mana": MANA },
    }));
    for player in [P1, P2] {
        s.state_mut().players[player].auto_end_turn = Some(false);
    }
    s
}

fn hero_health(s: &Scenario, player: PlayerId) -> i32 {
    s.state().players[player].hero.health
}

fn play_first(s: &mut Scenario, player: PlayerId, def: &str) {
    let id = s
        .hand(player)
        .iter()
        .find(|card| card.def_id == def)
        .map(|card| card.id.clone())
        .unwrap_or_else(|| panic!("{def} in {player:?}'s hand"));
    s.play(&id, json!({}));
}

fn own_hand_views(s: &Scenario, player: PlayerId) -> Vec<CardView> {
    let HandView::Cards(cards) = s.view(player).you.hand else {
        panic!("the viewer's own hand is a list");
    };
    cards
}

/// R7760000: the marked effect happens once; a later copy still plays and runs its other text.
#[test]
fn r7760000_the_marked_effect_happens_once_and_the_card_still_plays() {
    let mut s = board(json!([WISH, WISH]), json!([]));
    let health = hero_health(&s, P2);
    play_first(&mut s, P1, WISH);
    assert_eq!(hero_health(&s, P2), health - WISH_HIT - TAIL_HIT);
    assert!(once_per_game_spent(s.state(), P1, WISH));
    play_first(&mut s, P1, WISH);
    assert_eq!(
        hero_health(&s, P2),
        health - WISH_HIT - 2 * TAIL_HIT,
        "the second copy runs its other text only"
    );
    assert_eq!(s.state().players[P1].turn_log.cards_played, 2, "both are plays");
}

/// R7760000: both faces share the mark.
#[test]
fn r7760000_both_faces_share_the_mark() {
    let mut s = board(json!([WISH, { "def": WISH, "radiant": true }]), json!([]));
    let health = hero_health(&s, P2);
    play_first(&mut s, P1, WISH);
    play_first(&mut s, P1, WISH);
    assert_eq!(hero_health(&s, P2), health - WISH_HIT - 2 * TAIL_HIT);
}

/// R7760000: the mark is the player's: the opponent's copy is theirs to spend.
#[test]
fn r7760000_each_player_has_their_own_mark() {
    let mut s = board(json!([WISH]), json!([WISH]));
    play_first(&mut s, P1, WISH);
    assert!(!once_per_game_spent(s.state(), P2, WISH));
    s.end_turn();
    let health = hero_health(&s, P1);
    play_first(&mut s, P2, WISH);
    assert_eq!(hero_health(&s, P1), health - WISH_HIT - TAIL_HIT);
}

/// R7760000, §10.8: the own hand copy shows its Once Per Game spent; the opponent's view shows nothing of it.
#[test]
fn r7760000_the_view_shows_an_own_spent_copy() {
    let mut s = board(json!([WISH, WISH]), json!([WISH]));
    assert!(
        own_hand_views(&s, P1)
            .iter()
            .all(|card| card.once_per_game_spent.is_none())
    );
    play_first(&mut s, P1, WISH);
    let mine = own_hand_views(&s, P1);
    assert_eq!(mine.len(), 1);
    assert_eq!(mine[0].once_per_game_spent, Some(true));
    assert!(
        own_hand_views(&s, P2)
            .iter()
            .all(|card| card.once_per_game_spent.is_none())
    );
}

#[test]
fn r9455000_a_fused_copy_shares_the_mark_and_shows_it_spent() {
    for fuse_the_first in [true, false] {
        let mut s = board(json!([WISH, WISH]), json!([]));
        let health = hero_health(&s, P2);
        let [first, second] = [0, 1].map(|at| s.hand(P1)[at].id.clone());
        let copy = if fuse_the_first { &first } else { &second };
        s.fuse_in(copy.as_str(), PLAIN);
        s.play(first.as_str(), json!({}));
        assert!(once_per_game_spent(s.state(), P1, WISH));
        assert_eq!(own_hand_views(&s, P1)[0].once_per_game_spent, Some(true));
        s.play(second.as_str(), json!({}));
        assert_eq!(hero_health(&s, P2), health - WISH_HIT - 2 * TAIL_HIT);
    }
}

#[test]
fn r9455000_the_text_fused_into_another_card_marks_its_own_card_not_the_host() {
    let mut s = board(json!([PLAIN, PLAIN, WISH]), json!([]));
    let health = hero_health(&s, P2);
    let host = s.hand(P1)[0].id.clone();
    s.fuse_in(host.as_str(), WISH);
    s.play(host.as_str(), json!({}));
    assert_eq!(hero_health(&s, P2), health - WISH_HIT - TAIL_HIT);
    assert!(once_per_game_spent(s.state(), P1, WISH));
    assert!(!once_per_game_spent(s.state(), P1, PLAIN));
    let shown: Vec<Option<bool>> = own_hand_views(&s, P1)
        .iter()
        .map(|card| card.once_per_game_spent)
        .collect();
    assert_eq!(shown, vec![None, Some(true)], "the plain copy, then the wish");
    play_first(&mut s, P1, WISH);
    assert_eq!(hero_health(&s, P2), health - WISH_HIT - 2 * TAIL_HIT);
}
