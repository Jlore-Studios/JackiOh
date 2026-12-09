//! Artifacts (R6063200 to R6063209): the card type no deck holds, the per-seat zone it sits in from setup, the
//! hooks that answer from it, its Activates, the disabled flag and the Discover over a side's artifacts, the
//! view, and what nothing else reaches.
//!
//! Fixtures: `fx-` defs from 60630 (BUILD §0), test-only artifacts through the testkit's override.

use jackioh_engine::effects::{
    DisableArtifactArgs, DisableArtifactsArgs, DiscoverArtifactArgs, ExileRandomFromCatalogArgs,
    RememberArgs, StealTarget, SummonArgs, destroy_all, disable_artifact, disable_artifacts,
    discover_artifact, draw, exile_random_from_catalog, remember, steal, summon,
};
use jackioh_engine::subsystems::activate::{ARTIFACT_DISABLED_REFUSAL, why_cannot_activate_ability};
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

use crate::rules::fixtures::catalog::{spell_def, token_def, unit_def, vanilla_deck};
use crate::rules::fixtures::harness::{act, act_logged, act_result, apply_now, both, input, setup_catalog};

/// "Your Units have +1 Attack."
const AURA: &str = "fx-60630";
/// "After you play a Spell, summon a Pup."
const FEEDER: &str = "fx-60631";
/// "Whenever a Unit dies, count it." Its count shows (R280) and lasts the game.
const TALLY: &str = "fx-60632";
/// "At the end of your turn, deal 1 damage to the enemy hero."
const DUSK: &str = "fx-60633";
/// "At the start of the game, deal 3 damage to the enemy hero."
const DAWN: &str = "fx-60634";
/// Handlock's Life Tap: "Activate: draw a card and take 2 damage."
const TAP: &str = "fx-60635";
/// "Your Spells cost (0)."
const PRICE: &str = "fx-60636";
/// Honest Work: "At the start of the game, the enemy Discovers one of their artifacts: it is disabled."
const HONEST: &str = "fx-60637";
/// A Spell that does nothing, cost `SPELL_COST`.
const SPELL: &str = "fx-60638";
/// A vanilla Unit, 2/2.
const GRUNT: &str = "fx-60639";
/// "Disable every enemy artifact."
const SNUFF: &str = "fx-60640";
const PUP_NAME: &str = "artifact-pup";
const AURA_ATTACK: i32 = 1;
const DUSK_DAMAGE: i32 = 1;
const DAWN_DAMAGE: i32 = 3;
const TAP_DAMAGE: i32 = 2;
const SPELL_COST: i32 = 3;
const TALLY_KEY: &str = "deaths";
const TALLY_LABEL: &str = "deaths";
const HONEST_STEP: &str = "pick";
/// A (5) Spell with the Fruit tag.
const FRUIT: &str = "fx-60641";
/// Mana Ceiling: "Your Fruits can't cost more than (2)."
const CEILING: &str = "fx-60642";
/// Lost Ones: "At the start of the game, put 3 random Radiant cards into your exile."
const LOST: &str = "fx-60643";
/// "At the start of the game, the enemy Discovers one of their artifacts but Life Tap: it is disabled."
const PICKY: &str = "fx-60644";
const FRUIT_COST: i32 = 5;
const CAP: i32 = 2;
const LOST_CARDS: i32 = 3;

fn pup() -> String {
    token_def(PUP_NAME, Vec::<Tag>::new()).id
}

fn artifact_def(index: i32, text: &str) -> CardDef {
    json_as(json!({
        "id": format!("fx-{index}"),
        "index": index.to_string(),
        "name": format!("Fixture Artifact {index}"),
        "set": "Core",
        "type": "Artifact",
        "tags": [],
        "rarity": "Common",
        "token": false,
        "cost": 0,
        "base": { "keywords": [], "text": text },
        "radiant": { "keywords": [], "text": text },
    }))
}

fn defs() -> Vec<CardDef> {
    vec![
        artifact_def(60630, "Your Units have +1 Attack."),
        artifact_def(60631, "After you play a Spell, summon a Pup."),
        artifact_def(60632, "Whenever a Unit dies, count it: deaths."),
        artifact_def(60633, "At the end of your turn, deal 1 damage to the enemy hero."),
        artifact_def(
            60634,
            "At the start of the game, deal 3 damage to the enemy hero.",
        ),
        artifact_def(60635, "Activate: Draw a card and take 2 damage."),
        artifact_def(60636, "Your Spells cost (0)."),
        artifact_def(
            60637,
            "At the start of the game, the enemy Discovers one of their artifacts: it is disabled.",
        ),
        spell_def(60638, json!({ "cost": SPELL_COST })),
        unit_def(60639, json!({})),
        spell_def(
            60640,
            json!({ "cost": 0, "base": { "keywords": [], "text": "Disable every enemy artifact." } }),
        ),
        token_def(PUP_NAME, Vec::<Tag>::new()),
        spell_def(60641, json!({ "cost": FRUIT_COST, "tags": ["Fruit"] })),
        artifact_def(60642, "Your Fruits can't cost more than (2)."),
        artifact_def(
            60643,
            "At the start of the game, put 3 random Radiant cards into your exile.",
        ),
        artifact_def(
            60644,
            "At the start of the game, the enemy Discovers one of their artifacts but Life Tap: it is disabled.",
        ),
    ]
}

