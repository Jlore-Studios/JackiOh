//! R1452 (SPEC §9.12): bot seat rules. Think time limits, R188 guard, fallback move.
//! R639000: think time scaling, mulligan and draw responses.
//! R2660000: concedes only facing an unstoppable lethal; R2660001: offers a draw while well behind.
//! R747000: skill roll vs miss; R2214000: beginner misses vs §10.7 random policy.
//! `jackioh_shared::bots::decide` is the decision the host runs when the machine asks; the pace, the aim
//! and the moment the move goes are the machine's (`tests/duel.rs`).

use jackioh_ai::{
    AI_SKILL_MAX, AI_SKILL_MIN, AiOptions, AiStyle, decide_styled, plays_best, skill_miss_action,
    unstoppable_lethal,
};
use jackioh_engine::testkit::{Value, json, scenario};
use jackioh_engine::wire::PLAYER_IDS;
use jackioh_engine::{
    Action, ActionBody, ActionType, Aim, AimEnd, CardType, GameState, PlayerId, RANDOM_ATTACK_TARGET, Rng,
    Row, Selection, Zone, seat_to_act,
};
use jackioh_shared::bots::aim::bot_aim;
use jackioh_shared::bots::decide::{BotAsk, BotChoice, decide};
use jackioh_shared::bots::signals::{accepts_draw, concedes, offers_draw, standard_normal, standing};
use jackioh_shared::bots::think::{THINK_MODEL, ThinkFor, ThinkModel, decision_deadline_ms, think_ms};
use jackioh_shared::config::{
    BOT_CLOCK_MARGIN_MS, BOT_CONCEDE_FIT, BOT_DECISION_DEADLINE_MS, BOT_DRAW_ANSWER_FIT, BOT_DRAW_OFFER,
    BOT_STRENGTHS, BOT_THINK_MAX_MS, BOT_THINK_MIN_MS, BOT_THINK_PRIOR_LN_LEGAL_MEAN, BOT_THINK_PRIORS,
    BotStrength, DrawAnswerFit, DrawOfferRule, SKILL_ELO_ANCHOR, SKILL_ELO_TABLE, THINK_COMPLEXITY_SLOPE,
    THINK_TIME_FITS, ThinkTimeFit, ThinkTimePrior, expected_elo_for_skill,
};
use jackioh_shared::host::bot::{never_played, r188_forbidden};

/// What the machine's host has at hand to run a game on the real catalog: the engine's calls with the
/// catalog registered, and the bot's fallback move.
mod harness {
    use jackioh_ai::{AiDeckOptions, build_ai_deck};
    use jackioh_engine::{
        Action, ActionBody, CreateGameArgs, CreateGameOptions, DECK_SIZE, GameState, PlayerId, ReduceResult,
        Rng, SetName,
    };

    /// The catalog every call here reads; the server's calls take the match's pinned one.
    #[derive(Clone, Copy, Default)]
    pub struct Pinned;

    pub fn create_game_args(
        seed: &str,
        decks: &(Vec<String>, Vec<String>),
        _last_boards: Option<()>,
        _glitch_boards: Option<()>,
        _dealt: Option<()>,
    ) -> CreateGameArgs {
        CreateGameOptions {
            seed: seed.to_string(),
            decks: decks.clone(),
            catalog: None,
            handicaps: None,
            dealt: None,
            last_boards: None,
            glitch_boards: None,
            sandbox: None,
            deck_marks: None,
            win_rates: None,
            deck_sets: None,
            artifacts: None,
            deck_order: None,
        }
    }

    pub fn create_game(_: Pinned, args: &CreateGameArgs) -> GameState {
        jackioh_cards::register_all();
        jackioh_engine::create_game(args)
    }

    pub fn begin_game(_: Pinned, state: &GameState) -> ReduceResult {
        jackioh_cards::register_all();
        jackioh_engine::begin_game(state)
    }

    pub fn reduce(_: Pinned, state: &GameState, action: &Action) -> ReduceResult {
        jackioh_cards::register_all();
        jackioh_engine::reduce(state, action)
    }

    pub fn legal_actions(_: Pinned, state: &GameState, player: PlayerId) -> Vec<ActionBody> {
        jackioh_cards::register_all();
        jackioh_engine::legal_actions(state, player)
    }

    pub fn fallback_action(_: Pinned, state: &GameState, seat: PlayerId) -> Option<ActionBody> {
        jackioh_cards::register_all();
        jackioh_shared::host::bot::fallback_action(state, seat)
    }

    /// A random deck dealt from `seed`, as a player's All Random deal is.
    pub fn deal_random_deck(seed: &str, lean: Option<SetName>) -> Vec<String> {
        jackioh_cards::register_all();
        build_ai_deck(
            &mut Rng::new(seed, 0),
            DECK_SIZE,
            &AiDeckOptions {
                banned: Some(vec![]),
                lean_set: lean,
                gated_sets: Some(vec![]),
                ..AiDeckOptions::default()
            },
        )
    }
}

use harness::{
    Pinned, begin_game, create_game, create_game_args, deal_random_deck, fallback_action, legal_actions,
    reduce,
};

/// The catalog's playable ids (no tokens), sliced into two disjoint decks.
fn decks() -> (Vec<String>, Vec<String>) {
    jackioh_cards::register_all();
    let pool: Vec<String> = jackioh_cards::CATALOG
        .values()
        .filter(|def| !def.token)
        .map(|def| def.id.clone())
        .collect();
    let size = usize::try_from(jackioh_engine::config::DECK_SIZE).expect("a deck size");
    (pool[..size].to_vec(), pool[size..size * 2].to_vec())
}

/// A plain move's think time: not a lethal one, on a board of seven legal actions.
fn think(action_kind: ActionType, first_in_turn: bool) -> ThinkFor {
    ThinkFor {
        action_kind,
        first_in_turn,
        legal_count: 7,
        lethal: false,
    }
}

