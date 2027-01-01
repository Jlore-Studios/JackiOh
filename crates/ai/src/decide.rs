//! The AI's one entry point (SPEC §9.9, SURFACE §9). The order below is the contract:
//!
//! 1. ai_to_act / redact — the only two reads of the true state (R185).
//! 2. an unanswered draw offer is declined at once (R188).
//! 3. the mulligan keeps the cheap cards; a question of a sequence or C+ #42 KY's Test's Easy problem is
//!    answered with no search (R1184002).
//! 4. a single candidate is played with no search (the seat's legal actions never depend on hidden
//!    cards, so `options.rng` is untouched).
//! 5. the exact lethal solver, verified on every determinization and trimmed (R1965000), unless a style
//!    passes over it (R1452); scaled down, it may reach further near a lethal (R4788000).
//! 6. the beam on determinization 0, its best lines replied to and its best first actions re-scored on the
//!    other determinizations; the best mean wins (R4608000). A host's wrap-up stops the beam and skips the
//!    payoff line (R3696000), not the replies or other worlds (R3498000). R7066000: when every finalist
//!    loses on every world its mean counts, the finalists whose lines roll or move the seat's library are
//!    scored on extra worlds from the nodes left, and the best share of worlds not lost wins.
//! 7. a fallback when nothing could be scored.
//!
//! The chosen action is tried on the true state first (`submitted`); only it is played, so the AI re-plans
//! after every action. `decide` never panics out: a failure is a fallback counted in simErrors, a panic (an
//! engine invariant, SURFACE §4.4.9) in simPanics too.

use std::panic::{AssertUnwindSafe, catch_unwind};

use indexmap::{IndexMap, IndexSet};
use jackioh_engine::subsystems::ky_competition::worked_answer;
use jackioh_engine::subsystems::quests::quest_memory_of;
use jackioh_engine::{
    ANSWER_STOP_KEY, Action, ActionBody, CardInstance, GameState, PLAYER_IDS, PlayerId, PromptKind,
    PromptOption, Rng, active_units_of, held_still, identity_of, legal_actions, mulligan_prompt_for,
    reduce_unpiloted,
};

use crate::candidates::{candidate_actions, lethal_candidate_actions};
use crate::config::{
    AI_EVAL, AI_FINALIST_RESERVE_DIVISOR, AI_KY_COMPETITION_ACCURACY, AI_KY_COMPETITION_RADIANT_ACCURACY,
    AI_KY_TEST_ACCURACY, AI_LOST_EXTRA_WORLDS, AI_MULLIGAN, AI_MULLIGAN_CURVE, AI_PRICING_SHARE_DIVISOR,
    AI_QUESTS_SEEN_THROUGH, AI_REPLY, AI_SEARCH, AI_STYLE_EXACT, AI_WON_SCORE_SHARE, AI_WRAP_UP_SHARE,
};
use crate::determinize::{DetGround, DeterminizeOptions, det_ground, determinize_on};
use crate::evaluate::{
    CreatedSince, NextSwing, Prices, activation_prices, attack_hook_prices, awaken_prices, death_prices,
    evaluate_priced, evolve_prices, expected_turns_left, held_effect_prices, infinite_mana_freed,
    play_trigger_prices, prompt_activation_prices, quest_prices, root_cards_of, trap_prices, trigger_prices,
    turn_hook_prices,
};
use crate::jlards::{JLARDS_MIND, JlardsMind, JlardsPrices, buy_error};
use crate::lethal::{find_lethal_reaching, trim_lethal};
use crate::match_::replacements_for;
use crate::mulligan::mulligan_keep_curved;
use crate::observe::{HIDDEN_DEF_ID, ai_to_act, redact, unanswered_draw_offer};
use crate::rank_order::highest_ranked_first;
use crate::reply::{hidden_card_ids, reply_score};
use crate::search::{Line, ReplayFill, beam_search, open_in_main, replay_line};
use crate::simulate::{
    CountingNodeCounter, LineStatus, create_beam_counter, create_node_counter, create_sub_counter,
    line_status, note_sim_panic, simulate,
};
use crate::types::{
    AiOptions, AiStyle, Decision, DecisionReason, NodeCounter, SearchBudget, SearchStats, StoppedBy,
};
use crate::unstoppable::sure_step;

/// R3498000: the ms into `limit_ms` at which a host fires the wrap-up, `AI_WRAP_UP_SHARE` of it rounded (0
/// for a limit of 0 or below); applied only here, so all hosts agree.
pub fn wrap_up_after_ms(limit_ms: i64) -> i64 {
    (limit_ms.max(0) as f64 * AI_WRAP_UP_SHARE).round() as i64
}

/// Step 7: endTurn when listed, else the first candidate, else endTurn.
fn fallback_action(candidates: &[ActionBody]) -> ActionBody {
    candidates
        .iter()
        .find(|action| matches!(action, ActionBody::EndTurn))
        .or_else(|| candidates.first())
        .cloned()
        .unwrap_or(ActionBody::EndTurn)
}

/// R9157002: `candidates` less the plays from `seat`'s own graveyard.
fn without_graveyard_plays(det: &GameState, seat: PlayerId, candidates: &[ActionBody]) -> Vec<ActionBody> {
    let graveyard = &det.players[seat].graveyard;
    candidates
        .iter()
        .filter(|action| {
            !matches!(action, ActionBody::Play { instance_id, .. }
                if graveyard.iter().any(|card| card.id == *instance_id))
        })
        .cloned()
        .collect()
}

/// R4595001: the candidate whose one `reduce` on `det` scores best, prompts left open; `None` if all refused.
/// A panicking step is skipped but counted on `counter` (#1429).
fn best_single_step(
    det: &GameState,
    seat: PlayerId,
    candidates: &[ActionBody],
    prices: &Prices,
    counter: &dyn NodeCounter,
) -> Option<(ActionBody, f64)> {
    let mut best: Option<(ActionBody, f64)> = None;
    for (index, action) in candidates.iter().enumerate() {
        let stepped = catch_unwind(AssertUnwindSafe(|| {
            reduce_unpiloted(det, &Action::new(action.clone(), seat, format!("single:{index}")))
        }));
        let stepped = match stepped {
            Ok(stepped) => stepped,
            Err(payload) => {
                note_sim_panic(counter, payload.as_ref());
                continue;
            }
        };
        if stepped.error.is_some() {
            continue;
        }
        let score = evaluate_priced(&stepped.state, seat, NextSwing::Enemy, &AI_EVAL, prices);
        if best.as_ref().is_none_or(|(_, top)| score > *top) {
            best = Some((action.clone(), score));
        }
    }
    best
}

/// Step 3, R1184002: the answer to a question of a sequence (Meditative+ #20 KY's Competition) or C+ #42
/// KY's Test's Easy problem, worked from the redacted statement, never Stop: no key is read (R465)
/// and no search runs past the turn clock (R79). R1563005: right `AI_KY_COMPETITION_ACCURACY` of the time
/// (Radiant's own; `AI_KY_TEST_ACCURACY` with no streak). `None` for any other prompt.
fn worked_answer_action(public: &GameState, seat: PlayerId, rng: &mut Rng) -> Option<ActionBody> {
    let pending = public.pending.as_ref()?;
    if pending.player_id != seat || pending.kind != PromptKind::Answer {
        return None;
    }
    let answer = worked_answer(&pending.prompt)?.to_string();
    let option = pending.options.iter().find(|option| option.label == answer)?;
    let accuracy = match pending.streak {
        None => AI_KY_TEST_ACCURACY,
        Some(_) if pending.resume.radiant => AI_KY_COMPETITION_RADIANT_ACCURACY,
        Some(_) => AI_KY_COMPETITION_ACCURACY,
    };
    let selection = if rng.chance(accuracy) {
        option.selection.clone()
    } else {
        let wrong: Vec<&PromptOption> = pending
            .options
            .iter()
            .filter(|other| other.label != answer && other.key != ANSWER_STOP_KEY)
            .collect();
        match wrong.get(rng.int(wrong.len() as i32).max(0) as usize) {
            Some(miss) => miss.selection.clone(),
            None => option.selection.clone(),
        }
    };
    Some(ActionBody::Answer {
        choice_id: pending.id.clone(),
        selection: vec![selection],
    })
}

/// R3696000: whether `line` hands the turn over (`Passed`, `Yielded`) leaving a delayed entry of `seat`'s
/// that `root` lacks: a payoff to come (a countdown, a next-turn reward) the static score misses.
fn leaves_own_delayed(line: &Line, root: &GameState, seat: PlayerId) -> bool {
    matches!(line.status, LineStatus::Passed | LineStatus::Yielded)
        && line
            .end
            .delayed
            .iter()
            .any(|entry| entry.owner == seat && !root.delayed.iter().any(|held| held.id == entry.id))
}

/// The first lines, at most `perAction` per first action, `count` in all; and, if none of them
/// `leaves_own_delayed`, the best that does (R3696000).
fn shortlist_lines<'a>(
    found: &'a [Line],
    count: usize,
    root: &GameState,
    seat: PlayerId,
) -> (Vec<&'a Line>, Option<&'a Line>) {
    let mut taken: IndexMap<&ActionBody, i32> = IndexMap::new();
    let mut out: Vec<&'a Line> = Vec::new();
    for line in found {
        let Some(first) = line.actions.first() else {
            continue;
        };
        let already = taken.get(first).copied().unwrap_or(0);
        if already >= AI_SEARCH.lines_per_action {
            continue;
        }
        taken.insert(first, already + 1);
        out.push(line);
        if out.len() >= count {
            break;
        }
    }
    let waits = |line: &&Line| !line.actions.is_empty() && leaves_own_delayed(line, root, seat);
    let payoff = if out.iter().any(waits) {
        None
    } else {
        found.iter().find(|line| waits(line))
    };
    (out, payoff)
}

/// R3696000: the payoff line's reply score on the nodes past `keep`, which the finalists' other worlds
/// need; `None` when those run out.
fn payoff_score(
    line: &Line,
    seat: PlayerId,
    root_turn: i32,
    counter: &dyn NodeCounter,
    keep: usize,
    hidden: &IndexSet<String>,
    prices: &Prices,
) -> Option<f64> {
    let spare = create_sub_counter(
        counter,
        counter
            .limit()
            .saturating_sub(counter.used())
            .saturating_sub(keep),
    );
    reply_score(&line.end, seat, root_turn, &spare, hidden, prices)
}

#[derive(Clone, Copy)]
struct Scored<'a> {
    line: &'a Line,
    score: f64,
}

