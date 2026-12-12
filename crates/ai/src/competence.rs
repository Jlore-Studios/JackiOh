//! R6823000 (issue #6823): a card's AI competence, how well the practice and ladder AI can be expected to
//! use it, as a percentage. A card statistic (SPEC §9.11), not a decision: nothing in the AI reads it.
//!
//! It is read off two things the repository already measures. The card's complexity level (R5558000, from
//! R1846000's code lines) is how much script the AI's search has to see through: a plain unit, which the
//! evaluation reads off its stats and keywords alone, is Simple. The shadow-ban sweep's verdict (R186, R390)
//! is what the AI was seen to do with it: at risk and cleared (`SHADOW_WATCH`), banned and lifted by a person
//! (`SHADOW_UNBANNED`), or banned (`SHADOW_BAN`). Each costs the points `AI_COMPETENCE` names, the worst
//! verdict alone. A definition with no level (a fused or crafted one) has no figure.

use jackioh_engine::{Complexity, complexity_of};
use serde::Serialize;

use crate::config::AI_COMPETENCE;
use crate::shadow_ban::{SHADOW_BAN, SHADOW_UNBANNED, SHADOW_WATCH};

/// R6823000: the shadow-ban sweep's verdict on a card, worst last.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SweepStanding {
    /// No table lists it: the sweep cleared it, or never dealt it (a token).
    Clear,
    /// `SHADOW_WATCH`: the latest sweep to deal it found it at risk and did not ban it.
    Watched,
    /// `SHADOW_UNBANNED`: a sweep banned it and a person lifted the ban.
    Lifted,
    /// `SHADOW_BAN`: the AI never deals it to itself.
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
    /// Points the verdict took.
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

/// R6823000: the points a verdict takes.
pub fn sweep_penalty(verdict: SweepStanding) -> u8 {
    match verdict {
        SweepStanding::Clear => 0,
        SweepStanding::Watched => AI_COMPETENCE.watched,
        SweepStanding::Lifted => AI_COMPETENCE.lifted,
        SweepStanding::Banned => AI_COMPETENCE.banned,
    }
}

/// R6823000: `def_id`'s AI competence, or `None` for a definition with no complexity level (a fused or
/// crafted one, or an id the catalog does not list). Needs the catalog registered
/// (`jackioh_cards::register_all`).
pub fn ai_competence(def_id: &str) -> Option<AiCompetence> {
    let level = complexity_of(def_id)?;
    let sweep = sweep_standing(def_id);
    let level_penalty = level_penalty(level);
    let sweep_penalty = sweep_penalty(sweep);
    Some(AiCompetence {
        percent: AI_COMPETENCE.full - level_penalty - sweep_penalty,
        level,
        level_penalty,
        sweep,
        sweep_penalty,
    })
}