#[test]
fn r1452_a_think_time_stays_inside_its_bounds_and_the_clock() {
    let mut rng = Rng::new("think-bounds", 0);
    for at in 0..400 {
        let first = at % 2 == 0;
        let cursor = rng.cursor();
        let free = think_ms(&mut rng, &think(ActionType::Play, first), &THINK_MODEL, 1.0, None);
        assert!((BOT_THINK_MIN_MS..=BOT_THINK_MAX_MS).contains(&free), "{free}");
        // Two draws a think time (Box–Muller).
        assert_eq!(rng.cursor(), cursor + 2);
    }

    // The same draws at twice the speed multiple wait at least as long; at the clock's edge the
    // wait leaves BOT_CLOCK_MARGIN_MS.
    for at in 0..100u32 {
        let slow = think_ms(
            &mut Rng::new("think-speed", at * 2),
            &think(ActionType::EndTurn, true),
            &THINK_MODEL,
            2.0,
            None,
        );
        let plain = think_ms(
            &mut Rng::new("think-speed", at * 2),
            &think(ActionType::EndTurn, true),
            &THINK_MODEL,
            1.0,
            None,
        );
        assert!(slow >= plain, "{slow} < {plain}");
        let left = BOT_CLOCK_MARGIN_MS + 3_000;
        let tight = think_ms(
            &mut Rng::new("think-speed", at * 2),
            &think(ActionType::EndTurn, true),
            &THINK_MODEL,
            2.0,
            Some(left),
        );
        assert!((BOT_THINK_MIN_MS..=3_000).contains(&tight), "{tight}");
    }
    // With less than the margin and the minimum left, the bot moves at once rather than time out.
    let edge = BOT_CLOCK_MARGIN_MS + BOT_THINK_MIN_MS / 2;
    assert_eq!(
        think_ms(
            &mut Rng::new("think-edge", 0),
            &think(ActionType::EndTurn, false),
            &THINK_MODEL,
            1.0,
            Some(edge)
        ),
        BOT_THINK_MIN_MS / 2
    );
    assert_eq!(
        think_ms(
            &mut Rng::new("think-edge", 0),
            &think(ActionType::EndTurn, false),
            &THINK_MODEL,
            1.0,
            Some(0)
        ),
        0
    );
}

#[test]
fn r1452_the_decision_deadline_leaves_the_clock_margin() {
    assert_eq!(decision_deadline_ms(None), BOT_DECISION_DEADLINE_MS);
    assert_eq!(
        decision_deadline_ms(Some(BOT_CLOCK_MARGIN_MS + BOT_DECISION_DEADLINE_MS * 10)),
        BOT_DECISION_DEADLINE_MS
    );
    assert_eq!(
        decision_deadline_ms(Some(BOT_CLOCK_MARGIN_MS + BOT_DECISION_DEADLINE_MS / 2)),
        BOT_DECISION_DEADLINE_MS / 2
    );
    assert_eq!(decision_deadline_ms(Some(BOT_CLOCK_MARGIN_MS)), 0);
    assert_eq!(decision_deadline_ms(Some(0)), 0);
}

#[test]
fn r1452_r188_forbids_a_concession_a_draw_offer_an_accepted_draw_and_an_emote() {
    for body in [
        ActionBody::Concede,
        ActionBody::OfferDraw,
        ActionBody::AnswerDraw { accept: true },
        // R1127: a bot's emotes come from its persona, never from its moves.
        ActionBody::Emote {
            emote: jackioh_engine::wire::EmoteId::Greetings,
        },
    ] {
        assert!(r188_forbidden(&body), "{body:?}");
    }
    for body in [
        ActionBody::AnswerDraw { accept: false },
        ActionBody::EndTurn,
        ActionBody::SetAutoEndTurn { enabled: true },
    ] {
        assert!(!r188_forbidden(&body), "{body:?}");
    }
}

#[test]
fn r1452_the_fallback_move_answers_the_mulligan_ends_the_turn_and_never_concedes() {
    let decks = decks();
    let mut state = begin_game(
        Pinned,
        &create_game(
            Pinned,
            &create_game_args("seed-fallback", &decks, None, None, None),
        ),
    )
    .state;
    // Both mulligans open: each seat's fallback is its keep.
    for seat in PLAYER_IDS {
        let body = fallback_action(Pinned, &state, seat).expect("a mulligan is owed");
        assert!(matches!(body, ActionBody::Mulligan { .. }), "{body:?}");
        let result = reduce(
            Pinned,
            &state,
            &Action::new(body, seat, format!("fallback-{seat}")),
        );
        assert!(result.error.is_none(), "{:?}", result.error);
        state = result.state;
    }
    // The first turn: the active seat ends it; neither seat's fallback is ever one R188 forbids.
    assert_eq!(
        fallback_action(Pinned, &state, state.active),
        Some(ActionBody::EndTurn)
    );
    for seat in PLAYER_IDS {
        if let Some(body) = fallback_action(Pinned, &state, seat) {
            assert!(!r188_forbidden(&body), "{seat}: {body:?}");
        }
    }
}

/// A model with one later-move play fit of no spread, centered on seven legal actions, and a
/// concession prior centered on `prior_ln_legal_mean`, so each think time is its mean exactly.
const FIT: [ThinkTimeFit; 1] = [ThinkTimeFit {
    rank_bucket: None,
    action_kind: "play",
    first_in_turn: false,
    samples: 40,
    mu: 8.0,
    sigma: 0.0,
    ln_legal_mean: 1.945_910_149_055_313_3,
}];
const PRIOR: [ThinkTimePrior; 1] = [ThinkTimePrior {
    action_kind: "concede",
    mu: 8.5,
    sigma: 0.0,
}];
const MODEL: ThinkModel<'static> = ThinkModel {
    fits: &FIT,
    priors: &PRIOR,
    prior_ln_legal_mean: 1.5,
    complexity_slope: 0.5,
    lethal_shift: 0.7,
};

