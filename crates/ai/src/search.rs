//! Turn-level beam search (SPEC §9.9): `legal_actions` sequences played through `reduce` on one
//! determinization, the best `beamWidth` open lines kept per depth, each closed at the end of the seat's
//! turn (or where it yields or the game ends) and scored there. `decide` re-scores the best after the
//! opponent's reply (reply.rs) and the finalists on other determinizations (`replay_line`).

use std::cmp::Ordering;

use indexmap::{IndexMap, IndexSet};
use jackioh_engine::{
    ActionBody, AuraTable, CardInstance, GameState, KeywordKind, OffFieldZone, Phase, PlayerId,
    active_units_of, find_instance, has_keyword, identity_of, legal_actions, play_cost, unit_view,
    zone_cards,
};

use crate::candidates::{
    candidate_actions, cleaved_neighbours, priced_candidate_set, priced_root_candidate_set,
    root_candidate_actions, stands_down, wall_switches_priced,
};
use crate::config::{AI_EVAL, AI_SEARCH};
use crate::evaluate::{NextSwing, Prices, evaluate_priced, is_shipyard};
use crate::reply::{reply_score, trade_value};
use crate::simulate::{
    AnswersTried, LineStatus, SignatureParts, UNPAID_SURCHARGE, added_below_printed, added_play_score,
    best_auto_answer, close_line, create_sub_counter, idle_cast, lane_free_since, line_status,
    own_prompt_answered, own_prompt_score, simulate, simulate_walked, static_score, unit_lanes,
    unspent_price,
};
use crate::types::{NodeCounter, SearchBudget};

/// A complete line; `end` is the state it was scored at (after its closing endTurn).
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub actions: Vec<ActionBody>,
    pub score: f64,
    pub status: LineStatus,
    pub end: GameState,
}

struct OpenLine {
    state: GameState,
    /// `state`'s `lane_free_since`, by which a kept line keeps its lane variants (#1797, #8928).
    lane_free: String,
    actions: Vec<ActionBody>,
    score: f64,
    /// R4595002: a step of its line made another of the seat's hand cards cheaper.
    discounted: bool,
    /// R5419001: a discount line whose last step answered the seat's own prompt of a listed discount card;
    /// the beam keeps it past its width.
    answers_discount: bool,
    /// R5419003: steps answering a listed card's own prompt after a discount, at most
    /// `AI_SEARCH.discount_answer_depth`; `max_depth` does not count them.
    free_steps: usize,
    /// R5858000: a step of its line played an `AI_SEARCH.clear_def_ids` card.
    cleared: bool,
    /// R5868000: a step of its line played a shipyard.
    yarded: bool,
    /// R6714001: `cleave_granted` of its last step.
    granted_cleave: Option<f64>,
    /// R7318000: a step of its line played a card for a Tribute of `AI_SEARCH.tribute_line_units` or more.
    tributed: bool,
}

/// R5419001: whether `action`, taken at `before`, answered the seat's own prompt of an
/// `AI_SEARCH.discount_def_ids` card (its `resume.def_id`, as `played_added_score` reads it), or, R5679001,
/// of an `AI_SEARCH.activation_line_def_ids` card. R9157000: the prompt of a card with something fused into it
/// is that card's, whichever text asks. Any other choice, a Discover included, is an ordinary step (R5419003).
fn answers_listed_prompt(before: &GameState, action: Option<&ActionBody>, seat: PlayerId) -> bool {
    matches!(action, Some(ActionBody::Answer { .. }))
        && before.pending.as_ref().is_some_and(|pending| {
            let asker = identity_of(&pending.resume.def_id);
            pending.player_id == seat
                && (AI_SEARCH.discount_def_ids.contains(&asker)
                    || AI_SEARCH.activation_line_def_ids.contains(&asker))
        })
}