fn damage_to(of: &str, amount: i32) -> Effect {
    jackioh_engine::effects::damage(json_as(json!({ "to": { "of": of }, "amount": amount })))
}

fn deaths(card: &CardInstance) -> i32 {
    card.memory
        .get(TALLY_KEY)
        .and_then(Value::as_i64)
        .map_or(0, |n| n as i32)
}

fn scripts() -> Vec<(&'static str, CardScripts)> {
    vec![
        (
            AURA,
            both(Script {
                aura: Some(aura_hook(|args| {
                    let controller = args.self_.controller;
                    vec![AuraEntry {
                        applies: Box::new(move |unit: &CardInstance| {
                            matches!(unit.zone, Zone::Field { row: Row::Units, .. })
                                && unit.controller == controller
                        }),
                        mod_: json_as(json!({ "attack": AURA_ATTACK })),
                    }]
                })),
                ..Script::default()
            }),
        ),
        (
            FEEDER,
            both(Script {
                triggers: vec![
                    TriggerDef::new("feed", &[GameEventType::CardPlayed], |_ctx, _event| {
                        vec![summon(SummonArgs {
                            def_id: Some(pup()),
                            ..SummonArgs::default()
                        })]
                    })
                    .with_when(|ctx, event| {
                        matches!(event, GameEvent::CardPlayed { player, def_id, .. }
                            if *player == ctx.controller && def_id == SPELL)
                    }),
                ],
                ..Script::default()
            }),
        ),
        (
            TALLY,
            both(Script {
                triggers: vec![TriggerDef::new(
                    "tally",
                    &[GameEventType::Destroyed],
                    |ctx, _event| {
                        let seen = ctx.live_self().map_or(0, deaths);
                        vec![remember(RememberArgs {
                            key: TALLY_KEY.to_string(),
                            value: json!(seen + 1),
                        })]
                    },
                )],
                preview: Some(condition_hook(|c| {
                    vec![PreviewValue {
                        label: TALLY_LABEL.to_string(),
                        value: deaths(c.self_),
                        display: None,
                        ids: None,
                    }]
                })),
                ..Script::default()
            }),
        ),
        (
            DUSK,
            both(Script {
                end_of_turn: Some(hook(|_ctx| vec![damage_to("enemyHero", DUSK_DAMAGE)])),
                ..Script::default()
            }),
        ),
        (
            DAWN,
            both(Script {
                start_of_game: Some(hook(|_ctx| vec![damage_to("enemyHero", DAWN_DAMAGE)])),
                ..Script::default()
            }),
        ),
        (
            TAP,
            both(Script {
                activations: vec![ActivationDecl {
                    id: "lifeTap".to_string(),
                    label: "Life Tap".to_string(),
                    uses: ActivationUses::Count(1),
                    cost: None,
                    targets: vec![],
                    modes: vec![],
                    can_activate: None,
                    has: None,
                    run: hook(|_ctx| {
                        vec![
                            draw(json_as(json!({ "count": 1 }))),
                            damage_to("selfHero", TAP_DAMAGE),
                        ]
                    }),
                }],
                ..Script::default()
            }),
        ),
        (
            PRICE,
            both(Script {
                cost_aura: Some(read_hook(|_args| {
                    json_as::<Vec<CostAura>>(json!([{ "whose": "yours", "types": ["Spell"], "setTo": 0 }]))
                })),
                ..Script::default()
            }),
        ),
        (
            HONEST,
            both(Script {
                start_of_game: Some(hook(|_ctx| {
                    vec![discover_artifact(DiscoverArtifactArgs {
                        step: HONEST_STEP.to_string(),
                        ..DiscoverArtifactArgs::default()
                    })]
                })),
                resume: [(
                    HONEST_STEP,
                    hook(|_ctx| vec![disable_artifact(DisableArtifactArgs::default())]),
                )]
                .into_iter()
                .collect(),
                ..Script::default()
            }),
        ),
        (
            SNUFF,
            both(Script {
                cry: Some(hook(|_ctx| {
                    vec![disable_artifacts(DisableArtifactsArgs::default())]
                })),
                ..Script::default()
            }),
        ),
        (
            CEILING,
            both(Script {
                cost_aura: Some(read_hook(|_args: CostAuraArgs<'_>| -> Vec<CostAura> {
                    vec![CostAura {
                        rule: CostRule {
                            tags: Some(vec![Tag::Fruit]),
                            cap: Some(CAP),
                            ..CostRule::default()
                        },
                        whose: CostAuraWhose::Yours,
                        ban: None,
                    }]
                })),
                ..Script::default()
            }),
        ),
        (
            LOST,
            both(Script {
                start_of_game: Some(hook(|_ctx| {
                    vec![exile_random_from_catalog(ExileRandomFromCatalogArgs {
                        query: CatalogQueryArgs::default(),
                        count: LOST_CARDS,
                        player: None,
                        radiant: Some(true),
                    })]
                })),
                ..Script::default()
            }),
        ),
        (
            PICKY,
            both(Script {
                start_of_game: Some(hook(|ctx| {
                    let only: Vec<String> = live_artifacts_of(&*ctx.state, ctx.controller.opponent())
                        .filter(|card| card.def_id != TAP)
                        .map(|card| card.id.clone())
                        .collect();
                    vec![discover_artifact(DiscoverArtifactArgs {
                        step: HONEST_STEP.to_string(),
                        only: Some(only),
                        ..DiscoverArtifactArgs::default()
                    })]
                })),
                resume: [(
                    HONEST_STEP,
                    hook(|_ctx| vec![disable_artifact(DisableArtifactArgs::default())]),
                )]
                .into_iter()
                .collect(),
                ..Script::default()
            }),
        ),
    ]
}

