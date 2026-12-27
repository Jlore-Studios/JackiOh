//! The Vainglorious rank system (R7771000 to R7771006, issue #7771, E29), VG #209 to #213 a line each.

use jackioh_engine::config::{
    NATURAL_RANK_MAX, NATURAL_RANK_MIN, RANK_BONUS_ARMOR, RANK_BONUS_HIT_CAP, RANK_BONUS_TOP, RANK_BOOST,
    RANK_MIN, RANK_SHIFT_STEP,
};
use jackioh_engine::effects::{DELAYED_ALLURE_HOOK, fuse_cards, rank_down, rank_up};
use jackioh_engine::ranks::{self, RankMemory, RankText};
use jackioh_engine::resolve::{HookOptions, apply_effects, make_context};
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

use crate::rules::fixtures::harness::{live, live_mut, setup_catalog};

/// The rank line alone.
const SYSTEM: &str = "vg-rank-system";
/// BOOST.
const BOOSTER: &str = "vg-rank-booster";
/// #209's fight.
const FIGHT: &str = "vg-rank-fight";
/// #210's bonus.
const BONUS: &str = "vg-rank-bonus";
/// #212's memory.
const MEMORY: &str = "vg-rank-memory";
/// A first-attack rider (VG #42's shape, R5865217).
const RIDER: &str = "vg-rank-rider";
/// A (0) 3/6 Unit.
const UNIT: &str = "vg-rank-unit";
/// Indestructible.
const STURDY: &str = "vg-rank-sturdy";
/// A (0) 0/20 wall.
const WALL: &str = "vg-rank-wall";
/// A blank Spell.
const SPELL: &str = "vg-rank-spell";

const ATTACK: i32 = 3;
const HEALTH: i32 = 6;
const WALL_HEALTH: i32 = 20;
const RIDER_DAMAGE: i32 = 5;

// Fixtures

fn card(index: u32, id: &str, type_: &str, stats: Option<(i32, i32)>, keywords: Value) -> CardDef {
    let face = match stats {
        Some((attack, health)) => json!({
            "attack": attack, "health": health, "keywords": keywords, "text": id,
        }),
        None => json!({ "keywords": keywords, "text": id }),
    };
    json_as(json!({
        "id": id,
        "index": index.to_string(),
        "name": format!("{id} (rank fixture)"),
        "set": "Core",
        "type": type_,
        "tags": [],
        "rarity": "Common",
        "token": false,
        "cost": 0,
        "base": face.clone(),
        "radiant": face,
    }))
}

/// The catalog's `boost`, as #209 to #213 declare it.
fn boost_param() -> Vec<Param> {
    json_as(json!([{
        "key": "boost", "base": RANK_BOOST.base, "radiant": RANK_BOOST.radiant,
        "better": "up", "step": 1, "min": 1,
    }]))
}

fn defs() -> Vec<CardDef> {
    let field_spell = |index: u32, id: &str| card(index, id, "Field Spell", None, json!([]));
    vec![
        field_spell(7771000, SYSTEM),
        CardDef {
            params: Some(boost_param()),
            ..field_spell(7771001, BOOSTER)
        },
        field_spell(7771002, FIGHT),
        field_spell(7771003, BONUS),
        field_spell(7771004, MEMORY),
        card(7771005, UNIT, "Unit", Some((ATTACK, HEALTH)), json!([])),
        card(
            7771006,
            STURDY,
            "Unit",
            Some((ATTACK, HEALTH)),
            json!([{ "kind": "Indestructible" }]),
        ),
        card(7771007, WALL, "Unit", Some((0, WALL_HEALTH)), json!([])),
        card(7771008, SPELL, "Spell", None, json!([])),
        field_spell(8819007, RIDER),
    ]
}

fn ranked(text: RankText) -> Script {
    Script {
        ranks: Some(text),
        ..Script::default()
    }
}

fn faces(base: RankText, radiant: RankText) -> CardScripts {
    CardScripts {
        base: ranked(base),
        radiant: ranked(radiant),
    }
}

/// Fixtures plus this file's.
fn register() {
    setup_catalog();
    let mut catalog: CardDefs = registered_catalog().clone();
    for def in defs() {
        catalog.insert(def.id.clone(), def);
    }
    register_catalog(catalog);
    let text = RankText::default();
    let mut scripts = scripts::registered_scripts();
    scripts.insert(SYSTEM.to_string(), faces(text, text));
    scripts.insert(
        BOOSTER.to_string(),
        faces(RankText::boosting(false), RankText::boosting(true)),
    );
    let fight = RankText { fight: true, ..text };
    scripts.insert(FIGHT.to_string(), faces(fight, fight));
    let bonus = RankText { bonus: true, ..text };
    scripts.insert(BONUS.to_string(), faces(bonus, bonus));
    scripts.insert(
        MEMORY.to_string(),
        faces(
            RankText {
                memory: Some(RankMemory::Lower),
                ..text
            },
            RankText {
                memory: Some(RankMemory::LowerOrEqual),
                ..text
            },
        ),
    );
    let rider = Script {
        static_flags: Some(json_as(json!({ "firstAttackRider": { "damage": RIDER_DAMAGE } }))),
        ..Script::default()
    };
    scripts.insert(
        RIDER.to_string(),
        CardScripts {
            base: rider.clone(),
            radiant: rider,
        },
    );
    register_scripts(scripts);
}

