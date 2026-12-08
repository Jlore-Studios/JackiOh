//! Heroic (Vainglorious, tracker #5865; `docs/vainglorious-set.md` VG2 "Heroic", E3; R5865020), on
//! `vg-heroic-` fixtures (from 5865220) through `scenario()`: a Heroic card's options are a mode declaration
//! holding `MIGHTY`; its Embiggen price is its Mighty price.

use jackioh_engine::effects;
use jackioh_engine::heroic::{MIGHTY, heroic_modes, heroic_options};
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

use crate::rules::fixtures::harness::{both, setup_catalog};

/// A Heroic Spell, (2) or Mighty (5): `TEXT_HIT` to the enemy hero, then its options'.
const HERO: &str = "vg-heroic-hero";
/// (0) Spell: cast a new `HERO` at random.
const CASTER: &str = "vg-heroic-caster";
/// (0) Field Spell: Mountaintop Garden's flag, premium `GARDEN_PREMIUM` (R1181002).
const GARDEN: &str = "vg-heroic-garden";

const PRICE: i32 = 2;
const MIGHTY_PRICE: i32 = 5;
const MANA: i32 = 10;
const GARDEN_PREMIUM: i32 = 1;
/// The text's own hit, then each option's: 1, 2 and 4, so a sum names the options run.
const TEXT_HIT: i32 = 8;
const OPTIONS: [&str; 3] = ["one", "two", "four"];

fn option_hit(option: &str) -> i32 {
    match option {
        "one" => 1,
        "two" => 2,
        _ => 4,
    }
}

// Fixtures

fn spell(index: u32, id: &str, cost: Value) -> CardDef {
    json_as(json!({
        "id": id,
        "index": index.to_string(),
        "name": format!("{id} (Heroic fixture)"),
        "set": "Core",
        "type": "Spell",
        "tags": [],
        "rarity": "Common",
        "token": false,
        "cost": cost,
        "base": { "keywords": [], "text": id },
        "radiant": { "keywords": [], "text": id },
    }))
}

fn defs() -> Vec<CardDef> {
    vec![
        spell(5865220, HERO, json!({ "base": PRICE, "embiggen": MIGHTY_PRICE })),
        spell(5865221, CASTER, json!(0)),
        json_as(json!({
            "id": GARDEN,
            "index": "5865222",
            "name": "vg-heroic-garden (Heroic fixture)",
            "set": "Core",
            "type": "Field Spell",
            "tags": [],
            "rarity": "Common",
            "token": false,
            "cost": 0,
            "base": { "keywords": [], "text": GARDEN },
            "radiant": { "keywords": [], "text": GARDEN },
        })),
    ]
}

fn hit_enemy_hero(amount: i32) -> Effect {
    effects::damage(json_as(json!({ "to": { "of": "enemyHero" }, "amount": amount })))
}

fn hero() -> Script {
    Script {
        modes: vec![heroic_modes(&OPTIONS)],
        cry: Some(hook(|ctx| {
            let mut out = vec![hit_enemy_hero(TEXT_HIT)];
            for option in heroic_options(ctx, &OPTIONS) {
                out.push(hit_enemy_hero(option_hit(&option)));
            }
            out
        })),
        ..Script::default()
    }
}

fn caster() -> Script {
    Script {
        cry: Some(hook(|_ctx| {
            vec![effects::cast_new(json_as(json!({ "def": HERO, "random": true })))]
        })),
        ..Script::default()
    }
}

fn register() {
    setup_catalog();
    let mut catalog: CardDefs = registered_catalog().clone();
    for def in defs() {
        catalog.insert(def.id.clone(), def);
    }
    register_catalog(catalog);
    let mut merged: IndexMap<String, CardScripts> = registered_scripts().clone();
    merged.insert(HERO.to_string(), both(hero()));
    merged.insert(CASTER.to_string(), both(caster()));
    merged.insert(
        GARDEN.to_string(),
        both(Script {
            static_flags: Some(json_as(json!({ "embiggenGarden": GARDEN_PREMIUM }))),
            ..Script::default()
        }),
    );
    register_scripts(merged);
}

/// p1's main phase with `MANA` mana, holding `hand`.
fn board(seed: &str, hand: Value) -> Scenario {
    board_with(seed, hand, json!([]))
}

/// `board` with p1's `backrow`.
fn board_with(seed: &str, hand: Value, backrow: Value) -> Scenario {
    register();
    let mut s = scenario(json!({
        "seed": seed,
        "p1": { "hand": hand, "backrow": backrow, "library": [], "mana": MANA },
        "p2": { "library": [] },
    }));
    for player in [P1, P2] {
        s.state_mut().players[player].auto_end_turn = Some(false);
    }
    s
}