/// R4595002: whether `action` played an `AI_SEARCH.discount_def_ids` card and `next` prices some card of
/// `seat`'s hand below what `before` did (`play_cost`), or, R5224002, one `before` did not hold below its
/// printed cost (`printed_cost`; Half-True Craft a Card's fused card at 0). A step awaiting the seat's own
/// prompt is read where its answers lead (`own_prompt_answered`). R5679001: or it played an
/// `AI_SEARCH.activation_line_def_ids` card, whatever it priced. Both lists ask the card it is (R9157000).
fn discount_played(
    before: &GameState,
    action: Option<&ActionBody>,
    next: &GameState,
    seat: PlayerId,
) -> bool {
    let Some(ActionBody::Play { instance_id, .. }) = action else {
        return false;
    };
    let Some(played) = find_instance(before, instance_id) else {
        return false;
    };
    let card = identity_of(&played.def_id);
    if AI_SEARCH.activation_line_def_ids.contains(&card) {
        return true;
    }
    if !AI_SEARCH.discount_def_ids.contains(&card) {
        return false;
    }
    let held = zone_cards(before, seat, OffFieldZone::Hand);
    let held_cheaper = zone_cards(next, seat, OffFieldZone::Hand).iter().any(|card| {
        held.iter()
            .find(|old| old.id == card.id)
            .is_some_and(|old| play_cost(next, card) < play_cost(before, old))
    });
    held_cheaper || added_below_printed(before, next, seat).is_some()
}

/// R5858000: whether `action` played an `AI_SEARCH.clear_def_ids` card from `before`.
fn clear_played(before: &GameState, action: Option<&ActionBody>) -> bool {
    let Some(ActionBody::Play { instance_id, .. }) = action else {
        return false;
    };
    find_instance(before, instance_id)
        .is_some_and(|card| AI_SEARCH.clear_def_ids.contains(&identity_of(&card.def_id)))
}

/// R5868000: whether `action` played a shipyard from `before`.
fn yard_played(before: &GameState, action: Option<&ActionBody>) -> bool {
    let Some(ActionBody::Play { instance_id, .. }) = action else {
        return false;
    };
    find_instance(before, instance_id).is_some_and(|card| is_shipyard(before, card))
}

/// R7318000: whether `action` played a card paying a Tribute of at least `AI_SEARCH.tribute_line_units`
/// Units (its set's own count: a Sheep Token worth 2 is one Unit lost).
fn tribute_paid(action: Option<&ActionBody>) -> bool {
    matches!(
        action,
        Some(ActionBody::Play { tributes: Some(tributes), .. })
            if tributes.len() >= AI_SEARCH.tribute_line_units.max(1)
    )
}

/// R6714001: when `action` gave an own Unit on the field Cleave, its best `trade_value` among its legal
/// attacks on an enemy Unit with a neighbour (`cleaved_neighbours`).
fn cleave_granted(
    before: &GameState,
    action: Option<&ActionBody>,
    next: &GameState,
    seat: PlayerId,
    prices: &Prices,
) -> Option<f64> {
    if !AI_EVAL.cleave_board_read
        || AI_SEARCH.cleave_grant_lines <= 0
        || !matches!(
            action,
            Some(ActionBody::Play { .. } | ActionBody::Activate { .. } | ActionBody::ActivatePower { .. })
        )
    {
        return None;
    }
    let cleaves = |state: &GameState, unit: &CardInstance| {
        has_keyword(&unit_view(state, unit).keywords, KeywordKind::Cleave)
    };
    let granted: Vec<&CardInstance> = active_units_of(next, seat)
        .into_iter()
        .filter(|unit| {
            cleaves(next, unit)
                && active_units_of(before, seat)
                    .into_iter()
                    .any(|old| old.id == unit.id && !cleaves(before, old))
        })
        .collect();
    if granted.is_empty() {
        return None;
    }
    legal_actions(next, seat)
        .iter()
        .filter_map(|legal| {
            let ActionBody::Attack {
                attacker_id,
                target_id,
            } = legal
            else {
                return None;
            };
            let unit = granted.iter().find(|unit| unit.id == *attacker_id)?;
            let target = find_instance(next, target_id)?;
            if cleaved_neighbours(next, unit, target).is_empty() {
                return None;
            }
            Some(trade_value(next, unit, target_id, prices).value)
        })
        .max_by(|a, b| a.partial_cmp(b).unwrap_or(Ordering::Equal))
}