/// A backrow entry, face-up.
fn standing(def: &str) -> Value {
    json!({ "def": def, "faceUp": true })
}

/// A Radiant backrow entry, face-up.
fn standing_radiant(def: &str) -> Value {
    json!({ "def": def, "faceUp": true, "radiant": true })
}

/// An Attack Position entry.
fn attacking(def: &str) -> Value {
    json!({ "def": def, "position": "ATK" })
}

/// p1's main phase.
fn board(seed: &str, p1: Value, p2: Value) -> Scenario {
    register();
    let mut s = scenario(json!({ "seed": seed, "active": "p1", "p1": p1, "p2": p2 }));
    for player in [P1, P2] {
        s.state_mut().players[player].auto_end_turn = Some(false);
    }
    s
}

fn set_rank(s: &mut Scenario, id: &str, rank: i32) {
    live_mut(s.state_mut(), id).rank = Some(rank);
}

fn rank(s: &Scenario, id: &str) -> Option<i32> {
    ranks::rank_of(s.state(), &live(s.state(), id))
}

fn keywords(s: &Scenario, id: &str) -> Vec<Keyword> {
    layers::unit_view(s.state(), &live(s.state(), id)).keywords
}

fn has(s: &Scenario, id: &str, kind: KeywordKind) -> bool {
    keywords(s, id).iter().any(|keyword| keyword.kind() == kind)
}

fn zone_of(s: &Scenario, id: &str) -> ZoneName {
    live(s.state(), id).zone.z()
}

/// One state check.
fn check(s: &mut Scenario) {
    let state = s.state_mut();
    let mut events: Vec<GameEvent> = Vec::new();
    let mut rng = Rng::new(&state.seed.clone(), state.rng_cursor);
    {
        let mut sink = EngineSink::new(state, &mut events, &mut rng);
        state_check::state_check(&mut sink);
    }
    state.rng_cursor = rng.cursor();
}

/// Runs `effect` as p1's.
fn run(s: &mut Scenario, effect: Effect) {
    let state = s.state_mut();
    let mut events: Vec<GameEvent> = Vec::new();
    let mut rng = Rng::new(&state.seed.clone(), state.rng_cursor);
    {
        let mut sink = EngineSink::new(state, &mut events, &mut rng);
        let mut ctx = make_context(
            &mut sink,
            None,
            HookOptions {
                controller: Some(P1),
                ..HookOptions::default()
            },
        );
        apply_effects(&[effect], &mut ctx);
    }
    state.rng_cursor = rng.cursor();
}

fn damage_of(s: &Scenario, id: &str) -> i32 {
    live(s.state(), id).damage
}

mod r7771000_natural_ranks {
    use super::*;

    #[test]
    fn r7771000_no_ranked_field_spell_draws_no_rank_and_reads_none() {
        let mut s = board(
            "r7771000-off",
            json!({ "field": [attacking(UNIT)], "hand": [UNIT], "library": [] }),
            json!({ "field": [], "hand": [], "library": [] }),
        );
        let unit = s.unit_at(P1, 1).id;
        let cursor = s.state().rng_cursor;
        check(&mut s);
        assert_eq!(s.state().rng_cursor, cursor, "no draw while the system is off");
        assert_eq!(live(s.state(), &unit).rank, None);
        assert_eq!(rank(&s, &unit), None);
        assert!(!ranks::ranks_on(s.state()));
    }

    #[test]
    fn r7771000_a_ranked_field_spell_draws_a_natural_rank_1_to_10_for_hands_graveyards_and_the_field() {
        let mut s = board(
            "r7771000-on",
            json!({
                "field": [attacking(UNIT)],
                "backrow": [standing(SYSTEM)],
                "hand": [UNIT, SPELL],
                "graveyard": [UNIT],
                "library": [UNIT],
            }),
            json!({ "field": [attacking(WALL)], "hand": [SPELL], "library": [UNIT] }),
        );
        // Start unranked.
        let ids: Vec<String> = every_instance(s.state()).map(|card| card.id.clone()).collect();
        for id in &ids {
            live_mut(s.state_mut(), id.as_str()).rank = None;
        }
        let cursor = s.state().rng_cursor;
        check(&mut s);
        assert!(
            s.state().rng_cursor > cursor,
            "the ranks are the match rng's draws"
        );
        let ranked: Vec<CardInstance> = [P1, P2]
            .into_iter()
            .flat_map(|player| {
                let mut cards = s.hand(player);
                cards.extend(s.pile(player, "graveyard"));
                cards.extend(s.unit(player, 1));
                cards
            })
            .collect();
        assert_eq!(ranked.len(), 6);
        for card in ranked {
            let natural = card
                .rank
                .expect("every card in a hand, a graveyard or on the field is ranked");
            assert!((NATURAL_RANK_MIN..=NATURAL_RANK_MAX).contains(&natural));
        }
        for player in [P1, P2] {
            for card in s.pile(player, "library") {
                assert_eq!(card.rank, None, "a library card waits until it is needed");
            }
        }
        // Drawn once.
        let after = s.state().rng_cursor;
        check(&mut s);
        assert_eq!(s.state().rng_cursor, after);
    }

