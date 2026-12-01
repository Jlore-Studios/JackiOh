//! R3925000: measures `RESOLUTION_EVENT_CAP`: the most events one interaction emitted (turn, kind) as
//! `loop_cap.rs` closes it, and how many hit the cap (not marked). Printed under `JACKIOH_LOOP_PEAK`; atomics
//! the rules never read.

use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

use crate::wire::ActionType;

/// Packed `events << 24 | turn << 8 | kind`, so `fetch_max` keeps the most events.
static PEAK: AtomicU64 = AtomicU64::new(0);

/// Interactions that hit the cap.
static CAPPED: AtomicUsize = AtomicUsize::new(0);

/// The peak and where.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LoopPeak {
    pub events: usize,
    pub turn: i32,
    /// `None`: setup or a Glitch reset.
    pub kind: Option<ActionType>,
    /// Interactions that hit the cap.
    pub capped: usize,
}

/// Notes a closing interaction.
pub fn note(events: usize, turn: i32, kind: Option<ActionType>, capped: bool) {
    if capped {
        CAPPED.fetch_add(1, Ordering::Relaxed);
        return;
    }
    let code = kind
        .and_then(|kind| ActionType::ALL.iter().position(|each| *each == kind))
        .map_or(0, |at| at as u64 + 1);
    let turn = u64::from(turn.clamp(0, 0xFFFF) as u16);
    let packed = ((events as u64) << 24) | (turn << 8) | code;
    PEAK.fetch_max(packed, Ordering::Relaxed);
}

/// The mark so far.
pub fn peak() -> LoopPeak {
    let packed = PEAK.load(Ordering::Relaxed);
    let code = (packed & 0xFF) as usize;
    LoopPeak {
        events: (packed >> 24) as usize,
        turn: ((packed >> 8) & 0xFFFF) as i32,
        kind: code
            .checked_sub(1)
            .and_then(|at| ActionType::ALL.get(at).copied()),
        capped: CAPPED.load(Ordering::Relaxed),
    }
}
