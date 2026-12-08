//! Where a Buff or Nerf is live (§6.3, R3888000), for every menu row (`tune.rs`,
//! `params::steppable_params_in`): only where it can still matter, in the card's zone or one it reaches
//! normally (deck to hand, field to graveyard unless a token; not bounce, resurrect or "Trigger a Cry",
//! R1748000).
//!
//! ```text
//!   | TuneActs      | Deck | Hand | Played | Field | FaceDown | Dormant | Graveyard | Exile
//!   | Price         |  ✓   |  ✓   |   –    |   –   |    –     |    –    |     –     |   –
//!   | InHand        |  ✓   |  ✓   |   –    |   –   |    –     |    –    |     –     |   –
//!   | HandOrDeck    |  ✓   |  ✓   |   –    |   –   |    –     |    –    |     –     |   –
//!   | OnDraw        |  ✓   |  –   |   ✓¹   |   –   |    –     |    –    |     –     |   –
//!   | AtResolve     |  ✓   |  ✓   |   ✓    |   –   |    –     |    –    |    ✓²     |   –
//!   | AtPlay        |  ✓   |  ✓   |   ✓    |   –   |    ✓     |    –    |    ✓²     |   –
//!   | EntryTurn     |  ✓   |  ✓   |   ✓    |  ✓³   |    ✓     |    ✓    |    ✓²     |   –
//!   | OnAwaken      |  ✓⁴  |  ✓⁴  |   ✓⁴   |   –   |    ✓⁴    |    ✓    |    ✓²⁴    |   –
//!   | OnEvolve      |  ✓⁵  |  ✓⁵  |   ✓⁵   |  ✓⁵   |    ✓⁵    |    ✓⁵   |    ✓⁵     |   –
//!   | Lasting       |  ✓   |  ✓   |   ✓    |   ✓   |    ✓     |    ✓    |    ✓²     |   –
//!   | FromGraveyard |  ✓⁶  |  ✓⁶  |   ✓⁶   |  ✓⁶   |    ✓⁶    |    ✓⁶   |    ✓      |   –
//!   | Plague        |  –   |  –   |   –    |   ✓   |    –     |    ✓    |     –     |   –
//! ```
//!
//! 1. While its draw casts it (`cast_on_draw_now::is_cast_on_draw`).
//! 2. While a play may take it from there (`graveyard_play::playable_from_graveyard`).
//! 3. While summoning sick (`combat::is_sick`) or holding a Reborn that returns it sick (R83).
//! 4. While never awoken (`awakened`, R3039000).
//! 5. While not evolved (`evolved`, R3536000); Evolve reaches graveyards (`evolution::evolve_now`).
//! 6. Never a unit token (`zones::is_unit_token`), which no graveyard keeps (R11).
//!
//! Rows add their own conditions (types, bounds, R65, Vanilla, Immutable). Pure reads.

use crate::config::{
    TUNE_ACTS_AT_PLAY, TUNE_ACTS_FROM_GRAVEYARD, TUNE_ACTS_IN_HAND, TUNE_ACTS_ON_ENTRY_TURN,
};
use crate::numbers::NumberedKey;
use crate::state::{CardInstance, GameState};
use crate::wire::{CardType, KeywordKind, Param, ParamRead, ZoneName};

/// R3888000: the table's columns, where the card is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TuneZone {
    Deck,
    Hand,
    /// Played or cast (§10.5 step 3, where hidden Nerfs land, R1845001), or resolving.
    Played,
    /// Face-up, not Dormant.
    Field,
    /// Face-down: a set Trap or Cloaked card (R783004).
    FaceDown,
    /// Dormant (§6.1, R1839000).
    Dormant,
    Graveyard,
    Exile,
}

/// R3888000: the table's rows, when a change acts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TuneActs {
    /// Cost and Tribute, paid at play.
    Price,
    /// Hand-only keywords (`TUNE_ACTS_IN_HAND`).
    InHand,
    /// Hand-or-deck numbers (`read: "handOrDeck"`).
    HandOrDeck,
    /// Numbers only a Unit's or Field Spell's "Cast on draw:" reads (`read: "castOnDraw"`).
    OnDraw,
    /// An X-cost card's X.
    AtResolve,
    /// Play or entry keywords (`TUNE_ACTS_AT_PLAY`), Echo, and numbers only a Cry, Combo or Spell's Cast on
    /// draw reads.
    AtPlay,
    /// Rush and Charge (`TUNE_ACTS_ON_ENTRY_TURN`).
    EntryTurn,
    /// Numbers only "When awoken:" reads (`read: "awaken"`).
    OnAwaken,
    /// Numbers only Evolve reads (`read: "evolve"`).
    OnEvolve,
    /// Stats, other keywords, numbered keywords and lasting-text numbers.
    Lasting,
    /// Flashback (`TUNE_ACTS_FROM_GRAVEYARD`) and graveyard-only numbers (`read: "graveyard"`).
    FromGraveyard,
    /// The Plague row (R1748002): a field card's own counters.
    Plague,
}