fn register() {
    setup_catalog();
    let mut catalog = registered_catalog().clone();
    for def in defs() {
        catalog.insert(def.id.clone(), def);
    }
    register_catalog(catalog);
    let mut table = registered_scripts();
    for (id, script) in scripts() {
        table.insert(id.to_string(), script);
    }
    register_scripts(table);
}

/// p1's main phase with these artifacts; both hands hold a card and both libraries two, so no turn ends by
/// itself.
fn board(seed: &str, p1: Value, p2: Value) -> Scenario {
    register();
    let side = |artifacts: Value, field: Value| {
        json!({
            "hand": [GRUNT],
            "library": [GRUNT, GRUNT, GRUNT],
            "artifacts": artifacts,
            "field": field,
            "mana": 10,
        })
    };
    let mut s = scenario(json!({
        "seed": seed,
        "p1": side(p1, json!([{ "def": GRUNT, "lane": 1 }])),
        "p2": side(p2, json!([{ "def": GRUNT, "lane": 1 }])),
    }));
    s.state_mut().players.p1.auto_end_turn = Some(false);
    s.state_mut().players.p2.auto_end_turn = Some(false);
    s
}

fn seeds(ids: &[(&str, bool)]) -> Option<Vec<ArtifactSeed>> {
    (!ids.is_empty()).then(|| {
        ids.iter()
            .map(|(id, radiant)| ArtifactSeed {
                id: (*id).to_string(),
                radiant: *radiant,
            })
            .collect()
    })
}

fn options(seed: &str, p1: &[(&str, bool)], p2: &[(&str, bool)]) -> CreateGameOptions {
    register();
    CreateGameOptions {
        seed: seed.to_string(),
        decks: (vanilla_deck(DECK_SIZE, 1), vanilla_deck(DECK_SIZE, 21)),
        artifacts: Some(PerPlayerOpt {
            p1: seeds(p1),
            p2: seeds(p2),
        }),
        ..CreateGameOptions::default()
    }
}

/// Both seats keep their hands; the actions, logged.
fn past_mulligans(state: &GameState, log: &mut Vec<Action>) -> GameState {
    let mut state = state.clone();
    for player in [P1, P2] {
        if state.pending.is_some() {
            break;
        }
        let keep: Vec<String> = state.players[player]
            .hand
            .iter()
            .map(|card| card.id.clone())
            .collect();
        state = act_logged(
            &state,
            input(json!({ "type": "mulligan", "keep": keep, "playerId": player })),
            log,
        )
        .state;
    }
    state
}

fn begun(options: &CreateGameOptions, log: &mut Vec<Action>) -> GameState {
    past_mulligans(&begin_game(&create_game(options)).state, log)
}

fn artifact_ids(state: &GameState, player: PlayerId) -> Vec<String> {
    artifacts_of(state, player)
        .iter()
        .map(|card| card.id.clone())
        .collect()
}

fn artifact_of(state: &GameState, player: PlayerId, def_id: &str) -> CardInstance {
    artifacts_of(state, player)
        .iter()
        .find(|card| card.def_id == def_id)
        .cloned()
        .unwrap_or_else(|| panic!("{player:?} holds no {def_id}"))
}

mod r6063200_the_artifact_type {
    use super::*;

    #[test]
    fn r6063200_no_deck_holds_an_artifact() {
        register();
        let mut deck = vanilla_deck(DECK_SIZE - 1, 1);
        deck.push(AURA.to_string());
        let refusal = refusal_of(&CreateGameOptions {
            seed: "r6063200-deck".to_string(),
            decks: (deck, vanilla_deck(DECK_SIZE, 21)),
            ..CreateGameOptions::default()
        });
        assert!(
            refusal.contains("is an Artifact and cannot be in a deck"),
            "{refusal}"
        );
    }