#[test]
fn r639000_think_time_grows_with_legal_actions_and_on_lethal() {
    let at = |action_kind, legal_count, lethal| {
        think_ms(
            &mut Rng::new("think-model", 0),
            &ThinkFor {
                action_kind,
                first_in_turn: false,
                legal_count,
                lethal,
            },
            &MODEL,
            1.0,
            None,
        )
    };
    let exact = |ln_ms: f64| ln_ms.exp().round() as i64;
    // At the fit's own complexity, the fit's mean; each unit of ln(legal) above it adds the slope.
    assert_eq!(at(ActionType::Play, 7, false), exact(8.0));
    assert_eq!(
        at(ActionType::Play, 20, false),
        exact(8.0 + 0.5 * (20f64.ln() - 7f64.ln()))
    );
    assert_eq!(at(ActionType::Play, 1, false), exact(8.0 - 0.5 * 7f64.ln()));
    // No legal action counts as one.
    assert_eq!(at(ActionType::Play, 0, false), at(ActionType::Play, 1, false));
    // A lethal decision takes the shift on top.
    assert_eq!(at(ActionType::Play, 7, true), exact(8.0 + 0.7));
    assert!(at(ActionType::Play, 20, false) > at(ActionType::Play, 7, false));
    assert!(at(ActionType::Play, 7, true) > at(ActionType::Play, 7, false));
    // A kind with no fit takes its own prior, centered on the priors' complexity.
    assert_eq!(at(ActionType::Concede, 1, false), exact(8.5 - 0.5 * 1.5));
    // The shipped model leans the same way.
    let shipped = |legal_count, lethal| {
        think_ms(
            &mut Rng::new("think-shipped", 0),
            &ThinkFor {
                action_kind: ActionType::Attack,
                first_in_turn: false,
                legal_count,
                lethal,
            },
            &THINK_MODEL,
            1.0,
            None,
        )
    };
    assert!(shipped(30, false) >= shipped(3, false));
    assert!(shipped(7, true) >= shipped(7, false));
}

#[test]
fn r639000_a_mulligan_draws_the_mulligan_prior() {
    let mulligan = |legal_count| ThinkFor {
        action_kind: ActionType::Mulligan,
        first_in_turn: true,
        legal_count,
        lethal: false,
    };
    // While no fit holds the mulligan, its prior is the one drawn: one standard normal, two draws.
    if THINK_TIME_FITS.iter().all(|fit| fit.action_kind != "mulligan") {
        let prior = BOT_THINK_PRIORS
            .iter()
            .find(|prior| prior.action_kind == "mulligan")
            .expect("a mulligan prior");
        for at in 0..200u32 {
            let legal_count = 2 + (at as usize % 30);
            let z = standard_normal(&mut Rng::new("think-mulligan", at * 2));
            let ln_ms = prior.mu
                + THINK_COMPLEXITY_SLOPE.value * ((legal_count as f64).ln() - BOT_THINK_PRIOR_LN_LEGAL_MEAN)
                + prior.sigma * z;
            let expected = (ln_ms.exp().round() as i64).clamp(BOT_THINK_MIN_MS, BOT_THINK_MAX_MS);
            let mut rng = Rng::new("think-mulligan", at * 2);
            assert_eq!(
                think_ms(&mut rng, &mulligan(legal_count), &THINK_MODEL, 1.0, None),
                expected
            );
            assert_eq!(rng.cursor(), at * 2 + 2);
        }
    }
    // A person's mulligan takes seconds, never the practice AI's instant answer (R266).
    let mut drawn: Vec<i64> = (0..400u32)
        .map(|at| {
            think_ms(
                &mut Rng::new("think-mulligan-median", at * 2),
                &mulligan(8),
                &THINK_MODEL,
                1.0,
                None,
            )
        })
        .collect();
    drawn.sort_unstable();
    let median = drawn[drawn.len() / 2];
    assert!((5_000..=15_000).contains(&median), "{median}");
}

#[test]
fn r2660001_never_played_is_only_an_emote() {
    assert!(never_played(&ActionBody::Emote {
        emote: jackioh_engine::wire::EmoteId::Greetings,
    }));
    // A ladder bot's concession, its draw answer either way (R639000) and its draw offer (R2660001) are
    // played.
    for body in [
        ActionBody::OfferDraw,
        ActionBody::Concede,
        ActionBody::AnswerDraw { accept: true },
        ActionBody::AnswerDraw { accept: false },
        ActionBody::EndTurn,
    ] {
        assert!(!never_played(&body), "{body:?}");
    }
}

/// A game on `seed` past both mulligans (each seat keeps its hand), ended turn by turn until it is
/// at least `turn` and the first seat's: the active seat's main phase.
fn opened_at(seed: &str, turn: i32) -> GameState {
    let decks = decks();
    let mut state = begin_game(
        Pinned,
        &create_game(Pinned, &create_game_args(seed, &decks, None, None, None)),
    )
    .state;
    for seat in PLAYER_IDS {
        let body = fallback_action(Pinned, &state, seat).expect("a mulligan is owed");
        let result = reduce(Pinned, &state, &Action::new(body, seat, format!("keep-{seat}")));
        assert!(result.error.is_none(), "{:?}", result.error);
        state = result.state;
    }
    let first = state.active;
    let mut at = 0;
    while state.turn < turn || state.active != first {
        let result = reduce(
            Pinned,
            &state,
            &Action::new(ActionBody::EndTurn, state.active, format!("end-{at}")),
        );
        assert!(result.error.is_none(), "{:?}", result.error);
        state = result.state;
        at += 1;
    }
    state
}

/// One move a bot owes, as the host asks `decide` for it.
struct Job {
    state: GameState,
    seat: PlayerId,
    home: PlayerId,
    seed: String,
    strength: BotStrength,
    own_turn_start: bool,
}

/// What the host runs for a job: the decision, with no wall-clock cap.
fn play(job: Job) -> BotChoice {
    play_clocked(job, None, None)
}

/// `play` under a host's clock: its hard stop and its wrap-up (R3498000).
fn play_clocked(
    job: Job,
    should_stop: Option<&dyn Fn() -> bool>,
    wrap_up: Option<&dyn Fn() -> bool>,
) -> BotChoice {
    jackioh_cards::register_all();
    decide(
        &BotAsk {
            state: &job.state,
            seat: job.seat,
            home: job.home,
            seed: &job.seed,
            strength: &job.strength,
            hidden: true,
            own_turn_start: job.own_turn_start,
            ai_cursor: 0,
        },
        should_stop,
        wrap_up,
    )
}

/// The job for `seat`'s move on `state`, its R639000 rolls on `seed`, at the weakest strength's search
/// and style with full skill: the search always runs.
fn job(state: &GameState, seat: PlayerId, seed: &str, own_turn_start: bool) -> Job {
    job_at(state, seat, seed, own_turn_start, AI_SKILL_MAX)
}

