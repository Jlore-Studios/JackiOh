//! Cast on Discard (Vainglorious, tracker #5865; `docs/vainglorious-set.md` VG2 "Cast on Discard", E2;
//! R5865010), on `vg-cod-` fixtures (from 5865210) through `scenario()`: a discarded card with the flag is cast
//! from its graveyard once the discard has resolved, for its owner, as no play.

use jackioh_engine::config::{CAST_ON_DISCARD_ACTION_CAP, UNIT_ZONES};
use jackioh_engine::effects;
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

use crate::rules::fixtures::harness::{both, setup_catalog};

/// (1) Spell, Cast on Discard: `FLARE_HIT` to the enemy hero.
const FLARE: &str = "vg-cod-flare";
/// (1) Spell, Cast on Discard: `SPARK_HIT` to the enemy hero.
const SPARK: &str = "vg-cod-spark";
/// (2) 2/2 Unit, Cast on Discard.
const RECRUIT: &str = "vg-cod-recruit";
/// (1) Spell: `FLARE_HIT` to the enemy hero, no Cast on Discard.
const PLAIN: &str = "vg-cod-plain";
/// (0) Spell: discard a random card of your own.
const TOSS: &str = "vg-cod-toss";
/// (0) Spell: discard your hand.
const DUMP: &str = "vg-cod-dump";
/// (0) Spell: discard a random card of your opponent's.
const TOSS_THEIRS: &str = "vg-cod-toss-theirs";
/// (0) Spell, Cast on Discard: add a copy of this to your hand, then discard your hand.
const LOOP: &str = "vg-cod-loop";
/// (0) 1/1 vanilla Unit, to fill a row.
const FILLER: &str = "vg-cod-filler";

const FLARE_HIT: i32 = 2;
const SPARK_HIT: i32 = 1;
const RECRUIT_STATS: i32 = 2;
const MANA: i32 = 10;

// Fixtures

fn card(index: u32, id: &str, type_: &str, cost: i32) -> CardDef {
    let face = if type_ == "Unit" {
        json!({ "attack": RECRUIT_STATS, "health": RECRUIT_STATS, "keywords": [], "text": id })
    } else {
        json!({ "keywords": [], "text": id })
    };
    json_as(json!({
        "id": id,
        "index": index.to_string(),
        "name": format!("{id} (Cast on Discard fixture)"),
        "set": "Core",
        "type": type_,
        "tags": [],
        "rarity": "Common",
        "token": false,
        "cost": cost,
        "base": face.clone(),
        "radiant": face,
    }))
}

fn defs() -> Vec<CardDef> {
    vec![
        card(5865210, FLARE, "Spell", 1),
        card(5865211, SPARK, "Spell", 1),
        card(5865212, RECRUIT, "Unit", 2),
        card(5865213, PLAIN, "Spell", 1),
        card(5865214, TOSS, "Spell", 0),
        card(5865215, DUMP, "Spell", 0),
        card(5865216, TOSS_THEIRS, "Spell", 0),
        card(5865217, LOOP, "Spell", 0),
        card(5865218, FILLER, "Unit", 0),
    ]
}

fn casts_on_discard() -> Option<StaticFlags> {
    Some(json_as(json!({ "castOnDiscard": true })))
}

fn hit_enemy_hero(amount: i32) -> Effect {
    effects::damage(json_as(json!({ "to": { "of": "enemyHero" }, "amount": amount })))
}

fn spell(effects: fn() -> Vec<Effect>, on_discard: bool) -> Script {
    Script {
        cry: Some(hook(move |_ctx| effects())),
        static_flags: if on_discard { casts_on_discard() } else { None },
        ..Script::default()
    }
}