    /// The fuzz pools and the dungeon run's cards deal from `deck_legal` and `deckable`: an open set's
    /// Artifact is in neither.
    #[test]
    fn r6063200_no_deck_pool_takes_an_artifact_even_of_an_open_set() {
        use jackioh_engine::catalog::{deck_legal, deckable, set_is_open};
        register();
        let aura = &registered_catalog()[AURA];
        assert!(set_is_open(aura.set), "setup: its set is open");
        assert!(!deck_legal(aura));
        assert!(!deckable(aura));
        assert!(
            deckable(&registered_catalog()[GRUNT]),
            "setup: a Unit of the same set is"
        );
    }

    #[test]
    fn r6063200_no_pool_holds_an_artifact_but_one_naming_it() {
        register();
        let every = jackioh_engine::catalog::query(&Default::default());
        assert!(every.iter().all(|def| def.type_ != CardType::Artifact));
        let named = jackioh_engine::catalog::query(&json_as(json!({ "type": "Artifact", "set": "Core" })));
        assert!(
            named.iter().any(|def| def.id == AURA),
            "a pool naming the type holds it"
        );
        let by_id = jackioh_engine::catalog::query(&json_as(json!({ "defId": TAP })));
        assert_eq!(by_id.len(), 1, "a pool naming its id holds it");
    }
}

mod r6063201_the_zone {
    use super::*;

    /// More artifacts than a hand may hold (`HAND_CAP`), so a limit would show.
    const MANY: usize = jackioh_engine::config::HAND_CAP as usize + 2;
    /// Turns the zone is watched over, two of each seat's.
    const TURNS: usize = 4;

    #[test]
    fn r6063201_each_seat_holds_its_own_artifacts_with_no_limit_for_the_whole_game() {
        let many: Vec<(&str, bool)> = std::iter::repeat_n((AURA, false), MANY).collect();
        let options = options("r6063201-zone", &many, &[]);
        let mut log = Vec::new();
        let mut state = begun(&options, &mut log);
        let ids = artifact_ids(&state, P1);
        assert_eq!(ids.len(), MANY);
        assert!(artifacts_of(&state, P2).is_empty(), "a seat holds only its own");
        for _ in 0..TURNS {
            let active = state.active;
            state = act_logged(
                &state,
                input(json!({ "type": "endTurn", "playerId": active })),
                &mut log,
            )
            .state;
        }
        assert_eq!(artifact_ids(&state, P1), ids, "no card left or joined the zone");
        assert!(
            artifacts_of(&state, P1)
                .iter()
                .all(|card| card.zone == Zone::Artifacts { player: P1 })
        );
    }
}

mod r6063202_setup_lays_the_artifacts {
    use super::*;

    #[test]
    fn r6063202_each_seat_starts_with_its_artifacts_and_a_replay_folds_to_the_same_hash() {
        let options = options("r6063202-setup", &[(TAP, false), (AURA, true)], &[(DUSK, false)]);
        let mut log = Vec::new();
        let state = begun(&options, &mut log);
        let p1: Vec<(String, bool)> = artifacts_of(&state, P1)
            .iter()
            .map(|card| (card.def_id.clone(), card.radiant))
            .collect();
        assert_eq!(p1, [(TAP.to_string(), false), (AURA.to_string(), true)]);
        assert_eq!(artifacts_of(&state, P2)[0].def_id, DUSK);
        assert!(
            artifacts_of(&state, P1)
                .iter()
                .all(|card| card.controller == P1 && card.owner == P1)
        );

        // Life Tap, then the turn ends, Dusk's end of turn on p2's.
        let tap = artifact_of(&state, P1, TAP).id;
        let state = act_logged(
            &state,
            input(json!({ "type": "activate", "instanceId": tap, "playerId": P1 })),
            &mut log,
        )
        .state;
        let state = act_logged(
            &state,
            input(json!({ "type": "endTurn", "playerId": P1 })),
            &mut log,
        )
        .state;
        let folded = jackioh_engine::replay::fold(&jackioh_engine::replay::ReplayInput {
            seed: options.seed.clone(),
            decks: options.decks.clone(),
            log,
            artifacts: options.artifacts.clone(),
            ..Default::default()
        });
        assert_eq!(folded.errors, Vec::new());
        assert_eq!(
            jackioh_engine::replay::hash_state(&folded.state),
            jackioh_engine::replay::hash_state(&state)
        );
    }

    #[test]
    fn r6063202_no_artifacts_hash_as_a_game_without_the_field() {
        let without = CreateGameOptions {
            artifacts: None,
            ..options("r6063202-absent", &[], &[])
        };
        let empty = options("r6063202-absent", &[], &[]);
        let a = create_game(&without);
        let b = create_game(&empty);
        assert_eq!(
            jackioh_engine::replay::hash_state(&a),
            jackioh_engine::replay::hash_state(&b)
        );
        let text = serde_json::to_string(&a).expect("a state serializes");
        assert!(!text.contains("\"artifacts\""), "no seat writes an empty zone");
        assert!(!text.contains("\"disabled\""), "no card writes the flag unset");
    }

