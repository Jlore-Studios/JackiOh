//! Brittle X's count on a card instance (docs/classic-sets.md B3.3, R385, R441, R638): readers and sink-free
//! writes. Kept in every zone (R78), ticking only on the field, never copied (R57). Imports nothing heavier
//! than the catalog, so `zones.rs` and `layers.rs` avoid the destroy machinery.

use crate::faces::{card_type_of, running_face};
use crate::state::{BrittleCounter, CardInstance, GameState, find_instance, find_instance_mut};
use crate::tuning::{numbered_sum, tuned_count};
use crate::wire::{CardType, KeywordKind, Row, Zone, ZoneName};

/// B3.3 rule 1: the Brittle a card's running face prints, as tuned (B3.4). None on a Vanilla (§6.3).
pub fn printed_brittle_of(state: &GameState, card: &CardInstance) -> Option<i32> {
    if card.vanilla {
        return None;
    }
    let printed = numbered_sum(&running_face(state, card).keywords, KeywordKind::Brittle)?;
    // As `tuning::tuned_keywords` tunes it, so the layers and the count agree.
    Some(tuned_count(card, KeywordKind::Brittle.as_str(), printed))
}

/// B3.3 rule 5: the count in force. A printed one is off under a Vanilla; a given one stays (§10.4).
pub fn active_brittle_count(card: &CardInstance) -> Option<i32> {
    let brittle = card.brittle?;
    if brittle.printed == Some(true) && card.vanilla {
        return None;
    }
    Some(brittle.count)
}

/// B3.3 rule 1, R638: a printed Brittle starts on field arrival, unless the card has a count.
/// `from_off_field` restarts its cycle, so its first tick waits a round. R687: none for a face-down Trap
/// until it reveals.
pub fn start_brittle_on_field(state: &GameState, card: &mut CardInstance, from_off_field: bool) {
    if let Some(brittle) = card.brittle {
        if from_off_field {
            card.brittle = Some(BrittleCounter {
                since: state.turn,
                ..brittle
            });
        }
        return;
    }
    if let Zone::Field {
        row: Row::Backrow, ..
    } = card.zone
    {
        let kind = card_type_of(state, card);
        if (kind == CardType::Trap || kind == CardType::FieldTrap)
            && card.face_up != Some(true)
            && card.revealed != Some(true)
        {
            return;
        }
    }
    let Some(printed) = printed_brittle_of(state, card) else {
        return;
    };
    if printed <= 0 {
        return;
    }
    card.brittle = Some(BrittleCounter {
        count: printed,
        since: state.turn,
        printed: Some(true),
    });
}

/// R4817000: a face swapped in place (§5.2) re-reads its new face's Brittle, once `radiant` is written. A
/// printed or Vanilla-off count (R78) goes when the new face prints none; on the field a countless card
/// starts the new face's (R687 excepted). A kept count keeps its number and cycle (B3.3 rule 5).
pub(crate) fn refit_brittle_to_face(state: &mut GameState, id: &str) {
    let Some(mut card) = find_instance(state, id).cloned() else {
        return;
    };
    let face_prints = numbered_sum(&running_face(state, &card).keywords, KeywordKind::Brittle).is_some();
    if card.brittle.is_some_and(|brittle| brittle.printed == Some(true)) && !face_prints {
        card.brittle = None;
    } else if card.zone.z() == ZoneName::Field {
        start_brittle_on_field(state, &mut card, false);
    }
    if let Some(live) = find_instance_mut(state, id) {
        live.brittle = card.brittle;
    }
}

/// B3.3 rule 4: "Give Brittle N" sets a given count to N, starting now.
pub fn give_brittle_count(state: &GameState, card: &mut CardInstance, count: i32) {
    card.brittle = Some(BrittleCounter {
        count: count.max(0),
        since: state.turn,
        printed: None,
    });
}

/// B3.3 rule 4: "gain +N Brittle" adds N to the count in force, else starts a given one at printed + N
/// (R441).
pub fn gain_brittle_count(state: &GameState, card: &mut CardInstance, amount: i32) {
    let add = amount;
    if let (Some(active), Some(brittle)) = (active_brittle_count(card), card.brittle) {
        card.brittle = Some(BrittleCounter {
            count: (active + add).max(0),
            ..brittle
        });
        return;
    }
    let printed = printed_brittle_of(state, card).unwrap_or(0);
    card.brittle = Some(BrittleCounter {
        count: (printed + add).max(0),
        since: state.turn,
        printed: None,
    });
}

/// R441: a crumbled card's count is spent, so it does not return crumbling at 0 (R78).
pub fn drop_spent_brittle(card: &mut CardInstance) {
    if card.brittle.is_some_and(|brittle| brittle.count <= 0) {
        card.brittle = None;
    }
}