    #[test]
    fn r7771000_a_card_keeps_its_natural_rank_through_r78s_reset() {
        let mut s = board(
            "r7771000-kept",
            json!({ "field": [attacking(UNIT)], "backrow": [standing(SYSTEM)], "library": [] }),
            json!({ "library": [] }),
        );
        let unit = s.unit_at(P1, 1).id;
        set_rank(&mut s, &unit, 7);
        live_mut(s.state_mut(), &unit).rank_shift = Some(2);
        let mut card = live(s.state(), &unit);
        zones::reset_instance(&mut card);
        assert_eq!(card.rank, Some(7));
        assert_eq!(card.rank_shift, None, "a shift is the stay's (R7771004)");
    }

    #[test]
    fn r7771000_the_view_shows_a_readable_cards_rank_and_hides_the_opponents_hand() {
        let mut s = board(
            "r7771000-view",
            json!({ "field": [attacking(UNIT)], "backrow": [standing(SYSTEM)], "hand": [SPELL], "library": [] }),
            json!({ "field": [attacking(WALL)], "hand": [SPELL], "library": [] }),
        );
        let unit = s.unit_at(P1, 1).id;
        let wall = s.unit_at(P2, 1).id;
        let mine = s.hand(P1)[0].id.clone();
        set_rank(&mut s, &unit, 4);
        set_rank(&mut s, &wall, 6);
        set_rank(&mut s, &mine, 2);
        let theirs = s.hand(P2)[0].id.clone();
        set_rank(&mut s, &theirs, 9);
        let view = s.view(P1);
        let unit_rank = view.you.units[0].as_ref().and_then(|unit| unit.rank);
        let wall_rank = view.opponent.units[0].as_ref().and_then(|unit| unit.rank);
        assert_eq!(unit_rank, Some(4));
        assert_eq!(wall_rank, Some(6), "a Unit's rank is public");
        match &view.you.hand {
            HandView::Cards(cards) => assert_eq!(cards[0].rank, Some(2)),
            HandView::Count { .. } => panic!("the viewer's own hand is cards"),
        }
        assert!(
            matches!(view.opponent.hand, HandView::Count { .. }),
            "the opponent's hand is a count, its ranks unseen"
        );
        let off = board(
            "r7771000-view-off",
            json!({ "field": [attacking(UNIT)], "library": [] }),
            json!({ "library": [] }),
        );
        let view = off.view(P1);
        assert_eq!(view.you.units[0].as_ref().and_then(|unit| unit.rank), None);
    }
}

mod r7771001_boost {
    use super::*;

    #[test]
    fn r7771001_a_boost_raises_its_controllers_units_only_while_it_stands() {
        let mut s = board(
            "r7771001-boost",
            json!({ "field": [attacking(UNIT)], "backrow": [standing(BOOSTER)], "hand": [SPELL], "library": [] }),
            json!({ "field": [attacking(WALL)], "library": [] }),
        );
        let unit = s.unit_at(P1, 1).id;
        let wall = s.unit_at(P2, 1).id;
        let held = s.hand(P1)[0].id.clone();
        set_rank(&mut s, &unit, 4);
        set_rank(&mut s, &wall, 4);
        set_rank(&mut s, &held, 4);
        assert_eq!(rank(&s, &unit), Some(4 + RANK_BOOST.base));
        assert_eq!(rank(&s, &wall), Some(4), "an enemy Unit is not BOOSTED");
        assert_eq!(rank(&s, &held), Some(4), "a hand card is no Unit on the field");
    }

    #[test]
    fn r7771001_a_radiant_face_boosts_three_and_two_sources_add() {
        let mut s = board(
            "r7771001-radiant",
            json!({
                "field": [attacking(UNIT)],
                "backrow": [standing_radiant(BOOSTER), standing(BOOSTER)],
                "library": [],
            }),
            json!({ "library": [] }),
        );
        let unit = s.unit_at(P1, 1).id;
        set_rank(&mut s, &unit, 2);
        assert_eq!(rank(&s, &unit), Some(2 + RANK_BOOST.radiant + RANK_BOOST.base));
    }

    /// p1's backrow cards.
    fn backrow(s: &Scenario) -> Vec<String> {
        let row = &s.state().players[P1].backrow;
        row.iter().flatten().map(|card| card.id.clone()).collect()
    }

    fn tune(s: &mut Scenario, id: &str, steps: i32) {
        step_param(live_mut(s.state_mut(), id), "boost", steps);
    }