/// `job` at `skill` (R747000), the weakest strength's search and style otherwise.
fn job_at(state: &GameState, seat: PlayerId, seed: &str, own_turn_start: bool, skill: f64) -> Job {
    Job {
        state: state.clone(),
        seat,
        home: seat,
        seed: seed.to_string(),
        strength: BotStrength {
            skill,
            ..BOT_STRENGTHS[0]
        },
        own_turn_start,
    }
}

/// The first of the seeds `{prefix}-{k}` that `wanted` holds for.
fn seed_where(prefix: &str, wanted: impl Fn(&str) -> bool) -> String {
    (0..10_000)
        .map(|k| format!("{prefix}-{k}"))
        .find(|seed| wanted(seed))
        .unwrap_or_else(|| panic!("no {prefix} seed"))
}

/// A scenario on the real cards with the bot, p1, on its own turn as `p1`, facing `p2`.
fn facing(p1: Value, p2: Value) -> GameState {
    jackioh_cards::register_all();
    scenario(json!({ "seed": "facing", "active": "p1", "p1": p1, "p2": p2 }))
        .state()
        .clone()
}

/// R738, R639000: the aim a bot shows is the one a person's client would. An attack runs from its unit's
/// zone to its target's, a play from its card's place in the hand to the last target it declares, an
/// Activate from its unit and a hero power from the hero; a random attack, a play declaring no target
/// (none, or only a mode) and every other move show none.
#[test]
fn r738_a_bots_aim_runs_from_its_moves_source_to_the_last_target_it_declares() {
    jackioh_cards::register_all();
    let built = scenario(json!({
        "seed": "aim",
        "active": "p1",
        "p1": { "field": ["core-011"], "hand": ["core-010", "core-025"] },
        "p2": { "field": ["core-008"] },
    }));
    let state = built.state().clone();
    let (bot, other) = (PlayerId::P1, PlayerId::P2);
    let mine = built.unit(bot, 1).expect("p1's unit in lane 1").id;
    let theirs = built.unit(other, 1).expect("p2's unit in lane 1").id;
    let zone = |player: PlayerId| AimEnd::Zone {
        player,
        row: Row::Units,
        lane: 1,
    };
    let hero = |player: PlayerId| AimEnd::Hero { player };
    let aim = |source: AimEnd, target: AimEnd| {
        Some(Aim {
            source,
            target: Some(target),
        })
    };

    let attack = |target_id: &str| ActionBody::Attack {
        attacker_id: mine.clone(),
        target_id: target_id.to_owned(),
    };
    assert_eq!(
        bot_aim(&state, bot, &attack(theirs.as_str())),
        aim(zone(bot), zone(other))
    );
    assert_eq!(
        bot_aim(&state, bot, &attack("hero-p2")),
        aim(zone(bot), hero(other))
    );
    assert_eq!(bot_aim(&state, bot, &attack(RANDOM_ATTACK_TARGET)), None);

    // The second card of the hand, so its place is not the first card's.
    let card = state.players[bot].hand[1].id.clone();
    let from_hand = AimEnd::Hand {
        player: bot,
        index: 1,
    };
    let play = |targets: Value| -> ActionBody {
        serde_json::from_value(json!({ "type": "play", "instanceId": card.as_str(), "targets": targets }))
            .expect("a play reads")
    };
    let at_hero = json!({ "pick": "hero", "player": "p2" });
    let at_unit = json!({ "pick": "instance", "instanceId": theirs.as_str() });
    let a_mode = json!({ "pick": "mode", "option": "first" });
    assert_eq!(
        bot_aim(&state, bot, &play(json!([at_hero.clone()]))),
        aim(from_hand, hero(other))
    );
    assert_eq!(
        bot_aim(&state, bot, &play(json!([at_hero.clone(), at_unit.clone()]))),
        aim(from_hand, zone(other))
    );
    assert_eq!(
        bot_aim(&state, bot, &play(json!([at_unit, a_mode.clone(), at_hero]))),
        aim(from_hand, hero(other))
    );
    assert_eq!(bot_aim(&state, bot, &play(json!([a_mode]))), None);
    assert_eq!(bot_aim(&state, bot, &play(Value::Null)), None);

    let at_their_hero = vec![Selection::Hero { player: other }];
    let activate = ActionBody::Activate {
        instance_id: mine.clone(),
        ability: None,
        targets: Some(at_their_hero.clone()),
        modes: None,
        tributes: None,
    };
    assert_eq!(bot_aim(&state, bot, &activate), aim(zone(bot), hero(other)));
    // A hero's power stands in no zone, so its aim starts at the hero.
    let power = ActionBody::ActivatePower {
        instance_id: "heroic-power".to_owned(),
        targets: Some(at_their_hero),
    };
    assert_eq!(bot_aim(&state, bot, &power), aim(hero(bot), hero(other)));
    assert_eq!(bot_aim(&state, bot, &ActionBody::EndTurn), None);
}

#[test]
fn r2660000_a_bot_facing_an_unstoppable_lethal_concedes_at_its_turn_start_and_only_then() {
    // A Tempo Timmy 3/3 and a Mr. Vanilla 4/4 swing for 7 at a bot on 6 with nothing to stop them.
    let bot = PlayerId::P1;
    let state = facing(
        json!({ "health": 6 }),
        json!({ "field": ["core-011", "core-008"] }),
    );
    assert!(
        unstoppable_lethal(&state, bot, None),
        "PREMISE: the lethal is unstoppable"
    );
    let gives_up = seed_where("concede", |seed| concedes(seed, bot, || true, &BOT_CONCEDE_FIT));
    let plays_on = seed_where("stay", |seed| !concedes(seed, bot, || true, &BOT_CONCEDE_FIT));

    // At its turn's start, the bot whose temper gives up concedes, without a search.
    let conceded = play(job(&state, bot, &gives_up, true));
    assert_eq!(conceded.body, Some(ActionBody::Concede));
    assert_eq!(conceded.ai_cursor, 0, "no search ran");
    // Past its turn's start it plays on, and so does one whose temper never gives up.
    for (seed, own_turn_start) in [(&gives_up, false), (&plays_on, true)] {
        let played = play(job(&state, bot, seed, own_turn_start));
        assert!(
            played.body.is_some() && played.body != Some(ActionBody::Concede),
            "{seed} at turn start {own_turn_start}: {:?}",
            played.body
        );
    }
}