/// The best line per first action, best first, at most `count`; a play that differs from a better one only
/// in lane and scores the same is left out: it would only displace another first action.
fn best_per_first_action<'a>(scored: &[Scored<'a>], count: usize) -> Vec<Scored<'a>> {
    let mut best: IndexMap<&'a ActionBody, Scored<'a>> = IndexMap::new();
    for entry in scored {
        let Some(first) = entry.line.actions.first() else {
            continue;
        };
        match best.get_mut(first) {
            None => {
                best.insert(first, *entry);
            }
            Some(held) => {
                if entry.score > held.score {
                    *held = *entry;
                }
            }
        }
    }
    let mut entries: Vec<Scored<'a>> = best.into_values().collect();
    // Stable over the map's first-seen order, so equal scores keep the beam's order.
    entries.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
    let mut out: Vec<Scored<'a>> = Vec::new();
    for entry in entries {
        if out.len() >= count {
            break;
        }
        let first = entry.line.actions.first().map(lane_free);
        let another_lane = out
            .iter()
            .any(|held| held.score == entry.score && held.line.actions.first().map(lane_free) == first);
        if !another_lane {
            out.push(entry);
        }
    }
    out
}

/// `action` with its zone's lane cleared.
fn lane_free(action: &ActionBody) -> ActionBody {
    let mut action = action.clone();
    if let ActionBody::Play { zone: Some(zone), .. } = &mut action {
        zone.lane = 0;
    }
    action
}

/// How many of `candidates` a decision's width counts. R7318001: a card's Tribute sets once per placement,
/// since which Units a play sacrifices makes no step dearer. R9185000: a play that carries an X once per
/// placement too, whatever its X, modes and targets; a play without one counts each of its modes and targets.
fn counted_width(candidates: &[ActionBody]) -> usize {
    let mut seen: IndexSet<ActionBody> = IndexSet::new();
    for action in candidates {
        let mut action = action.clone();
        if let ActionBody::Play {
            x,
            modes,
            targets,
            tributes,
            ..
        } = &mut action
        {
            if let Some(tributes) = tributes {
                tributes.clear();
            }
            if x.is_some() {
                // Any X, so the play still reads as one that carries an X.
                *x = Some(0);
                *modes = None;
                *targets = None;
            }
        }
        seen.insert(action);
    }
    seen.len()
}

/// A decision's width (AI_SEARCH.fat_*), which makes each `reduce` dearer: its candidates (as
/// `counted_width` counts them) or, if more, the cards held and in play (a prompt's few answers hide the
/// state).
fn fat_width(probe: &GameState, candidates: usize) -> usize {
    let mut size = 0usize;
    for player in PLAYER_IDS {
        let side = &probe.players[player];
        size += side.hand.len();
        size += active_units_of(probe, player).len();
        size += side.backrow.iter().flatten().count();
    }
    candidates.max(size)
}

/// The budget at `fat` width (AI_SEARCH.fat_*): the caller's (solver capped at `nodes`) up to
/// fat_reference; past it, at most `fat_budget_nodes` (R2575000) in inverse proportion to width, floored at
/// fat_min_nodes, with the solver's share floored at fat_min_lethal. R4802000: no floor beats the caller's
/// figure; the share saturates.
fn scaled_budget(budget: SearchBudget, fat: usize) -> SearchBudget {
    let reference = AI_SEARCH.fat_reference.max(1) as usize;
    if fat <= reference {
        return SearchBudget {
            lethal_nodes: budget.lethal_nodes.min(budget.nodes),
            ..budget
        };
    }
    let from = budget.nodes.min(AI_SEARCH.fat_budget_nodes.max(0) as usize);
    let nodes = (from * reference / fat)
        .max(AI_SEARCH.fat_min_nodes.max(0) as usize)
        .min(budget.nodes);
    let lethal_nodes = (budget.lethal_nodes.saturating_mul(nodes) / budget.nodes.max(1))
        .max(AI_SEARCH.fat_min_lethal.max(0) as usize)
        .min(budget.lethal_nodes)
        .min(nodes);
    SearchBudget {
        nodes,
        lethal_nodes,
        ..budget
    }
}

/// Step 6's split of the `remaining` nodes: `(beam, reserve)`. The reserve is what the finalists need
/// (`need`), capped at `remaining / AI_FINALIST_RESERVE_DIVISOR`; the beam gets the rest.
fn beam_split(remaining: usize, need: usize) -> (usize, usize) {
    let reserve = (remaining / AI_FINALIST_RESERVE_DIVISOR).min(need);
    (remaining - reserve, reserve)
}

/// R4788000: the solver's reach and the searched section with room for it. Scaled down, it may walk on to
/// the caller's allowance (at most its `nodes`, R4802000) while a position reads as lethal; unscaled or
/// given nothing, none. The section is the scaled `nodes` plus the reach, capped at the caller's.
fn lethal_reach(budget: SearchBudget, scaled: SearchBudget) -> (usize, usize) {
    let reach = if AI_SEARCH.lethal_reach && scaled.lethal_nodes > 0 {
        budget.lethal_nodes.min(budget.nodes).max(scaled.lethal_nodes)
    } else {
        scaled.lethal_nodes
    };
    let section = scaled
        .nodes
        .saturating_add(reach - scaled.lethal_nodes)
        .min(budget.nodes);
    (reach, section)
}

/// R1452: whether this decision passes over the solver's lethal; a style that never misses draws nothing.
fn passes_over_lethal(style: &AiStyle, rng: &mut Rng) -> bool {
    style.missed_lethal_chance > 0.0 && rng.chance(style.missed_lethal_chance)
}

/// R1452: the beam's lines after a passed-over lethal: none that wins on determinization 0 or opens with the
/// solver's first action (the beam would find the same lethal); all of them if that leaves none.
fn lines_missing_lethal(found: Vec<Line>, first_lethal: &ActionBody, seat: PlayerId) -> Vec<Line> {
    let kept: Vec<Line> = found
        .iter()
        .filter(|line| {
            let wins = line
                .end
                .result
                .as_ref()
                .is_some_and(|result| result.winner.player() == Some(seat));
            let opens_lethal = line.actions.first().is_some_and(|action| action == first_lethal);
            !wins && !opens_lethal
        })
        .cloned()
        .collect();
    if kept.is_empty() { found } else { kept }
}

/// R1452: the finalist to play: the first best mean, with no draw, at a temperature of 0 or below or under
/// two finalists; else one softmax draw.
pub fn pick_finalist(means: &[f64], temperature: f64, rng: &mut Rng) -> usize {
    let mut best_index = 0usize;
    for (index, mean) in means.iter().enumerate() {
        if means.get(best_index).is_some_and(|best| mean > best) {
            best_index = index;
        }
    }
    if temperature <= 0.0 || means.len() < 2 {
        return best_index;
    }
    let best = means.get(best_index).copied().unwrap_or(0.0);
    let weights: Vec<f64> = means
        .iter()
        .map(|mean| ((mean - best) / temperature).exp())
        .collect();
    let draw = rng.next() * weights.iter().sum::<f64>();
    let mut running = 0.0;
    for (index, weight) in weights.iter().enumerate() {
        running += weight;
        if running > draw {
            return index;
        }
    }
    best_index
}

/// R4608000: each finalist's mean of its row (determinization 0 first); a row won on 0 alone (above
/// `AI_WON_SCORE_SHARE` of `AI_EVAL.win`, others present and none won) takes the others' mean.
pub fn finalist_means(rows: &[Vec<f64>]) -> Vec<f64> {
    let won = AI_EVAL.win * AI_WON_SCORE_SHARE;
    rows.iter()
        .map(|row| match row.split_first() {
            Some((first, others))
                if *first > won && !others.is_empty() && others.iter().all(|score| *score <= won) =>
            {
                mean_of(others)
            }
            _ => mean_of(row),
        })
        .collect()
}

/// The mean of `scores`, summed in order; 0 for none.
fn mean_of(scores: &[f64]) -> f64 {
    match scores.split_first() {
        None => 0.0,
        Some((first, rest)) => rest.iter().fold(*first, |total, score| total + score) / scores.len() as f64,
    }
}

/// R7066000: whether `score` is a game the seat lost there, the mirror of R4608000's won floor.
fn lost_score(score: f64) -> bool {
    score < -AI_EVAL.win * AI_WON_SCORE_SHARE
}

/// R7066000: whether the seat plays for its outs: every row (determinization 0 first) scored on two worlds
/// or more, and none scores anything but a loss on a world its R4608000 mean counts (a win on world 0 alone
/// is set aside, as `finalist_means` sets it aside).
pub fn plays_for_outs(rows: &[Vec<f64>]) -> bool {
    let won = AI_EVAL.win * AI_WON_SCORE_SHARE;
    !rows.is_empty()
        && rows.iter().all(|row| match row.split_first() {
            Some((first, others)) if !others.is_empty() => {
                let counted: &[f64] = if *first > won && others.iter().all(|score| *score <= won) {
                    others
                } else {
                    row
                };
                counted.iter().all(|score| lost_score(*score))
            }
            _ => false,
        })
}

/// R7066000: the share of `row`'s worlds, determinization 0 included, not lost; 0 for none.
fn share_not_lost(row: &[f64]) -> f64 {
    if row.is_empty() {
        return 0.0;
    }
    row.iter().filter(|score| !lost_score(**score)).count() as f64 / row.len() as f64
}

/// R7066000: the finalist a lost seat plays: among the rows with the best share of worlds not lost, the
/// best plain mean (`pick_finalist` at the style's temperature, R1452: the first best with no draw at 0).
pub fn pick_out(rows: &[Vec<f64>], temperature: f64, rng: &mut Rng) -> usize {
    let best = rows.iter().map(|row| share_not_lost(row)).fold(0.0, f64::max);
    let (tied, means): (Vec<usize>, Vec<f64>) = rows
        .iter()
        .enumerate()
        .filter(|(_, row)| share_not_lost(row) == best)
        .map(|(index, row)| (index, mean_of(row)))
        .unzip();
    tied.get(pick_finalist(&means, temperature, rng))
        .copied()
        .unwrap_or(0)
}

/// What the guarded body decided; the stats come off the counter, with this score and stop reason.
struct Plan {
    action: ActionBody,
    reason: DecisionReason,
    line: Vec<ActionBody>,
    score: f64,
    stopped_by: Option<StoppedBy>,
    /// The finalists not chosen; empty off step 6.
    runners_up: Vec<RunnerUp>,
}

impl Plan {
    /// `action` alone, scored 0.
    fn single(action: ActionBody, reason: DecisionReason, stopped_by: Option<StoppedBy>) -> Plan {
        Plan {
            line: vec![action.clone()],
            action,
            reason,
            score: 0.0,
            stopped_by,
            runners_up: Vec::new(),
        }
    }

    /// Answered before any node or world: zero stats, Exhausted whatever the clock says.
    fn immediate(action: ActionBody, reason: DecisionReason) -> Plan {
        Plan::single(action, reason, Some(StoppedBy::Exhausted))
    }

    /// Step 7: the fallback action alone.
    fn fallback(candidates: &[ActionBody], stopped_by: Option<StoppedBy>) -> Plan {
        Plan::single(fallback_action(candidates), DecisionReason::Fallback, stopped_by)
    }
}