    #[test]
    fn r6063202_a_seed_that_is_not_an_artifact_is_refused() {
        let refusal = refusal_of(&options("r6063202-refused", &[(GRUNT, false)], &[]));
        assert!(refusal.contains("R6063202"), "{refusal}");
    }
}

mod r6063203_hooks_answer_from_the_zone {
    use super::*;

    #[test]
    fn r6063203_an_aura_artifact_buffs_its_seats_units() {
        let s = board("r6063203-aura", json!([AURA]), json!([]));
        let mine = s.unit_at(P1, 1).id;
        let theirs = s.unit_at(P2, 1).id;
        assert_eq!(s.stats(mine.as_str()).attack, 2 + AURA_ATTACK);
        assert_eq!(s.stats(theirs.as_str()).attack, 2);
    }

    #[test]
    fn r6063203_a_cost_rule_artifact_prices_its_seats_spells() {
        let mut s = board("r6063203-price", json!([PRICE]), json!([]));
        s.state_mut().players.p1.mana.current = 0;
        let spell = in_hand_of(&mut s, SPELL, P1);
        assert!(s.can_play(spell.as_str()), "a (0) Spell with no mana");
        s.play(spell.as_str(), json!({}));
        assert_eq!(s.state().players.p1.mana.current, 0);
    }

    #[test]
    fn r6063203_after_you_play_a_spell_the_artifact_summons() {
        let mut s = board("r6063203-feeder", json!([FEEDER]), json!([]));
        let spell = in_hand_of(&mut s, SPELL, P1);
        s.play(spell.as_str(), json!({}));
        let pup = pup();
        assert!(
            jackioh_engine::zones::active_units_of(s.state(), P1)
                .iter()
                .any(|unit| unit.def_id == pup),
            "a Pup was summoned"
        );
    }

    #[test]
    fn r6063203_an_end_of_turn_artifact_answers_at_its_seats_end_of_turn() {
        let mut s = board("r6063203-dusk", json!([DUSK]), json!([]));
        let health = s.state().players.p2.hero.health;
        s.end_turn();
        assert_eq!(s.state().players.p2.hero.health, health - DUSK_DAMAGE);
    }

    #[test]
    fn r6063203_a_death_watching_artifact_keeps_its_count_all_game() {
        let mut s = board("r6063203-tally", json!([TALLY]), json!([]));
        apply_now(s.state_mut(), destroy_all(json_as(json!({ "side": "any" }))));
        let tally = artifact_of(s.state(), P1, TALLY);
        assert_eq!(deaths(&tally), 2, "both Grunts died");
        // Two turns later the count stands, and the view shows it (R280).
        s.end_turn().end_turn();
        let tally = artifact_of(s.state(), P1, TALLY);
        assert_eq!(deaths(&tally), 2);
        let view = s.view(P2);
        let shown = view.opponent.artifacts.expect("p1's artifacts show to p2");
        let preview = shown[0].preview.clone().expect("its count shows");
        assert_eq!(preview[0].value, 2);
    }
}

mod r6063204_start_of_game {
    use super::*;

    #[test]
    fn r6063204_a_start_of_game_artifact_fires_after_the_mulligans() {
        let mut log = Vec::new();
        let with = begun(&options("r6063204-dawn", &[(DAWN, false)], &[]), &mut log);
        let without = begun(&options("r6063204-dawn", &[], &[]), &mut log);
        assert_eq!(
            with.players.p2.hero.health,
            without.players.p2.hero.health - DAWN_DAMAGE
        );
        assert_eq!(with.phase, without.phase);
    }

    #[test]
    fn r6063204_both_seats_artifacts_fire_player_1s_first() {
        let mut log = Vec::new();
        let options = options("r6063204-order", &[(DAWN, false)], &[(DAWN, false)]);
        let created = begin_game(&create_game(&options)).state;
        let order = [
            artifact_of(&created, P1, DAWN).id,
            artifact_of(&created, P2, DAWN).id,
        ];
        let mut state = created;
        let mut events: Vec<GameEvent> = Vec::new();
        for player in [P1, P2] {
            let keep: Vec<String> = state.players[player]
                .hand
                .iter()
                .map(|card| card.id.clone())
                .collect();
            let result = act_logged(
                &state,
                input(json!({ "type": "mulligan", "keep": keep, "playerId": player })),
                &mut log,
            );
            events.extend(result.events);
            state = result.state;
        }
        let sources: Vec<String> = events
            .iter()
            .filter_map(|event| match event {
                GameEvent::Damage { source_id, .. } => source_id.clone(),
                _ => None,
            })
            .collect();
        assert_eq!(sources, order, "p1's artifact first, then p2's");
    }
}

mod r6063205_disabled {
    use super::*;

