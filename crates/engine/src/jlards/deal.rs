//! The shop (§19.3), dealt off a side stream so the match's own draws do not move with it, and the decks.

use crate::catalog::{find_def, query_cost};
use crate::config::{
    JLARDS_CHEAP_COST_MAX, JLARDS_COPPER_DEF_ID, JLARDS_DRAFT_CHEAP_PILES, JLARDS_DRAFT_DEAR_PILES,
    JLARDS_DRAFT_MIDDLING_PILES, JLARDS_DRAFT_MYTHIC_DEF_ID, JLARDS_DRAFT_MYTHIC_PRICE, JLARDS_DRAFT_OWN_MIN,
    JLARDS_DRAFT_PERMANENT_MIN, JLARDS_DRAFT_PILES, JLARDS_DRAFT_SPELL_MIN, JLARDS_DRAFT_UNIT_MIN,
    JLARDS_MIDDLING_COST_MAX, JLARDS_PROPHET_LOW_PILES, JLARDS_PROPHET_LOW_PRICE_MAX, JLARDS_PROPHET_PILES,
    JLARDS_SHOP_STREAM, JLARDS_STARTING_COPPERS, JLARDS_STARTING_OTHERS,
};
use crate::jlards::levels::{draft_pool, rules_of};
use crate::jlards::pool::{
    FixedPile, PROPHET_POOL, RESOURCE_PILES, VALOR_PILES, draft_copies_of, prophet_copies_of,
};
use crate::jlards::{Pile, PileKind};
use crate::rng::Rng;
use crate::state::GameState;
use crate::wire::{CardDef, CardType, SetName};