    #[test]
    fn r7771001_a_tuned_boost_moves_the_rank_the_view_and_the_fight() {
        let tuned = RANK_BOOST.base + 2;
        for (steps, boost, winner_is_mine) in [(0, RANK_BOOST.base, false), (2, tuned, true)] {
            let mut s = board(
                "r7771001-tuned",
                json!({ "field": [attacking(UNIT)], "backrow": [standing(BOOSTER), standing(FIGHT)], "library": [] }),
                json!({ "field": [attacking(UNIT)], "library": [] }),
            );
            let mine = s.unit_at(P1, 1).id;
            let theirs = s.unit_at(P2, 1).id;
            set_rank(&mut s, &mine, 3);
            set_rank(&mut s, &theirs, 5);
            let booster = backrow(&s)[0].clone();
            tune(&mut s, &booster, steps);
            assert_eq!(rank(&s, &mine), Some(3 + boost));
            assert_eq!(rank(&s, &theirs), Some(5), "an enemy Unit's rank does not move");
            let shown = s.view(P1).you.units[0].as_ref().and_then(|unit| unit.rank);
            assert_eq!(shown, Some(3 + boost));
            s.attack(mine.as_str(), theirs.as_str());
            let (won, lost) = if winner_is_mine {
                (&mine, &theirs)
            } else {
                (&theirs, &mine)
            };
            assert_eq!(zone_of(&s, won), ZoneName::Field);
            assert_eq!(zone_of(&s, lost), ZoneName::Graveyard);
        }
    }

    #[test]
    fn r7771001_a_radiant_boost_nerfed_once_gives_two_ranks() {
        let mut s = board(
            "r7771001-nerfed",
            json!({ "field": [attacking(UNIT)], "backrow": [standing_radiant(BOOSTER)], "library": [] }),
            json!({ "library": [] }),
        );
        let unit = s.unit_at(P1, 1).id;
        set_rank(&mut s, &unit, 4);
        let booster = backrow(&s)[0].clone();
        tune(&mut s, &booster, -1);
        assert_eq!(rank(&s, &unit), Some(4 + RANK_BOOST.radiant - 1));
    }

    #[test]
    fn r7771001_a_fusion_of_two_boosts_moves_once_a_step() {
        // (each source's steps before the Fuse, the fused card's after it)
        for (before, after) in [(0, 0), (0, 1), (1, 0)] {
            let mut s = board(
                "r7771001-fused",
                json!({ "field": [attacking(UNIT)], "backrow": [standing(BOOSTER), standing(BOOSTER)], "library": [] }),
                json!({ "library": [] }),
            );
            let unit = s.unit_at(P1, 1).id;
            set_rank(&mut s, &unit, 4);
            let sources = backrow(&s);
            for source in &sources {
                tune(&mut s, source, before);
            }
            let apart = 4 + 2 * (RANK_BOOST.base + before);
            assert_eq!(rank(&s, &unit), Some(apart));
            run(
                &mut s,
                fuse_cards(json_as(json!({
                    "targetInstanceId": sources[0], "instanceIds": [sources[1]],
                }))),
            );
            let fused = backrow(&s);
            assert_eq!(fused.len(), 1, "PREMISE: the two are one card");
            assert_eq!(rank(&s, &unit), Some(apart), "the Fuse alone moves nothing");
            tune(&mut s, &fused[0], after);
            assert_eq!(rank(&s, &unit), Some(apart + after));
        }
    }
}

mod r7771002_fight {
    use super::*;

    fn fight_board(seed: &str, attacker: i32, defender: i32, backrow: Value) -> (Scenario, String, String) {
        let mut s = board(
            seed,
            json!({ "field": [attacking(UNIT)], "backrow": backrow, "library": [] }),
            json!({ "field": [attacking(UNIT)], "library": [] }),
        );
        let a = s.unit_at(P1, 1).id;
        let d = s.unit_at(P2, 1).id;
        set_rank(&mut s, &a, attacker);
        set_rank(&mut s, &d, defender);
        (s, a, d)
    }

    #[test]
    fn r7771002_the_lower_ranked_defender_is_destroyed_before_combat() {
        let (mut s, a, d) = fight_board("r7771002-defender", 6, 3, json!([standing(FIGHT)]));
        s.attack(a.as_str(), d.as_str());
        assert_eq!(zone_of(&s, &d), ZoneName::Graveyard);
        assert_eq!(
            damage_of(&s, &a),
            0,
            "no combat: the defender struck nothing back"
        );
    }

    #[test]
    fn r7771002_the_lower_ranked_attacker_is_destroyed_and_deals_nothing() {
        let (mut s, a, d) = fight_board("r7771002-attacker", 2, 8, json!([standing(FIGHT)]));
        s.attack(a.as_str(), d.as_str());
        assert_eq!(zone_of(&s, &a), ZoneName::Graveyard);
        assert_eq!(damage_of(&s, &d), 0);
    }

    #[test]
    fn r5865217_an_attack_a_rank_fight_ends_leaves_no_bonus() {
        let riding = json!([standing(FIGHT), standing(RIDER)]);
        let (mut s, a, d) = fight_board("r5865217-rank-fight", 6, 3, riding);
        s.attack(a.as_str(), d.as_str());
        assert_eq!(zone_of(&s, &d), ZoneName::Graveyard);
        assert_eq!(live(s.state(), &a).attack_rider, None);
        // Its second attack this turn is not the turn's first.
        live_mut(s.state_mut(), &a)
            .granted_keywords
            .push(Keyword::Windfury);
        let hero = s.state().players[P2].hero.health;
        s.attack(a.as_str(), "hero");
        assert_eq!(hero - s.state().players[P2].hero.health, ATTACK);
    }

