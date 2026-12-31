//! The shop (§19.3), dealt off a side stream so the match's own draws do not move with it, and the decks.

use crate::catalog::{find_def, query_cost};
use crate::config::{
    JLARDS_ACOLYTE_DEF_ID, JLARDS_CHEAP_COST_MAX, JLARDS_COPPER_DEF_ID, JLARDS_DRAFT_CHEAP_PILES,
    JLARDS_DRAFT_DEAR_PILES, JLARDS_DRAFT_MIDDLING_PILES, JLARDS_DRAFT_OWN_MIN, JLARDS_DRAFT_PERMANENT_MIN,
    JLARDS_DRAFT_PILES, JLARDS_DRAFT_SPELL_MIN, JLARDS_DRAFT_UNIT_MIN, JLARDS_MIDDLING_COST_MAX,
    JLARDS_PROPHET_LOW_PILES, JLARDS_PROPHET_LOW_PRICE_MAX, JLARDS_PROPHET_PILES, JLARDS_SHOP_STREAM,
    JLARDS_STARTING_ACOLYTES, JLARDS_STARTING_COPPERS,
};
use crate::jlards::pool::{
    DRAFT_POOL, FixedPile, PROPHET_POOL, RESOURCE_PILES, VALOR_PILES, draft_copies_of, prophet_copies_of,
};
use crate::jlards::{Pile, PileKind};
use crate::rng::Rng;
use crate::state::GameState;
use crate::wire::{CardDef, CardType, SetName};

pub fn starting_deck() -> Vec<String> {
    let coppers = std::iter::repeat_n(JLARDS_COPPER_DEF_ID, JLARDS_STARTING_COPPERS);
    let acolytes = std::iter::repeat_n(JLARDS_ACOLYTE_DEF_ID, JLARDS_STARTING_ACOLYTES);
    coppers.chain(acolytes).map(str::to_string).collect()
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

pub(crate) fn deal_shop(state: &GameState) -> Vec<Pile> {
    let mut rng = Rng::new(&format!("{}{}", state.seed, JLARDS_SHOP_STREAM), 0);
    let def = |def_id: &str| find_def(Some(state), def_id);
    let fixed = |piles: &[FixedPile], kind: PileKind| -> Vec<Pile> {
        piles
            .iter()
            .filter_map(|row| def(row.def_id).map(|card| pile_of(card, kind, row.copies, query_cost(card))))
            .collect()
    };
    let mut piles = fixed(RESOURCE_PILES, PileKind::Resource);
    piles.extend(fixed(VALOR_PILES, PileKind::Valor));

    let pool: Vec<&CardDef> = DRAFT_POOL.iter().filter_map(|def_id| def(def_id)).collect();
    let mut draft = deal_draft(&rng.shuffle(&pool));
    draft.sort_by(|a, b| (query_cost(a), a.id.as_str()).cmp(&(query_cost(b), b.id.as_str())));
    piles.extend(draft.into_iter().map(|card| {
        pile_of(
            card,
            PileKind::Draft,
            draft_copies_of(card.rarity),
            query_cost(card),
        )
    }));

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
fn deal_draft<'a>(pool: &[&'a CardDef]) -> Vec<&'a CardDef> {
    let mut room = Room {
        cheap: JLARDS_DRAFT_CHEAP_PILES,
        middling: JLARDS_DRAFT_MIDDLING_PILES,
        dear: JLARDS_DRAFT_DEAR_PILES,
    };
    let mut dealt: Vec<&CardDef> = Vec::with_capacity(JLARDS_DRAFT_PILES);
    let needs: [Need; 5] = [
        (JLARDS_DRAFT_OWN_MIN, |card| card.set == SetName::JloreJlards),
        (JLARDS_DRAFT_PERMANENT_MIN, |card| is_backrow_type(card.type_)),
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
            let left = room.of(band_of(query_cost(card)));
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
