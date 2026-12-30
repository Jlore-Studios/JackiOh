//! What a seat sees of the mode (§19.6): the shop as it stands for them, both sides' counts, their own deck, and,
//! on the other player's turn, what they could do if theirs had just begun.

use indexmap::IndexMap;

use crate::jlards::shop::{price_for, why_buy_refused};
use crate::jlards::{Jlards, Pile, is_jlards, owned_cards_of};
use crate::script::EngineSink;
use crate::state::GameState;
use crate::wire::{
    ActionBody, ActionType, JlardsDeckCard, JlardsSideView, JlardsView, Phase, PileView, PlayerId, ZoneName,
    opponent_of,
};

/// `PlayerView.jlards`; `None` in any other game.
pub fn jlards_view(state: &GameState, viewer: PlayerId) -> Option<JlardsView> {
    let jlards = state.jlards.as_ref()?;
    Some(JlardsView {
        piles: jlards
            .piles
            .iter()
            .map(|pile| pile_view(state, viewer, pile))
            .collect(),
        you: side_view(state, jlards, viewer, true),
        opponent: side_view(state, jlards, opponent_of(viewer), false),
        goal: crate::config::JLARDS_GOAL,
        thresholds: crate::config::JLARDS_GLORY_THRESHOLDS.to_vec(),
        premoves: premoves_of(state, viewer),
    })
}

fn pile_view(state: &GameState, viewer: PlayerId, pile: &Pile) -> PileView {
    let refused = |radiant: bool| {
        why_buy_refused(state, viewer, &pile.id, radiant)
            .err()
            .map(|error| error.to_string())
    };
    PileView {
        id: pile.id.clone(),
        kind: pile.kind,
        def_id: pile.def_id.clone(),
        left: pile.left,
        price: price_for(state, viewer, pile, false),
        radiant_price: price_for(state, viewer, pile, true),
        locked_through: pile.locked_through.filter(|through| state.turn <= *through),
        reason: refused(false),
        radiant_reason: refused(true),
    }
}

fn side_view(state: &GameState, jlards: &Jlards, player: PlayerId, own: bool) -> JlardsSideView {
    let side = &jlards.sides[player];
    JlardsSideView {
        valor: side.valor,
        prophet: side.prophet,
        buys: side.buys,
        glory: side.glory,
        glory_paid: side.glory_paid,
        bought: side.bought.clone(),
        next_buy: side.next_buy,
        deck: own.then(|| deck_of(state, player)),
    }
}

/// `player`'s deck as they know it, counted by definition, face and zone, in the order the cards are met. A
/// library card counts as they were last shown it (R311), one never shown to them not at all, nor one of theirs
/// that stands face-down on the other side.
fn deck_of(state: &GameState, player: PlayerId) -> Vec<JlardsDeckCard> {
    let mut counts: IndexMap<(String, bool, ZoneName), i32> = IndexMap::new();
    for card in owned_cards_of(state, player) {
        let zone = card.zone.z();
        let known = if zone == ZoneName::Library {
            match &card.known_as {
                Some(known) => (known.def_id.clone(), known.radiant),
                None => continue,
            }
        } else if card.zone.player() != player && crate::preview::is_face_down(state, card) {
            continue;
        } else {
            (card.def_id.clone(), card.radiant)
        };
        *counts.entry((known.0, known.1, zone)).or_insert(0) += 1;
    }
    counts
        .into_iter()
        .map(|((def_id, radiant, zone), count)| JlardsDeckCard {
            def_id,
            radiant,
            zone,
            count,
        })
        .collect()
}

/// The actions a premove may queue.
const PREMOVE_TYPES: &[ActionType] = &[
    ActionType::Play,
    ActionType::Attack,
    ActionType::SwitchPosition,
    ActionType::Activate,
    ActionType::ActivatePower,
    ActionType::Trade,
    ActionType::Disenchant,
    ActionType::Buy,
    ActionType::EndTurn,
];

/// On the other player's turn, what `player` could do if their own had just begun with everything as it stands:
/// their Units rested, their mana with what a turn's start adds, no question open. `None` on their own turn, in
/// setup and once the game is over.
pub fn premoves_of(state: &GameState, player: PlayerId) -> Option<Vec<ActionBody>> {
    if !is_jlards(state)
        || state.result.is_some()
        || state.active == player
        || matches!(state.phase, Phase::Setup | Phase::Mulligan | Phase::Over)
    {
        return None;
    }
    let mut next = state.clone();
    next.pending = None;
    next.work.clear();
    next.active = player;
    next.phase = Phase::Main;
    next.turn += 1;
    let natural = crate::mana::natural_mana_on(&next);
    let bonus = crate::mana::mana_per_turn_of(&next, player);
    let side = &mut next.players[player];
    side.turns_started += 1;
    crate::jlards::turn::start_mana(side, natural, bonus);
    let mut events = Vec::new();
    let mut rng = crate::rng::Rng::new(&next.seed, next.rng_cursor);
    crate::turn::reset_exertion(&mut EngineSink::new(&mut next, &mut events, &mut rng), player);
    Some(
        crate::reduce::legal_actions(&next, player)
            .into_iter()
            .filter(|body| PREMOVE_TYPES.contains(&body.action_type()))
            .collect(),
    )
}