    #[test]
    fn r7771002_a_tie_is_won_by_the_side_holding_the_fight() {
        let (mut s, a, d) = fight_board("r7771002-tie-attacker", 5, 5, json!([standing(FIGHT)]));
        s.attack(a.as_str(), d.as_str());
        assert_eq!(
            zone_of(&s, &d),
            ZoneName::Graveyard,
            "p1 holds the fight, so p1's Unit wins"
        );
        assert_eq!(zone_of(&s, &a), ZoneName::Field);

        // Defender holds the fight.
        let mut s = board(
            "r7771002-tie-defender",
            json!({ "field": [attacking(UNIT)], "library": [] }),
            json!({ "field": [attacking(UNIT)], "backrow": [standing(FIGHT)], "library": [] }),
        );
        let a = s.unit_at(P1, 1).id;
        let d = s.unit_at(P2, 1).id;
        set_rank(&mut s, &a, 5);
        set_rank(&mut s, &d, 5);
        s.attack(a.as_str(), d.as_str());
        assert_eq!(zone_of(&s, &a), ZoneName::Graveyard);
        assert_eq!(zone_of(&s, &d), ZoneName::Field);
    }

    #[test]
    fn r7771002_a_tie_with_both_sides_holding_the_fight_is_a_coin() {
        let mut losers: Vec<&str> = Vec::new();
        for seed in 0..40 {
            let mut s = board(
                &format!("r7771002-coin-{seed}"),
                json!({ "field": [attacking(UNIT)], "backrow": [standing(FIGHT)], "library": [] }),
                json!({ "field": [attacking(UNIT)], "backrow": [standing(FIGHT)], "library": [] }),
            );
            let a = s.unit_at(P1, 1).id;
            let d = s.unit_at(P2, 1).id;
            set_rank(&mut s, &a, 5);
            set_rank(&mut s, &d, 5);
            s.attack(a.as_str(), d.as_str());
            let a_gone = zone_of(&s, &a) == ZoneName::Graveyard;
            let d_gone = zone_of(&s, &d) == ZoneName::Graveyard;
            assert!(a_gone != d_gone, "exactly one Unit loses the tie");
            losers.push(if a_gone { "attacker" } else { "defender" });
        }
        assert!(losers.contains(&"attacker") && losers.contains(&"defender"));
    }

    #[test]
    fn r7771002_with_no_fight_the_combat_is_plain() {
        let (mut s, a, d) = fight_board("r7771002-none", 9, 1, json!([standing(SYSTEM)]));
        s.attack(a.as_str(), d.as_str());
        assert_eq!(damage_of(&s, &d), ATTACK);
        assert_eq!(damage_of(&s, &a), ATTACK);
    }

    #[test]
    fn r7771002_an_indestructible_loser_stands_and_the_combat_goes_on() {
        let mut s = board(
            "r7771002-sturdy",
            json!({ "field": [attacking(UNIT)], "backrow": [standing(FIGHT)], "library": [] }),
            json!({ "field": [attacking(STURDY)], "library": [] }),
        );
        let a = s.unit_at(P1, 1).id;
        let d = s.unit_at(P2, 1).id;
        set_rank(&mut s, &a, 8);
        set_rank(&mut s, &d, 1);
        s.attack(a.as_str(), d.as_str());
        assert_eq!(zone_of(&s, &d), ZoneName::Field);
        assert_eq!(damage_of(&s, &a), ATTACK, "the combat went on: it struck back");
    }
    /// The seat's forecast of `attacker`'s attack on `defender` (R3100000).
    fn forecast_of(s: &Scenario, attacker: &str, defender: &str) -> AttackForecast {
        query::combat_forecast(s.state(), P1)
            .attacks
            .into_iter()
            .find(|entry| entry.attacker_id == attacker && entry.target_id == defender)
            .expect("the attack is legal, so it is forecast")
    }

    #[test]
    fn r7771002_the_forecast_reads_the_fight_as_the_attack_plays_it() {
        // The defender loses: the forecast says it dies and no blow is traded.
        let (mut s, a, d) = fight_board("r7771002-forecast-defender", 6, 3, json!([standing(FIGHT)]));
        let forecast = forecast_of(&s, &a, &d);
        assert!(forecast.kills && forecast.survives);
        assert_eq!(
            (forecast.dealt, forecast.taken),
            (0, 0),
            "no combat follows the fight"
        );
        s.attack(a.as_str(), d.as_str());
        assert_eq!(zone_of(&s, &d), ZoneName::Graveyard);
        assert_eq!(damage_of(&s, &a), forecast.taken);

        // The attacker loses: the forecast says it dies and deals nothing.
        let (mut s, a, d) = fight_board("r7771002-forecast-attacker", 2, 8, json!([standing(FIGHT)]));
        let forecast = forecast_of(&s, &a, &d);
        assert!(!forecast.kills && !forecast.survives);
        assert_eq!((forecast.dealt, forecast.taken), (0, 0));
        s.attack(a.as_str(), d.as_str());
        assert_eq!(zone_of(&s, &a), ZoneName::Graveyard);
        assert_eq!(damage_of(&s, &d), forecast.dealt);

        // An Indestructible loser stands, so the forecast is the plain combat's.
        let mut s = board(
            "r7771002-forecast-sturdy",
            json!({ "field": [attacking(UNIT)], "backrow": [standing(FIGHT)], "library": [] }),
            json!({ "field": [attacking(STURDY)], "library": [] }),
        );
        let a = s.unit_at(P1, 1).id;
        let d = s.unit_at(P2, 1).id;
        set_rank(&mut s, &a, 8);
        set_rank(&mut s, &d, 1);
        let forecast = forecast_of(&s, &a, &d);
        assert_eq!(forecast.taken, ATTACK, "the defender strikes back");
        s.attack(a.as_str(), d.as_str());
        assert_eq!(zone_of(&s, &d), ZoneName::Field);
        assert_eq!(damage_of(&s, &a), forecast.taken);
        assert_eq!(damage_of(&s, &d), forecast.dealt);
    }
}