fn hero_id(s: &Scenario) -> String {
    s.hand(P1)
        .iter()
        .find(|card| card.def_id == HERO)
        .map(|card| card.id.clone())
        .expect("in hand")
}

/// Each listed play's embiggen choice and modes.
fn listed(s: &Scenario) -> Vec<(bool, Vec<String>)> {
    plays_in(s.state(), P1, &hero_id(s))
        .into_iter()
        .filter_map(|action| match action {
            ActionBody::Play { embiggen, modes, .. } => {
                Some((embiggen == Some(true), modes.unwrap_or_default()))
            }
            _ => None,
        })
        .collect()
}

/// Every hit on p2's hero, in order.
fn hits(s: &Scenario) -> Vec<i32> {
    let hero = format!("hero-{P2}");
    s.events()
        .iter()
        .filter_map(|event| match event {
            GameEvent::Damage {
                target_id, amount, ..
            } if *target_id == hero => Some(*amount),
            _ => None,
        })
        .collect()
}

fn mana(s: &Scenario) -> i32 {
    s.state().players[P1].mana.current
}

mod r5865020_heroic {
    use super::*;

    /// R5865020: the normal price offers each option and never Mighty; the Mighty price offers Mighty alone.
    #[test]
    fn r5865020_each_price_offers_its_own_options() {
        let s = board("vg-heroic", json!([HERO]));
        let mut offered = listed(&s);
        offered.dedup();
        let one = |option: &str| vec![option.to_string()];
        assert_eq!(
            offered,
            vec![
                (false, one("one")),
                (false, one("two")),
                (false, one("four")),
                (true, one(MIGHTY)),
            ]
        );
    }

    /// R5865020: a normal play pays its price and runs its text, then the declared option.
    #[test]
    fn r5865020_a_normal_play_runs_one_option() {
        let mut s = board("vg-heroic", json!([HERO]));
        let id = hero_id(&s);
        s.play(&id, json!({ "modes": ["two"] }));
        assert_eq!(hits(&s), vec![TEXT_HIT, option_hit("two")]);
        assert_eq!(mana(&s), MANA - PRICE);
    }

    /// R5865020: a Mighty play pays the dearer price and runs every option, in the order printed.
    #[test]
    fn r5865020_a_mighty_play_runs_every_option_in_order() {
        let mut s = board("vg-heroic", json!([HERO]));
        let id = hero_id(&s);
        s.play(&id, json!({ "embiggen": true, "modes": [MIGHTY] }));
        let mut want = vec![TEXT_HIT];
        want.extend(OPTIONS.iter().map(|option| option_hit(option)));
        assert_eq!(hits(&s), want);
        assert_eq!(mana(&s), MANA - MIGHTY_PRICE);
    }

    /// R5865020: Mighty at the normal price, an option at the Mighty price and no option are refused.
    #[test]
    fn r5865020_a_choice_not_matching_its_price_is_refused() {
        let mut s = board("vg-heroic", json!([HERO]));
        let id = hero_id(&s);
        s.expect_refused(|s| s.play(&id, json!({ "modes": [MIGHTY] })));
        s.expect_refused(|s| s.play(&id, json!({ "embiggen": true, "modes": ["one"] })));
        s.expect_refused(|s| s.play(&id, json!({ "modes": [] })));
        assert!(hits(&s).is_empty());
    }

    /// R5865020: a cast is never Mighty: a random cast runs one option at random, free.
    #[test]
    fn r5865020_a_random_cast_runs_one_option() {
        for seed in ["vg-heroic-a", "vg-heroic-b", "vg-heroic-c", "vg-heroic-d"] {
            let mut s = board(seed, json!([CASTER]));
            let id = s.hand(P1)[0].id.clone();
            s.play(&id, json!({}));
            let hits = hits(&s);
            assert_eq!(hits.len(), 2, "{seed}: the text and one option");
            assert_eq!(hits[0], TEXT_HIT);
            assert!(
                OPTIONS.iter().any(|option| option_hit(option) == hits[1]),
                "{seed}"
            );
            assert_eq!(mana(&s), MANA, "{seed}: free");
        }
    }

    /// R5865020, R5109000: while Mountaintop Garden acts, the normal price plays it Embiggened, so Mighty.
    #[test]
    fn r5865020_mountaintop_garden_plays_it_mighty_at_its_normal_price() {
        let mut s = board_with("vg-heroic", json!([HERO]), json!([GARDEN]));
        let id = hero_id(&s);
        s.play(&id, json!({ "modes": ["two"] }));
        let mut want = vec![TEXT_HIT];
        want.extend(OPTIONS.iter().map(|option| option_hit(option)));
        assert_eq!(hits(&s), want);
        assert_eq!(mana(&s), MANA - PRICE);
    }
}
