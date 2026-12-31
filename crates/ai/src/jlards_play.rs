//! Whole games of Jlore Jlards between two policies (R10374003), for `cargo jackioh jlards-sim` and the strength
//! gates: a game is a function of its seed and its two policies.

use std::panic::{AssertUnwindSafe, catch_unwind};

use jackioh_engine::config::Difficulty;
use jackioh_engine::jlards::{BoughtCard, JlardsSetup, Pile, buys_of, owned_cards_of, valor_of};
use jackioh_engine::{
    Action, ActionBody, CreateGameOptions, GameEvent, GameResult, GameState, PerPlayer, PlayerId, Rng,
    active_units_of, begin_game, create_game, find_def, reduce, seat_to_act, unit_view,
};

use crate::baselines::random_action;
use crate::jlards::{JLARDS_QUICK, JlardsPlan, JlardsTier, decide_jlards_at, jlards_tier};
use crate::match_::replacements_for;
use crate::simulate::panic_message;
use crate::types::{AiOptions, DecisionReason};

/// The most actions a game may take, and the most one turn may before the runner ends it.
const MAX_ACTIONS: usize = 6000;
const MAX_TURN_ACTIONS: usize = 100;

/// A policy's answer.
#[derive(Default)]
struct Move {
    action: Option<ActionBody>,
    fell_back: bool,
    panics: usize,
    nodes: usize,
}

/// Who plays a seat.
#[derive(Clone, Copy, Debug, PartialEq)]
#[expect(
    clippy::large_enum_variant,
    reason = "a run holds two, so a box would save nothing and take `Copy` away"
)]
pub enum JlardsPolicy {
    Random,
    Ai(JlardsTier),
}

/// The names `JlardsPolicy::parse` knows, for a command's help.
pub const JLARDS_POLICIES: &str = "random, or [ai|money|no-valor|board][@quick|easy|medium|hard], such as hard, no-valor or money@medium, then :weight=value,… of JLARDS_WEIGHTS";

impl JlardsPolicy {
    /// `plan@tier`, where either may be left out: the AI's own plan, and the `quick` tier; then `:name=value,…` for
    /// weights of its own.
    pub fn parse(text: &str) -> Result<JlardsPolicy, String> {
        let (text, weights) = text.split_once(':').unwrap_or((text, ""));
        let tier_of = |name: &str| match name {
            "quick" => Some(JLARDS_QUICK),
            "easy" => Some(jlards_tier(Difficulty::Easy)),
            "medium" => Some(jlards_tier(Difficulty::Medium)),
            "hard" => Some(jlards_tier(Difficulty::Hard)),
            _ => None,
        };
        let plan_of = |name: &str| match name {
            "ai" => Some(JlardsPlan::All),
            "money" => Some(JlardsPlan::Money),
            "no-valor" => Some(JlardsPlan::NoValor),
            "board" => Some(JlardsPlan::Board),
            _ => None,
        };
        let unknown = || format!("no policy \"{text}\": {JLARDS_POLICIES}");
        if text == "random" {
            return Ok(JlardsPolicy::Random);
        }
        let (plan, tier) = match text.split_once('@') {
            Some((plan, tier)) => (plan_of(plan), tier_of(tier)),
            None => match tier_of(text) {
                Some(tier) => (Some(JlardsPlan::All), Some(tier)),
                None => (plan_of(text), Some(JLARDS_QUICK)),
            },
        };
        match (plan, tier) {
            (Some(plan), Some(mut tier)) => {
                tier.mind.plan = plan;
                for pair in weights.split(',').filter(|pair| !pair.is_empty()) {
                    let (name, value) = pair.split_once('=').ok_or_else(unknown)?;
                    let value: f64 = value.parse().map_err(|_| unknown())?;
                    tier.mind.weights = tier.mind.weights.with(name, value)?;
                }
                Ok(JlardsPolicy::Ai(tier))
            }
            _ => Err(unknown()),
        }
    }