mod r7771003_bonus {
    use super::*;

    fn bonus_board(seed: &str, rank: i32) -> (Scenario, String) {
        let mut s = board(
            seed,
            json!({ "field": [attacking(UNIT)], "backrow": [standing(BONUS)], "library": [] }),
            json!({ "field": [attacking(WALL)], "library": [] }),
        );
        let unit = s.unit_at(P1, 1).id;
        set_rank(&mut s, &unit, rank);
        let wall = s.unit_at(P2, 1).id;
        set_rank(&mut s, &wall, NATURAL_RANK_MIN + 1);
        (s, unit)
    }

    #[test]
    fn r7771003_each_rank_has_the_tables_keywords() {
        let (s, unit) = bonus_board("r7771003-rush", 2);
        assert!(has(&s, &unit, KeywordKind::Rush));
        assert!(!has(&s, &unit, KeywordKind::Fragile));
        let (s, unit) = bonus_board("r7771003-armor", 3);
        assert_eq!(
            layers::unit_view(s.state(), &live(s.state(), &unit)).armor,
            RANK_BONUS_ARMOR
        );
        let (s, unit) = bonus_board("r7771003-swagger", 5);
        assert!(has(&s, &unit, KeywordKind::Frenzy) && has(&s, &unit, KeywordKind::FirstStrike));
        let (s, unit) = bonus_board("r7771003-amazing", 8);
        for kind in [
            KeywordKind::Ranged,
            KeywordKind::Lifesteal,
            KeywordKind::Pierce,
            KeywordKind::Windfury,
        ] {
            assert!(has(&s, &unit, kind));
        }
    }

    #[test]
    fn r7771003_rank_10_and_past_has_every_bonus_from_rank_1() {
        let (s, unit) = bonus_board("r7771003-top", 13);
        for kind in [
            KeywordKind::Fragile,
            KeywordKind::Rush,
            KeywordKind::Frenzy,
            KeywordKind::FirstStrike,
            KeywordKind::Poisonous,
            KeywordKind::Ranged,
            KeywordKind::Lifesteal,
            KeywordKind::Pierce,
            KeywordKind::Windfury,
        ] {
            assert!(has(&s, &unit, kind), "{kind:?}");
        }
        let bonus = ranks::bonus_at(13);
        assert_eq!(bonus, ranks::bonus_at(RANK_BONUS_TOP));
        assert!(bonus.always_radiant && bonus.allures_damaged);
        assert_eq!(bonus.hit_cap, Some(RANK_BONUS_HIT_CAP));
        assert!(!bonus.destroyed_at_end_of_turn, "Unranked's is no rank's bonus");
        let ranged = bonus
            .keywords
            .iter()
            .filter(|keyword| keyword.kind() == KeywordKind::Ranged);
        assert_eq!(ranged.count(), 1, "a keyword had twice is had once");
    }

    #[test]
    fn r7771003_no_bonus_without_a_bonus_aura() {
        let mut s = board(
            "r7771003-none",
            json!({ "field": [attacking(UNIT)], "backrow": [standing(SYSTEM)], "library": [] }),
            json!({ "library": [] }),
        );
        let unit = s.unit_at(P1, 1).id;
        set_rank(&mut s, &unit, 2);
        assert!(!has(&s, &unit, KeywordKind::Rush));
    }

    #[test]
    fn r7771003_worthy_foe_takes_one_damage_a_hit() {
        let mut s = board(
            "r7771003-cap",
            json!({ "field": [attacking(UNIT)], "backrow": [standing(BONUS)], "library": [] }),
            json!({ "field": [attacking(UNIT)], "library": [] }),
        );
        let a = s.unit_at(P1, 1).id;
        let d = s.unit_at(P2, 1).id;
        set_rank(&mut s, &a, 4);
        set_rank(&mut s, &d, 4);
        s.attack(a.as_str(), d.as_str());
        assert_eq!(damage_of(&s, &a), RANK_BONUS_HIT_CAP);
        assert_eq!(
            damage_of(&s, &d),
            RANK_BONUS_HIT_CAP,
            "the bonus is every Unit's, the enemy's too"
        );
    }