/// `b.score - a.score` as a comparator: best first; NaN ties.
fn by_score_desc(a: f64, b: f64) -> Ordering {
    b.partial_cmp(&a).unwrap_or(Ordering::Equal)
}

/// The first `width` candidates that are not endTurn, then the first `AI_SEARCH.position_switches`
/// stand-downs (`stands_down`) the cut left out (#1759, R1759000), then, while the opponent's board
/// threatens lethal, as many Defense switches that lower the threat (`wall_switches_priced`, #2976,
/// R2976000), then endTurn if legal, in `candidate_actions`' order (R4159000).
pub fn expansion(state: &GameState, seat: PlayerId, width: usize, prices: &Prices) -> Vec<ActionBody> {
    expand(candidate_actions(state, seat, prices), state, seat, width, prices)
}

type Expansion = fn(&GameState, PlayerId, usize, &Prices) -> Vec<ActionBody>;

/// `expansion` at the root (#1635), of `root_candidate_actions` (every distinct placement of a play).
pub fn root_expansion(state: &GameState, seat: PlayerId, width: usize, prices: &Prices) -> Vec<ActionBody> {
    expand(
        root_candidate_actions(state, seat, prices),
        state,
        seat,
        width,
        prices,
    )
}

fn expand(
    candidates: Vec<ActionBody>,
    state: &GameState,
    seat: PlayerId,
    width: usize,
    prices: &Prices,
) -> Vec<ActionBody> {
    let end = candidates
        .iter()
        .find(|action| matches!(action, ActionBody::EndTurn))
        .cloned();
    let stand_downs: Vec<ActionBody> = candidates
        .iter()
        .filter(|action| stands_down(state, action))
        .cloned()
        .collect();
    let walls = wall_switches_priced(state, seat, &candidates, prices);
    let mut moves: Vec<ActionBody> = candidates
        .into_iter()
        .filter(|action| !matches!(action, ActionBody::EndTurn))
        .collect();
    moves.truncate(width);
    for switches in [stand_downs, walls] {
        let left_out: Vec<ActionBody> = switches
            .into_iter()
            .filter(|switch| !moves.contains(switch))
            .take(AI_SEARCH.position_switches.max(0) as usize)
            .collect();
        moves.extend(left_out);
    }
    if let Some(end) = end {
        moves.push(end);
    }
    moves
}

/// R9739000: removes from `complete` those of the lines at `casts`, each ending on a play that ended the turn,
/// whose play was idle beside `ended`, the state End turn reaches from the same position.
fn drop_idle_casts(complete: &mut Vec<Line>, casts: &[usize], ended: &GameState, seat: PlayerId) {
    for at in casts.iter().rev() {
        let idle = complete.get(*at).is_some_and(|line| {
            line.actions
                .last()
                .is_some_and(|cast| idle_cast(ended, &line.end, seat, cast))
        });
        if idle {
            complete.remove(*at);
        }
    }
}