/// A finalist not chosen and its mean, for `submitted` when the true state refuses the chosen action.
struct RunnerUp {
    line: Vec<ActionBody>,
    score: f64,
}

/// Every finalist but the chosen one, best mean first, ties in the finalists' order; R7066000: a lost
/// seat's by its `rows`' share of worlds not lost first.
fn runners_up_of(
    finalists: &[Scored<'_>],
    means: &[f64],
    chosen_index: usize,
    lost_rows: Option<&[Vec<f64>]>,
) -> Vec<RunnerUp> {
    let mut out: Vec<(f64, RunnerUp)> = finalists
        .iter()
        .zip(means)
        .enumerate()
        .filter(|(index, _)| *index != chosen_index)
        .map(|(index, (entry, mean))| {
            let share = lost_rows
                .and_then(|rows| rows.get(index))
                .map_or(0.0, |row| share_not_lost(row));
            (
                share,
                RunnerUp {
                    line: entry.line.actions.clone(),
                    score: *mean,
                },
            )
        })
        .collect();
    out.sort_by(|(a_share, a), (b_share, b)| {
        b_share
            .partial_cmp(a_share)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal))
    });
    out.into_iter().map(|(_, runner_up)| runner_up).collect()
}

/// What the guarded body leaves behind for the fallback when it panics.
#[derive(Default)]
struct Scratch {
    candidates: Vec<ActionBody>,
    determinizations: usize,
    lines: usize,
    /// R3498000: `SearchStats.replied`.
    replied: usize,
    /// R3498000: `SearchStats.worldsScored`.
    worlds_scored: usize,
    /// R4447000: `SearchStats.replaysCut`.
    replays_cut: usize,
}

/// R4070000: the world a decision lists candidates and probes prices on, determinized once on
/// `AI_SEARCH.probe_seed`, not the decision's `Rng`.
pub fn probe_world(public: &GameState, seat: PlayerId, ground: &DetGround) -> GameState {
    determinize_on(
        public,
        seat,
        &mut Rng::new(AI_SEARCH.probe_seed, 0),
        DeterminizeOptions::default(),
        ground,
    )
}

/// R2424000, R2477000, R2564000, R2565000, R2603000, R2687000, R2688000, R3064000, R4648000, R5247000: every
/// Death (a backrow card's, a hand Field Spell's), turn hook, Activate, attack hook, Dormant awakening,
/// Evolve card's evolution and unit's text answering a staged event the seat can read, priced once on the
/// probe world before any is passed. R7322000: each reveal of the seat's own face-down Traps, its hand's set
/// first. R4197000: each answer's power at the seat's own prompt that grants one
/// (Heroic Power's Discover). R5413000: what an infinite-mana card frees each side. R7404000: what the seat's
/// Field Spells answering a play give its first play of a turn, beside the trigger prices. R9126000: what each
/// open quest's reward gives, and one use of an Activate it earns. R9127000: last, so no other probe loses a
/// node to it, one firing of each rest-of-game effect. R9740000: the cards as the root holds them, for the prices
/// of one a line fuses or makes Radiant.
pub fn decision_prices(probe: &GameState, seat: PlayerId, counter: &dyn NodeCounter) -> Prices {
    let deaths = death_prices(probe, seat, counter);
    let turn_hooks = turn_hook_prices(probe, seat, counter);
    let mut activations = activation_prices(probe, seat, counter);
    activations.extend(prompt_activation_prices(probe, seat, counter));
    let attack_hooks = attack_hook_prices(probe, seat, counter);
    let awakenings = awaken_prices(probe, seat, counter);
    let evolutions = evolve_prices(probe, seat, counter);
    let triggers = trigger_prices(probe, seat, counter);
    let traps = trap_prices(probe, seat, counter);
    let play_triggers = play_trigger_prices(probe, seat, counter);
    let (quests, earned) = quest_prices(probe, seat, &activations, counter);
    activations.extend(earned);
    let held_effects = held_effect_prices(probe, seat, counter);
    Prices {
        deaths,
        turn_hooks,
        activations,
        attack_hooks,
        awakenings,
        evolutions,
        triggers,
        play_triggers,
        traps,
        quests,
        pool_loss: None,
        infinite_freed: PLAYER_IDS
            .into_iter()
            .map(|player| (player, infinite_mana_freed(probe, player, seat, &AI_EVAL)))
            .collect(),
        stay_turns: Some(expected_turns_left(probe)),
        created_since: Some(CreatedSince::root(probe, seat)),
        held_effects,
        root_cards: root_cards_of(probe, seat),
        jlards: JlardsPrices::root(probe, seat, 0.0, &JLARDS_MIND),
    }
}

/// R4797000: a sampled world with the opponent's automatic turn end off (R82, R345; as `unstoppable.rs`),
/// so the seat's turn ends where the opponent's begins, its turn log still holding its unspent crystals
/// (`passed_score`), and the reply ends it. With `AI_SEARCH.hold_opponent_turn` off, the world as sampled.
pub fn search_world(mut world: GameState, seat: PlayerId) -> GameState {
    if AI_SEARCH.hold_opponent_turn {
        world.players[seat.opponent()].auto_end_turn = Some(false);
    }
    world
}

/// R10742009: `planned`, or, where it ends the turn with a quest of `AI_QUESTS_SEEN_THROUGH` on `seat`'s field whose
/// next goal a hand card it can play meets, that play. So the seat has played what it wanted to first.
fn seen_through(state: &GameState, seat: PlayerId, planned: Plan) -> Plan {
    if planned.action != ActionBody::EndTurn {
        return planned;
    }
    let side = &state.players[seat];
    let awaited: Vec<&str> = side
        .backrow
        .iter()
        .flatten()
        .filter_map(|card| {
            let (_, goals) = AI_QUESTS_SEEN_THROUGH
                .iter()
                .find(|(quest, _)| *quest == identity_of(&card.def_id))?;
            let line = quest_memory_of(card)?;
            goals
                .iter()
                .find(|(goal, _)| {
                    line.active.iter().any(|id| id == goal) && !line.met.iter().any(|id| id == goal)
                })
                .map(|(_, step)| *step)
        })
        .collect();
    if awaited.is_empty() {
        return planned;
    }
    let step = legal_actions(state, seat).into_iter().find(|action| {
        matches!(action, ActionBody::Play { instance_id, .. }
        if side.hand.iter().any(|card| {
            card.id == *instance_id && awaited.contains(&identity_of(&card.def_id))
        }))
    });
    match step {
        Some(step) => Plan {
            line: vec![step.clone()],
            action: step,
            ..planned
        },
        None => planned,
    }
}

/// What a caller asks of a decision beside its budget and style.
#[derive(Clone, Copy, Debug)]
struct Asked {
    /// `decide_with_pool_loss`'s (R4188000).
    pool_loss: Option<i32>,
    /// `decide_jlards_mind`'s.
    mind: JlardsMind,
}

/// What `decide` asks.
const ASKED: Asked = Asked {
    pool_loss: None,
    mind: JLARDS_MIND,
};