#[test]
fn r2660000_a_bot_far_behind_with_no_unstoppable_lethal_plays_on() {
    // A conceder by its temper, on its last points: before R2660000 it gave up on the deficit alone.
    let bot = PlayerId::P1;
    let gives_up = seed_where("concede", |seed| concedes(seed, bot, || true, &BOT_CONCEDE_FIT));
    for (p1, p2) in [
        // Nothing on the opponent's board to kill it.
        (json!({ "health": 1 }), json!({})),
        // A 4/4 that Midrange Menace's Taunt walls.
        (
            json!({ "health": 3, "field": ["core-019"] }),
            json!({ "field": ["core-008"] }),
        ),
    ] {
        let state = facing(p1.clone(), p2.clone());
        let behind = standing(&state, bot, &gives_up, bot).behind;
        assert!(behind > 0.0, "PREMISE: {p1} {p2} stands behind ({behind})");
        assert!(
            !unstoppable_lethal(&state, bot, None),
            "PREMISE: {p1} {p2} faces no unstoppable lethal"
        );
        let played = play(job(&state, bot, &gives_up, true));
        assert!(
            played.body.is_some() && played.body != Some(ActionBody::Concede),
            "{p1} {p2}: {:?}",
            played.body
        );
    }
}

/// R639000: where a seat stands reads the board as the side whose turn it is swinging next. On a board
/// where each side holds the same unit, each threatening the other's hero, the seat whose turn it is
/// stands ahead and the other behind.
#[test]
fn r639000_on_a_mirrored_board_the_seat_whose_turn_it_is_stands_ahead() {
    let side = json!({ "field": ["core-008"] });
    let state = facing(side.clone(), side);
    assert_eq!(state.active, PlayerId::P1, "PREMISE: p1's turn");
    let to_move = standing(&state, PlayerId::P1, "mirror", PlayerId::P1);
    let waiting = standing(&state, PlayerId::P2, "mirror", PlayerId::P2);
    assert!(to_move.behind < 0.0, "the seat to move: {to_move:?}");
    assert!(waiting.behind > 0.0, "the seat waiting: {waiting:?}");
}

#[test]
fn r2660001_a_bot_well_behind_offers_a_draw_at_its_turn_start_by_its_own_roll() {
    // A card to play keeps the turn open past the offer, which R82 would otherwise end (R36).
    let bot = PlayerId::P1;
    let state = facing(json!({ "health": 5, "hand": ["core-008"] }), json!({}));
    let behind = standing(&state, bot, "premise", bot).behind;
    assert!(
        behind >= BOT_DRAW_OFFER.min_behind,
        "PREMISE: the bot stands well behind ({behind})"
    );
    assert!(
        legal_actions(Pinned, &state, bot).contains(&ActionBody::OfferDraw),
        "PREMISE: R36 lets the bot offer"
    );
    let offering = |seed: &str| {
        offers_draw(
            seed,
            bot,
            state.turn,
            &standing(&state, bot, seed, bot),
            &BOT_DRAW_OFFER,
        )
    };
    let offers = seed_where("offer", offering);
    let holds = seed_where("hold", |seed| !offering(seed));

    // At its turn's start, the bot whose roll offers offers, without a search.
    let offered = play(job(&state, bot, &offers, true));
    assert_eq!(offered.body, Some(ActionBody::OfferDraw));
    assert_eq!(offered.ai_cursor, 0, "no search ran");
    // Past its turn's start it plays on, and so does one whose roll holds.
    for (seed, own_turn_start) in [(&offers, false), (&holds, true)] {
        let played = play(job(&state, bot, seed, own_turn_start));
        assert!(
            played.body.is_some() && played.body != Some(ActionBody::OfferDraw),
            "{seed} at turn start {own_turn_start}: {:?}",
            played.body
        );
    }
    // R36: one offer a turn. Once the engine has the bot's offer, the same roll offers no second.
    let after = reduce(
        Pinned,
        &state,
        &Action::new(ActionBody::OfferDraw, bot, "bot-offer".to_string()),
    );
    assert!(after.error.is_none(), "{:?}", after.error);
    let again = play(job(&after.state, bot, &offers, true));
    assert!(
        again.body.is_some() && again.body != Some(ActionBody::OfferDraw),
        "{:?}",
        again.body
    );
}

#[test]
fn r639000_a_bot_answers_a_draw_offer_by_its_own_roll_not_the_searchs_decline() {
    let mut state = opened_at("seed-play-draw", 1);
    let person = state.active;
    let bot = person.opponent();
    state.players[bot].hero.health = 1;
    let offered = reduce(
        Pinned,
        &state,
        &Action::new(ActionBody::OfferDraw, person, "offer".to_string()),
    );
    assert!(offered.error.is_none(), "{:?}", offered.error);
    let state = offered.state;
    let behind = standing(&state, bot, "premise", bot).behind;
    assert!(behind > 0.0, "PREMISE: the bot stands behind ({behind})");
    // `decide` declines every offer (R188); the bot's answer is its roll's, either way.
    for accept in [true, false] {
        let seed = seed_where("draw", |seed| {
            let standing = standing(&state, bot, seed, bot);
            accepts_draw(seed, bot, state.turn, &standing, &BOT_DRAW_ANSWER_FIT) == accept
        });
        let body = play(job(&state, bot, &seed, false)).body;
        assert_eq!(body, Some(ActionBody::AnswerDraw { accept }), "{seed}");
    }
}

/// `state` with a Trap the opponent of `seat` controls set face-down in its first backrow lane: a
/// card of its library, made a Trap, which `redact` hides from `seat` as a placeholder.
fn with_face_down_trap(mut state: GameState, seat: PlayerId) -> GameState {
    let opp = seat.opponent();
    let trap = jackioh_cards::CATALOG
        .values()
        .find(|def| !def.token && def.type_ == CardType::Trap)
        .expect("a Trap in the catalog");
    let mut card = state.players[opp].library.pop().expect("a library card");
    card.def_id = trap.id.clone();
    card.zone = Zone::Field {
        player: opp,
        row: Row::Backrow,
        lane: 0,
    };
    card.face_up = None;
    state.players[opp].backrow[0] = Some(card);
    state
}