pub fn starting_deck(complexity: u8) -> Vec<String> {
    let coppers = std::iter::repeat_n(JLARDS_COPPER_DEF_ID, JLARDS_STARTING_COPPERS);
    let others = std::iter::repeat_n(rules_of(complexity).starter, JLARDS_STARTING_OTHERS);
    coppers.chain(others).map(str::to_string).collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Band {
    Cheap,
    Middling,
    Dear,
}

pub fn band_of(cost: i32) -> Band {
    if cost <= JLARDS_CHEAP_COST_MAX {
        Band::Cheap
    } else if cost <= JLARDS_MIDDLING_COST_MAX {
        Band::Middling
    } else {
        Band::Dear
    }
}

struct Room {
    cheap: usize,
    middling: usize,
    dear: usize,
}

impl Room {
    fn of(&mut self, band: Band) -> &mut usize {
        match band {
            Band::Cheap => &mut self.cheap,
            Band::Middling => &mut self.middling,
            Band::Dear => &mut self.dear,
        }
    }
}

/// A draft pile's price: the card's mana cost, but for Prophesized Jlore's, which prices it as the Valor it is
/// worth rather than the Prophet it asks at level 4.
pub fn draft_price_of(card: &CardDef) -> i32 {
    if card.id == JLARDS_DRAFT_MYTHIC_DEF_ID {
        JLARDS_DRAFT_MYTHIC_PRICE
    } else {
        query_cost(card)
    }
}

pub(crate) fn deal_shop(state: &GameState, complexity: u8) -> Vec<Pile> {
    let mut rng = Rng::new(&format!("{}{}", state.seed, JLARDS_SHOP_STREAM), 0);
    let rules = rules_of(complexity);
    let def = |def_id: &str| find_def(Some(state), def_id);
    let fixed = |piles: &[FixedPile], kind: PileKind| -> Vec<Pile> {
        piles
            .iter()
            .filter_map(|row| def(row.def_id).map(|card| pile_of(card, kind, row.copies, query_cost(card))))
            .collect()
    };
    let mut piles = fixed(RESOURCE_PILES, PileKind::Resource);
    piles.extend(fixed(VALOR_PILES, PileKind::Valor));

    let pool: Vec<&CardDef> = draft_pool(complexity).into_iter().filter_map(def).collect();
    let mut draft = deal_draft(&rng.shuffle(&pool), rules.permanents);
    draft.sort_by(|a, b| (draft_price_of(a), a.id.as_str()).cmp(&(draft_price_of(b), b.id.as_str())));
    piles.extend(draft.into_iter().map(|card| {
        pile_of(
            card,
            PileKind::Draft,
            draft_copies_of(card.rarity),
            draft_price_of(card),
        )
    }));

    if !rules.prophet {
        return piles;
    }
    let prophets: Vec<(&CardDef, i32)> = PROPHET_POOL
        .iter()
        .filter_map(|row| def(row.def_id).map(|card| (card, row.price)))
        .collect();
    let mut chosen = deal_prophets(&rng.shuffle(&prophets));
    chosen.sort_by(|a, b| (a.1, a.0.id.as_str()).cmp(&(b.1, b.0.id.as_str())));
    piles.extend(
        chosen
            .into_iter()
            .map(|(card, price)| pile_of(card, PileKind::Prophet, prophet_copies_of(card.rarity), price)),
    );
    piles
}

/// How many cards a dealing rule wants at least, and which cards meet it.
type Need = (usize, fn(&CardDef) -> bool);

/// The first cards of the shuffled `pool` that keep the dealing rules. A card counts for every rule it meets.
fn deal_draft<'a>(pool: &[&'a CardDef], permanents: bool) -> Vec<&'a CardDef> {
    let mut room = Room {
        cheap: JLARDS_DRAFT_CHEAP_PILES,
        middling: JLARDS_DRAFT_MIDDLING_PILES,
        dear: JLARDS_DRAFT_DEAR_PILES,
    };
    let mut dealt: Vec<&CardDef> = Vec::with_capacity(JLARDS_DRAFT_PILES);
    let permanent_min = if permanents { JLARDS_DRAFT_PERMANENT_MIN } else { 0 };
    let needs: [Need; 5] = [
        (JLARDS_DRAFT_OWN_MIN, |card| card.set == SetName::JloreJlards),
        (permanent_min, |card| is_backrow_type(card.type_)),
        (JLARDS_DRAFT_SPELL_MIN, |card| card.type_ == CardType::Spell),
        (JLARDS_DRAFT_UNIT_MIN, |card| card.type_ == CardType::Unit),
        (JLARDS_DRAFT_PILES, |_| true),
    ];
    for (least, wanted) in needs {
        let mut found = dealt.iter().filter(|card| wanted(card)).count();
        for card in pool {
            if found >= least {
                break;
            }
            if !wanted(card) || dealt.iter().any(|other| other.id == card.id) {
                continue;
            }
            let left = room.of(band_of(draft_price_of(card)));
            if *left == 0 {
                continue;
            }
            *left -= 1;
            found += 1;
            dealt.push(card);
        }
    }
    dealt
}

/// The first cards of the shuffled Prophet pool, one of them at a low price and the rest above it, so that a few
/// Acolytes can reach one pile and the other is worth saving for.
fn deal_prophets<'a>(pool: &[(&'a CardDef, i32)]) -> Vec<(&'a CardDef, i32)> {
    let (low, high): (Vec<_>, Vec<_>) = pool
        .iter()
        .partition(|(_, price)| *price <= JLARDS_PROPHET_LOW_PRICE_MAX);
    let dear = JLARDS_PROPHET_PILES - JLARDS_PROPHET_LOW_PILES;
    low.into_iter()
        .take(JLARDS_PROPHET_LOW_PILES)
        .chain(high.into_iter().take(dear))
        .collect()
}

pub fn is_backrow_type(kind: CardType) -> bool {
    !matches!(kind, CardType::Unit | CardType::Spell)
}

fn pile_of(card: &CardDef, kind: PileKind, copies: i32, price: i32) -> Pile {
    Pile {
        id: card.id.clone(),
        kind,
        def_id: card.id.clone(),
        left: copies,
        price,
        locked_through: None,
    }
}