/// Steps 1–7 on the redacted copy, `stats`'s other numbers in `scratch`.
fn plan(
    state: &GameState,
    seat: PlayerId,
    style: &AiStyle,
    options: &mut AiOptions,
    counter: &dyn NodeCounter,
    scratch: &mut Scratch,
    asked: Asked,
) -> Plan {
    let budget = options.budget;
    let wrap_up = options.wrap_up;
    let rng = &mut options.rng;
    // 1. Everything below reads the redacted copy.
    let public = redact(state, seat);

    // 2. R188.
    if unanswered_draw_offer(&public, seat) {
        return Plan::immediate(
            ActionBody::AnswerDraw { accept: false },
            DecisionReason::DrawOffer,
        );
    }

    // 3. The mulligan, whether or not the other seat has answered (R265).
    if public.pending.is_none() && mulligan_prompt_for(&public, seat).is_some() {
        let keep = mulligan_keep_curved(&public, seat, AI_MULLIGAN.keep_max_cost, &AI_MULLIGAN_CURVE);
        return Plan::immediate(ActionBody::Mulligan { keep }, DecisionReason::Mulligan);
    }

    // 3, R1184002: a worked answer (`worked_answer_action`), at once.
    if let Some(answer) = worked_answer_action(&public, seat, rng) {
        return Plan::immediate(answer, DecisionReason::Prompt);
    }

    // 4. Forced. Every determinization shares one read-only part (det_ground). An owed sale waits for
    // step 5 (R7234000).
    let ground = det_ground(&public, seat);
    let probe = held_still(probe_world(&public, seat, &ground));
    scratch.candidates = candidate_actions(&probe, seat, Prices::NONE);
    let mut deferred_forced: Option<ActionBody> = None;
    if scratch.candidates.len() == 1
        && let Some(only) = scratch.candidates.first()
    {
        if lethal_candidate_actions(&probe, seat, Prices::NONE).len() == 1 {
            return Plan::immediate(only.clone(), DecisionReason::Forced);
        }
        deferred_forced = Some(only.clone());
    }

    // Fat states get fewer nodes (R186); the searched section (solver, beam, replies) shares one
    // sub-counter, so the replies cannot spend what the beam was denied.
    let scaled = scaled_budget(budget, fat_width(&probe, counted_width(&scratch.candidates)));
    // R4788000: `wide` has room for the solver's reach; the rest draws on `narrow` or `stage`.
    let (reach, section) = lethal_reach(budget, scaled);
    let wide = create_sub_counter(counter, section);
    let narrow = create_sub_counter(&wide, scaled.nodes);
    let budget = scaled;
    let counter: &dyn NodeCounter = &narrow;

    // From the searched section's nodes, on a slice of them (R9185000), so the solver and the beam keep the
    // rest, with what the probes leave of the slice; R4188000: with the pool's coming loss.
    let pricing = create_sub_counter(counter, scaled.nodes / AI_PRICING_SHARE_DIVISOR);
    let prices = Prices {
        pool_loss: asked.pool_loss.map(|loss| (seat, loss)),
        jlards: JlardsPrices::root(&probe, seat, buy_error(style), &asked.mind),
        ..decision_prices(&probe, seat, &pricing)
    };

    // These draws, R7066000's extra worlds and a style's two (passing over lethal, picking a finalist) are
    // the only ones decide takes from options.rng.
    let k = budget.determinizations.max(1);
    let mut dets: Vec<GameState> = Vec::new();
    for _ in 0..k {
        dets.push(held_still(search_world(
            determinize_on(&public, seat, rng, DeterminizeOptions::default(), &ground),
            seat,
        )));
    }
    scratch.determinizations = k;

    // 5. Lethal (R1452: unless the style passes over it, then kept off every winning line), trimmed to the
    // actions it needs (R1965000) so a free no-op step is not played at every decision; a trim cut short
    // plays none.
    let mut passed_over: Option<ActionBody> = None;
    let before_lethal = counter.used();
    let found_lethal = find_lethal_reaching(&dets, seat, counter, budget.lethal_nodes, &wide, reach, &prices);
    // R4788000: what the walk spent past its allowance is added back, so the beam and replies keep theirs.
    let extended = (counter.used() - before_lethal).saturating_sub(budget.lethal_nodes);
    let budget = SearchBudget {
        nodes: budget.nodes.saturating_add(extended),
        ..budget
    };
    let stage = create_sub_counter(&wide, budget.nodes.saturating_sub(wide.used()));
    let counter: &dyn NodeCounter = &stage;
    let proved_lethal = found_lethal.is_some();
    if let Some(lethal) = found_lethal
        && let Some(first_lethal) = lethal.first().cloned()
    {
        if passes_over_lethal(style, rng) {
            passed_over = Some(first_lethal);
        } else if let Some(trimmed) = trim_lethal(&dets, seat, lethal, counter, &prices)
            && let Some(first) = trimmed.first().cloned()
        {
            return Plan {
                action: first,
                reason: DecisionReason::Lethal,
                line: trimmed,
                score: AI_EVAL.win - f64::from(public.turn),
                stopped_by: None,
                runners_up: Vec::new(),
            };
        }
    }
    // R7234000: no lethal, so the owed sale.
    if let Some(only) = deferred_forced {
        return Plan::immediate(only, DecisionReason::Forced);
    }

    // 6. The beam on determinization 0, keeping back enough to score the finalists on every world.
    let Some(det0) = dets.first() else {
        return Plan::fallback(&scratch.candidates, None);
    };
    let root_turn = det0.turn;
    let remaining = budget.nodes.saturating_sub(counter.used());
    let finalist_count = budget.finalists.max(1);
    // R3696000's `keep` per finalist, R4447000's fill included.
    let fill = ReplayFill::configured(budget.branching);
    // R4802000: saturating, so a "no limit" field overflows nothing; a `.min` or counter bounds each result.
    let per_world = budget
        .max_depth
        .saturating_add(1 + AI_REPLY.reserve_steps as usize)
        .saturating_add(fill.ceiling());
    let other_worlds = (k - 1).saturating_mul(per_world);
    let per_finalist =
        ((AI_SEARCH.lines_per_action * AI_REPLY.reserve_steps) as usize).saturating_add(other_worlds);
    let (beam_nodes, _) = beam_split(remaining, finalist_count.saturating_mul(per_finalist));
    // The beam's slice. R3498000: the wrap-up stops it alone, the reply and other worlds running to the
    // hard stop. R4801000, R4604014: neither binds before every root move is tried (`end_root`), so it
    // always leaves a line.
    let before_beam = counter.used();
    let (found, beam_stopped_by) = {
        let beam_counter = create_beam_counter(counter, beam_nodes, wrap_up);
        let found = beam_search(det0, seat, &beam_counter, budget, &prices);
        (found, beam_counter.stopped_by())
    };
    scratch.lines = found.len();

    if found.is_empty() {
        let stopped_by = if counter.stopped_by() != StoppedBy::Exhausted {
            counter.stopped_by()
        } else {
            beam_stopped_by
        };
        // R4595001: the beam spent nodes but no candidate's step fit them: one ply (`best_single_step`)
        // rather than a fallback, unless the beam got no node at all (B15). R9157002: or the prices and the
        // solver took them all with no lethal proved, and then no replay from the graveyard, which a free
        // Spell would offer at every decision (R1965000).
        let steps = if counter.used() > before_beam {
            scratch.candidates.clone()
        } else if wide.used() > 0 && stopped_by == StoppedBy::Budget && !proved_lethal {
            without_graveyard_plays(det0, seat, &scratch.candidates)
        } else {
            Vec::new()
        };
        if let Some((action, score)) = best_single_step(det0, seat, &steps, &prices, counter) {
            return Plan {
                score,
                ..Plan::single(action, DecisionReason::Search, Some(stopped_by))
            };
        }
        return Plan::fallback(&scratch.candidates, Some(stopped_by));
    }

    let found = match &passed_over {
        Some(first_lethal) => lines_missing_lethal(found, first_lethal, seat),
        None => found,
    };

    // Only a first action is played: the shortlist and payoff line are replied to on determinization 0,
    // each first action's best line rescored on every other world, the best mean winning.
    let (shortlist, payoff) = shortlist_lines(
        &found,
        finalist_count.saturating_mul(AI_SEARCH.lines_per_action as usize),
        det0,
        seat,
    );
    let hidden0 = hidden_card_ids(det0, seat);
    // R3498000: only a passed or yielded line is replied to; `reply_score` scores any other statically.
    let hands_over = |end: &GameState| {
        matches!(
            line_status(end, seat, root_turn),
            LineStatus::Passed | LineStatus::Yielded
        )
    };
    // R4791000: once the beam's slice refused a node, a shortlisted line it left open in the seat's main
    // phase ends its turn here and is replied to; a refusal there ends the replies.
    let close_cut = AI_SEARCH.close_cut_lines && beam_stopped_by != StoppedBy::Exhausted;
    let mut replied: Vec<Scored<'_>> = Vec::new();
    let mut replied_count = 0;
    for &line in &shortlist {
        let closed;
        let end = if close_cut && open_in_main(&line.end, seat, root_turn) {
            match simulate(&line.end, seat, &ActionBody::EndTurn, counter, &prices) {
                None => break,
                Some(Ok(next)) => {
                    closed = next;
                    &closed
                }
                Some(Err(_)) => &line.end,
            }
        } else {
            &line.end
        };
        let Some(score) = reply_score(end, seat, root_turn, counter, &hidden0, &prices) else {
            break;
        };
        replied_count += usize::from(hands_over(end));
        replied.push(Scored { line, score });
    }
    // R3696000: the payoff line last, after the whole shortlist; skipped past the wrap-up (R3498000).
    let mut payoff_stop: Option<StoppedBy> = None;
    if let Some(line) = payoff
        && replied.len() == shortlist.len()
    {
        if wrap_up.is_some_and(|wrapped| wrapped()) {
            payoff_stop = Some(StoppedBy::Clock);
        } else {
            match payoff_score(
                line,
                seat,
                root_turn,
                counter,
                finalist_count.saturating_mul(other_worlds),
                &hidden0,
                &prices,
            ) {
                Some(score) => {
                    replied_count += usize::from(hands_over(&line.end));
                    replied.push(Scored { line, score });
                }
                None => payoff_stop = Some(StoppedBy::Budget),
            }
        }
    }
    scratch.replied = replied_count;
    let unreplied: Vec<Scored<'_>> = found
        .iter()
        .map(|line| Scored {
            line,
            score: line.score,
        })
        .collect();
    let finalists = best_per_first_action(
        if !replied.is_empty() { &replied } else { &unreplied },
        finalist_count,
    );

    let mut rows: Vec<Vec<f64>> = finalists.iter().map(|entry| vec![entry.score]).collect();
    let mut scored_on: i32 = 1;
    for world in dets.iter().skip(1) {
        let hidden = hidden_card_ids(world, seat);
        let mut row: Vec<f64> = Vec::new();
        let mut cuts: usize = 0;
        for entry in &finalists {
            let Some(replay) = replay_line(
                world,
                seat,
                &entry.line.actions,
                counter,
                (!replied.is_empty()).then_some(&hidden),
                &prices,
                fill,
            ) else {
                break;
            };
            row.push(replay.score);
            cuts += usize::from(replay.cut);
        }
        // A world the counter could not finish is left out for every finalist alike.
        if row.len() < finalists.len() {
            break;
        }
        for (index, score) in row.into_iter().enumerate() {
            if let Some(scores) = rows.get_mut(index) {
                scores.push(score);
            }
        }
        scored_on += 1;
        scratch.replays_cut += cuts;
    }
    scratch.worlds_scored = usize::try_from(scored_on).unwrap_or(0);

    // R7066000: no node or draw, so a seat not lost decides as before; unreplied lines never read as lost.
    let lost = !replied.is_empty() && plays_for_outs(&rows);
    if lost && scratch.worlds_scored == k && !wrap_up.is_some_and(|wrapped| wrapped()) {
        // The chancy finalists, on extra worlds while the nodes left pay for them all.
        let chancy: Vec<usize> = finalists
            .iter()
            .enumerate()
            .filter(|(_, entry)| !sure_step(det0, &entry.line.end, seat))
            .map(|(index, _)| index)
            .collect();
        let need = chancy.len().saturating_mul(per_world);
        let extra = create_sub_counter(counter, counter.limit().saturating_sub(counter.used()));
        let mut drawn = 0;
        while !chancy.is_empty()
            && drawn < AI_LOST_EXTRA_WORLDS
            && extra.limit().saturating_sub(extra.used()) >= need
        {
            drawn += 1;
            scratch.determinizations += 1;
            let world = held_still(search_world(
                determinize_on(&public, seat, rng, DeterminizeOptions::default(), &ground),
                seat,
            ));
            let hidden = hidden_card_ids(&world, seat);
            let mut scores: Vec<f64> = Vec::new();
            for entry in chancy.iter().filter_map(|index| finalists.get(*index)) {
                let Some(replay) = replay_line(
                    &world,
                    seat,
                    &entry.line.actions,
                    &extra,
                    Some(&hidden),
                    &prices,
                    fill,
                ) else {
                    break;
                };
                scores.push(replay.score);
            }
            if scores.len() < chancy.len() {
                break;
            }
            for (index, score) in chancy.iter().zip(scores) {
                if let Some(row) = rows.get_mut(*index) {
                    row.push(score);
                }
            }
            scratch.worlds_scored += 1;
        }
    }

    // R4608000: a finalist that won on determinization 0 alone is ranked by its mean on the others;
    // R7066000: a lost seat's by its share of worlds not lost, then its plain mean.
    let means = if lost {
        rows.iter().map(|row| mean_of(row)).collect()
    } else {
        finalist_means(&rows)
    };
    let chosen_index = if lost {
        pick_out(&rows, style.temperature, rng)
    } else {
        pick_finalist(&means, style.temperature, rng)
    };
    let chosen_mean = means.get(chosen_index).copied().unwrap_or(0.0);

    let chosen = finalists.get(chosen_index).map(|entry| entry.line);
    let Some((chosen, action)) =
        chosen.and_then(|line| line.actions.first().map(|action| (line, action.clone())))
    else {
        return Plan::fallback(&scratch.candidates, None);
    };
    let stopped_by = if counter.stopped_by() != StoppedBy::Exhausted {
        counter.stopped_by()
    } else {
        payoff_stop.unwrap_or(beam_stopped_by)
    };
    let reason = if public
        .pending
        .as_ref()
        .is_some_and(|pending| pending.player_id == seat)
    {
        DecisionReason::Prompt
    } else {
        DecisionReason::Search
    };
    // R9686011: the ranked memory's play order, on the plan alone; a question's answer keeps its line.
    let line = if reason == DecisionReason::Search {
        highest_ranked_first(det0, seat, &chosen.actions, &prices).unwrap_or_else(|| chosen.actions.clone())
    } else {
        chosen.actions.clone()
    };
    Plan {
        action: line.first().cloned().unwrap_or(action),
        reason,
        line,
        score: chosen_mean,
        stopped_by: Some(stopped_by),
        runners_up: runners_up_of(&finalists, &means, chosen_index, lost.then_some(rows.as_slice())),
    }
}