    #[test]
    fn r6063205_honest_work_asks_the_other_seat_and_disables_its_pick() {
        let mut log = Vec::new();
        let state = begun(
            &options(
                "r6063205-honest",
                &[(AURA, false), (TAP, false)],
                &[(HONEST, false)],
            ),
            &mut log,
        );
        let pending = state.pending.clone().expect("Honest Work's Discover is open");
        assert_eq!(pending.player_id, P1, "the seat whose artifacts they are chooses");
        assert_eq!(pending.kind, PromptKind::Discover);
        let mut offered: Vec<String> = pending
            .options
            .iter()
            .filter_map(|option| match &option.selection {
                Selection::Instance { instance_id } => Some(instance_id.clone()),
                _ => None,
            })
            .collect();
        offered.sort();
        let mut mine = artifact_ids(&state, P1);
        mine.sort();
        assert_eq!(offered, mine, "p1's artifacts, and only theirs");
        // p2's view shows the prompt as p1's, and p1's view offers the cards.
        assert!(view_for(&state, P1).pending.is_some());

        let aura = artifact_of(&state, P1, AURA).id;
        let state = act(
            &state,
            input(json!({
                "type": "answer",
                "choiceId": pending.id,
                "selection": [{ "pick": "instance", "instanceId": aura }],
                "playerId": P1,
            })),
        );
        assert!(state.pending.is_none());
        assert!(is_disabled(&artifact_of(&state, P1, AURA)));
        assert!(!is_disabled(&artifact_of(&state, P1, TAP)));
        let view = view_for(&state, P2);
        let shown = view.opponent.artifacts.expect("p1's artifacts show");
        assert_eq!(shown[0].disabled, Some(true));
        assert_eq!(shown[1].disabled, None);
    }

    #[test]
    fn r6063205_a_disabled_artifacts_hooks_are_silent() {
        let mut s = board("r6063205-silent", json!([AURA, DUSK]), json!([]));
        let mine = s.unit_at(P1, 1).id;
        let snuff = in_hand_of(&mut s, SNUFF, P2);
        // p2 plays "Disable every enemy artifact" on its turn.
        s.end_turn();
        let health = s.state().players.p2.hero.health;
        s.play(snuff.as_str(), json!({}));
        assert!(artifacts_of(s.state(), P1).iter().all(is_disabled));
        assert_eq!(s.stats(mine.as_str()).attack, 2, "the aura is off");
        s.end_turn().end_turn();
        assert_eq!(s.state().players.p2.hero.health, health, "Dusk is silent");
    }
}

mod r6063206_activate {
    use super::*;

    #[test]
    fn r6063206_life_tap_is_a_legal_action_and_draws_and_hurts() {
        let mut s = board("r6063206-tap", json!([TAP]), json!([]));
        let tap = artifact_of(s.state(), P1, TAP).id;
        assert_eq!(s.activations_of(tap.as_str()).len(), 1, "its Activate is legal");
        let (hand, health) = (s.hand(P1).len(), s.state().players.p1.hero.health);
        s.activate(tap.as_str(), json!({}));
        assert_eq!(s.hand(P1).len(), hand + 1);
        assert_eq!(s.state().players.p1.hero.health, health - TAP_DAMAGE);
        // p2 neither activates it nor sees its Activates.
        assert!(why_cannot_activate_ability(s.state(), P2, &tap, None).is_err());
        assert!(
            s.view(P2).opponent.artifacts.expect("shown")[0]
                .activations
                .is_none()
        );
    }

    #[test]
    fn r6063206_a_disabled_artifact_cannot_activate() {
        let mut s = board("r6063206-disabled", json!([TAP]), json!([]));
        let tap = artifact_of(s.state(), P1, TAP).id;
        jackioh_engine::state::find_instance_mut(s.state_mut(), &tap)
            .expect("the artifact")
            .disabled = Some(true);
        assert!(s.activations_of(tap.as_str()).is_empty());
        let refusal = why_cannot_activate_ability(s.state(), P1, &tap, None).expect_err("refused");
        assert_eq!(refusal.message, ARTIFACT_DISABLED_REFUSAL);
    }
}

mod r6063207_the_view {
    use super::*;

    #[test]
    fn r6063207_both_seats_see_both_seats_artifacts_face_up() {
        let s = board(
            "r6063207-view",
            json!([{ "def": AURA, "radiant": true }]),
            json!([DUSK]),
        );
        for viewer in [P1, P2] {
            let view = s.view(viewer);
            let (p1, p2) = if viewer == P1 {
                (view.you, view.opponent)
            } else {
                (view.opponent, view.you)
            };
            let p1 = p1.artifacts.expect("p1's artifacts");
            let p2 = p2.artifacts.expect("p2's artifacts");
            assert_eq!((p1[0].def_id.as_str(), p1[0].radiant), (AURA, true));
            assert_eq!((p2[0].def_id.as_str(), p2[0].radiant), (DUSK, false));
        }
        let none = board("r6063207-none", json!([]), json!([]));
        assert!(none.view(P1).you.artifacts.is_none());
    }
}

