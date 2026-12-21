//! VG casts and time (E10, E11, E15; R7767005 to R7767008) on `vg-turn-` fixtures: a Cast for the opponent,
//! a frozen hero and set max mana with its upkeep.

use jackioh_engine::effects::{
    self, CastHow, CastNewArgs, CastNewDef, FreezeHeroArgs, LoseMaxManaArgs, PlayerSpec, SetMaxManaArgs,
};
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

use crate::rules::fixtures::harness::{Bench, both, setup_catalog};

/// (1) Spell: `HIT` to its caster's enemy hero.
const BOLT: &str = "vg-turn-bolt";
/// (1) Spell: `HIT` to a Unit or hero its caster declares.
const AIMED: &str = "vg-turn-aimed";
/// (1) Spell: "Freeze your hero" (VG #215.3's shape).
const WINTER: &str = "vg-turn-winter";
/// (0) Spell, for the libraries.
const BLANK: &str = "vg-turn-blank";

const HIT: i32 = 2;
/// The max a Payday Loan sets (VG #190's base face).
const LOAN: i32 = 8;

fn card(index: u32, id: &str, cost: i32) -> CardDef {
    let face = json!({ "keywords": [], "text": id });
    json_as(json!({
        "id": id,
        "index": index.to_string(),
        "name": format!("{id} (VG turn fixture)"),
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

fn register() {
    setup_catalog();
    let mut catalog: CardDefs = registered_catalog().clone();
    for def in [
        card(7767020, BOLT, 1),
        card(7767021, AIMED, 1),
        card(7767022, WINTER, 1),
        card(7767023, BLANK, 0),
    ] {
        catalog.insert(def.id.clone(), def);
    }
    register_catalog(catalog);
    let mut scripts: IndexMap<String, CardScripts> = registered_scripts().clone();
    scripts.insert(
        BOLT.to_string(),
        both(Script {
            cry: Some(hook(|_ctx| {
                vec![effects::damage(json_as(
                    json!({ "to": { "of": "enemyHero" }, "amount": HIT }),
                ))]
            })),
            ..Script::default()
        }),
    );
    scripts.insert(
        AIMED.to_string(),
        both(Script {
            targets: vec![TargetDecl::target(
                1,
                1,
                json!({ "side": "any", "of": ["unit", "hero"] }),
            )],
            cry: Some(hook(|_ctx| {
                vec![effects::damage(json_as(
                    json!({ "to": { "of": "chosen" }, "amount": HIT }),
                ))]
            })),
            ..Script::default()
        }),
    );
    scripts.insert(
        WINTER.to_string(),
        both(Script {
            cry: Some(hook(|_ctx| vec![effects::freeze_hero(FreezeHeroArgs::default())])),
            ..Script::default()
        }),
    );
    scripts.insert(BLANK.to_string(), both(Script::default()));
    register_scripts(scripts);
}

fn board(p1_hand: Value) -> Scenario {
    register();
    let mut s = scenario(json!({
        "seed": "vg-turn",
        "p1": { "hand": p1_hand, "library": [BLANK, BLANK, BLANK, BLANK], "mana": 3 },
        "p2": { "hand": [], "library": [BLANK, BLANK, BLANK, BLANK], "mana": 3 },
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

/// p1 three turns in, below the mana cap, so each turn still brings a crystal (§2.3).
fn early(s: &mut Scenario) {
    let side = &mut s.state_mut().players[P1];
    side.turns_started = 3;
    side.mana.perm_mod = 0;
    side.mana.max = max_mana_for(side);
    side.mana.current = side.mana.max;
}

fn hero_health(s: &Scenario, player: PlayerId) -> i32 {
    s.state().players[player].hero.health
}

fn mana(s: &Scenario, player: PlayerId) -> (i32, i32) {
    let held = &s.state().players[player].mana;
    (held.max, held.current)
}

fn labels(s: &Scenario, player: PlayerId) -> Vec<String> {
    s.view(player)
        .you
        .modifiers
        .iter()
        .map(|modifier| modifier.label.clone())
        .collect()
}

fn cast_for_enemy(def: &str) -> Effect {
    effects::cast_new(CastNewArgs {
        def: CastNewDef::from(def),
        radiant: None,
        how: CastHow {
            caster: Some(PlayerSpec::Enemy),
            ..CastHow::default()
        },
    })
}

mod r7767005_set_max_mana {
    use super::*;

    #[test]
    fn r7767005_max_mana_is_set_and_gained_crystals_arrive_empty() {
        let mut s = board(json!([]));
        early(&mut s);
        let (_, current) = mana(&s, P1);
        run(
            &mut s,
            effects::set_max_mana(SetMaxManaArgs {
                amount: LOAN,
                player: None,
            }),
            P1,
        );
        assert_eq!(mana(&s, P1), (LOAN, current));
        s.end_turn().end_turn();
        assert_eq!(
            mana(&s, P1),
            (LOAN + 1, LOAN + 1),
            "a crystal more at the next turn"
        );
    }

    #[test]
    fn r7767005_a_lower_max_takes_current_down_to_it() {
        let mut s = board(json!([]));
        run(
            &mut s,
            effects::set_max_mana(SetMaxManaArgs {
                amount: LOAN,
                player: None,
            }),
            P1,
        );
        run(
            &mut s,
            effects::set_max_mana(SetMaxManaArgs {
                amount: 2,
                player: None,
            }),
            P1,
        );
        let (max, current) = mana(&s, P1);
        assert_eq!(max, 2);
        assert!(current <= 2);
        run(
            &mut s,
            effects::set_max_mana(SetMaxManaArgs {
                amount: -5,
                player: None,
            }),
            P1,
        );
        assert_eq!(mana(&s, P1), (0, 0), "held to 0");
    }
}

mod r7767006_upkeep {
    use super::*;

    #[test]
    fn r7767006_max_mana_falls_at_each_of_its_players_turn_ends() {
        let mut s = board(json!([]));
        early(&mut s);
        run(
            &mut s,
            effects::set_max_mana(SetMaxManaArgs {
                amount: LOAN,
                player: None,
            }),
            P1,
        );
        run(
            &mut s,
            effects::lose_max_mana_each_turn(LoseMaxManaArgs {
                amount: 1,
                player: None,
                no_growth: None,
            }),
            P1,
        );
        assert_eq!(
            labels(&s, P1),
            vec!["At the end of your turn, lose 1 max mana".to_string()]
        );
        s.end_turn();
        assert_eq!(mana(&s, P1).0, LOAN - 1, "this turn's end");
        let p2_max = mana(&s, P2).0;
        s.end_turn();
        assert_eq!(mana(&s, P2).0, p2_max, "the opponent's turn end leaves theirs");
        assert_eq!(mana(&s, P1).0, LOAN, "the next turn's crystal");
        s.end_turn();
        assert_eq!(mana(&s, P1).0, LOAN - 1);
    }

    /// R8566015 (VG #190's Payday Loan since #8566): with `noGrowth` the turn's start gives no crystal, so the
    /// upkeep walks max mana down a step each turn.
    #[test]
    fn r8566015_with_no_growth_the_crystals_stop_and_the_upkeep_walks_max_mana_down() {
        let mut s = board(json!([]));
        early(&mut s);
        run(
            &mut s,
            effects::lose_max_mana_each_turn(LoseMaxManaArgs {
                amount: 1,
                player: None,
                no_growth: Some(true),
            }),
            P1,
        );
        assert_eq!(
            labels(&s, P1),
            vec!["You gain no mana crystals, and at the end of your turn lose 1 max mana".to_string()]
        );
        let max = mana(&s, P1).0;
        s.end_turn();
        assert_eq!(mana(&s, P1).0, max - 1, "this turn's end");
        s.end_turn();
        assert_eq!(mana(&s, P1).0, max - 1, "no crystal at the next turn's start");
        s.end_turn();
        assert_eq!(mana(&s, P1).0, max - 2);
    }

    #[test]
    fn r7767006_one_made_during_a_turns_end_waits_a_turn() {
        let mut s = board(json!([]));
        early(&mut s);
        s.state_mut().phase = Phase::End;
        run(
            &mut s,
            effects::lose_max_mana_each_turn(LoseMaxManaArgs {
                amount: 1,
                player: None,
                no_growth: None,
            }),
            P1,
        );
        s.state_mut().phase = Phase::Main;
        let max = mana(&s, P1).0;
        s.end_turn();
        assert_eq!(mana(&s, P1).0, max, "not this turn's end");
        s.end_turn().end_turn();
        assert_eq!(mana(&s, P1).0, max, "a crystal gained, one lost");
    }
}

mod r7767007_frozen_hero {
    use super::*;

    fn turn_events(s: &Scenario) -> Vec<(String, PlayerId)> {
        s.events()
            .iter()
            .filter_map(|event| match event {
                GameEvent::TurnStarted { player, .. } => Some(("started".to_string(), *player)),
                GameEvent::TurnEnded { player, .. } => Some(("ended".to_string(), *player)),
                GameEvent::TurnCutShort { player, .. } => Some(("cut".to_string(), *player)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn r7767007_the_rest_of_the_turn_is_passed() {
        let mut s = board(json!([WINTER, BOLT]));
        let winter = s.hand(P1)[0].id.clone();
        s.play(winter.as_str(), json!({}));
        assert_eq!(s.state().active, P2, "the turn ended once it resolved");
        let cut = s.events().iter().find_map(|event| match event {
            GameEvent::TurnCutShort {
                player,
                by_instance_id,
            } => Some((*player, by_instance_id.clone())),
            _ => None,
        });
        assert_eq!(cut, Some((P1, Some(winter))));
        assert!(
            labels(&s, P1)
                .iter()
                .any(|label| label
                    == "Your hero is frozen: you take no action until the end of your next turn")
        );
    }

    #[test]
    fn r7767007_the_next_turn_starts_and_ends_with_no_action() {
        let mut s = board(json!([WINTER]));
        let winter = s.hand(P1)[0].id.clone();
        s.play(winter.as_str(), json!({}));
        let held = s.hand(P1).len();
        s.end_turn();
        assert_eq!(
            turn_events(&s),
            vec![
                ("cut".to_string(), P1),
                ("ended".to_string(), P1),
                ("started".to_string(), P2),
                ("ended".to_string(), P2),
                ("started".to_string(), P1),
                ("cut".to_string(), P1),
                ("ended".to_string(), P1),
                ("started".to_string(), P2),
            ]
        );
        assert_eq!(s.state().active, P2);
        assert_eq!(s.hand(P1).len(), held + 1, "its draw happened");
        assert!(labels(&s, P1).is_empty(), "thawed at that turn's cleanup");
        s.end_turn();
        assert_eq!(
            (s.state().active, s.state().phase),
            (P1, Phase::Main),
            "free again"
        );
    }

    #[test]
    fn r7767007_frozen_on_the_opponents_turn_passes_the_next_one() {
        let mut s = board(json!([]));
        s.end_turn();
        run(
            &mut s,
            effects::freeze_hero(FreezeHeroArgs {
                player: Some(PlayerSpec::Enemy),
            }),
            P2,
        );
        assert_eq!(s.state().active, P2, "not the opponent's turn");
        s.end_turn();
        assert_eq!(s.state().active, P2, "p1's turn passed");
        s.end_turn();
        assert_eq!(s.state().active, P1);
    }
}

mod r7767008_cast_for_the_opponent {
    use super::*;

    #[test]
    fn r7767008_a_cast_for_the_opponent_is_theirs() {
        let mut s = board(json!([]));
        let (mine, theirs) = (hero_health(&s, P1), hero_health(&s, P2));
        run(&mut s, cast_for_enemy(BOLT), P1);
        assert_eq!((hero_health(&s, P1), hero_health(&s, P2)), (mine - HIT, theirs));
        let landed: Vec<String> = s
            .pile(P2, "graveyard")
            .iter()
            .map(|card| card.def_id.clone())
            .collect();
        assert_eq!(
            landed,
            vec![BOLT.to_string()],
            "into its caster's graveyard (R87)"
        );
        assert!(s.pile(P1, "graveyard").is_empty());
    }

    #[test]
    fn r7767008_its_choices_are_the_opponents() {
        let mut s = board(json!([]));
        run(&mut s, cast_for_enemy(AIMED), P1);
        let asked = s.state().pending.as_ref().map(|pending| pending.player_id);
        assert_eq!(asked, Some(P2));
    }
}