/// What a decision submits: the chosen action if the true state accepts it, else the first action of the
/// first runner-up it accepts, else the first accepted `replacements_for`. A hidden tax can refuse
/// it there (a face-down aura trap, R403), and a submitted refusal counts against the AI. A trial that
/// panics is refused too, and counted on `counter` (#1429) into the stats of what it submits.
fn submitted(
    state: &GameState,
    seat: PlayerId,
    decision: Decision,
    runners_up: &[RunnerUp],
    counter: &dyn NodeCounter,
) -> Decision {
    if holds_placeholder(state) {
        // A redacted state (the worker's, the arena's) cannot be tried; the match replaces a refusal.
        return decision;
    }
    let trial = |action: &ActionBody| {
        catch_unwind(AssertUnwindSafe(|| {
            reduce_unpiloted(state, &Action::new(action.clone(), seat, "submitted".to_string()))
                .error
                .is_none()
        }))
        .unwrap_or_else(|payload| {
            note_sim_panic(counter, payload.as_ref());
            false
        })
    };
    if trial(&decision.action) {
        return decision;
    }
    // Past a failed trial, what it submits carries the trials' panics (#1429).
    let counted = |decision: Decision| Decision {
        stats: SearchStats {
            sim_errors: counter.sim_errors(),
            sim_panics: counter.sim_panics(),
            ..decision.stats
        },
        first_sim_panic: counter.first_sim_panic(),
        ..decision
    };
    for runner_up in runners_up {
        if let Some(first) = runner_up.line.first()
            && trial(first)
        {
            return counted(Decision {
                action: first.clone(),
                line: runner_up.line.clone(),
                stats: SearchStats {
                    score: runner_up.score,
                    ..decision.stats
                },
                ..decision
            });
        }
    }
    for replacement in replacements_for(state, seat) {
        if trial(&replacement) {
            return counted(Decision {
                line: vec![replacement.clone()],
                action: replacement,
                reason: DecisionReason::Fallback,
                ..decision
            });
        }
    }
    counted(decision)
}

/// Any `ai:hidden` placeholder (determinize.rs `is_placeholder`): a redacted state no trial `reduce` runs on.
fn holds_placeholder(state: &GameState) -> bool {
    fn any(pile: &[CardInstance]) -> bool {
        pile.iter().any(|card| card.def_id == HIDDEN_DEF_ID)
    }
    PLAYER_IDS.iter().any(|seat| {
        let player = &state.players[*seat];
        any(&player.hand)
            || any(&player.library)
            || any(&player.graveyard)
            || any(&player.exile)
            || any(&player.resolving)
            || player.units.iter().flatten().any(|pile| any(pile))
            || player
                .backrow
                .iter()
                .flatten()
                .any(|card| card.def_id == HIDDEN_DEF_ID)
            || player
                .backrow_piles
                .iter()
                .flatten()
                .flatten()
                .any(|card| card.def_id == HIDDEN_DEF_ID)
            || player
                .carried
                .iter()
                .flatten()
                .flatten()
                .any(|card| card.def_id == HIDDEN_DEF_ID)
    })
}

/// The AI's one entry point. `None` when !ai_to_act(state, seat); a panic there is a counted fallback.
pub fn decide(state: &GameState, seat: PlayerId, options: &mut AiOptions) -> Option<Decision> {
    decide_styled(state, seat, options, &AI_STYLE_EXACT)
}

/// `decide` under `style` (R1452), the ladder bots' entry point; at `AI_STYLE_EXACT`, `decide` draw for draw.
pub fn decide_styled(
    state: &GameState,
    seat: PlayerId,
    options: &mut AiOptions,
    style: &AiStyle,
) -> Option<Decision> {
    decide_in(state, seat, options, style, ASKED)
}

/// `decide_styled` for a seat of Jlore Jlards with its own plan and weights.
pub(crate) fn decide_jlards_mind(
    state: &GameState,
    seat: PlayerId,
    options: &mut AiOptions,
    style: &AiStyle,
    mind: JlardsMind,
) -> Option<Decision> {
    let asked = Asked { mind, ..ASKED };
    decide_in(state, seat, options, style, asked)
}

/// R4188000: `decide` for a Duos seat, its threat judged against its life less `pool_loss`
/// (`duos_pool_loss`).
pub fn decide_with_pool_loss(
    state: &GameState,
    seat: PlayerId,
    options: &mut AiOptions,
    pool_loss: i32,
) -> Option<Decision> {
    let asked = Asked {
        pool_loss: Some(pool_loss),
        ..ASKED
    };
    decide_in(state, seat, options, &AI_STYLE_EXACT, asked)
}

/// `decide_styled`, with what else its caller asks.
fn decide_in(
    state: &GameState,
    seat: PlayerId,
    options: &mut AiOptions,
    style: &AiStyle,
    asked: Asked,
) -> Option<Decision> {
    decide_checked(state, seat, options, style, asked, || ai_to_act(state, seat))
}

