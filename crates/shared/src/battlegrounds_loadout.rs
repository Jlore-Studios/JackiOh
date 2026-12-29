//! What a Battlegrounds seat wears, and when a receiver may be told a card's own picks (SPEC §14.2, §18.10;
//! R9962000, R9962001): [`crate::loadout`]'s rules for a mode with no deck and up to eight seats.
//!
//! A card is named here by the card of the card game it comes from ([`look_of`]): its picks and its ownership are held
//! under that id. The caller owns the `sent` set, as in [`crate::loadout::cards_due`].

use std::collections::BTreeSet;

use jackioh_engine::PLAYER_IDS;
use jackioh_engine::catalog::registered_catalog;
use jackioh_run::battlegrounds::{BgBackrowKind, BgCardView, BgContent, BgFightView, BgFinish, BgView};

use crate::loadout::{CardPicks, Loadout};

/// R9962000: the card whose picks `def` wears: the one it was adapted from (`CardDef.look_of`), else itself.
pub fn look_of(def: &str) -> &str {
    registered_catalog()
        .get(def)
        .and_then(|card| card.look_of.as_deref())
        .unwrap_or(def)
}

/// R9962000: every card a seat may come to hold, as its loadout freezes them: a lobby has no deck to read them from.
pub fn cards_to_freeze(content: &BgContent) -> Vec<String> {
    let units = content.units.values().map(|entry| &entry.def);
    let spells = content.spells.values().map(|entry| &entry.def);
    let backrow = content.backrow.values().map(|entry| &entry.def);
    let cards: BTreeSet<&str> = units
        .chain(spells)
        .chain(backrow)
        .map(|def| look_of(def))
        .collect();
    cards.into_iter().map(str::to_string).collect()
}

/// A seat's card, by the card its picks are held under.
pub type SeatCard = (usize, String);

fn def_of<'c>(content: &'c BgContent, id: &str) -> Option<&'c str> {
    let unit = content.units.get(id).map(|entry| &entry.def);
    let def = unit
        .or_else(|| content.spells.get(id).map(|entry| &entry.def))
        .or_else(|| content.backrow.get(id).map(|entry| &entry.def));
    def.map(String::as_str)
}

/// R9962001: the cards `view` shows as somebody's: the viewer's hand, lanes and backrow, and once the game is over
/// every seat's last warband. The shop, a find and an offer belong to nobody, and a Trap hidden from its own player
/// has no id.
pub fn shown_in_view(content: &BgContent, view: &BgView) -> BTreeSet<SeatCard> {
    let lanes = view.own.board.iter().chain(&view.own.backrow).flatten();
    let own = view
        .own
        .hand
        .iter()
        .chain(lanes)
        .filter_map(|card: &BgCardView| Some((view.seat, card.id.as_deref()?)));
    let last = view.seats.iter().flat_map(|seat| {
        let cards = |finish: &BgFinish| -> Vec<String> {
            let cards = finish.units.iter().chain(&finish.backrow);
            cards.map(|card| card.id.clone()).collect()
        };
        let cards = seat.finish.as_ref().map(cards).unwrap_or_default();
        cards.into_iter().map(|id| (seat.seat, id))
    });
    own.map(|(seat, id)| (seat, id.to_string()))
        .chain(last)
        .filter_map(|(seat, id)| Some((seat, look_of(def_of(content, &id)?).to_string())))
        .collect()
}

/// R9962001: the cards a fight shows face up, as `seat` watches it: both sides' Units, opening Spells and Field
/// Spells. Its input names the enemy's Traps too (R9249009), which nobody is told the picks of.
pub fn shown_in_fight(content: &BgContent, seat: usize, fight: &BgFightView) -> BTreeSet<SeatCard> {
    let is_open = |def: &str| {
        content
            .backrow
            .values()
            .any(|entry| entry.def == def && entry.kind == BgBackrowKind::FieldSpell)
    };
    PLAYER_IDS
        .into_iter()
        .flat_map(|side| {
            let owner = if side == fight.side { seat } else { fight.foe.seat };
            let warband = fight.input.side(side);
            let units = warband.units.iter().map(|unit| unit.card.as_str());
            let opening = warband.opening.iter().map(|spell| spell.card.as_str());
            let backrow = warband.backrow.iter().map(|card| card.card.as_str());
            units
                .chain(opening)
                .chain(backrow.filter(|def| is_open(def)))
                .map(move |def| (owner, look_of(def).to_string()))
        })
        .collect()
}

/// R9962001: the picks `shown` makes due to a receiver already told of `sent`, by seat, each card then marked. A card
/// that wears nothing of its own is marked and sends nothing.
pub fn picks_due(
    shown: &BTreeSet<SeatCard>,
    loadouts: &[Loadout],
    sent: &mut BTreeSet<SeatCard>,
) -> Vec<(usize, Vec<CardPicks>)> {
    let mut due: Vec<(usize, Vec<CardPicks>)> = Vec::new();
    // In seat order, as the set is.
    for card in shown {
        if !sent.insert(card.clone()) {
            continue;
        }
        let (seat, id) = card;
        let Some(picks) = loadouts.get(*seat).and_then(|loadout| loadout.card(id)) else {
            continue;
        };
        match due.last_mut() {
            Some((last, cards)) if last == seat => cards.push(picks.clone()),
            _ => due.push((*seat, vec![picks.clone()])),
        }
    }
    due
}
