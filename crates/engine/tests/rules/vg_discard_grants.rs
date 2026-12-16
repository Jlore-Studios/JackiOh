//! VG hand discards (E14; R7767003, R7767004) on `vg-dg-` fixtures: Cast on Discard given for good, and a
//! hand card's "End of turn: Discard this".

use jackioh_engine::discard_cast::casts_on_discard;
use jackioh_engine::discard_this::discard_this_trigger;
use jackioh_engine::effects;
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

use crate::rules::fixtures::harness::{Bench, both, setup_catalog};

/// (1) Spell: `FLARE_HIT` to the enemy hero, no Cast on Discard.
const FLARE: &str = "vg-dg-flare";
/// (0) Spell: discard a random card of your own.
const TOSS: &str = "vg-dg-toss";
/// (0) Spell: "End of turn: Discard this", and `FLARE_HIT` to the enemy hero when cast.
const DEVIL: &str = "vg-dg-devil";
/// (0) Spell: as `DEVIL`, with Cast on Discard printed (VG #190's shape).
const DEVIL_CAST: &str = "vg-dg-devil-cast";
/// (0) Spell, for the libraries.
const BLANK: &str = "vg-dg-blank";

const FLARE_HIT: i32 = 2;
const MANA: i32 = 10;

fn card(index: u32, id: &str, cost: i32) -> CardDef {
    let face = json!({ "keywords": [], "text": id });
    json_as(json!({
        "id": id,
        "index": index.to_string(),
        "name": format!("{id} (VG discard fixture)"),
        "set": "Core",
        "type": "Spell",
        "tags": [],
        "rarity": "Common",
        "token": false,
        "cost": cost,
        "base": face.clone(),
        "radiant": face,
    }))
}

fn hit_enemy_hero() -> Effect {
    effects::damage(json_as(
        json!({ "to": { "of": "enemyHero" }, "amount": FLARE_HIT }),
    ))
}

fn register() {
    setup_catalog();
    let mut catalog: CardDefs = registered_catalog().clone();
    for def in [
        card(7767010, FLARE, 1),
        card(7767011, TOSS, 0),
        card(7767012, DEVIL, 0),
        card(7767013, DEVIL_CAST, 0),
        card(7767014, BLANK, 0),
    ] {
        catalog.insert(def.id.clone(), def);
    }
    register_catalog(catalog);
    let mut scripts: IndexMap<String, CardScripts> = registered_scripts().clone();
    scripts.insert(
        FLARE.to_string(),
        both(Script {
            cry: Some(hook(|_ctx| vec![hit_enemy_hero()])),
            ..Script::default()
        }),
    );
    scripts.insert(
        TOSS.to_string(),
        both(Script {
            cry: Some(hook(|_ctx| {
                vec![effects::discard_random(json_as(
                    json!({ "player": "self", "count": 1 }),
                ))]
            })),
            ..Script::default()
        }),
    );
    scripts.insert(
        DEVIL.to_string(),
        both(Script {
            cry: Some(hook(|_ctx| vec![hit_enemy_hero()])),
            hand_triggers: vec![discard_this_trigger()],
            ..Script::default()
        }),
    );
    scripts.insert(
        DEVIL_CAST.to_string(),
        both(Script {
            cry: Some(hook(|_ctx| vec![hit_enemy_hero()])),
            hand_triggers: vec![discard_this_trigger()],
            static_flags: Some(json_as(json!({ "castOnDiscard": true }))),
            ..Script::default()
        }),
    );
    scripts.insert(BLANK.to_string(), both(Script::default()));
    register_scripts(scripts);
}

fn board(p1_hand: Value) -> Scenario {
    register();
    let mut s = scenario(json!({
        "seed": "vg-dg",
        "p1": { "hand": p1_hand, "library": [BLANK, BLANK, BLANK], "mana": MANA },
        "p2": { "hand": [], "library": [BLANK, BLANK, BLANK], "mana": MANA },
    }));
    for player in [P1, P2] {
        s.state_mut().players[player].auto_end_turn = Some(false);
    }
    s
}

/// One effect for `controller` outside any card, then settle, as a resolution does.
fn run(s: &mut Scenario, effect: Effect, controller: PlayerId) {
    let state = s.state_mut();
    let mut bench = Bench::new(state);
    {
        let mut engine = bench.sink(state);
        {
            let mut ctx = make_context(
                &mut engine,
                None,
                HookOptions {
                    controller: Some(controller),
                    ..Default::default()
                },
            );
            (effect.apply)(&mut ctx);
        }
        settle(&mut engine, Default::default());
    }
    state.rng_cursor = bench.rng.cursor();
}