    fn act(&self, state: &GameState, seat: PlayerId, rng: &mut Rng) -> Move {
        match self {
            JlardsPolicy::Random => Move {
                action: random_action(state, seat, rng),
                ..Move::default()
            },
            JlardsPolicy::Ai(tier) => {
                let mut options = AiOptions::with_budget(rng.clone(), tier.budget);
                let decision = decide_jlards_at(state, seat, &mut options, tier);
                *rng = options.rng;
                match decision {
                    Some(decision) => Move {
                        action: Some(decision.action),
                        fell_back: decision.reason == DecisionReason::Fallback,
                        panics: decision.stats.sim_panics,
                        nodes: decision.stats.nodes,
                    },
                    None => Move {
                        fell_back: true,
                        ..Move::default()
                    },
                }
            }
        }
    }
}

/// How a side stood as one of its turns began.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JlardsTurnRow {
    /// Its own turn, from 1.
    pub turn: i32,
    pub player: PlayerId,
    pub mana: i32,
    pub buys: i32,
    pub valor: i32,
    pub health: i32,
    /// Its Units' Attack and Health on the field.
    pub board: i32,
    /// The cards of its whole deck, wherever they are, tokens aside.
    pub deck: usize,
}

/// One game, as the simulation counts it.
#[derive(Clone, Debug, PartialEq)]
pub struct JlardsRecord {
    pub seed: String,
    pub result: Option<GameResult>,
    /// The player turns begun.
    pub turns: i32,
    pub piles: Vec<Pile>,
    pub bought: PerPlayer<Vec<BoughtCard>>,
    /// The definitions of the cards each side played.
    pub played: PerPlayer<Vec<String>>,
    pub valor: PerPlayer<i32>,
    pub health: PerPlayer<i32>,
    pub rows: Vec<JlardsTurnRow>,
    pub log: Vec<Action>,
    /// Each side's decisions, the nodes they took together and the most one did.
    pub decisions: PerPlayer<usize>,
    pub nodes: PerPlayer<usize>,
    pub most_nodes: PerPlayer<usize>,
    /// The most cards one side drew a second time between two of its turn's ends: a deck that comes round within itself.
    pub came_round: usize,
    /// Decisions that fell back, and refusals and panics, which a sound AI has none of.
    pub fallbacks: usize,
    pub faults: Vec<String>,
}

/// Plays the game of `seed`, the policies in seat order.
pub fn play_jlards(seed: &str, policies: &PerPlayer<JlardsPolicy>) -> JlardsRecord {
    play_jlards_on(seed, None, policies)
}