/// Beam search on one determinization (`root_expansion`, #1635, then `expansion`): scores intermediate
/// states (`own_prompt_score`, #1112), drops transpositions and idle casts (R9739000), tracks lane variants
/// (#1797, R4132000).
pub fn beam_search(
    det: &GameState,
    seat: PlayerId,
    counter: &dyn NodeCounter,
    budget: SearchBudget,
    prices: &Prices,
) -> Vec<Line> {
    let root_turn = det.turn;
    if let Some(memo) = counter.sim_memo() {
        memo.walk_from(det, seat);
    }
    let mut complete: Vec<Line> = Vec::new();
    let mut frontier: Vec<OpenLine> = vec![OpenLine {
        state: det.clone(),
        lane_free: lane_free_since(det, seat, prices),
        actions: Vec::new(),
        score: evaluate_priced(det, seat, NextSwing::Enemy, &AI_EVAL, prices),
        discounted: false,
        answers_discount: false,
        free_steps: 0,
        cleared: false,
        yarded: false,
        granted_cleave: None,
        tributed: false,
    }];
    let mut left_open: Vec<OpenLine> = Vec::new();
    let mut lane_variants: Vec<(GameState, Vec<ActionBody>)> = Vec::new();
    let mut stopped = false;

    let free_depth = AI_SEARCH.discount_answer_depth.max(0) as usize;
    let mut depth = 0;
    while depth < budget.max_depth.saturating_add(free_depth) && !frontier.is_empty() {
        // R5419003: a line whose non-free steps fill `max_depth` stops here and is closed with the open
        // ones; with no free step, every line once `depth` reaches `max_depth`.
        let (full, open): (Vec<OpenLine>, Vec<OpenLine>) = std::mem::take(&mut frontier)
            .into_iter()
            .partition(|line| line.actions.len().saturating_sub(line.free_steps) >= budget.max_depth);
        left_open.extend(full);
        frontier = open;
        if frontier.is_empty() {
            break;
        }
        let mut children: Vec<OpenLine> = Vec::new();
        // #1797: each open child's position with its lanes; how many children each lane-free position
        // (`lane_free_since`, R4132000) has had; its lane variants.
        let mut seen: IndexSet<(String, String)> = IndexSet::new();
        let mut placements: IndexMap<String, usize> = IndexMap::new();
        let mut variants: Vec<(String, GameState, Vec<ActionBody>)> = Vec::new();
        let (width, moves_of): (usize, Expansion) = if depth == 0 {
            (budget.root_branching, root_expansion)
        } else {
            (budget.branching, expansion)
        };
        // R4791000: frontier lines expanded in full before a stop; each filed its End turn.
        let mut finished = 0;

        for line in &frontier {
            if stopped {
                break;
            }
            let moves = moves_of(&line.state, seat, width, prices);
            // R5044000: the root's End turn (last move, `expand`) is simulated and filed first, so a root
            // move that draws every node left still leaves the beam a line.
            let mut end_turn = (depth == 0 && moves.last().is_some_and(|m| matches!(m, ActionBody::EndTurn)))
                .then(|| simulate(&line.state, seat, &ActionBody::EndTurn, counter, prices));
            // R9739000: this line's casts that ended the turn, by index in `complete`, read against its End turn.
            let mut ending_casts: Vec<usize> = Vec::new();
            for action in moves {
                let stepped = match end_turn.take_if(|_| matches!(action, ActionBody::EndTurn)) {
                    Some(stepped) => stepped,
                    None => simulate_walked(&line.actions, &line.state, seat, &action, counter, prices),
                };
                let next = match stepped {
                    None => {
                        stopped = true;
                        break;
                    }
                    Some(Err(_)) => continue,
                    Some(Ok(next)) => next,
                };
                if matches!(action, ActionBody::EndTurn) {
                    drop_idle_casts(&mut complete, &ending_casts, &next, seat);
                } else if idle_cast(&line.state, &next, seat, &action) {
                    continue;
                }

                let status = line_status(&next, seat, root_turn);
                if status == LineStatus::Passed && matches!(action, ActionBody::Play { .. }) {
                    ending_casts.push(complete.len());
                }
                let mut actions = line.actions.clone();
                actions.push(action);
                if status != LineStatus::Open {
                    let score = static_score(&next, seat, root_turn, prices);
                    complete.push(Line {
                        actions,
                        score,
                        status,
                        end: next,
                    });
                    continue;
                }
                // #8928: one build of the position's parts says both its signatures.
                let parts = SignatureParts::since(&AuraTable::with_units(&next), seat, prices);
                if !seen.insert((parts.with_order(), unit_lanes(&next))) {
                    continue;
                }
                // #1797: a later child differing from its position's first only in where its cards stand
                // (R4132000) is a lane variant: the evaluation reads no lane but a lane-priced card's, whose
                // best comes first (R10126001), so it would fill the beam with equal scores. It is closed beside the first so the reply can tell the lanes apart; at most
                // AI_SEARCH.zone_variants of a position.
                let lane_free = parts.lane_free();
                let placed = placements.entry(lane_free.clone()).or_insert(0);
                *placed += 1;
                if *placed > 1 {
                    if *placed <= AI_SEARCH.zone_variants.max(1) as usize {
                        variants.push((lane_free, next, actions));
                    }
                    continue;
                }
                // #1112: a child awaiting the seat's own prompt is ranked where its answers lead (R5224002:
                // its discount read there).
                let answered = own_prompt_answered(&next, seat, counter, prices);
                let score = answered.as_ref().map_or_else(
                    || evaluate_priced(&next, seat, NextSwing::Enemy, &AI_EVAL, prices),
                    |(_, score)| *score,
                );
                let reached = answered.as_ref().map_or(&next, |(state, _)| state);
                // R7321001: a card the step handed below its printed cost ranks the child at its play too.
                // A spent counter leaves it held, as `own_prompt_answered` leaves it unanswered.
                let score = if AI_SEARCH.added_card_play_read {
                    added_play_score(&line.state, reached, seat, NextSwing::Enemy, counter, prices)
                        .flatten()
                        .map_or(score, |played| score.max(played))
                } else {
                    score
                };
                let discounted =
                    line.discounted || discount_played(&line.state, actions.last(), reached, seat);
                let answers_discount = discounted && answers_listed_prompt(&line.state, actions.last(), seat);
                let cleared = line.cleared || clear_played(&line.state, actions.last());
                let yarded = line.yarded || yard_played(&line.state, actions.last());
                let tributed = line.tributed || tribute_paid(actions.last());
                let granted_cleave = cleave_granted(&line.state, actions.last(), reached, seat, prices);
                let mut child = OpenLine {
                    state: next,
                    lane_free,
                    actions,
                    score,
                    discounted,
                    answers_discount,
                    free_steps: line.free_steps,
                    cleared,
                    yarded,
                    granted_cleave,
                    tributed,
                };
                if child.answers_discount && child.free_steps < free_depth {
                    child.free_steps += 1;
                }
                children.push(child);
            }
            // R5044000: a cut before End turn's place files the line End turn already closed.
            if let Some(Some(Ok(next))) = end_turn {
                drop_idle_casts(&mut complete, &ending_casts, &next, seat);
                let mut actions = line.actions.clone();
                actions.push(ActionBody::EndTurn);
                let status = line_status(&next, seat, root_turn);
                if status == LineStatus::Open {
                    let score = own_prompt_score(&next, seat, counter, prices)
                        .unwrap_or_else(|| evaluate_priced(&next, seat, NextSwing::Enemy, &AI_EVAL, prices));
                    children.push(OpenLine {
                        lane_free: lane_free_since(&next, seat, prices),
                        state: next,
                        actions,
                        score,
                        discounted: line.discounted,
                        answers_discount: false,
                        free_steps: line.free_steps,
                        cleared: line.cleared,
                        yarded: line.yarded,
                        granted_cleave: None,
                        tributed: line.tributed,
                    });
                } else {
                    let score = static_score(&next, seat, root_turn, prices);
                    complete.push(Line {
                        actions,
                        score,
                        status,
                        end: next,
                    });
                }
            }
            finished += usize::from(!stopped);
        }
        // R4801000: every root move has been tried; a host's wrap-up is polled from here, so one fired
        // earlier still leaves the beam lines, End turn among them.
        if depth == 0 {
            counter.end_root();
        }

        if stopped {
            // R4791000: a line the beam finished expanding has its End turn filed; only the line the stop cut
            // short and those after it are closed below.
            let open_from = if AI_SEARCH.close_cut_lines { finished } else { 0 };
            left_open.extend(frontier.split_off(open_from));
            left_open.extend(children);
            lane_variants.extend(variants.into_iter().map(|(_, state, actions)| (state, actions)));
            break;
        }
        let mut next_frontier = children;
        next_frontier.sort_by(|a, b| by_score_desc(a.score, b.score));
        let cut = next_frontier.split_off(budget.beam_width.max(1).min(next_frontier.len()));
        // R4595002: a discount the beam cut is played on beside it; R5419001: the children of discount lines
        // that answered a listed card's own prompt first (`answers_discount`).
        let kept_discounts = next_frontier.iter().filter(|line| line.discounted).count();
        let room = (AI_SEARCH.discount_lines.max(0) as usize).saturating_sub(kept_discounts);
        let kept_answers = next_frontier.iter().filter(|line| line.answers_discount).count();
        let mut answer_room = (AI_SEARCH.discount_answer_lines.max(0) as usize).saturating_sub(kept_answers);
        let mut rest: Vec<OpenLine> = Vec::new();
        for line in cut {
            if answer_room > 0 && line.answers_discount {
                answer_room -= 1;
                next_frontier.push(line);
            } else {
                rest.push(line);
            }
        }
        // R5858000: a listed board clear's line is kept past the width, so the attacks it opens are searched.
        let kept_clears = next_frontier.iter().filter(|line| line.cleared).count();
        let clear_room = (AI_SEARCH.clear_lines.max(0) as usize).saturating_sub(kept_clears);
        let (cleared, rest): (Vec<OpenLine>, Vec<OpenLine>) = rest
            .into_iter()
            .partition(|line| line.cleared && !line.discounted);
        next_frontier.extend(cleared.into_iter().take(clear_room));
        // R5868000: and a shipyard's.
        let kept_yards = next_frontier.iter().filter(|line| line.yarded).count();
        let yard_room = (AI_SEARCH.yard_lines.max(0) as usize).saturating_sub(kept_yards);
        let (yarded, rest): (Vec<OpenLine>, Vec<OpenLine>) =
            rest.into_iter().partition(|line| line.yarded && !line.discounted);
        next_frontier.extend(yarded.into_iter().take(yard_room));
        // R6714001: and a line that just gave an own Unit Cleave, its best attack first, then its score.
        let kept_grants = next_frontier
            .iter()
            .filter(|line| line.granted_cleave.is_some())
            .count();
        let grant_room = (AI_SEARCH.cleave_grant_lines.max(0) as usize).saturating_sub(kept_grants);
        let (mut granted, rest): (Vec<OpenLine>, Vec<OpenLine>) = rest
            .into_iter()
            .partition(|line| line.granted_cleave.is_some() && !line.discounted);
        granted.sort_by(|a, b| {
            let attack = |line: &OpenLine| line.granted_cleave.unwrap_or(f64::NEG_INFINITY);
            by_score_desc(attack(a), attack(b)).then_with(|| by_score_desc(a.score, b.score))
        });
        next_frontier.extend(granted.into_iter().take(grant_room));
        // R7318000: and a line that paid a Tribute of `tribute_line_units` Units or more, best first.
        let kept_tributes = next_frontier.iter().filter(|line| line.tributed).count();
        let tribute_room = (AI_SEARCH.tribute_lines.max(0) as usize).saturating_sub(kept_tributes);
        let (tributed, rest): (Vec<OpenLine>, Vec<OpenLine>) = rest
            .into_iter()
            .partition(|line| line.tributed && !line.discounted);
        next_frontier.extend(tributed.into_iter().take(tribute_room));
        next_frontier.extend(rest.into_iter().filter(|line| line.discounted).take(room));
        let kept: IndexSet<&str> = next_frontier.iter().map(|line| line.lane_free.as_str()).collect();
        lane_variants.extend(
            variants
                .into_iter()
                .filter(|(signature, _, _)| kept.contains(signature.as_str()))
                .map(|(_, state, actions)| (state, actions)),
        );
        frontier = next_frontier;
        depth += 1;
    }

    if !stopped {
        left_open.extend(frontier);
    }
    if let Some(memo) = counter.sim_memo() {
        memo.forget_walk();
    }

    // Open lines at maxDepth, or where the counter refused, close where they stand, then the lane variants
    // (#1797; a tie goes to the first lane). R3498000: a wrap-up that refused exploring lets these endTurns
    // through, so cut-short lines can be replied to.
    counter.end_exploring();
    let open_lines = left_open
        .into_iter()
        .map(|line| (line.state, line.actions))
        .chain(lane_variants);
    for (state, actions) in open_lines {
        if actions.is_empty() {
            continue;
        }
        // R4791000: `close_line` scores an open line as the hand eval, in the seat's main phase as a passed
        // line (`closed_score`).
        let end = close_line(&state, seat, root_turn, counter, prices);
        let score = closed_score(&end, seat, root_turn, prices);
        let status = line_status(&end, seat, root_turn);
        complete.push(Line {
            actions,
            score,
            status,
            end,
        });
    }

    complete.sort_by(|a, b| by_score_desc(a.score, b.score));
    complete
}