/// States at each turn start of game with random legal moves.
fn random_turn_starts(seed: &str) -> Vec<GameState> {
    jackioh_cards::register_all();
    let decks = (
        deal_random_deck(&format!("{seed}-a"), None),
        deal_random_deck(&format!("{seed}-b"), None),
    );
    let mut state = begin_game(
        Pinned,
        &create_game(Pinned, &create_game_args(seed, &decks, None, None, None)),
    )
    .state;
    let mut rng = Rng::new(seed, 0);
    let mut starts: Vec<GameState> = Vec::new();
    for step in 0..2_000 {
        let Some(seat) = seat_to_act(&state).filter(|_| state.result.is_none()) else {
            break;
        };
        if state.mulligan.is_none()
            && state.pending.is_none()
            && starts.last().is_none_or(|last| last.turn != state.turn)
        {
            starts.push(state.clone());
        }
        let legal: Vec<ActionBody> = legal_actions(Pinned, &state, seat)
            .into_iter()
            .filter(|body| !matches!(body, ActionBody::Concede | ActionBody::OfferDraw))
            .collect();
        let at = (rng.next() * legal.len() as f64) as usize;
        let Some(body) = legal.get(at) else { break };
        let result = reduce(
            Pinned,
            &state,
            &Action::new(body.clone(), seat, format!("random-{step}")),
        );
        if result.error.is_none() {
            state = result.state;
        }
    }
    starts
}

#[test]
fn r639000_a_face_down_enemy_card_stops_neither_the_standing_read_nor_the_bots_turn() {
    // Evaluates determinized world, reading at each turn start.
    let mut hidden = 0;
    for game in 0..12 {
        let seed = format!("hidden-game-{game}");
        for state in random_turn_starts(&seed) {
            let seat = state.active;
            hidden += usize::from(
                state.players[seat.opponent()]
                    .backrow
                    .iter()
                    .flatten()
                    .any(|card| card.face_up != Some(true)),
            );
            let read = standing(&state, seat, &seed, seat);
            assert!(read.deficit.is_finite() && read.behind.is_finite(), "{read:?}");
        }
    }
    assert!(
        hidden > 50,
        "PREMISE: turn starts facing a face-down card: {hidden}"
    );

    // With a Trap set against it, the bot's turn start plays a move.
    let state = opened_at("seed-play-hidden", BOT_CONCEDE_FIT.min_turn);
    let bot = state.active;
    let state = with_face_down_trap(state, bot);
    let played = play(job(&state, bot, "hidden-play", true));
    assert!(played.body.is_some(), "the turn start played nothing");
    assert!(played.ai_cursor > 0, "the search ran");

    // And so does a draw answer with the Trap set.
    let person = bot.opponent();
    let mut state = with_face_down_trap(opened_at("seed-play-hidden-draw", 1), bot);
    if state.active != person {
        state = reduce(
            Pinned,
            &state,
            &Action::new(ActionBody::EndTurn, bot, "pass".to_string()),
        )
        .state;
    }
    let offered = reduce(
        Pinned,
        &state,
        &Action::new(ActionBody::OfferDraw, person, "offer".to_string()),
    );
    assert!(offered.error.is_none(), "{:?}", offered.error);
    let body = play(job(&offered.state, bot, "hidden-draw", false)).body;
    assert!(matches!(body, Some(ActionBody::AnswerDraw { .. })), "{body:?}");
}

#[test]
fn r639000_r2660001_an_even_board_reads_level_though_its_deficit_does_not() {
    // Both seats have only ended their turns: no board, both heroes whole. The seed is the first
    // whose seats cast nothing on draw by then (Core #27 Blood Ridden Glowy Jelly Bean costs its
    // hero health, R58), so nothing has hurt a hero or reached a graveyard.
    let seed = seed_where("seed-even", |seed| {
        let state = opened_at(seed, BOT_CONCEDE_FIT.min_turn);
        PLAYER_IDS.iter().all(|&seat| {
            state.players[seat].hero.health == jackioh_engine::config::HERO_HEALTH
                && state.players[seat].graveyard.is_empty()
        })
    });
    let state = opened_at(&seed, BOT_CONCEDE_FIT.min_turn);
    let bot = state.active;
    let read = standing(&state, bot, "even", bot);
    // R1442's deficit counts the enemy hero's health against the seat, so an even board reads
    // about that far behind on it; the standing's `behind` is centered on the even board.
    assert!(read.deficit > 20.0, "PREMISE: {read:?}");
    assert!(read.behind.abs() < 6.0, "{read:?}");

    // A bot that offers a draw at any lead the opponent holds offers only while it trails its
    // opponent: never with the opponent on its last point, and at once with its own hero there.
    let any_lead = DrawOfferRule {
        chance_per_turn: 1.0,
        min_behind: f64::MIN_POSITIVE,
    };
    let mut winning = state.clone();
    winning.players[bot.opponent()].hero.health = 1;
    let ahead = standing(&winning, bot, "even", bot);
    assert!(ahead.behind < 0.0, "{ahead:?}");
    assert!(!offers_draw("even", bot, state.turn, &ahead, &any_lead));
    assert!(!accepts_draw(
        "even",
        bot,
        state.turn,
        &ahead,
        &DrawAnswerFit {
            samples: 0,
            accept_share: 1.0
        }
    ));
    let mut losing = state;
    losing.players[bot].hero.health = 1;
    let trailing = standing(&losing, bot, "even", bot);
    assert!(trailing.behind > 0.0, "{trailing:?}");
    assert!(offers_draw("even", bot, losing.turn, &trailing, &any_lead));
}

/// The AI stream `job_at` gives the bot on `seed`.
fn ai_stream(seed: &str, seat: PlayerId) -> Rng {
    Rng::new(&format!("{seed}:bot-ai:{seat}"), 0)
}

/// AI move decision at weakest strength search and style.
fn ai_move(state: &GameState, seat: PlayerId, rng: Rng) -> (Option<ActionBody>, u32) {
    let strength = BOT_STRENGTHS[0];
    let mut options = AiOptions {
        rng,
        budget: strength.budget,
        should_stop: None,
        wrap_up: None,
    };
    let style = AiStyle {
        temperature: strength.temperature,
        missed_lethal_chance: strength.missed_lethal_chance,
    };
    let decision = decide_styled(state, seat, &mut options, &style);
    (decision.map(|decision| decision.action), options.rng.cursor())
}