/// R3888000: the card's column; `None` once it ceased.
pub fn tune_zone_of(state: &GameState, card: &CardInstance) -> Option<TuneZone> {
    Some(match card.zone.z() {
        ZoneName::Library => TuneZone::Deck,
        ZoneName::Hand => TuneZone::Hand,
        ZoneName::Resolving => TuneZone::Played,
        ZoneName::Field if crate::slumber::is_slumbering(card) => TuneZone::Dormant,
        ZoneName::Field if crate::preview::is_face_down(state, card) => TuneZone::FaceDown,
        ZoneName::Field => TuneZone::Field,
        ZoneName::Graveyard => TuneZone::Graveyard,
        ZoneName::Exile => TuneZone::Exile,
        // R6063208: no Buff or Nerf reaches an artifact.
        ZoneName::Gone | ZoneName::Artifacts => return None,
    })
}

/// R3888000: when a toggled keyword acts.
pub fn keyword_acts(kind: KeywordKind) -> TuneActs {
    if TUNE_ACTS_IN_HAND.contains(&kind) {
        TuneActs::InHand
    } else if TUNE_ACTS_AT_PLAY.contains(&kind) {
        TuneActs::AtPlay
    } else if TUNE_ACTS_ON_ENTRY_TURN.contains(&kind) {
        TuneActs::EntryTurn
    } else if TUNE_ACTS_FROM_GRAVEYARD.contains(&kind) {
        TuneActs::FromGraveyard
    } else {
        TuneActs::Lasting
    }
}

/// R3888000: when a numbered keyword acts: Tribute with the price (R2261000), Echo on repeat, the rest last.
pub fn numbered_acts(key: NumberedKey) -> TuneActs {
    match key {
        NumberedKey::Tribute => TuneActs::Price,
        NumberedKey::Echo => TuneActs::AtPlay,
        _ => TuneActs::Lasting,
    }
}

/// R3888000, R3888001: by the shown face's `read` mark; a Spell's "Cast on draw:" at play, a Unit's as its
/// draw casts it.
pub fn param_acts(state: &GameState, card: &CardInstance, param: &Param) -> TuneActs {
    match param.read_on_face(card.radiant) {
        None => TuneActs::Lasting,
        Some(ParamRead::Cry | ParamRead::Combo) => TuneActs::AtPlay,
        Some(ParamRead::CastOnDraw) => {
            if crate::alt_play::priced_type_of(state, card) == CardType::Spell {
                TuneActs::AtPlay
            } else {
                TuneActs::OnDraw
            }
        }
        Some(ParamRead::Awaken) => TuneActs::OnAwaken,
        Some(ParamRead::Evolve) => TuneActs::OnEvolve,
        Some(ParamRead::HandOrDeck) => TuneActs::HandOrDeck,
        Some(ParamRead::Graveyard) => TuneActs::FromGraveyard,
    }
}

/// R3888000: whether `acts` is live on `card` in `zone`: the cell and its footnotes.
pub fn is_live(state: &GameState, card: &CardInstance, zone: TuneZone, acts: TuneActs) -> bool {
    use TuneZone::{Deck, Dormant, Exile, FaceDown, Field, Graveyard, Hand, Played};
    let from_graveyard = || crate::graveyard_play::playable_from_graveyard(state, card);
    match acts {
        TuneActs::Price | TuneActs::InHand | TuneActs::HandOrDeck => matches!(zone, Deck | Hand),
        TuneActs::OnDraw => match zone {
            Deck => true,
            Played => crate::cast_on_draw_now::is_cast_on_draw(state, card),
            _ => false,
        },
        TuneActs::AtResolve => match zone {
            Deck | Hand | Played => true,
            Graveyard => from_graveyard(),
            Field | FaceDown | Dormant | Exile => false,
        },
        TuneActs::AtPlay => match zone {
            Deck | Hand | Played | FaceDown => true,
            Graveyard => from_graveyard(),
            Field | Dormant | Exile => false,
        },
        TuneActs::EntryTurn => match zone {
            Deck | Hand | Played | FaceDown | Dormant => true,
            Field => {
                crate::combat::is_sick(state, card)
                    || crate::layers::unit_has(state, card, KeywordKind::Reborn)
            }
            Graveyard => from_graveyard(),
            Exile => false,
        },
        TuneActs::OnAwaken => {
            card.awakened != Some(true)
                && match zone {
                    Deck | Hand | Played | FaceDown | Dormant => true,
                    Graveyard => from_graveyard(),
                    Field | Exile => false,
                }
        }
        TuneActs::OnEvolve => card.evolved != Some(true) && zone != Exile,
        TuneActs::Lasting => match zone {
            Graveyard => from_graveyard(),
            Exile => false,
            _ => true,
        },
        TuneActs::FromGraveyard => zone != Exile && !crate::zones::is_unit_token(state, card),
        TuneActs::Plague => matches!(zone, Field | Dormant),
    }
}