/// R4447000: how a finalist's replay on another determinization plays on past the first step that world
/// does not offer: at most `steps` greedy steps (`fill_turn`) of `width` candidates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReplayFill {
    pub steps: usize,
    pub width: usize,
}

impl ReplayFill {
    /// No fill: the replay ends its turn at the cut, as before R4447000.
    pub const OFF: ReplayFill = ReplayFill { steps: 0, width: 0 };

    /// `AI_SEARCH.replay_fill_steps` steps of `width` candidates (the decision's `branching`).
    pub fn configured(width: usize) -> ReplayFill {
        ReplayFill {
            steps: AI_SEARCH.replay_fill_steps.max(0) as usize,
            width,
        }
    }

    /// The most nodes one replay's fill may take, `steps × (width + 1)`; 0 when off. R4802000: saturating.
    pub fn ceiling(self) -> usize {
        self.steps.saturating_mul(self.width.saturating_add(1))
    }
}

/// R4447000: a replayed line's score, whether a step its world does not offer cut it, and the state it was
/// scored at (after its closing endTurn, before the reply).
#[derive(Clone, Debug, PartialEq)]
pub struct LineReplay {
    pub score: f64,
    pub cut: bool,
    pub closed: GameState,
}

/// R4791000: the score of a line `close_line` stopped at. One still open in the seat's main phase (End turn
/// refused by the counter) ranks as a passed line: its hand eval less unspent crystals at
/// `AI_EVAL.unspent_mana` (`passed_score`), no Float credit. Any other scores as `static_score`.
fn closed_score(end: &GameState, seat: PlayerId, root_turn: i32, prices: &Prices) -> f64 {
    if AI_SEARCH.close_cut_lines && open_in_main(end, seat, root_turn) {
        let unspent = end.players[seat].mana.current;
        return evaluate_priced(end, seat, NextSwing::Enemy, &AI_EVAL, prices)
            - unspent_price(end) * f64::from(unspent);
    }
    static_score(end, seat, root_turn, prices)
}