#[test]
fn r747000_bot_seat_applies_strength_skill() {
    let state = opened_at("seed-skill", 1);
    let bot = state.active;

    // Skill 0.0 plays the skill miss (R2214000) on the bot's own stream, with no search and no roll
    // drawn.
    let seed = "skill-zero";
    let mut stream = ai_stream(seed, bot);
    let missed = skill_miss_action(&state, bot, &mut stream);
    let played = play(job_at(&state, bot, seed, false, AI_SKILL_MIN));
    assert!(missed.is_some(), "PREMISE: the miss has a move");
    assert_eq!(played.body, missed);
    assert_eq!(played.ai_cursor, stream.cursor());

    // Skill 1.0 decides exactly as the search does, on a stream no roll was drawn from, and the same
    // job reproduces.
    let seed = "skill-full";
    let (decided, cursor) = ai_move(&state, bot, ai_stream(seed, bot));
    let first = play(job_at(&state, bot, seed, false, AI_SKILL_MAX));
    let second = play(job_at(&state, bot, seed, false, AI_SKILL_MAX));
    assert!(decided.is_some() && cursor > 0, "PREMISE: the search ran");
    assert_eq!(first.body, decided);
    assert_eq!(first.ai_cursor, cursor);
    assert_eq!(second, first);

    // In between, one roll of the stream says which: a decision it keeps from the AI searches on
    // the stream after the roll, one it does not is the miss's on that stream.
    for keeps in [false, true] {
        let seed = seed_where("skill-roll", |seed| {
            plays_best(0.5, &mut ai_stream(seed, bot)) == keeps
        });
        let mut stream = ai_stream(&seed, bot);
        assert_eq!(plays_best(0.5, &mut stream), keeps);
        assert_eq!(stream.cursor(), 1, "one draw a roll");
        let (expected, cursor) = if keeps {
            ai_move(&state, bot, stream)
        } else {
            let action = skill_miss_action(&state, bot, &mut stream);
            (action, stream.cursor())
        };
        let played = play(job_at(&state, bot, &seed, false, 0.5));
        assert_eq!(played.body, expected, "{seed} keeps the AI: {keeps}");
        assert_eq!(played.ai_cursor, cursor, "{seed} keeps the AI: {keeps}");
        assert_eq!(play(job_at(&state, bot, &seed, false, 0.5)), played);
    }
}

/// R639000: only a bot that passes for a person answers a draw offer as a person does; one that shows
/// as a bot keeps the plain decline (R188), whatever its roll would have answered.
#[test]
fn r639000_a_bot_that_shows_as_a_bot_declines_a_draw_offer_whatever_its_roll() {
    let mut state = opened_at("seed-shown-draw", 1);
    let person = state.active;
    let bot = person.opponent();
    state.players[bot].hero.health = 1;
    let offered = reduce(
        Pinned,
        &state,
        &Action::new(ActionBody::OfferDraw, person, "offer".to_string()),
    );
    assert!(offered.error.is_none(), "{:?}", offered.error);
    let state = offered.state;
    let seed = seed_where("shown-draw", |seed| {
        let standing = standing(&state, bot, seed, bot);
        accepts_draw(seed, bot, state.turn, &standing, &BOT_DRAW_ANSWER_FIT)
    });
    let job = job_at(&state, bot, &seed, false, AI_SKILL_MIN);
    jackioh_cards::register_all();
    let shown = decide(
        &BotAsk {
            state: &job.state,
            seat: job.seat,
            home: job.home,
            seed: &job.seed,
            strength: &job.strength,
            hidden: false,
            own_turn_start: job.own_turn_start,
            ai_cursor: 0,
        },
        None,
        None,
    );
    assert_eq!(
        shown.body,
        Some(ActionBody::AnswerDraw { accept: false }),
        "{seed}"
    );
    assert_eq!(
        play(job).body,
        Some(ActionBody::AnswerDraw { accept: true }),
        "{seed}"
    );
}

/// R639000: the bot's choice says when its move is a lethal one, which its think time takes the shift
/// on, and not when it is not.
#[test]
fn r639000_a_bots_choice_marks_a_lethal_move_lethal_and_no_other() {
    let bot = PlayerId::P1;
    // Its search never passes a lethal over (R1452), so a lethal is always played as one.
    let sure = |state: &GameState| {
        let job = job(state, bot, "lethal", false);
        Job {
            strength: BotStrength {
                missed_lethal_chance: 0.0,
                ..job.strength
            },
            ..job
        }
    };
    // A Tempo Timmy 3/3 and a Mr. Vanilla 4/4 swing for 7 at a hero on 6, then at a full one.
    let lethal = facing(
        json!({ "field": ["core-011", "core-008"] }),
        json!({ "health": 6 }),
    );
    assert!(play(sure(&lethal)).lethal, "7 at a hero on 6");
    let plain = facing(json!({ "field": ["core-011", "core-008"] }), json!({}));
    assert!(!play(sure(&plain)).lethal, "7 at a full hero");
}

#[test]
fn r747000_a_random_bot_still_answers_a_draw_offer_by_its_own_roll() {
    let mut state = opened_at("seed-skill-draw", 1);
    let person = state.active;
    let bot = person.opponent();
    state.players[bot].hero.health = 1;
    let offered = reduce(
        Pinned,
        &state,
        &Action::new(ActionBody::OfferDraw, person, "offer".to_string()),
    );
    assert!(offered.error.is_none(), "{:?}", offered.error);
    let state = offered.state;
    // The skill miss declines an offer as the search does (R2214000), and the bot's roll turns it into
    // its answer (R639000), whatever the skill.
    for accept in [true, false] {
        let seed = seed_where("skill-draw", |seed| {
            let standing = standing(&state, bot, seed, bot);
            accepts_draw(seed, bot, state.turn, &standing, &BOT_DRAW_ANSWER_FIT) == accept
        });
        let played = play(job_at(&state, bot, &seed, false, AI_SKILL_MIN));
        assert_eq!(played.body, Some(ActionBody::AnswerDraw { accept }), "{seed}");
        assert_eq!(played.ai_cursor, 0, "no search and no draw ran");
    }
}