fn first_in_hand(s: &Scenario, def: &str) -> String {
    s.hand(P1)
        .iter()
        .find(|card| card.def_id == def)
        .map(|card| card.id.clone())
        .expect("in hand")
}

fn give_cast_on_discard(s: &mut Scenario, instance_id: &str) {
    let effect = effects::enchant(json_as(json!({
        "instanceId": instance_id,
        "enchantment": { "kind": "castOnDiscard" },
    })));
    run(s, effect, P1);
}

fn hero_health(s: &Scenario, player: PlayerId) -> i32 {
    s.state().players[player].hero.health
}

/// The `cardPlayed` events' def ids and `onDraw`, in order.
fn casts(s: &Scenario) -> Vec<(String, Option<bool>)> {
    s.events()
        .iter()
        .filter_map(|event| match event {
            GameEvent::CardPlayed { def_id, on_draw, .. } => Some((def_id.clone(), *on_draw)),
            _ => None,
        })
        .collect()
}

mod r7767003_given_cast_on_discard {
    use super::*;

    /// R7767003: a hand card given Cast on Discard is cast from the graveyard when it is discarded.
    #[test]
    fn r7767003_a_card_given_it_is_cast_when_discarded() {
        let mut s = board(json!([TOSS, FLARE]));
        let flare = first_in_hand(&s, FLARE);
        give_cast_on_discard(&mut s, &flare);
        assert!(casts_on_discard(s.state(), s.card(flare.as_str())));
        let health = hero_health(&s, P2);
        let toss = first_in_hand(&s, TOSS);
        s.play(toss.as_str(), json!({}));
        assert_eq!(hero_health(&s, P2), health - FLARE_HIT);
        assert_eq!(
            casts(&s),
            vec![(TOSS.to_string(), None), (FLARE.to_string(), Some(true))],
            "cast as no play (R2179002)"
        );
    }

    /// R7767003: "for good": it outlasts the turn, and the card shows it.
    #[test]
    fn r7767003_the_grant_lasts_past_the_turn_and_shows() {
        let mut s = board(json!([FLARE]));
        let flare = first_in_hand(&s, FLARE);
        give_cast_on_discard(&mut s, &flare);
        s.end_turn().end_turn();
        assert!(casts_on_discard(s.state(), s.card(flare.as_str())));
        let HandView::Cards(hand) = s.view(P1).you.hand else {
            panic!("p1 reads their own hand");
        };
        let shown = hand
            .iter()
            .find(|card| card.instance_id == flare)
            .and_then(|card| card.enchantments.clone());
        assert_eq!(shown, Some(vec![Enchantment::CastOnDiscard]));
    }
}

mod r7767004_discard_this {
    use super::*;

    /// R7767004: discarded from its holder's hand at their turn end, not at the opponent's.
    #[test]
    fn r7767004_it_is_discarded_at_its_holders_turn_end() {
        let mut s = board(json!([DEVIL]));
        let devil = first_in_hand(&s, DEVIL);
        let health = hero_health(&s, P2);
        s.end_turn();
        assert_eq!(s.card(devil.as_str()).zone.z(), ZoneName::Graveyard);
        assert!(
            s.events().iter().any(
                |event| matches!(event, GameEvent::Discarded { instance_id, .. } if *instance_id == devil)
            )
        );
        assert_eq!(
            hero_health(&s, P2),
            health,
            "without Cast on Discard nothing is cast"
        );
    }

    /// R7767004: the opponent's turn end leaves it in its holder's hand.
    #[test]
    fn r7767004_the_opponents_turn_end_leaves_it() {
        let mut s = board(json!([]));
        s.end_turn();
        run(
            &mut s,
            effects::add_to_hand(json_as(json!({ "defId": DEVIL, "player": "self" }))),
            P1,
        );
        let devil = first_in_hand(&s, DEVIL);
        s.end_turn();
        assert_eq!(s.card(devil.as_str()).zone.z(), ZoneName::Hand);
    }

    /// R7767004, R5865010: with Cast on Discard, its own discard casts it (VG #190).
    #[test]
    fn r7767004_with_cast_on_discard_its_own_discard_casts_it() {
        let mut s = board(json!([DEVIL_CAST]));
        let health = hero_health(&s, P2);
        s.end_turn();
        assert_eq!(hero_health(&s, P2), health - FLARE_HIT);
        assert_eq!(casts(&s), vec![(DEVIL_CAST.to_string(), Some(true))]);
    }
}