mod r6063208_untouchable {
    use super::*;

    #[test]
    fn r6063208_no_target_no_wipe_no_steal_reaches_an_artifact() {
        let mut s = board("r6063208-reach", json!([]), json!([AURA, DUSK]));
        let before = artifact_ids(s.state(), P2);
        let aura = artifact_of(s.state(), P2, AURA).id;

        // A forged play naming it is refused.
        let bolt = in_hand_of(&mut s, SPELL, P1);
        let forged = act_result(
            s.state(),
            input(json!({
                "type": "play",
                "instanceId": bolt,
                "targets": [{ "pick": "instance", "instanceId": aura }],
                "playerId": P1,
            })),
        );
        assert!(forged.error.is_some(), "an artifact is no target");

        // A board wipe of every row, and a steal naming it, leave it where it was.
        apply_now(
            s.state_mut(),
            destroy_all(json_as(json!({ "side": "any", "rows": ["units", "backrow"] }))),
        );
        apply_now(
            s.state_mut(),
            steal(StealTarget {
                instance_id: Some(aura.clone()),
                ..StealTarget::default()
            }),
        );
        assert_eq!(artifact_ids(s.state(), P2), before);
        assert_eq!(artifact_of(s.state(), P2, AURA).controller, P2);
        assert!(artifacts_of(s.state(), P1).is_empty());
    }

    #[test]
    fn r6063208_no_permanent_pool_or_count_holds_an_artifact() {
        let s = board("r6063208-pools", json!([AURA, TAP]), json!([DUSK]));
        let state = s.state();
        let artifacts: Vec<String> = [artifact_ids(state, P1), artifact_ids(state, P2)].concat();
        let permanents: Vec<String> = jackioh_engine::plague::permanents_on_field(state, P1)
            .iter()
            .map(|card| card.id.clone())
            .collect();
        assert_eq!(permanents.len(), 2, "the two Grunts");
        assert!(permanents.iter().all(|id| !artifacts.contains(id)));
        let enemy: Vec<String> = jackioh_engine::query::enemy_permanents(state, P2)
            .iter()
            .map(|card| card.id.clone())
            .collect();
        assert!(
            enemy.iter().all(|id| !artifacts.contains(id)),
            "p2's enemy permanents"
        );
    }
}

mod r6063209_an_encounters_artifacts_act {
    use super::*;

    #[test]
    fn r6063209_the_enemy_seats_card_artifacts_act_in_its_fight() {
        // The enemy's aura buffs its Units, and its start-of-game card hits the human.
        let s = board("r6063209-enemy", json!([]), json!([AURA]));
        let theirs = s.unit_at(P2, 1).id;
        assert_eq!(s.stats(theirs.as_str()).attack, 2 + AURA_ATTACK);
        let mut log = Vec::new();
        let with = begun(&options("r6063209-dawn", &[], &[(DAWN, false)]), &mut log);
        let without = begun(&options("r6063209-dawn", &[], &[]), &mut log);
        assert_eq!(
            with.players.p1.hero.health,
            without.players.p1.hero.health - DAWN_DAMAGE
        );
    }
}

/// `create_game`'s refusal of these options.
fn refusal_of(options: &CreateGameOptions) -> String {
    validate_setup(options, registered_catalog(), SetupKind::New)
        .expect_err("the setup is refused")
        .message
}

/// A fresh copy of `def_id` in `player`'s hand; its id.
fn in_hand_of(s: &mut Scenario, def_id: &str, player: PlayerId) -> String {
    let state = s.state_mut();
    let card = new_instance(state, def_id, player, Zone::Hand { player });
    let id = card.id.clone();
    state.players[player].hand.push(card);
    id
}

mod r6063402_price_rules {
    use jackioh_engine::cost_rules::{PriceRules, climb_price_rules, rule_reaches};

    use super::*;

    fn auras(rules: &[CostRule]) -> PriceRules {
        PriceRules {
            mods: vec![],
            auras: rules
                .iter()
                .map(|rule| CostAura {
                    rule: rule.clone(),
                    whose: CostAuraWhose::Yours,
                    ban: None,
                })
                .collect(),
        }
    }

    fn capped(cap: i32) -> CostRule {
        CostRule {
            cap: Some(cap),
            ..CostRule::default()
        }
    }

    fn climbed(price: i32, rules: &[CostRule]) -> i32 {
        climb_price_rules(price, &auras(rules), |_| 0).price
    }

    #[test]
    fn r6063402_a_cap_is_the_last_rung_lowering_only_and_the_lowest_holds() {
        assert_eq!(climbed(5, &[capped(2)]), 2);
        assert_eq!(climbed(1, &[capped(2)]), 1, "a cheaper card keeps its price");
        let add = CostRule {
            amount: Some(3),
            ..CostRule::default()
        };
        assert_eq!(climbed(1, &[capped(2), add]), 2, "after the flat rungs");
        let set = CostRule {
            set_to: Some(4),
            ..CostRule::default()
        };
        assert_eq!(climbed(0, &[capped(2), set]), 2, "after a set price");
        assert_eq!(
            climbed(9, &[capped(3), capped(1), capped(2)]),
            1,
            "the lowest cap"
        );
    }

