//! What a seat sees of the mode (§19.6).

use indexmap::IndexMap;

use crate::config::JLARDS_COMPLEXITY_DEFAULT;
use crate::jlards::shop::{price_for, why_buy_refused};
use crate::jlards::{Jlards, Pile, glory, is_jlards, owned_cards_of, rules_in};
use crate::script::EngineSink;
use crate::state::GameState;
use crate::wire::{
    ActionBody, ActionType, JlardsDeckCard, JlardsSideView, JlardsView, Phase, PileView, PlayerId, ZoneName,
    opponent_of,
};

/// `PlayerView.jlards`; `None` in any other game. A trail's step `offers` nothing, so it works out no premoves
/// (R10440000).
pub fn jlards_view(state: &GameState, viewer: PlayerId, offers: bool) -> Option<JlardsView> {
    let jlards = state.jlards.as_ref()?;
    Some(JlardsView {
        complexity: (jlards.complexity != JLARDS_COMPLEXITY_DEFAULT).then_some(jlards.complexity),
        piles: jlards
            .piles
            .iter()
            .map(|pile| pile_view(state, viewer, pile))
            .collect(),
        you: side_view(state, jlards, viewer, true),
        opponent: side_view(state, jlards, opponent_of(viewer), false),
        goal: crate::config::JLARDS_GOAL,
        thresholds: glory::thresholds_of(state).to_vec(),
        premoves: if offers { premoves_of(state, viewer) } else { None },
    })
}

fn pile_view(state: &GameState, viewer: PlayerId, pile: &Pile) -> PileView {
    let refused = |radiant: bool| {
        why_buy_refused(state, viewer, &pile.id, radiant)
            .err()
            .map(|error| error.to_string())
    };
    let radiant = rules_in(state).radiant;
    PileView {
        id: pile.id.clone(),
        kind: pile.kind,
        def_id: pile.def_id.clone(),
        left: pile.left,
        price: price_for(state, viewer, pile, false),
        radiant_price: radiant.then(|| price_for(state, viewer, pile, true)),
        locked_through: pile.locked_through.filter(|through| state.turn <= *through),
        reason: refused(false),
        radiant_reason: if radiant { refused(true) } else { None },
    }
}

fn side_view(state: &GameState, jlards: &Jlards, player: PlayerId, own: bool) -> JlardsSideView {
    let side = &jlards.sides[player];
    JlardsSideView {
        valor: side.valor,
        prophet: rules_in(state).prophet.then_some(side.prophet),
        buys: side.buys,
        glory: side.glory,
        glory_paid: side.glory_paid,
        bought: side.bought.clone(),
        next_buy: side.next_buy,
        deck: own.then(|| deck_of(state, player)),
    }
}

/// Counted by definition, face and zone. A library card counts as they were last shown it (R311), one never
/// shown to them not at all, nor one of theirs face-down on the other side. Sorted by what each row names, or the
/// library's rows would come in the order it is drawn (§10.8, R310).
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
    let mut deck: Vec<JlardsDeckCard> = counts
        .into_iter()
        .map(|((def_id, radiant, zone), count)| JlardsDeckCard {
            def_id,
            radiant,
            zone,
            count,
        })
        .collect();
    deck.sort_by(|a, b| {
        (&a.def_id, a.radiant, a.zone.as_str()).cmp(&(&b.def_id, b.radiant, b.zone.as_str()))
    });
    deck
}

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

/// What `player` could do if their own turn had just begun with everything as it stands.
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
