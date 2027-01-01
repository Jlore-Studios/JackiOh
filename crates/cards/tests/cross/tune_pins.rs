//! The §6.3 Nerf/Buff row's literals, pinned (R386, R3888000): every `TUNE_*` scalar and
//! keyword table in `jackioh_engine::config` restated here, in declared order, so a tuning change
//! that edits one literal without the row fails. Compared directly, never through the tune helpers,
//! which read the same constants symbolically (R386, R65, R10343000, R1220, R2436000, R2657005,
//! R2727000, R2727001, R5236005, R5236011, R5236021, R10308002, R10343020, R1748000, R1748001,
//! R1748002). Exact-content equality is also the negative check: Two-Man-L/R, Wide, Cloaked,
//! Can't attack and Can't Defend appear in no add-list they do not belong in.
//!
//! Scope is the `TUNE_` prefix. Neighbours stay out: `PARAM_DEFAULT_STEP` is pinned through
//! `tune_audit.rs`'s departures check, `UNLUCKY_TUNED_FLOOR`, `VOLATILITY_*`, `DURABILITY_*` and
//! `CRIT_*` belong to other subsystems' rows, and `MARKETPLACE_TUNE_MAX` is marketplace pricing.

use jackioh_engine::KeywordKind;
use jackioh_engine::config::{
    TUNE_ACTS_AT_PLAY, TUNE_ACTS_FROM_GRAVEYARD, TUNE_ACTS_IN_HAND, TUNE_ACTS_ON_ENTRY_TURN,
    TUNE_ATTACK_FLOOR, TUNE_BUFF_ANY_KEYWORDS, TUNE_BUFF_HAND_KEYWORDS, TUNE_BUFF_HAND_REMOVES,
    TUNE_BUFF_REMOVES, TUNE_COST_CAP, TUNE_COST_FLOOR, TUNE_COST_STEP, TUNE_DAMAGE_KEYWORDS,
    TUNE_FIELD_SPELL_KEYWORDS, TUNE_HARMFUL_KEYWORDS, TUNE_HEALTH_FLOOR, TUNE_MIN_AMOUNT,
    TUNE_MULTIPLIER_NONE, TUNE_NERF_HAND_KEYWORDS, TUNE_NERF_UNIT_KEYWORDS, TUNE_PERCENT_MAX,
    TUNE_PERCENT_STEP_MOST, TUNE_PLAGUE_STEP, TUNE_SET_COST_FLOOR, TUNE_STAT_TOTAL, TUNE_X_STEP,
};

/// R386, R65, R10343000 (§6.3 Nerf row): cost, stat-split and X scalars.
#[test]
fn r386_tune_cost_stat_and_x_scalars_are_the_spec_row_s_literals() {
    assert_eq!(TUNE_COST_STEP, 1, "a Nerf +1, a Buff -1");
    assert_eq!(TUNE_COST_CAP, 5, "a Nerf never above (5)");
    assert_eq!(TUNE_COST_FLOOR, 0, "a Buff never below (0)");
    assert_eq!(TUNE_STAT_TOTAL, 4, "roll k in 0-4, -k attack and -(4-k) health");
    assert_eq!(TUNE_ATTACK_FLOOR, 0, "attack floors at 0");
    assert_eq!(TUNE_HEALTH_FLOOR, 1, "current health never falls below 1");
    assert_eq!(TUNE_X_STEP, 1, "one X gets 1 worse or better");
}

/// R3888000 (§6.3 Nerf row and the live table): keyword tables, in declared order (R1220, R2436000,
/// R2657005, R2727000, R2727001, R5236005, R5236011, R5236021, R10308002, R10343020, R1748000,
/// R1748001, R1748002).
#[test]
fn r3888000_tune_keyword_tables_are_the_spec_row_s_lists_in_order() {
    assert_eq!(
        TUNE_HARMFUL_KEYWORDS,
        &[
            KeywordKind::CantAttack,
            KeywordKind::Brittle,
            KeywordKind::Untributable,
            KeywordKind::CantDefend,
            KeywordKind::Crater,
            KeywordKind::Durability,
            KeywordKind::Fragile,
            KeywordKind::Unlucky,
            KeywordKind::Wide,
            KeywordKind::TwoManL,
            KeywordKind::TwoManR,
        ]
    );
    assert_eq!(TUNE_BUFF_REMOVES, &[KeywordKind::CantAttack, KeywordKind::CantDefend, KeywordKind::Fragile]);
    assert_eq!(TUNE_NERF_UNIT_KEYWORDS, &[KeywordKind::Fragile]);
    assert_eq!(TUNE_BUFF_ANY_KEYWORDS, &[KeywordKind::Flashback]);
    assert_eq!(TUNE_NERF_HAND_KEYWORDS, &[KeywordKind::Crater]);
    assert_eq!(TUNE_BUFF_HAND_KEYWORDS, &[KeywordKind::Cloaked]);
    assert_eq!(TUNE_BUFF_HAND_REMOVES, &[KeywordKind::Crater]);
    assert_eq!(
        TUNE_ACTS_IN_HAND,
        &[KeywordKind::Cloaked, KeywordKind::Tradable, KeywordKind::Disenchant, KeywordKind::Temporary,]
    );
    assert_eq!(
        TUNE_ACTS_AT_PLAY,
        &[
            KeywordKind::Crater,
            KeywordKind::Equip,
            KeywordKind::Stack,
            KeywordKind::Giga,
            KeywordKind::Woozy,
            KeywordKind::Flexible,
            KeywordKind::TwoManL,
            KeywordKind::TwoManR,
        ]
    );
    assert_eq!(TUNE_ACTS_ON_ENTRY_TURN, &[KeywordKind::Rush, KeywordKind::Charge]);
    assert_eq!(TUNE_ACTS_FROM_GRAVEYARD, &[KeywordKind::Flashback]);
    assert_eq!(TUNE_FIELD_SPELL_KEYWORDS, &[KeywordKind::Indestructible, KeywordKind::Immutable]);
    assert_eq!(TUNE_DAMAGE_KEYWORDS, &[KeywordKind::Pierce, KeywordKind::Lifesteal]);
}

/// R386, R3888000 (§6.3 Nerf row): number floors and caps, the Plague step and the R1160
/// no-multiplier (R5236021, R1748002, R8854000).
#[test]
fn r386_r3888000_number_floor_and_multiplier_scalars_are_the_spec_row_s_literals() {
    assert_eq!(TUNE_MIN_AMOUNT, 1, "an amount never drops below 1");
    assert_eq!(TUNE_SET_COST_FLOOR, 0, "a set cost's floor");
    assert_eq!(TUNE_PERCENT_MAX, 100, "a percentage's cap");
    assert_eq!(TUNE_PERCENT_STEP_MOST, 10, "the most one step moves a percentage");
    assert_eq!(TUNE_PLAGUE_STEP, 1, "a Buff places one, a Nerf removes one");
    assert_eq!(TUNE_MULTIPLIER_NONE, 1, "no multiplier, each row moves once");
}