    #[test]
    fn r7771003_unranked_is_destroyed_at_its_controllers_end_of_turn() {
        let mut s = board(
            "r7771003-unranked",
            json!({ "field": [attacking(UNIT)], "backrow": [standing(BONUS)], "library": [UNIT, UNIT] }),
            json!({ "field": [attacking(UNIT)], "library": [UNIT, UNIT] }),
        );
        let mine = s.unit_at(P1, 1).id;
        let theirs = s.unit_at(P2, 1).id;
        set_rank(&mut s, &mine, RANK_MIN);
        set_rank(&mut s, &theirs, RANK_MIN);
        s.end_turn();
        assert_eq!(zone_of(&s, &mine), ZoneName::Graveyard);
        assert_eq!(
            zone_of(&s, &theirs),
            ZoneName::Field,
            "only at the end of its controller's turn"
        );
    }

    #[test]
    fn r7771003_the_hotness_allures_the_enemy_it_damages() {
        let (mut s, unit) = bonus_board("r7771003-hotness", 7);
        let wall = s.unit_at(P2, 1).id;
        s.attack(unit.as_str(), wall.as_str());
        let allures = s
            .state()
            .delayed
            .iter()
            .filter(|delayed| {
                delayed.owner == P1
                    && delayed.watch.as_deref() == Some(wall.as_str())
                    && delayed.resume.hook == DELAYED_ALLURE_HOOK
            })
            .count();
        assert_eq!(allures, 1);
    }

    #[test]
    fn r7771003_pinnacle_makes_the_unit_radiant_and_it_stays_so() {
        let (mut s, unit) = bonus_board("r7771003-pinnacle", 9);
        assert!(!live(s.state(), &unit).radiant);
        check(&mut s);
        assert!(live(s.state(), &unit).radiant);
        set_rank(&mut s, &unit, 2);
        check(&mut s);
        assert!(live(s.state(), &unit).radiant, "Always Radiant: it stays Radiant");
    }
}

mod r7771004_shifts {
    use super::*;

    #[test]
    fn r7771004_a_shift_moves_the_rank_and_stops_at_rank_0() {
        let mut s = board(
            "r7771004-shift",
            json!({ "field": [attacking(UNIT)], "backrow": [standing(SYSTEM)], "library": [] }),
            json!({ "library": [] }),
        );
        let unit = s.unit_at(P1, 1).id;
        set_rank(&mut s, &unit, 1);
        run(&mut s, rank_up(unit.as_str()));
        assert_eq!(rank(&s, &unit), Some(1 + RANK_SHIFT_STEP));
        run(&mut s, rank_down(unit.as_str()));
        run(&mut s, rank_down(unit.as_str()));
        assert_eq!(rank(&s, &unit), Some(RANK_MIN));
        run(&mut s, rank_down(unit.as_str()));
        assert_eq!(rank(&s, &unit), Some(RANK_MIN));
        run(&mut s, rank_up(unit.as_str()));
        assert_eq!(rank(&s, &unit), Some(1), "a shift down past 0 was no shift");
    }

    #[test]
    fn r7771004_the_highest_ranked_unit_is_the_leftmost_on_a_tie() {
        let mut s = board(
            "r7771004-highest",
            json!({
                "field": [attacking(UNIT), attacking(UNIT), attacking(UNIT)],
                "backrow": [standing(SYSTEM)],
                "library": [],
            }),
            json!({ "library": [] }),
        );
        let ids: Vec<String> = (1..=3).map(|lane| s.unit_at(P1, lane).id).collect();
        set_rank(&mut s, &ids[0], 3);
        set_rank(&mut s, &ids[1], 7);
        set_rank(&mut s, &ids[2], 7);
        let highest = ranks::highest_ranked_unit(s.state(), P1).map(|unit| unit.id);
        assert_eq!(highest, Some(ids[1].clone()));
        let order: Vec<String> = ranks::units_by_rank(s.state(), P1)
            .into_iter()
            .map(|(unit, _)| unit.id)
            .collect();
        assert_eq!(order, vec![ids[1].clone(), ids[2].clone(), ids[0].clone()]);
    }
}

mod r7771005_memory {
    use super::*;

    fn memory_board(seed: &str, memory: Value) -> (Scenario, Vec<String>) {
        let s = board(
            seed,
            json!({ "backrow": [memory], "hand": [UNIT, UNIT, SPELL], "library": [] }),
            json!({ "library": [] }),
        );
        let hand: Vec<String> = s.hand(P1).into_iter().map(|card| card.id).collect();
        (s, hand)
    }

    #[test]
    fn r7771005_a_card_played_at_a_lower_rank_than_the_last_is_made_radiant() {
        let (mut s, hand) = memory_board("r7771005-lower", standing(MEMORY));
        set_rank(&mut s, &hand[0], 6);
        set_rank(&mut s, &hand[1], 4);
        set_rank(&mut s, &hand[2], 4);
        s.play(hand[0].as_str(), json!({ "zone": 1 }));
        assert!(
            !live(s.state(), &hand[0]).radiant,
            "the first play has nothing to compare"
        );
        assert_eq!(s.state().players[P1].last_played_rank, Some(6));
        s.play(hand[1].as_str(), json!({ "zone": 2 }));
        assert!(live(s.state(), &hand[1]).radiant);
        assert_eq!(s.state().players[P1].last_played_rank, Some(4));
        s.play(hand[2].as_str(), json!({}));
        assert!(!live(s.state(), &hand[2]).radiant, "an equal rank is not lower");
    }