    #[test]
    fn r6063402_a_rule_of_tags_or_ids_reaches_only_those_cards() {
        let mut s = board("r6063402-reach", json!([]), json!([]));
        let fruit = in_hand_of(&mut s, FRUIT, P1);
        let spell = in_hand_of(&mut s, SPELL, P1);
        let (fruit, spell) = (s.card(fruit.as_str()).clone(), s.card(spell.as_str()).clone());
        let by_tag = CostRule {
            tags: Some(vec![Tag::Fruit]),
            ..CostRule::default()
        };
        assert!(rule_reaches(s.state(), &by_tag, &fruit));
        assert!(!rule_reaches(s.state(), &by_tag, &spell));
        let by_id = CostRule {
            def_ids: Some(vec![SPELL.to_string()]),
            ..CostRule::default()
        };
        assert!(rule_reaches(s.state(), &by_id, &spell));
        assert!(!rule_reaches(s.state(), &by_id, &fruit));
    }

    #[test]
    fn r6063402_an_artifacts_cap_prices_its_seats_fruits_and_a_cards_floor_lifts_it() {
        let mut s = board("r6063402-ceiling", json!([CEILING]), json!([]));
        let fruit = in_hand_of(&mut s, FRUIT, P1);
        let spell = in_hand_of(&mut s, SPELL, P1);
        let theirs = in_hand_of(&mut s, FRUIT, P2);
        let price = |s: &Scenario, id: &str| effective_cost(s.state(), s.card(id), CostOptions::default());
        assert_eq!(price(&s, &fruit), CAP);
        assert_eq!(price(&s, &spell), SPELL_COST, "no Fruit");
        assert_eq!(price(&s, &theirs), FRUIT_COST, "the other seat's");
        // A floor of 3 on the card ("can't cost less than (3)") lifts the capped price.
        jackioh_engine::state::find_instance_mut(s.state_mut(), &fruit)
            .expect("the Fruit")
            .enchantments = Some(vec![Enchantment::ReturnAfterResolve { floor: CAP + 1 }]);
        assert_eq!(price(&s, &fruit), CAP + 1);
    }
}

mod r6063406_put_into_exile {
    use super::*;

    #[test]
    fn r6063406_random_radiant_cards_are_put_into_the_seats_exile_and_none_is_exiled() {
        register();
        let options = options("r6063406-lost", &[(LOST, false)], &[]);
        let mut state = begin_game(&create_game(&options)).state;
        let mut events = Vec::new();
        for player in [P1, P2] {
            let keep: Vec<String> = state.players[player]
                .hand
                .iter()
                .map(|card| card.id.clone())
                .collect();
            let result = act_result(
                &state,
                input(json!({ "type": "mulligan", "keep": keep, "playerId": player })),
            );
            events.extend(result.events);
            state = result.state;
        }
        let exile = &state.players.p1.exile;
        assert_eq!(exile.len(), LOST_CARDS as usize);
        for card in exile {
            assert!(card.radiant);
            assert_eq!(card.owner, P1);
            assert_eq!(card.zone, Zone::Exile { player: P1 });
            let def = def_of(Some(&state), &card.def_id);
            assert!(!def.token);
            assert_ne!(
                def.type_,
                CardType::Artifact,
                "never an artifact, this one or another"
            );
        }
        assert!(state.players.p2.exile.is_empty());
        assert!(
            !events
                .iter()
                .any(|event| matches!(event, GameEvent::Exiled { .. })),
            "put there, not exiled"
        );
    }
}

mod r6063413_a_narrowed_discover {
    use super::*;

    #[test]
    fn r6063413_only_the_artifacts_named_are_offered() {
        let mut log = Vec::new();
        let state = begun(
            &options(
                "r6063413-picky",
                &[(AURA, false), (TAP, false)],
                &[(PICKY, false)],
            ),
            &mut log,
        );
        let pending = state.pending.clone().expect("the Discover is open");
        let offered: Vec<String> = pending
            .options
            .iter()
            .filter_map(|option| match &option.selection {
                Selection::Instance { instance_id } => Some(instance_id.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(
            offered,
            vec![artifact_of(&state, P1, AURA).id],
            "Life Tap is passed by"
        );
    }

    #[test]
    fn r6063413_with_none_named_nothing_is_asked() {
        let mut log = Vec::new();
        let state = begun(
            &options("r6063413-none", &[(TAP, false)], &[(PICKY, false)]),
            &mut log,
        );
        assert!(state.pending.is_none());
        assert!(!is_disabled(&artifact_of(&state, P1, TAP)));
    }
}
