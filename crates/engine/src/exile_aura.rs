//! R5865311 (VG #80.6 Fusatron-3000): "Aura: All permanents that cost (N) or less are exiled", checked at every
//! state check (§4.5) while its card acts on the field.

use crate::script::EngineSink;
use crate::state::{CardInstance, GameState, find_instance};
use crate::wire::{PLAYER_IDS, Row};

/// The declared number a tune moves (B3.4 rule 5).
pub const EXILE_COST_PARAM: &str = "exileCost";

/// R5865311: each acting exile aura: its card's id and its N.
fn exile_auras(state: &GameState) -> Vec<(String, i32)> {
    let mut auras: Vec<(String, i32)> = Vec::new();
    for player in PLAYER_IDS {
        for card in crate::damage::acting_texts_of(state, player) {
            for text in crate::scripts::texts_of(state, &card) {
                if let Some(printed) = text.flags.exiles_costing_at_most {
                    let n = crate::params::declared_or(state, &card, EXILE_COST_PARAM, printed);
                    auras.push((card.id.clone(), n));
                }
            }
        }
    }
    auras
}

/// R5865311: a face-up permanent on either side, not Dormant, whose cost now (`mana::cost_now`, R396) is at
/// most the N of an aura other than its own.
fn exiled_by(state: &GameState, card: &CardInstance, auras: &[(String, i32)]) -> bool {
    if crate::preview::is_face_down(state, card) || crate::slumber::is_slumbering(card) {
        return false;
    }
    let cost = crate::mana::cost_now(state, card);
    auras.iter().any(|(source, n)| *source != card.id && cost <= *n)
}

/// R5865311: exile, by §6.3 Exile's move (no Death, R1124), every permanent an aura reaches; true if any went.
pub fn exile_cheap_permanents(sink: &mut EngineSink<'_>) -> bool {
    let auras = exile_auras(sink.state);
    if auras.is_empty() {
        return false;
    }
    // The active player's first, lane by lane, units before the backrow.
    let mut reached: Vec<CardInstance> = Vec::new();
    for player in [sink.state.active, crate::wire::opponent_of(sink.state.active)] {
        for row in [Row::Units, Row::Backrow] {
            for slot in crate::zones::slots_of(player, row) {
                if let Some(card) = crate::zones::card_at(sink.state, slot)
                    && exiled_by(sink.state, card, &auras)
                {
                    reached.push(card.clone());
                }
            }
        }
    }
    let mut any = false;
    for card in reached {
        let Some(live) = find_instance(sink.state, &card.id).cloned() else {
            continue;
        };
        crate::zones::exile_to_pile(sink, live);
        // A card that stayed is not counted, so the check cannot loop on it.
        any |= find_instance(sink.state, &card.id)
            .is_none_or(|left| left.zone.z() != crate::wire::ZoneName::Field);
    }
    any
}
