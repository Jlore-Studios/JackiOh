//! A card changing owner (docs/classic-sets.md B5 E2, E16): beside R73's library swap, the second exception
//! to "a card goes to its owner's piles" (§3.2). A card taken off the stack, a hand or a deck becomes the
//! thief's, with their hand, piles, cap and burns (§2.4), via `change_owner` from `take_into_hand` (E2's
//! countered Spell, E16, Classic+ #12.3, a field Unit, R1185003, M+ #24 Bob) or `draw_from_library_of`
//! (Classic #58, §2.4).
//!
//! Hidden information (R466): `stolen` names the card only to who could read it before and after
//! (`view_for::redact_event`); a deck steal turns the rest of the library unknown to its owner, or their list
//! (R310) would tell (R312's `hide_from_owner`).

use serde::{Deserialize, Serialize};

use crate::draw::DrawOutcome;
use crate::own_library::hide_from_owner;
use crate::preview::is_face_down;
use crate::script::EngineSink;
use crate::state::{CardInstance, GameState, find_instance_mut};
use crate::wire::{GameEvent, PLAYER_IDS, PlayerId, Zone, ZoneName};
use crate::zones::live_or;

/// Every zone name but "gone".
type StolenFrom = ZoneName;

fn stolen_from(instance: &CardInstance) -> Option<StolenFrom> {
    let zone = instance.zone.z();
    if zone == ZoneName::Gone { None } else { Some(zone) }
}

/// E2, E16: `card` becomes `thief`'s, with `stolen`; the caller moves it. R311's record goes; R466: a library
/// steal hides the rest. False if gone, or if it is a starting card's copy in a regenerating library, which
/// no other player takes (R6063006).
pub fn change_owner(sink: &mut EngineSink<'_>, card: &CardInstance, thief: PlayerId) -> bool {
    let card = live_or(sink.state, card);
    let Some(zone) = stolen_from(&card) else {
        return false;
    };
    if card.owner != thief && crate::regenerating::is_regenerating_copy(sink.state, &card.id) {
        return false;
    }
    // R466: judged before anything changes.
    let readable_from = readers_where_it_lies(sink.state, &card);
    let from = card.owner;
    let kept = crate::recursion_log::kept(sink.state);
    if let Some(taken) = find_instance_mut(sink.state, &card.id) {
        crate::origin::note_origin(kept, taken);
        taken.owner = thief;
        taken.controller = thief;
        hide_from_owner(taken);
    }
    if zone == ZoneName::Library && from != thief {
        for left in sink.state.players[from].library.iter_mut() {
            hide_from_owner(left);
        }
    }
    sink.events.push(GameEvent::Stolen {
        instance_id: card.id.clone(),
        def_id: card.def_id.clone(),
        from,
        to: thief,
        zone,
        readable_from: Some(readable_from),
    });
    // R1854002: a steal for the thief's quests.
    if from != thief {
        crate::subsystems::quests::note_steal(sink, thief);
    }
    true
}

/// R466: readers where a card lies (§9.1, §10.8): a hand its holder, a library nobody, face-down backrow its
/// controller (R33), public places everyone (R98).
pub(crate) fn readers_where_it_lies(state: &GameState, card: &CardInstance) -> Vec<PlayerId> {
    match card.zone {
        Zone::Hand { player } => vec![player],
        Zone::Library { .. } => Vec::new(),
        Zone::Field { .. } if is_face_down(state, card) => vec![card.controller],
        _ => PLAYER_IDS.to_vec(),
    }
}

/// Hand, its new owner's graveyard from a full hand (§2.4, R4), or nowhere: a ceased unit token (R11,
/// R1185003).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TakenTo {
    #[serde(rename = "hand")]
    Hand,
    #[serde(rename = "burned")]
    Burned,
    #[serde(rename = "vanished")]
    Vanished,
}

/// E2, E16: `stolen`, then `addedToHand` or `burned` (§2.4); `None` if it ceased. R1185003: off the field as
/// a Bounce (R747): R78's reset, the pile beneath resuming (R13); a unit token ceases (R11).
pub fn take_into_hand(sink: &mut EngineSink<'_>, card: &CardInstance, thief: PlayerId) -> Option<TakenTo> {
    if !change_owner(sink, card, thief) {
        return None;
    }
    let mut card = live_or(sink.state, card);
    if card.zone.z() == ZoneName::Field && crate::zones::is_unit_token(sink.state, &card) {
        crate::zones::move_to_zone(
            sink.state,
            &mut card,
            crate::zones::OffFieldZone::Hand,
            Default::default(),
        );
        return Some(TakenTo::Vanished);
    }
    // §2.4, R4: burns into a full hand.
    Some(match crate::draw::add_to_hand(sink, &mut card) {
        crate::draw::AddToHandOutcome::Hand => TakenTo::Hand,
        crate::draw::AddToHandOutcome::Burned => TakenTo::Burned,
    })
}

/// Which end a library draw takes (`library[0]` is the top, `effects/library.rs`).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum LibraryEnd {
    #[serde(rename = "top")]
    Top,
    #[default]
    #[serde(rename = "bottom")]
    Bottom,
}

/// E16, E2: `drawer` draws from `from`'s library, bottom by default (Classic #58 Common Resources):
/// `change_owner`, then §2.4's `draw::complete_draw` (R58's cast on draw, R4's hand cap). Empty, or a
/// regenerating library's starting card no other player takes (R6063006): `None`, no fatigue.
pub fn draw_from_library_of(
    sink: &mut EngineSink<'_>,
    drawer: PlayerId,
    from: PlayerId,
    end: LibraryEnd,
) -> Option<DrawOutcome> {
    let library = &sink.state.players[from].library;
    if library.is_empty() {
        return None;
    }
    // B5 E3, R457: the drawer's draw limit stops it first.
    if crate::draw::draw_blocked(sink, drawer) {
        return Some(DrawOutcome::Limited);
    }
    let library = &sink.state.players[from].library;
    let at = match end {
        LibraryEnd::Top => 0,
        LibraryEnd::Bottom => library.len() - 1,
    };
    let card = library.get(at)?.clone();
    if crate::draw::draw_blocked(sink, drawer) {
        return Some(DrawOutcome::Limited);
    }
    // Owner first, so `stolen` names the library; then it leaves as `draw::draw_one` does, before §2.4
    // finishes.
    if !change_owner(sink, &card, drawer) {
        return None;
    }
    let index = sink.state.players[from]
        .library
        .iter()
        .position(|held| held.id == card.id)?;
    let taken = crate::regenerating::take_from_library(sink.state, from, index)?;
    Some(crate::draw::complete_draw(sink, drawer, taken, None))
}