fn scripts() -> IndexMap<String, CardScripts> {
    let mut all: IndexMap<String, CardScripts> = IndexMap::new();
    all.insert(
        FLARE.to_string(),
        both(spell(|| vec![hit_enemy_hero(FLARE_HIT)], true)),
    );
    all.insert(
        SPARK.to_string(),
        both(spell(|| vec![hit_enemy_hero(SPARK_HIT)], true)),
    );
    all.insert(
        PLAIN.to_string(),
        both(spell(|| vec![hit_enemy_hero(FLARE_HIT)], false)),
    );
    all.insert(
        RECRUIT.to_string(),
        both(Script {
            static_flags: casts_on_discard(),
            ..Script::default()
        }),
    );
    all.insert(
        TOSS.to_string(),
        both(spell(
            || {
                vec![effects::discard_random(json_as(
                    json!({ "player": "self", "count": 1 }),
                ))]
            },
            false,
        )),
    );
    all.insert(
        DUMP.to_string(),
        both(spell(
            || vec![effects::discard_hand(json_as(json!({ "player": "self" })))],
            false,
        )),
    );
    all.insert(
        TOSS_THEIRS.to_string(),
        both(spell(
            || {
                vec![effects::discard_random(json_as(
                    json!({ "player": "enemy", "count": 1 }),
                ))]
            },
            false,
        )),
    );
    all.insert(
        LOOP.to_string(),
        both(spell(
            || {
                vec![
                    effects::add_to_hand(json_as(json!({ "defId": LOOP, "player": "self" }))),
                    effects::discard_hand(json_as(json!({ "player": "self" }))),
                ]
            },
            true,
        )),
    );
    all.insert(FILLER.to_string(), both(Script::default()));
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

/// p1's main phase with `MANA` mana, p1 holding `hand` and `field`, p2 holding `p2_hand`.
fn board(hand: Value, field: Value, p2_hand: Value) -> Scenario {
    register();
    let mut s = scenario(json!({
        "seed": "vg-cod",
        "p1": { "hand": hand, "field": field, "library": [], "mana": MANA },
        "p2": { "hand": p2_hand, "library": [] },
    }));
    for player in [P1, P2] {
        s.state_mut().players[player].auto_end_turn = Some(false);
    }
    s
}

fn play_first(s: &mut Scenario, def: &str) {
    let id = s
        .hand(P1)
        .iter()
        .find(|card| card.def_id == def)
        .map(|card| card.id.clone())
        .expect("in hand");
    s.play(&id, json!({}));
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

fn in_pile(s: &Scenario, player: PlayerId, pile: &str, def: &str) -> usize {
    s.pile(player, pile)
        .iter()
        .filter(|card| card.def_id == def)
        .count()
}

mod r5865010_cast_on_discard {
    use super::*;

    /// R5865010: the discarded Spell is cast from the graveyard, free, as no play, and lands back there.
    #[test]
    fn r5865010_a_discarded_spell_casts_from_the_graveyard_as_no_play() {
        let mut s = board(json!([TOSS, FLARE]), json!([]), json!([]));
        let health = hero_health(&s, P2);
        play_first(&mut s, TOSS);
        assert_eq!(hero_health(&s, P2), health - FLARE_HIT, "the discard casts it");
        assert_eq!(
            casts(&s),
            vec![(TOSS.to_string(), None), (FLARE.to_string(), Some(true))],
            "a cast, marked as no play (R2179002)"
        );
        assert_eq!(
            s.state().players[P1].turn_log.cards_played,
            1,
            "Toss alone is a play"
        );
        assert_eq!(s.state().players[P1].mana.current, MANA, "it costs nothing");
        assert_eq!(in_pile(&s, P1, "graveyard", FLARE), 1);
        assert!(s.hand(P1).is_empty());
    }

    /// R5865010: a discarded card without the flag stays in the graveyard.
    #[test]
    fn r5865010_a_card_without_it_stays_discarded() {
        let mut s = board(json!([TOSS, PLAIN]), json!([]), json!([]));
        let health = hero_health(&s, P2);
        play_first(&mut s, TOSS);
        assert_eq!(hero_health(&s, P2), health);
        assert_eq!(casts(&s), vec![(TOSS.to_string(), None)]);
        assert_eq!(in_pile(&s, P1, "graveyard", PLAIN), 1);
    }

    /// R5865010, R459: a discarded Unit is cast into its owner's leftmost open unit zone.
    #[test]
    fn r5865010_a_discarded_unit_takes_an_open_zone() {
        let mut s = board(json!([TOSS, RECRUIT]), json!([]), json!([]));
        play_first(&mut s, TOSS);
        let field: Vec<String> = s.state().players[P1]
            .units
            .iter()
            .flatten()
            .flatten()
            .map(|card| card.def_id.clone())
            .collect();
        assert_eq!(field, vec![RECRUIT.to_string()]);
        assert_eq!(in_pile(&s, P1, "graveyard", RECRUIT), 0);
    }

    /// R5865010, R459: with every unit zone taken, a discarded Unit stays in the graveyard uncast.
    #[test]
    fn r5865010_a_unit_with_no_open_zone_stays_in_the_graveyard() {
        let fillers: Vec<&str> = (0..UNIT_ZONES).map(|_| FILLER).collect();
        let mut s = board(json!([TOSS, RECRUIT]), json!(fillers), json!([]));
        play_first(&mut s, TOSS);
        assert_eq!(in_pile(&s, P1, "graveyard", RECRUIT), 1);
        assert_eq!(casts(&s), vec![(TOSS.to_string(), None)]);
    }

    /// R5865010: a whole hand discarded casts each card in the order it was discarded, after the discard.
    #[test]
    fn r5865010_a_discarded_hand_casts_in_discard_order() {
        let mut s = board(json!([DUMP, SPARK, PLAIN, FLARE]), json!([]), json!([]));
        let health = hero_health(&s, P2);
        play_first(&mut s, DUMP);
        assert_eq!(
            casts(&s),
            vec![
                (DUMP.to_string(), None),
                (SPARK.to_string(), Some(true)),
                (FLARE.to_string(), Some(true)),
            ]
        );
        assert_eq!(hero_health(&s, P2), health - SPARK_HIT - FLARE_HIT);
        let discarded_last = s
            .events()
            .iter()
            .rposition(|event| matches!(event, GameEvent::Discarded { .. }))
            .expect("discards");
        let first_cast = s
            .events()
            .iter()
            .position(|event| {
                matches!(
                    event,
                    GameEvent::CardPlayed {
                        on_draw: Some(true),
                        ..
                    }
                )
            })
            .expect("a cast");
        assert!(discarded_last < first_cast, "the whole discard resolves first");
    }

    /// R5865010: the opponent's discarded card is cast for its owner, at its owner's enemy.
    #[test]
    fn r5865010_an_opponents_discard_is_cast_for_its_owner() {
        let mut s = board(json!([TOSS_THEIRS]), json!([]), json!([FLARE]));
        let mine = hero_health(&s, P1);
        let theirs = hero_health(&s, P2);
        play_first(&mut s, TOSS_THEIRS);
        assert_eq!(hero_health(&s, P1), mine - FLARE_HIT, "p2's Flare hits p1");
        assert_eq!(hero_health(&s, P2), theirs);
        assert_eq!(in_pile(&s, P2, "graveyard", FLARE), 1);
        assert_eq!(s.state().players[P2].turn_log.cards_played, 0);
    }

    /// R5865010: a card that discards itself again is cast at most `CAST_ON_DISCARD_ACTION_CAP` times an
    /// action, and the action ends.
    #[test]
    fn r5865010_a_discard_loop_stops_at_the_cap() {
        let mut s = board(json!([DUMP, LOOP]), json!([]), json!([]));
        play_first(&mut s, DUMP);
        let looped = casts(&s).iter().filter(|(def, _)| def == LOOP).count();
        assert_eq!(
            looped, CAST_ON_DISCARD_ACTION_CAP as usize,
            "cast up to the cap, no further"
        );
        assert_eq!(
            in_pile(&s, P1, "graveyard", LOOP),
            CAST_ON_DISCARD_ACTION_CAP as usize + 1,
            "the last discarded copy stays"
        );
        assert!(s.state().trigger_queue.is_empty(), "nothing left queued");
        assert!(s.state().pending.is_none());
    }
}