    #[test]
    fn r7771005_the_radiant_face_counts_an_equal_rank() {
        let (mut s, hand) = memory_board("r7771005-equal", standing_radiant(MEMORY));
        set_rank(&mut s, &hand[0], 5);
        set_rank(&mut s, &hand[1], 5);
        s.play(hand[0].as_str(), json!({ "zone": 1 }));
        s.play(hand[1].as_str(), json!({ "zone": 2 }));
        assert!(live(s.state(), &hand[1]).radiant);
    }

    #[test]
    fn r7771005_a_higher_rank_is_not_made_radiant_and_no_memory_means_no_compare() {
        let (mut s, hand) = memory_board("r7771005-higher", standing(MEMORY));
        set_rank(&mut s, &hand[0], 3);
        set_rank(&mut s, &hand[1], 8);
        s.play(hand[0].as_str(), json!({ "zone": 1 }));
        s.play(hand[1].as_str(), json!({ "zone": 2 }));
        assert!(!live(s.state(), &hand[1]).radiant);
        assert_eq!(s.state().players[P1].last_played_rank, Some(8));

        // System off.
        let mut off = board(
            "r7771005-off",
            json!({ "hand": [UNIT], "library": [] }),
            json!({ "library": [] }),
        );
        let card = off.hand(P1)[0].id.clone();
        off.play(card.as_str(), json!({ "zone": 1 }));
        assert_eq!(off.state().players[P1].last_played_rank, None);
    }
}

mod r9686003_the_memory_holds_a_boosted_rank {
    use super::*;

    /// p1's hand of two Units and a Spell beside a memory and a BOOST; the first played at rank 5.
    fn after_rank_5(seed: &str, first: usize, second_rank: i32) -> (Scenario, String) {
        let mut s = board(
            seed,
            json!({ "backrow": [standing(MEMORY), standing(BOOSTER)], "hand": [UNIT, UNIT, SPELL], "library": [] }),
            json!({ "library": [] }),
        );
        let hand: Vec<String> = s.hand(P1).into_iter().map(|card| card.id).collect();
        for id in &hand {
            set_rank(&mut s, id, second_rank);
        }
        set_rank(&mut s, &hand[first], 5);
        let zone = if first == 2 {
            json!({})
        } else {
            json!({ "zone": 1 })
        };
        s.play(hand[first].as_str(), zone);
        (s, hand[1].clone())
    }

    #[test]
    fn r9686003_a_unit_is_remembered_boosted_and_the_next_card_judged_unboosted() {
        let boosted = 5 + RANK_BOOST.base;
        for (rank, radiant) in [(boosted - 1, true), (boosted, false)] {
            let (mut s, second) = after_rank_5(&format!("r9686003-unit-{rank}"), 0, rank);
            assert_eq!(s.state().players[P1].last_played_rank, Some(boosted));
            s.play(second.as_str(), json!({ "zone": 2 }));
            assert_eq!(live(s.state(), &second).radiant, radiant, "rank {rank}");
        }
    }

    #[test]
    fn r9686003_a_spell_is_never_boosted_so_an_equal_rank_is_not_lower() {
        for (rank, radiant) in [(4, true), (5, false)] {
            let (mut s, second) = after_rank_5(&format!("r9686003-spell-{rank}"), 2, rank);
            assert_eq!(s.state().players[P1].last_played_rank, Some(5));
            s.play(second.as_str(), json!({ "zone": 2 }));
            assert_eq!(live(s.state(), &second).radiant, radiant, "rank {rank}");
        }
    }
}

mod r7771006_many_sources {
    use super::*;

    #[test]
    fn r7771006_two_bonus_auras_give_one_bonus() {
        let mut s = board(
            "r7771006-bonus",
            json!({ "field": [attacking(UNIT)], "backrow": [standing(BONUS), standing(BONUS)], "library": [] }),
            json!({ "library": [] }),
        );
        let unit = s.unit_at(P1, 1).id;
        set_rank(&mut s, &unit, 3);
        assert_eq!(
            layers::unit_view(s.state(), &live(s.state(), &unit)).armor,
            RANK_BONUS_ARMOR,
            "Armor 3, not 6"
        );
    }

    #[test]
    fn r7771006_two_fights_fight_once() {
        let mut s = board(
            "r7771006-fight",
            json!({ "field": [attacking(UNIT), attacking(UNIT)], "backrow": [standing(FIGHT), standing(FIGHT)], "library": [] }),
            json!({ "field": [attacking(UNIT)], "library": [] }),
        );
        let a = s.unit_at(P1, 1).id;
        let d = s.unit_at(P2, 1).id;
        set_rank(&mut s, &a, 9);
        set_rank(&mut s, &d, 2);
        s.attack(a.as_str(), d.as_str());
        assert_eq!(zone_of(&s, &d), ZoneName::Graveyard);
        assert_eq!(zone_of(&s, &a), ZoneName::Field);
    }
}