pub(crate) fn open_in_main(state: &GameState, seat: PlayerId, root_turn: i32) -> bool {
    line_status(state, seat, root_turn) == LineStatus::Open
        && state.pending.is_none()
        && state.active == seat
        && state.phase == Phase::Main
}

/// R4447000: a cut replay's turn played on greedily: at most `fill.steps` steps, each the best by
/// `static_score` of the first `fill.width` non-endTurn candidates, taken only above standing still. A step
/// leaving the seat's own prompt open is not tried; nodes come from a slice of `fill.ceiling()`, and a step
/// it or the counter cannot finish is not taken.
fn fill_turn(
    mut state: GameState,
    seat: PlayerId,
    root_turn: i32,
    counter: &dyn NodeCounter,
    fill: ReplayFill,
    prices: &Prices,
) -> GameState {
    let slice = create_sub_counter(counter, fill.ceiling());
    for _ in 0..fill.steps {
        if !open_in_main(&state, seat, root_turn) {
            break;
        }
        let mut best_score = static_score(&state, seat, root_turn, prices);
        let mut best: Option<GameState> = None;
        let moves = candidate_actions(&state, seat, prices)
            .into_iter()
            .filter(|action| !matches!(action, ActionBody::EndTurn))
            .take(fill.width);
        for action in moves {
            let next = match simulate(&state, seat, &action, &slice, prices) {
                None => return state,
                Some(Err(_)) => continue,
                Some(Ok(next)) => next,
            };
            if next
                .pending
                .as_ref()
                .is_some_and(|pending| pending.player_id == seat)
            {
                continue;
            }
            if idle_cast(&state, &next, seat, &action) {
                continue;
            }
            let score = static_score(&next, seat, root_turn, prices);
            // Strictly above: a tie keeps standing still or the earlier candidate.
            if score > best_score {
                best_score = score;
                best = Some(next);
            }
        }
        match best {
            Some(next) => state = next,
            None => break,
        }
    }
    state
}