#[test]
fn r2214000_a_strength_zero_miss_is_legal_and_replays() {
    let skill = BOT_STRENGTHS[0].skill;
    assert_eq!(
        skill, AI_SKILL_MIN,
        "PREMISE: the weakest strength misses every decision"
    );
    let starts: Vec<GameState> = (0..3)
        .flat_map(|game| random_turn_starts(&format!("r2214000-legal-{game}")))
        .collect();
    assert!(starts.len() >= 20, "PREMISE: {} turn starts", starts.len());
    for (at, state) in starts.iter().enumerate() {
        let seat = state.active;
        let seed = format!("r2214000-legal-{at}");
        let played = play(job_at(state, seat, &seed, false, skill));
        // The bot's move is the miss on its own stream, from cursor 0: no roll and no search.
        let mut stream = ai_stream(&seed, seat);
        assert_eq!(
            skill_miss_action(state, seat, &mut stream),
            played.body,
            "turn start {at}"
        );
        assert_eq!(stream.cursor(), played.ai_cursor, "turn start {at}");
        let body = played.body.clone().expect("a miss at a turn start");
        assert!(
            legal_actions(Pinned, state, seat).contains(&body),
            "turn start {at}: {body:?} is legal"
        );
        assert_eq!(
            play(job_at(state, seat, &seed, false, skill)),
            played,
            "turn start {at}"
        );
    }
}

#[test]
fn r747000_strength_seed_ratings_match_skill_curve() {
    let mut last = None;
    for (index, strength) in BOT_STRENGTHS.iter().enumerate() {
        assert!(
            (AI_SKILL_MIN..=AI_SKILL_MAX).contains(&strength.skill),
            "strength {index}"
        );
        assert_eq!(
            strength.seed_rating,
            expected_elo_for_skill(strength.skill),
            "strength {index}: its seed rating is the curve's at its skill"
        );
        // Weakest first: each strength is more skilled than the one before.
        if let Some(before) = last {
            assert!(strength.skill > before, "strength {index}");
        }
        last = Some(strength.skill);
    }
}

#[test]
fn r747000_expected_elo_reads_the_table_by_straight_lines() {
    // The table spans the whole range, and a higher skill is never worth fewer points.
    assert_eq!(SKILL_ELO_TABLE.first().map(|row| row.0), Some(AI_SKILL_MIN));
    assert_eq!(SKILL_ELO_TABLE.last().map(|row| row.0), Some(AI_SKILL_MAX));
    for pair in SKILL_ELO_TABLE.windows(2) {
        assert!(pair[0].0 < pair[1].0, "{pair:?}: skills ascend");
        assert!(
            pair[0].1 < pair[1].1,
            "{pair:?}: a higher skill is worth more Elo"
        );
    }
    // A row is read as it is, the middle of two rows as their mean, an end as the end it is past.
    for &(skill, elo) in SKILL_ELO_TABLE {
        assert_eq!(expected_elo_for_skill(skill), elo);
    }
    for pair in SKILL_ELO_TABLE.windows(2) {
        let middle = expected_elo_for_skill((pair[0].0 + pair[1].0) / 2.0);
        assert!((middle - (pair[0].1 + pair[1].1) / 2.0).abs() < 1e-9, "{pair:?}");
    }
    // The reference, full skill, is the table's anchor.
    assert_eq!(expected_elo_for_skill(AI_SKILL_MAX), SKILL_ELO_ANCHOR);
    let (_, lowest) = SKILL_ELO_TABLE[0];
    let (_, highest) = SKILL_ELO_TABLE[SKILL_ELO_TABLE.len() - 1];
    assert_eq!(expected_elo_for_skill(-1.0), lowest);
    assert_eq!(expected_elo_for_skill(2.0), highest);
    assert_eq!(expected_elo_for_skill(f64::NAN), highest);
}

#[test]
fn r3103000_a_bot_that_does_not_pass_for_a_person_never_concedes_offers_or_answers_a_draw_by_a_habit() {
    // A conceder by its temper, doomed at its turn's start: hidden, it gives up; not hidden, R188 holds for
    // its seat as for its search, and it plays on.
    let bot = PlayerId::P1;
    let state = facing(
        json!({ "health": 6 }),
        json!({ "field": ["core-011", "core-008"] }),
    );
    let gives_up = seed_where("concede", |seed| concedes(seed, bot, || true, &BOT_CONCEDE_FIT));
    let ask = |hidden: bool| {
        jackioh_cards::register_all();
        decide(
            &BotAsk {
                state: &state,
                seat: bot,
                home: bot,
                seed: &gives_up,
                strength: &BotStrength {
                    skill: AI_SKILL_MAX,
                    ..BOT_STRENGTHS[0]
                },
                hidden,
                own_turn_start: true,
                ai_cursor: 0,
            },
            None,
            None,
        )
    };
    assert_eq!(ask(true).body, Some(ActionBody::Concede));
    let plain = ask(false);
    assert!(
        plain.body.is_some() && plain.body != Some(ActionBody::Concede),
        "{:?}",
        plain.body
    );
    // Nor does it offer a draw or answer one by a habit, on its own turn's start or any other.
    assert_ne!(plain.body, Some(ActionBody::OfferDraw));
}

/// R3498000: the host's wrap-up reaches the bot's search. One that never fires decides as no clock does;
/// one that fires at its first poll still leaves the search a move to play.
#[test]
fn r3498000_a_bots_wrap_up_never_fired_decides_as_none_and_one_fired_at_once_still_plays() {
    let state = opened_at("r3498000-bot", 3);
    let bot = state.active;
    let plain = play(job(&state, bot, "r3498000-bot", false));
    assert!(plain.body.is_some(), "PREMISE: the search plays a move");

    let never = || false;
    let unfired = play_clocked(
        job(&state, bot, "r3498000-bot", false),
        Some(&never),
        Some(&never),
    );
    assert_eq!(unfired, plain);

    let polls = std::cell::Cell::new(0usize);
    let at_once = || {
        polls.set(polls.get() + 1);
        true
    };
    let wrapped = play_clocked(job(&state, bot, "r3498000-bot", false), None, Some(&at_once));
    assert!(polls.get() > 0, "the wrap-up reaches the search");
    assert!(wrapped.body.is_some(), "{wrapped:?}");
}