/// `decide_in` with its to-act check passed in, the seam a panicking check is tested through.
fn decide_checked(
    state: &GameState,
    seat: PlayerId,
    options: &mut AiOptions,
    style: &AiStyle,
    asked: Asked,
    to_act: impl FnOnce() -> bool,
) -> Option<Decision> {
    let budget = options.budget;
    let counter = create_node_counter(budget.nodes, options.should_stop);
    match catch_unwind(AssertUnwindSafe(to_act)) {
        Ok(true) => {}
        Ok(false) => return None,
        Err(payload) => {
            // An unreadable turn is the fallback, counted (#7793), and untried: `submitted`'s replacements
            // would read the state that just panicked, and `decide` never panics out.
            note_sim_panic(&counter, payload.as_ref());
            let planned = Plan::fallback(&[], None);
            return Some(Decision {
                action: planned.action,
                reason: planned.reason,
                line: planned.line,
                stats: SearchStats {
                    nodes: counter.used(),
                    sim_errors: counter.sim_errors(),
                    sim_panics: counter.sim_panics(),
                    stopped_by: counter.stopped_by(),
                    score: planned.score,
                    ..SearchStats::default()
                },
                first_sim_panic: counter.first_sim_panic(),
            });
        }
    }

    let mut scratch = Scratch::default();

    let outcome = catch_unwind(AssertUnwindSafe(|| {
        let planned = plan(state, seat, style, options, &counter, &mut scratch, asked);
        seen_through(state, seat, planned)
    }));

    let stats = |counter: &CountingNodeCounter, score: f64, stopped_by: Option<StoppedBy>| SearchStats {
        nodes: counter.used(),
        determinizations: scratch.determinizations,
        lines: scratch.lines,
        sim_errors: counter.sim_errors(),
        sim_panics: counter.sim_panics(),
        stopped_by: stopped_by.unwrap_or_else(|| counter.stopped_by()),
        replied: scratch.replied,
        worlds_scored: scratch.worlds_scored,
        replays_cut: scratch.replays_cut,
        score,
    };

    // A plan's panic counts in `sim_errors` and as a panic: the fallback, with the counter's stats.
    let planned = outcome.unwrap_or_else(|payload| {
        note_sim_panic(&counter, payload.as_ref());
        Plan::fallback(&scratch.candidates, None)
    });
    let decision = Decision {
        action: planned.action,
        reason: planned.reason,
        line: planned.line,
        stats: stats(&counter, planned.score, planned.stopped_by),
        first_sim_panic: counter.first_sim_panic(),
    };
    Some(submitted(state, seat, decision, &planned.runners_up, &counter))
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::{Scenario, json, scenario};
    use jackioh_engine::{DelayedAt, DelayedEffect, Phase, Resume, Row, ZoneChoice};

    use super::*;
    use crate::config::AI_BUDGET;
    use crate::simulate::{LineStatus, create_node_counter, simulate};

    const AI: PlayerId = PlayerId::P1;
    const HUMAN: PlayerId = PlayerId::P2;
    const LOBBYIST: &str = "classic-068"; // C #68: (3)+ Cost cards cost (1) more.
    const MENACE: &str = "core-019"; // (3) Unit 9/9 Taunt
    const VANILLA: &str = "core-008"; // (1) Unit 4/4

    /// R4802000: 150 nodes, 40 of them the lethal solver's.
    const SMALL_BUDGET: SearchBudget = SearchBudget {
        nodes: 150,
        lethal_nodes: 40,
        ..AI_BUDGET
    };

    #[test]
    fn r4802000_a_state_that_is_not_fat_keeps_the_callers_own_budget() {
        let reference = AI_SEARCH.fat_reference as usize;
        let small = SearchBudget {
            nodes: 30,
            lethal_nodes: 7,
            ..AI_BUDGET
        };
        let none = SearchBudget {
            lethal_nodes: 0,
            ..AI_BUDGET
        };
        for budget in [AI_BUDGET, SMALL_BUDGET, small, none] {
            assert_eq!(scaled_budget(budget, reference), budget);
        }
        let past = SearchBudget {
            nodes: 30,
            lethal_nodes: 100,
            ..AI_BUDGET
        };
        assert_eq!(scaled_budget(past, reference).lethal_nodes, 30);
    }

    #[test]
    fn r4802000_a_fat_states_floors_never_raise_the_callers_own_figures() {
        let fat = 2 * AI_SEARCH.fat_reference as usize;
        assert_eq!(
            scaled_budget(AI_BUDGET, fat),
            SearchBudget {
                nodes: 300,
                lethal_nodes: 75,
                ..AI_BUDGET
            }
        );
        assert_eq!(
            scaled_budget(AI_BUDGET, 1000),
            SearchBudget {
                nodes: 150,
                lethal_nodes: 60,
                ..AI_BUDGET
            }
        );
        // Below the floors, the caller's own figures.
        assert_eq!(scaled_budget(SMALL_BUDGET, fat), SMALL_BUDGET);
        let below = SearchBudget {
            nodes: 100,
            lethal_nodes: 30,
            ..AI_BUDGET
        };
        assert_eq!(scaled_budget(below, fat), below);
        let none = SearchBudget {
            lethal_nodes: 0,
            ..AI_BUDGET
        };
        assert_eq!(scaled_budget(none, fat).lethal_nodes, 0);
    }

    #[test]
    fn r4802000_a_budget_at_the_largest_values_scales_without_overflow() {
        let fat = 2 * AI_SEARCH.fat_reference as usize;
        let huge = SearchBudget {
            nodes: usize::MAX,
            lethal_nodes: usize::MAX,
            ..AI_BUDGET
        };
        let scaled = scaled_budget(huge, fat);
        assert_eq!(scaled.nodes, 300);
        assert!(scaled.lethal_nodes <= scaled.nodes, "{scaled:?}");
        assert_eq!(scaled_budget(huge, 1), huge);
    }

    #[test]
    fn the_finalists_reserve_is_capped_at_the_nodes_left_divided_by_the_divisor() {
        // The cap binds: 240 is the finalists' need at `AI_BUDGET`, and 200 nodes are left.
        let (beam, reserve) = beam_split(200, 240);
        assert_eq!(reserve, 200 / AI_FINALIST_RESERVE_DIVISOR);
        assert_eq!(beam + reserve, 200);
        assert!(reserve < 240);
        // The cap is idle: the need is under it.
        assert_eq!(beam_split(1200, 240), (960, 240));
        // No limit: the need still decides, and nothing overflows.
        let (beam, reserve) = beam_split(usize::MAX, 240);
        assert_eq!(reserve, 240);
        assert_eq!(beam + reserve, usize::MAX);
        assert_eq!(beam_split(0, 240), (0, 0));
    }

    #[test]
    fn r4788000_a_reach_never_passes_the_callers_own_figures() {
        let reference = AI_SEARCH.fat_reference as usize;
        // At twice the reference: 300 nodes, 75 the solver's, which reaches 300 in a section of 525.
        let fat = 2 * reference;
        assert_eq!(lethal_reach(AI_BUDGET, scaled_budget(AI_BUDGET, fat)), (300, 525));
        let none = SearchBudget {
            lethal_nodes: 0,
            ..AI_BUDGET
        };
        let past = SearchBudget {
            nodes: 200,
            lethal_nodes: 400,
            ..AI_BUDGET
        };
        let huge = SearchBudget {
            nodes: usize::MAX,
            lethal_nodes: usize::MAX,
            ..AI_BUDGET
        };
        for budget in [AI_BUDGET, SMALL_BUDGET, none, past, huge] {
            for width in [reference, fat, 1000] {
                let scaled = scaled_budget(budget, width);
                let (reach, section) = lethal_reach(budget, scaled);
                assert!(reach >= scaled.lethal_nodes, "{budget:?} at {width}");
                assert!(
                    reach <= budget.lethal_nodes.min(budget.nodes),
                    "{budget:?} at {width}"
                );
                assert!(
                    section >= scaled.nodes && section <= budget.nodes,
                    "{budget:?} at {width}"
                );
                if width <= reference || budget.lethal_nodes == 0 {
                    assert_eq!(
                        (reach, section),
                        (scaled.lethal_nodes, scaled.nodes),
                        "{budget:?} at {width}"
                    );
                }
            }
        }
    }

    /// The candidates a decision of the AI's on `setup`'s state lists.
    fn listed(setup: serde_json::Value) -> Vec<ActionBody> {
        jackioh_cards::register_all();
        let public = redact(scenario(setup).state(), AI);
        let probe = probe_world(&public, AI, &det_ground(&public, AI));
        candidate_actions(&probe, AI, Prices::NONE)
    }

    /// The AI at 7 mana with `hand`, `own` against five Units.
    fn busy(hand: &[&str], own: &[&str]) -> serde_json::Value {
        let enemy = ["stand-in (4) 4/7"; 5];
        json!({
            "seed": "r9185000",
            "turn": 9,
            "p1": { "hand": hand, "field": own, "mana": 7 },
            "p2": { "field": enemy },
        })
    }

    #[test]
    fn r9185000_an_x_cost_card_counts_once_in_each_placement() {
        const DIVIDEND: &str = "core-024"; // (X) Spell: damage X, heal X, or X mana next turn.
        const PROTOTYPE: &str = "stinkyscape-086"; // Tribute X Unit.
        const PUNCHER: &str = "core-044"; // (1) Spell: damage any target.
        let own = ["stand-in (2) 2/3", "stand-in (2) 3/2", "stand-in (1) 1/2"];
        let without = listed(busy(&[PUNCHER], &own));
        let targets = without
            .iter()
            .filter(|action| matches!(action, ActionBody::Play { targets: Some(_), .. }))
            .count();
        assert!(targets > 1, "PREMISE: a card without X lists {targets} targets");
        assert_eq!(
            counted_width(&without),
            without.len(),
            "a list with no X play and no Tribute counts whole, each target of a play included"
        );

        let dividend = listed(busy(&[PUNCHER, DIVIDEND], &own));
        assert!(
            dividend.len() > without.len() + 50,
            "PREMISE: {} candidates against {}",
            dividend.len(),
            without.len()
        );
        assert_eq!(counted_width(&dividend), counted_width(&without) + 1);
        // The same plays carrying no X count each of their modes and targets.
        let mut plain: Vec<ActionBody> = dividend
            .iter()
            .filter(|action| matches!(action, ActionBody::Play { x: Some(1), .. }))
            .cloned()
            .collect();
        for action in &mut plain {
            if let ActionBody::Play { x, .. } = action {
                *x = None;
            }
        }
        assert!(
            plain.len() > 10,
            "PREMISE: {} modes and targets at X = 1",
            plain.len()
        );
        assert_eq!(counted_width(&plain), plain.len());

        // A Unit with an X: one in each zone it can enter.
        let bare = listed(busy(&[], &own));
        let prototype = listed(busy(&[PROTOTYPE], &own));
        let plays: Vec<&ActionBody> = prototype
            .iter()
            .filter(|action| matches!(action, ActionBody::Play { x: Some(_), .. }))
            .collect();
        let zones: IndexSet<Option<ZoneChoice>> = plays
            .iter()
            .filter_map(|action| match action {
                ActionBody::Play { zone, .. } => Some(*zone),
                _ => None,
            })
            .collect();
        assert!(
            zones.len() > 1 && plays.len() > zones.len(),
            "PREMISE: {} plays in {} zones",
            plays.len(),
            zones.len()
        );
        assert_eq!(counted_width(&prototype), counted_width(&bare) + zones.len());
    }

    #[test]
    fn r9185000_pricing_leaves_the_search_its_share_at_the_floor() {
        jackioh_cards::register_all();
        // Seven Spells with a target each, no X among them, beside Units and Field Spells on both sides, and in
        // hand, whose turn hooks, attack hooks, triggers, Deaths and Activates the root prices.
        let state = scenario(json!({
            "seed": "r9185000-floor",
            "turn": 9,
            "p1": {
                "hand": ["core-044", "core-044", "core-044", "core-044", "core-044", "core-044", "core-044",
                         "stinkyscapeplus-019", "stinkyscape-116", "traininggrounds-030"],
                "field": ["core-037", "core-032", "traininggrounds-018", "classic-021", "meditative-069"],
                "backrow": ["meditative-075", "meditative-060", "core-033", "classic-020", "stinkyscape-039"],
                "mana": 7,
            },
            "p2": {
                "field": ["core-037", "core-032", "traininggrounds-018", "meditative-002", "meditative-003"],
                "backrow": ["meditative-075", "meditative-060", "core-033", "classic-020", "stinkyscape-039"],
                "health": 60,
            },
        }))
        .state()
        .clone();
        let public = redact(&state, AI);
        let probe = probe_world(&public, AI, &det_ground(&public, AI));
        let candidates = candidate_actions(&probe, AI, Prices::NONE);
        assert!(
            !candidates
                .iter()
                .any(|action| matches!(action, ActionBody::Play { x: Some(_), .. })),
            "PREMISE: no X play"
        );
        let floor = AI_SEARCH.fat_min_nodes as usize;
        let width = fat_width(&probe, counted_width(&candidates));
        assert_eq!(
            scaled_budget(AI_BUDGET, width).nodes,
            floor,
            "PREMISE: a width of {width} scales to the floor"
        );
        let share = floor / AI_PRICING_SHARE_DIVISOR;
        let uncapped = create_node_counter(AI_BUDGET.nodes, None);
        decision_prices(&probe, AI, &uncapped);
        assert!(
            uncapped.used() > share,
            "PREMISE: the probes would spend {} of {floor} nodes",
            uncapped.used()
        );

        let decided = |budget: SearchBudget| {
            decide(
                &state,
                AI,
                &mut AiOptions::with_budget(Rng::new("r9185000", 0), budget),
            )
            .expect("a decision")
        };
        // With no solver and no beam, a decision's nodes are its prices'.
        let priced = decided(SearchBudget {
            lethal_nodes: 0,
            max_depth: 0,
            ..AI_BUDGET
        });
        assert!(
            priced.stats.nodes <= share,
            "pricing spent {} of its {share} nodes",
            priced.stats.nodes
        );
        let decision = decided(AI_BUDGET);
        assert!(
            decision.stats.lines > 0,
            "the beam got nodes: {:?}",
            decision.stats
        );
        assert_ne!(decision.reason, DecisionReason::Fallback);
    }

    /// The AI (p1) at 3 mana with a (3) and a (1) Unit; with `lobbyist`, C #68 on the other side taxes the
    /// (3) to 4 (R403's hidden tax), listed last so every other id matches.
    fn board(lobbyist: bool) -> Scenario {
        jackioh_cards::register_all();
        let field: Vec<&str> = if lobbyist { vec![LOBBYIST] } else { Vec::new() };
        scenario(json!({
            "p1": { "hand": [MENACE, VANILLA], "mana": 3 },
            "p2": { "field": field },
        }))
    }

    /// What `decide` would submit, its runners-up beside it, as planned on `state`.
    fn planned(state: &GameState) -> (Decision, Vec<RunnerUp>) {
        let counter = create_node_counter(AI_BUDGET.nodes, None);
        let mut scratch = Scratch::default();
        let mut options = AiOptions::with_budget(Rng::new("decide-1575", 0), AI_BUDGET);
        let planned = plan(
            state,
            AI,
            &AI_STYLE_EXACT,
            &mut options,
            &counter,
            &mut scratch,
            ASKED,
        );
        let decision = Decision {
            action: planned.action,
            reason: planned.reason,
            line: planned.line,
            stats: SearchStats {
                score: planned.score,
                ..SearchStats::default()
            },
            first_sim_panic: None,
        };
        (decision, planned.runners_up)
    }

    fn plays(action: Option<&ActionBody>, card: &CardInstance) -> bool {
        matches!(action, Some(ActionBody::Play { instance_id, .. }) if *instance_id == card.id)
    }

    /// The true state refuses the (3) Unit, so the runner-up (1) Unit is submitted as the search's
    /// own decision, not endTurn.
    #[test]
    fn a_refused_choice_submits_the_runner_up_lines_first_action_not_end_turn() {
        let believed = board(false);
        let truth = board(true);
        let (decision, runners_up) = planned(believed.state());
        assert!(
            plays(Some(&decision.action), believed.card(MENACE)),
            "{:?}",
            decision.action
        );
        assert!(
            runners_up.windows(2).all(|pair| pair[0].score >= pair[1].score),
            "best mean first"
        );
        let runner_up = runners_up.first().expect("a runner-up");
        assert!(
            plays(runner_up.line.first(), believed.card(VANILLA)),
            "{:?}",
            runner_up.line
        );

        let counter = create_node_counter(AI_BUDGET.nodes, None);
        let sent = submitted(truth.state(), AI, decision, &runners_up, &counter);
        assert_eq!(Some(&sent.action), runner_up.line.first());
        assert_ne!(sent.action, ActionBody::EndTurn);
        assert_eq!(sent.reason, DecisionReason::Search);
        assert_eq!(sent.line, runner_up.line);
        assert_eq!(sent.stats.score, runner_up.score);
        // A refusal is no panic: nothing is counted, so it fails no gate.
        assert_eq!((sent.stats.sim_panics, sent.stats.sim_errors), (0, 0));
        assert_eq!(sent.first_sim_panic, None);
        assert_eq!((counter.sim_panics(), counter.sim_errors()), (0, 0));
    }

    const TRIAL_PANIC: &str = "ai-test #1429: the true state's trial panicked";

    /// Swaps each of `def_ids`' scripts, on this thread only, for one whose `cry` (its play) and start of
    /// turn panic.
    fn install_panicking(def_ids: &[&str]) {
        use jackioh_engine::testkit::{
            CardScripts, Effect, Script, hook, register_scripts, registered_scripts,
        };
        jackioh_cards::register_all();
        let script = || Script {
            cry: Some(hook(|_ctx| -> Vec<Effect> { panic!("{TRIAL_PANIC}") })),
            start_of_turn: Some(hook(|_ctx| -> Vec<Effect> { panic!("{TRIAL_PANIC}") })),
            ..Script::default()
        };
        let mut scripts = registered_scripts().clone();
        for def_id in def_ids {
            let scripts_of = CardScripts {
                base: script(),
                radiant: script(),
            };
            scripts.insert(def_id.to_string(), scripts_of);
        }
        register_scripts(scripts);
    }

    /// The (3) Unit's play panics on the true state: the panic is counted, and the runner-up (1) Unit is
    /// submitted as the search's own decision, as on a refusal.
    #[test]
    fn a_trial_that_panics_on_the_true_state_is_counted_and_the_runner_up_is_submitted() {
        let truth = board(false);
        let (decision, runners_up) = planned(truth.state());
        assert!(
            plays(Some(&decision.action), truth.card(MENACE)),
            "{:?}",
            decision.action
        );
        let runner_up = runners_up.first().expect("a runner-up");
        assert!(
            plays(runner_up.line.first(), truth.card(VANILLA)),
            "{:?}",
            runner_up.line
        );

        install_panicking(&[MENACE]);
        let counter = create_node_counter(AI_BUDGET.nodes, None);
        let sent = submitted(truth.state(), AI, decision, &runners_up, &counter);
        assert_eq!(Some(&sent.action), runner_up.line.first());
        assert_eq!(sent.reason, DecisionReason::Search);
        assert_eq!(sent.line, runner_up.line);
        assert_eq!(sent.stats.score, runner_up.score);
        assert_eq!((sent.stats.sim_panics, sent.stats.sim_errors), (1, 1));
        assert_eq!(sent.first_sim_panic.as_deref(), Some(TRIAL_PANIC));
        assert_eq!((counter.sim_panics(), counter.sim_errors()), (1, 1));
        assert_eq!(counter.first_sim_panic().as_deref(), Some(TRIAL_PANIC));
    }

    /// Every trial panics (both plays, and the endTurn that starts the other side's turn, C #68's there):
    /// each is counted, and the decision is submitted as planned, its stats carrying the count.
    #[test]
    fn a_trial_that_panics_on_every_action_keeps_the_decision_and_counts_each_panic() {
        let believed = board(false);
        let truth = board(true);
        let (decision, runners_up) = planned(believed.state());
        install_panicking(&[MENACE, VANILLA, LOBBYIST]);
        let tried = 1
            + runners_up
                .iter()
                .filter(|runner_up| !runner_up.line.is_empty())
                .count()
            + replacements_for(truth.state(), AI).len();
        let counter = create_node_counter(AI_BUDGET.nodes, None);
        let sent = submitted(truth.state(), AI, decision.clone(), &runners_up, &counter);
        assert_eq!(
            (sent.action.clone(), sent.reason, sent.line.clone()),
            (decision.action, decision.reason, decision.line)
        );
        assert_eq!(sent.stats.score, decision.stats.score);
        assert!(tried > 2, "{tried}");
        assert_eq!((sent.stats.sim_panics, sent.stats.sim_errors), (tried, tried));
        assert_eq!(sent.first_sim_panic.as_deref(), Some(TRIAL_PANIC));
    }

    /// With no runner-up the true state accepts, the refusal falls back to endTurn.
    #[test]
    fn a_refused_choice_with_no_runner_up_falls_back_to_end_turn() {
        let believed = board(false);
        let truth = board(true);
        let (decision, _) = planned(believed.state());
        let sent = submitted(
            truth.state(),
            AI,
            decision,
            &[],
            &create_node_counter(AI_BUDGET.nodes, None),
        );
        assert_eq!(sent.action, ActionBody::EndTurn);
        assert_eq!(sent.reason, DecisionReason::Fallback);
    }

    /// An accepted choice is submitted as decided, its runners-up unread.
    #[test]
    fn an_accepted_choice_is_submitted_as_decided() {
        let believed = board(false);
        let (decision, runners_up) = planned(believed.state());
        let counter = create_node_counter(AI_BUDGET.nodes, None);
        let sent = submitted(believed.state(), AI, decision.clone(), &runners_up, &counter);
        assert_eq!(sent, decision);
    }

    /// The (3) Unit's lanes 1 and 2 score alike, so lane 1 is a finalist beside lane 3, which
    /// scores otherwise, and the third is the (1) Unit's play.
    #[test]
    fn lanes_of_one_play_that_score_alike_are_one_finalist() {
        let scenario = board(false);
        let state = scenario.state();
        let play = |def_id: &str, lane: i32| ActionBody::Play {
            instance_id: scenario.card(def_id).id.clone(),
            zone: Some(ZoneChoice {
                row: Row::Units,
                lane,
                player: None,
                place: None,
            }),
            x: None,
            embiggen: None,
            equip: None,
            tributes: None,
            targets: None,
            modes: None,
            plague: None,
            face_down: None,
        };
        let line = |action: ActionBody| Line {
            actions: vec![action, ActionBody::EndTurn],
            score: 0.0,
            status: LineStatus::Passed,
            end: state.clone(),
        };
        let lines = [
            line(play(MENACE, 1)),
            line(play(MENACE, 2)),
            line(play(MENACE, 3)),
            line(play(VANILLA, 1)),
        ];
        let scored: Vec<Scored<'_>> = lines
            .iter()
            .zip([5.0, 5.0, 6.0, 4.0])
            .map(|(line, score)| Scored { line, score })
            .collect();
        let firsts: Vec<ActionBody> = best_per_first_action(&scored, 3)
            .iter()
            .filter_map(|entry| entry.line.actions.first().cloned())
            .collect();
        assert_eq!(firsts, vec![play(MENACE, 3), play(MENACE, 1), play(VANILLA, 1)]);
    }

    /// A delayed entry `id` of `owner`'s, due at the start of its next turn: a payoff still to come.
    fn waiting(id: &str, owner: PlayerId) -> DelayedEffect {
        DelayedEffect {
            id: id.to_string(),
            seq: 0,
            owner,
            at: DelayedAt {
                phase: Phase::Start,
                player: owner,
            },
            not_before: None,
            resume: Resume {
                def_id: MENACE.to_string(),
                hook: "resume".to_string(),
                step: "reward".to_string(),
                radiant: false,
                instance_id: None,
                data: IndexMap::new(),
            },
            watch: None,
            hand_watch: None,
            due_own_turn: None,
            label: None,
        }
    }

    /// One line per `firsts` entry, best first: a switch of unit `u<first>` and the end of turn, scored 10
    /// less its index, ending on `root` plus each entry of a `waits` row naming that index (with the row's
    /// status, else `Passed`).
    fn lines_of(
        root: &GameState,
        firsts: &[u32],
        waits: &[(usize, &str, PlayerId, LineStatus)],
    ) -> Vec<Line> {
        firsts
            .iter()
            .enumerate()
            .map(|(at, first)| {
                let mut end = root.clone();
                let mut status = LineStatus::Passed;
                for (index, id, owner, row_status) in waits {
                    if *index == at {
                        end.delayed.push(waiting(id, *owner));
                        status = *row_status;
                    }
                }
                Line {
                    actions: vec![
                        ActionBody::SwitchPosition {
                            instance_id: format!("u{first}"),
                        },
                        ActionBody::EndTurn,
                    ],
                    score: 10.0 - at as f64,
                    status,
                    end,
                }
            })
            .collect()
    }

    /// The shortlist's scores, the payoff line's last.
    fn scores((out, payoff): &(Vec<&Line>, Option<&Line>)) -> Vec<f64> {
        out.iter()
            .copied()
            .chain(*payoff)
            .map(|line| line.score)
            .collect()
    }

    /// Eight lines' first actions: two places for each of the first three, so the plain ranking of
    /// six places takes the first six lines and cuts lines 6 and 7.
    const SIX_AND_ONE: [u32; 8] = [1, 1, 2, 2, 3, 3, 4, 5];

    #[test]
    fn r3696000_the_best_delayed_payoff_line_keeps_a_place_after_the_six_that_outscore_it() {
        let root = board(false).state().clone();
        let lines = lines_of(
            &root,
            &SIX_AND_ONE,
            &[
                (6, "d9", AI, LineStatus::Passed),
                (7, "d10", AI, LineStatus::Passed),
            ],
        );
        let out = shortlist_lines(&lines, 6, &root, AI);
        assert_eq!(scores(&out), vec![10.0, 9.0, 8.0, 7.0, 6.0, 5.0, 4.0]);
    }

    #[test]
    fn r3696000_no_place_is_held_back_without_a_delayed_payoff_line() {
        let root = board(false).state().clone();
        let lines = lines_of(&root, &SIX_AND_ONE, &[]);
        let out = shortlist_lines(&lines, 6, &root, AI);
        assert_eq!(scores(&out), vec![10.0, 9.0, 8.0, 7.0, 6.0, 5.0]);
    }

    #[test]
    fn r3696000_no_place_is_held_back_when_a_delayed_payoff_line_made_the_cut() {
        let root = board(false).state().clone();
        let lines = lines_of(
            &root,
            &SIX_AND_ONE,
            &[
                (1, "d9", AI, LineStatus::Passed),
                (6, "d10", AI, LineStatus::Passed),
            ],
        );
        let out = shortlist_lines(&lines, 6, &root, AI);
        assert_eq!(scores(&out), vec![10.0, 9.0, 8.0, 7.0, 6.0, 5.0]);
    }

    /// Every line's end holds `d1`, which the root held too; line 6 leaves the other seat's entry and
    /// line 7, until it yields, is never replied to. None is a payoff of the AI's still to come.
    #[test]
    fn r3696000_an_entry_the_root_held_the_other_seat_owns_or_on_a_line_never_replied_to_is_no_payoff() {
        let mut root = board(false).state().clone();
        root.delayed.push(waiting("d1", AI));
        let mut lines = lines_of(
            &root,
            &SIX_AND_ONE,
            &[
                (6, "d2", HUMAN, LineStatus::Passed),
                (7, "d3", AI, LineStatus::Over),
            ],
        );
        assert_eq!(scores(&shortlist_lines(&lines, 6, &root, AI)).len(), 6);
        lines[7].status = LineStatus::Yielded;
        let out = shortlist_lines(&lines, 6, &root, AI);
        assert_eq!(scores(&out), vec![10.0, 9.0, 8.0, 7.0, 6.0, 5.0, 3.0]);
    }

    /// R3696000: `payoff_score` with exactly `keep` nodes left takes none of them and leaves the counter
    /// running for the other worlds; with more left it is the line's `reply_score`.
    #[test]
    fn r3696000_the_payoff_line_is_replied_to_on_no_node_the_other_worlds_keep() {
        let root = board(true).state().clone();
        let Some(Ok(end)) = simulate(
            &root,
            AI,
            &ActionBody::EndTurn,
            &create_node_counter(AI_BUDGET.nodes, None),
            Prices::NONE,
        ) else {
            panic!("the AI ends its turn");
        };
        let line = Line {
            actions: vec![ActionBody::EndTurn],
            score: 0.0,
            status: LineStatus::Passed,
            end,
        };
        let hidden = hidden_card_ids(&root, AI);
        let keep = 40;
        let tight = create_node_counter(AI_BUDGET.nodes, None);
        while tight.limit() - tight.used() > keep {
            assert!(tight.take());
        }
        assert_eq!(
            payoff_score(&line, AI, root.turn, &tight, keep, &hidden, Prices::NONE),
            None
        );
        assert_eq!(tight.used(), AI_BUDGET.nodes - keep);
        assert_eq!(tight.stopped_by(), StoppedBy::Exhausted);
        assert!(tight.take(), "the kept nodes are still the other worlds'");
        let plain = reply_score(
            &line.end,
            AI,
            root.turn,
            &create_node_counter(AI_BUDGET.nodes, None),
            &hidden,
            Prices::NONE,
        );
        assert!(plain.is_some(), "PREMISE: the reply scores the line");
        let ample = create_node_counter(AI_BUDGET.nodes, None);
        assert_eq!(
            payoff_score(&line, AI, root.turn, &ample, keep, &hidden, Prices::NONE),
            plain
        );
        assert!(ample.used() > 0);
    }

    #[test]
    fn r4595001_an_unsearched_decision_takes_the_candidate_whose_one_step_evaluates_best() {
        let s = board(false);
        let state = s.state();
        let candidates = candidate_actions(state, AI, Prices::NONE);
        let menace = s.card(MENACE).id.clone();
        let counter = create_node_counter(AI_BUDGET.nodes, None);
        let (action, score) =
            best_single_step(state, AI, &candidates, Prices::NONE, &counter).expect("a step is accepted");
        assert!(
            matches!(&action, ActionBody::Play { instance_id, .. } if *instance_id == menace),
            "the 9/9 Taunt beats the 4/4 and passing: {action:?}"
        );
        let best = candidates
            .iter()
            .filter_map(|candidate| {
                let stepped =
                    reduce_unpiloted(state, &Action::new(candidate.clone(), AI, "check".to_string()));
                stepped
                    .error
                    .is_none()
                    .then(|| evaluate_priced(&stepped.state, AI, NextSwing::Enemy, &AI_EVAL, Prices::NONE))
            })
            .fold(f64::MIN, f64::max);
        assert_eq!(score, best);
        let mut gone = action.clone();
        if let ActionBody::Play { instance_id, .. } = &mut gone {
            *instance_id = "no-such-card".to_string();
        }
        let refused = vec![gone];
        assert_eq!(
            best_single_step(state, AI, &refused, Prices::NONE, &counter),
            None
        );
        assert_eq!((counter.sim_panics(), counter.sim_errors()), (0, 0));
    }

    /// The pricing and the lethal solver spend the whole budget before the beam; b15 holds that no node at all
    /// still falls back.
    #[test]
    fn r9157002_a_decision_whose_nodes_ran_out_before_its_beam_takes_the_one_step_pick() {
        let s = board(true);
        let state = s.state();
        let ample = create_node_counter(AI_BUDGET.nodes, None);
        decision_prices(state, AI, &ample);
        let priced = ample.used();
        assert!(priced > 0, "PREMISE: the board has something to price");
        let budget = SearchBudget {
            nodes: priced,
            lethal_nodes: priced,
            ..AI_BUDGET
        };
        let mut options = AiOptions::with_budget(Rng::new("decide-9157", 0), budget);
        let decision = decide(state, AI, &mut options).expect("a decision");
        assert_eq!(decision.stats.nodes, priced, "PREMISE: every node is spent");
        assert_eq!(decision.stats.lines, 0, "PREMISE: the beam got none of them");
        assert_eq!(decision.reason, DecisionReason::Search);
        assert_eq!(decision.stats.stopped_by, StoppedBy::Budget);
        assert_ne!(
            decision.action,
            ActionBody::EndTurn,
            "a 9/9 is worth more than passing"
        );
    }

    /// C #90's reward L leaves a graveyard Coin free to replay: the bare one-step pick would play it at every
    /// decision (R1965000), so one with no nodes left for its beam ends the turn instead.
    #[test]
    fn r9157002_a_decision_with_no_nodes_left_for_its_beam_never_replays_a_free_spell_from_the_graveyard() {
        const IN_TOO_DEEP: &str = "classic-090";
        const COIN: &str = "core-t-coin";
        const DEATH_UNIT: &str = "core-081"; // Radiant Saintess, whose Death is priced
        jackioh_cards::register_all();
        // Four cards, so neither side is about to fatigue (R9738000).
        let library = [VANILLA; 4];
        let mut s = scenario(json!({
            "p1": { "backrow": [IN_TOO_DEEP], "graveyard": [COIN], "hand": [], "library": library, "mana": 3 },
            "p2": { "field": [DEATH_UNIT], "library": library },
        }));
        let quest = s.card(IN_TOO_DEEP).id.clone();
        jackioh_engine::testkit::find_instance_mut(s.state_mut(), &quest)
            .expect("In Too Deep")
            .memory
            .insert(
                jackioh_engine::testkit::subsystems::QUEST_MEMORY_KEY.to_string(),
                json!({ "active": [], "progress": {}, "done": ["9"], "auras": ["L"], "waiting": [] }),
            );
        let coin = s.card(COIN).id.clone();
        let state = s.state();
        let replays = |action: &ActionBody| matches!(action, ActionBody::Play { instance_id, .. } if *instance_id == coin);
        let counter = create_node_counter(AI_BUDGET.nodes, None);
        decision_prices(state, AI, &counter);
        let priced = counter.used();
        assert!(priced > 0, "PREMISE: the board has something to price");
        let candidates = candidate_actions(state, AI, Prices::NONE);
        let (bare, _) =
            best_single_step(state, AI, &candidates, Prices::NONE, &counter).expect("a step is accepted");
        assert!(replays(&bare), "PREMISE: the bare pick is the Coin: {bare:?}");
        let budget = SearchBudget {
            nodes: priced,
            lethal_nodes: priced,
            ..AI_BUDGET
        };
        let mut options = AiOptions::with_budget(Rng::new("decide-9157", 1), budget);
        let decision = decide(state, AI, &mut options).expect("a decision");
        assert_eq!(decision.stats.nodes, priced, "PREMISE: every node is spent");
        assert_eq!(decision.stats.lines, 0, "PREMISE: the beam got none of them");
        assert_eq!(decision.stats.stopped_by, StoppedBy::Budget);
        assert_eq!(decision.reason, DecisionReason::Search);
        assert_eq!(decision.action, ActionBody::EndTurn);
    }

    /// The 9/9's plays panic: each is skipped as before, the pick unchanged, and counted on the root.
    #[test]
    fn r4595001_a_candidate_whose_step_panics_is_skipped_and_counted_on_the_decision() {
        let s = board(false);
        let state = s.state();
        let candidates = candidate_actions(state, AI, Prices::NONE);
        let menace = s.card(MENACE);
        let calm: Vec<ActionBody> = candidates
            .iter()
            .filter(|action| !plays(Some(action), menace))
            .cloned()
            .collect();
        let panicking = candidates.len() - calm.len();
        assert!(panicking > 0, "PREMISE: the 9/9 can be played");
        install_panicking(&[MENACE]);
        let fresh = create_node_counter(AI_BUDGET.nodes, None);
        let expected = best_single_step(state, AI, &calm, Prices::NONE, &fresh);
        assert!(expected.is_some(), "PREMISE: another candidate is accepted");
        assert_eq!((fresh.sim_panics(), fresh.sim_errors()), (0, 0));
        let root = create_node_counter(AI_BUDGET.nodes, None);
        let stage = create_sub_counter(&root, AI_BUDGET.nodes);
        assert_eq!(
            best_single_step(state, AI, &candidates, Prices::NONE, &stage),
            expected
        );
        assert_eq!((root.sim_panics(), root.sim_errors()), (panicking, panicking));
        assert_eq!(root.first_sim_panic().as_deref(), Some(TRIAL_PANIC));
    }

    /// #7793: a to-act check that panics falls back to endTurn, counting the panic, before any node or draw.
    #[test]
    fn an_unreadable_turn_falls_back_counting_its_panic() {
        let scenario = board(false);
        let mut options = AiOptions::with_budget(Rng::new("decide-7793", 0), AI_BUDGET);
        let cursor = options.rng.cursor();
        let decision = decide_checked(scenario.state(), AI, &mut options, &AI_STYLE_EXACT, ASKED, || {
            panic!("to-act invariant")
        })
        .expect("a counted fallback, not None");
        assert_eq!(decision.action, ActionBody::EndTurn);
        assert_eq!(decision.line, vec![ActionBody::EndTurn]);
        assert_eq!(decision.reason, DecisionReason::Fallback);
        assert_eq!(
            decision.stats,
            SearchStats {
                sim_errors: 1,
                sim_panics: 1,
                stopped_by: StoppedBy::Exhausted,
                ..SearchStats::default()
            }
        );
        assert_eq!(decision.first_sim_panic.as_deref(), Some("to-act invariant"));
        assert_eq!(options.rng.cursor(), cursor);

        let not_to_act = decide_checked(scenario.state(), AI, &mut options, &AI_STYLE_EXACT, ASKED, || {
            false
        });
        assert_eq!(not_to_act, None);
    }
}