/// `play_jlards` with the shop of `piles` in place of the one `seed` deals. The shop has a stream of its own
/// (§19.3), so no other draw moves; the log folds only onto the same piles.
pub fn play_jlards_on(
    seed: &str,
    piles: Option<&[Pile]>,
    policies: &PerPlayer<JlardsPolicy>,
) -> JlardsRecord {
    let mut created = create_game(&CreateGameOptions {
        seed: seed.to_string(),
        jlards: Some(JlardsSetup::default()),
        ..CreateGameOptions::default()
    });
    if let (Some(piles), Some(jlards)) = (piles, created.jlards.as_mut()) {
        jlards.piles = piles.to_vec();
    }
    let mut state = begin_game(&created).state;
    let piles = state
        .jlards
        .as_ref()
        .map(|jlards| jlards.piles.clone())
        .unwrap_or_default();
    let mut rngs = PerPlayer::new(
        Rng::new(&format!("{seed}:ctl:p1"), 0),
        Rng::new(&format!("{seed}:ctl:p2"), 0),
    );
    let mut rows: Vec<JlardsTurnRow> = Vec::new();
    let mut log: Vec<Action> = Vec::new();
    let mut played: PerPlayer<Vec<String>> = PerPlayer::default();
    let mut decisions: PerPlayer<usize> = PerPlayer::default();
    let mut nodes: PerPlayer<usize> = PerPlayer::default();
    let mut most_nodes: PerPlayer<usize> = PerPlayer::default();
    let mut drawn: PerPlayer<Vec<String>> = PerPlayer::default();
    let mut came_round = 0;
    let mut fallbacks = 0;
    let mut faults: Vec<String> = Vec::new();
    let mut in_turn = 0;
    let mut turn = 0;
    while state.result.is_none() && log.len() < MAX_ACTIONS {
        if state.turn != turn {
            turn = state.turn;
            in_turn = 0;
            rows.push(row_of(&state));
        }
        let seat = seat_to_act(&state).unwrap_or(state.active);
        let chosen = if in_turn >= MAX_TURN_ACTIONS && state.pending.is_none() {
            Ok(Move {
                action: Some(ActionBody::EndTurn),
                ..Move::default()
            })
        } else {
            let policy = policies[seat];
            let rng = &mut rngs[seat];
            catch_unwind(AssertUnwindSafe(|| policy.act(&state, seat, rng)))
                .map_err(|payload| panic_message(payload.as_ref()))
        };
        in_turn += 1;
        let moved = chosen.unwrap_or_else(|message| {
            faults.push(message);
            Move {
                fell_back: true,
                ..Move::default()
            }
        });
        decisions[seat] += 1;
        nodes[seat] += moved.nodes;
        most_nodes[seat] = most_nodes[seat].max(moved.nodes);
        fallbacks += usize::from(moved.fell_back);
        if moved.panics > 0 {
            faults.push(format!(
                "{} panic(s) caught in a search on turn {turn}",
                moved.panics
            ));
        }
        let mut tries: Vec<ActionBody> = moved.action.into_iter().collect();
        tries.extend(replacements_for(&state, seat));
        let nonce = format!("m{}", log.len());
        let mut stepped = None;
        for body in tries {
            let action = Action::new(body, seat, nonce.clone());
            let next = reduce(&state, &action);
            match next.error {
                None => {
                    stepped = Some((action, next));
                    break;
                }
                Some(error) => faults.push(format!("refused {:?}: {error}", action.body)),
            }
        }
        let Some((action, next)) = stepped else {
            faults.push(format!("no action for {seat} on turn {turn}"));
            break;
        };
        for event in &next.events {
            match event {
                GameEvent::CardPlayed { player, def_id, .. } => played[*player].push(def_id.clone()),
                GameEvent::TurnEnded { player, .. } => drawn[*player].clear(),
                GameEvent::Drawn {
                    player, instance_id, ..
                } => {
                    let own = &mut drawn[*player];
                    own.push(instance_id.clone());
                    let again = own
                        .iter()
                        .enumerate()
                        .filter(|(at, id)| own[..*at].contains(id))
                        .count();
                    came_round = came_round.max(again);
                }
                _ => {}
            }
        }
        log.push(action);
        state = next.state;
    }
    let bought = |player: PlayerId| {
        jackioh_engine::jlards::side_of(&state, player).map_or(Vec::new(), |side| side.bought.clone())
    };
    JlardsRecord {
        seed: seed.to_string(),
        turns: state.turn,
        piles,
        bought: PerPlayer::new(bought(PlayerId::P1), bought(PlayerId::P2)),
        played,
        valor: PerPlayer::new(valor_of(&state, PlayerId::P1), valor_of(&state, PlayerId::P2)),
        health: PerPlayer::new(state.players.p1.hero.health, state.players.p2.hero.health),
        result: state.result,
        rows,
        log,
        decisions,
        nodes,
        most_nodes,
        came_round,
        fallbacks,
        faults,
    }
}

fn row_of(state: &GameState) -> JlardsTurnRow {
    let player = state.active;
    let side = &state.players[player];
    JlardsTurnRow {
        deck: owned_cards_of(state, player)
            .into_iter()
            .filter(|card| find_def(Some(state), &card.def_id).is_some_and(|def| !def.token))
            .count(),
        turn: side.turns_started,
        player,
        mana: side.mana.current,
        buys: buys_of(state, player),
        valor: valor_of(state, player),
        health: side.hero.health,
        board: active_units_of(state, player)
            .into_iter()
            .map(|unit| {
                let view = unit_view(state, unit);
                view.attack + view.health
            })
            .sum(),
    }
}