/// Replay `actions` on another determinization (`priced_root_candidate_set`, #1635, R10126001). A line diverging at an
/// own-prompt auto-answers up to `max_auto_answers` (#1636). Closes the turn and scores with `reply_score`
/// (`reply` is `Some(hidden)`) or statically. R4447000: reports whether a step its world does not offer cut
/// the line, and with `fill` on plays that world's turn on (`fill_turn`). R7236000: a step whose surcharge
/// the counter cannot pay (`UNPAID_SURCHARGE`) answers `None`, as a spent counter does, so `decide` leaves
/// that world out for every finalist; any other refusal still ends the line where it stopped, scored.
pub fn replay_line(
    det: &GameState,
    seat: PlayerId,
    actions: &[ActionBody],
    counter: &dyn NodeCounter,
    reply: Option<&IndexSet<String>>,
    prices: &Prices,
    fill: ReplayFill,
) -> Option<LineReplay> {
    let root_turn = det.turn;
    let mut state = det.clone();
    let mut answered: usize = 0;
    let mut at = 0;
    let mut cut = false;

    while let Some(action) = actions.get(at) {
        if line_status(&state, seat, root_turn) != LineStatus::Open {
            break;
        }
        let candidates = if at == 0 {
            priced_root_candidate_set(&state, seat, prices)
        } else {
            priced_candidate_set(&state, seat, prices)
        };
        if !candidates.iter().any(|candidate| candidate == action) {
            // #1636: the line's world did not offer the seat's own prompt: answer it and play on; anything
            // else ends the line.
            let own_prompt = state
                .pending
                .as_ref()
                .is_some_and(|pending| pending.player_id == seat);
            if !own_prompt || answered >= AI_SEARCH.max_auto_answers as usize {
                cut = true;
                break;
            }
            match best_auto_answer(&state, seat, AnswersTried::Drawn, counter, "line", prices)? {
                Err(_) => {
                    cut = true;
                    break;
                }
                Ok(next) => state = next,
            }
            answered += 1;
            if matches!(action, ActionBody::Answer { .. }) {
                at += 1;
            }
            continue;
        }
        match simulate(&state, seat, action, counter, prices) {
            None => return None,
            // R7236000: a step the counter cannot pay the surcharge of leaves this world unscored, as a
            // spent counter does, rather than scoring the line as if it stopped here.
            Some(Err(error)) if error == UNPAID_SURCHARGE => return None,
            Some(Err(_)) => break,
            Some(Ok(next)) => state = next,
        }
        at += 1;
    }

    if cut && fill.steps > 0 {
        state = fill_turn(state, seat, root_turn, counter, fill, prices);
    }

    // A line open in the seat's main phase ends its turn here, so every finalist is scored at one point.
    if open_in_main(&state, seat, root_turn) {
        match simulate(&state, seat, &ActionBody::EndTurn, counter, prices) {
            None => return None,
            Some(Err(_)) => {
                let score = evaluate_priced(&state, seat, NextSwing::Enemy, &AI_EVAL, prices);
                return Some(LineReplay {
                    score,
                    cut,
                    closed: state,
                });
            }
            Some(Ok(next)) => state = next,
        }
    }

    let score = match reply {
        Some(hidden) => reply_score(&state, seat, root_turn, counter, hidden, prices)?,
        None => static_score(&state, seat, root_turn, prices),
    };
    Some(LineReplay {
        score,
        cut,
        closed: state,
    })
}
