//! R6823000 (issue #6823): a card's AI competence, a card statistic (SPEC §9.11) read off its complexity
//! level (R5558000) and the shadow-ban sweep's verdict (R186, R390). Nothing in the AI reads it. R8631000: a
//! watch row pass 2 cleared on every face and tier takes `AI_COMPETENCE.watched_cleared`, not `watched`.

use jackioh_engine::{Complexity, complexity_of};
use serde::Serialize;

use crate::config::AI_COMPETENCE;
use crate::shadow_ban::{SHADOW_BAN, SHADOW_UNBANNED, SHADOW_WATCH};
use crate::sweep::PASS2_CLEARED;

/// R6823000: the shadow-ban sweep's verdict on a card, worst last.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SweepStanding {
    /// No table lists it.
    Clear,
    /// `SHADOW_WATCH`.
    Watched,
    /// `SHADOW_UNBANNED`.
    Lifted,
    /// `SHADOW_BAN`.
    Banned,
}

/// R6823000: a card's AI competence and what it was read off.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AiCompetence {
    /// Out of `AI_COMPETENCE.full` (100).
    pub percent: u8,
    pub level: Complexity,
    /// Points the level took.
    pub level_penalty: u8,
    pub sweep: SweepStanding,
    /// Points the verdict took (R8631000: a watch pass 2 cleared everywhere takes the cleared points).
    pub sweep_penalty: u8,
}

fn listed(table: &[(&str, &str)], def_id: &str) -> bool {
    table.binary_search_by(|(id, _)| (*id).cmp(def_id)).is_ok()
}

/// R6823000: the sweep's verdict on `def_id`, the worst of the three tables.
pub fn sweep_standing(def_id: &str) -> SweepStanding {
    if listed(SHADOW_BAN, def_id) {
        SweepStanding::Banned
    } else if SHADOW_UNBANNED.binary_search(&def_id).is_ok() {
        SweepStanding::Lifted
    } else if listed(SHADOW_WATCH, def_id) {
        SweepStanding::Watched
    } else {
        SweepStanding::Clear
    }
}

/// R6823000: the points a level takes.
pub fn level_penalty(level: Complexity) -> u8 {
    match level {
        Complexity::Simple => 0,
        Complexity::Standard => AI_COMPETENCE.standard,
        Complexity::Involved => AI_COMPETENCE.involved,
        Complexity::Complicated => AI_COMPETENCE.complicated,
        Complexity::Busted => AI_COMPETENCE.busted,
    }
}

/// R8631000: whether a `SHADOW_WATCH` reason is an `at risk:` row whose every face and tier clause pass 2
/// cleared. `sweep_verdict` joins the clauses with `"; "`, and inside a clause pass 1's numbers and pass 2's
/// with `"; "` too, so a segment starting `pass ` goes on the clause before it; a clause cleared has a
/// segment starting `PASS2_CLEARED`. A clause with pass 1's numbers alone (a row written before #6771) or
/// with pass 2's at risk is not cleared, and neither is a row flagged by name (`timeout: …`).
pub fn pass_2_cleared_everywhere(reason: &str) -> bool {
    let Some(clauses) = reason.strip_prefix("at risk: ") else {
        return false;
    };
    let mut seen = false;
    let mut cleared = Vec::new();
    for segment in clauses.split("; ") {
        if segment.starts_with("pass ") {
            if segment.starts_with(PASS2_CLEARED)
                && let Some(last) = cleared.last_mut()
            {
                *last = true;
            }
        } else {
            seen = true;
            cleared.push(false);
        }
    }
    seen && cleared.iter().all(|clause| *clause)
}

/// R6823000: the points a verdict takes; `Watched` is the full watch points (R8631000's cleared ones are
/// `card_sweep_penalty`'s).
pub fn sweep_penalty(verdict: SweepStanding) -> u8 {
    match verdict {
        SweepStanding::Clear => 0,
        SweepStanding::Watched => AI_COMPETENCE.watched,
        SweepStanding::Lifted => AI_COMPETENCE.lifted,
        SweepStanding::Banned => AI_COMPETENCE.banned,
    }
}

/// R8631000: the points `def_id`'s verdict takes: `sweep_penalty`'s, but a watched card whose
/// `SHADOW_WATCH` row pass 2 cleared everywhere (`pass_2_cleared_everywhere`) takes `watched_cleared`.
pub fn card_sweep_penalty(def_id: &str, verdict: SweepStanding) -> u8 {
    let cleared = verdict == SweepStanding::Watched
        && SHADOW_WATCH
            .binary_search_by(|(id, _)| (*id).cmp(def_id))
            .is_ok_and(|at| pass_2_cleared_everywhere(SHADOW_WATCH[at].1));
    if cleared {
        AI_COMPETENCE.watched_cleared
    } else {
        sweep_penalty(verdict)
    }
}

/// R6823000: `def_id`'s AI competence; `None` with no complexity level (a fused or crafted id).
pub fn ai_competence(def_id: &str) -> Option<AiCompetence> {
    let level = complexity_of(def_id)?;
    let sweep = sweep_standing(def_id);
    let level_penalty = level_penalty(level);
    let sweep_penalty = card_sweep_penalty(def_id, sweep);
    Some(AiCompetence {
        percent: AI_COMPETENCE.full - level_penalty - sweep_penalty,
        level,
        level_penalty,
        sweep,
        sweep_penalty,
    })
}
