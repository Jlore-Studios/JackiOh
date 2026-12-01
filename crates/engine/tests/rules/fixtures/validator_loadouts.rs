//! Builders for the loadout tests (SPEC §9.4 L1–L6, BUILD M6-T3, SURFACE §4.1): a synthetic catalog
//! keeping the real ids and names of the cards §9.4's messages name, sized by DECK_SIZE and LOADOUT_DECKS.
//! Each injection breaks one rule only, where a careless one breaks several (a second copy is also a copy
//! you may not own).

use std::sync::LazyLock;

use indexmap::IndexSet;
use serde_json::{Value, json};

use jackioh_engine::config::{DECK_SIZE, DORMANT_STARSHIP_DEF_ID};
use jackioh_engine::validator::{
    CardId, CatalogSnapshot, Collection, LOADOUT_DECKS, LoadoutDeck, LoadoutInput, LoadoutRule,
};
use jackioh_engine::wire::{CardDef, CardDefs};

/// The version the L6 "no such card" message quotes.
pub const CATALOG_VERSION: &str = "2026-09-01";

/// Legal Deck 1, owned twice: L4 adds it to a second deck.
pub const HIT_JOB: &str = "core-012";
/// Legal Deck 3, owned once: L5 zeroes what the profile owns.
pub const ARCHIVIST: &str = "core-030";
/// Legal Deck 2, owned twice: L3-copies duplicates it there.
pub const JELLY_BEAN: &str = "core-051";
/// Cataloged, owned, Token-tagged: L3 refuses it in a deck.
pub const SHEEP_TOKEN: &str = "core-051.1";
/// Cataloged, owned, banned in the snapshot: L6 refuses it.
pub const CEASELESS_VOID: &str = "core-100";
/// Owned, not in the snapshot: L6 refuses it by id alone.
pub const NOT_IN_CATALOG: &str = "core-999";
/// Cataloged, owned, no Token, of a shipping set, but rule-made (R1857001): L3 refuses it (R5497000).
pub const HULL: &str = DORMANT_STARSHIP_DEF_ID;

const DECK_LEN: usize = DECK_SIZE as usize;
const LOADOUT_LEN: usize = LOADOUT_DECKS;

/// Spares beyond the decks: a deck's worth, so a fourth deck can be legal.
const SPARE_COUNT: usize = DECK_LEN;
const POOL_SIZE: usize = LOADOUT_LEN * DECK_LEN + SPARE_COUNT;

const NAMED: &[(&str, &str)] = &[
    (HIT_JOB, "Hit Job"),
    (ARCHIVIST, "Archivist"),
    (JELLY_BEAN, "Glowy Jelly Bean"),
];

fn named(id: &str) -> Option<&'static str> {
    NAMED.iter().find(|(key, _)| *key == id).map(|(_, name)| *name)
}

fn pool_id(n: usize) -> CardId {
    format!("core-{n:03}")
}

fn vanilla_json(id: &str, index: &str, name: &str) -> Value {
    json!({
        "id": id,
        "index": index,
        "name": name,
        "set": "Core",
        "type": "Unit",
        "tags": [],
        "rarity": "Common",
        "token": false,
        "cost": 1,
        "base": { "attack": 1, "health": 1, "keywords": [], "text": "vanilla" },
        "radiant": { "attack": 2, "health": 2, "keywords": [], "text": "vanilla" },
    })
}

fn vanilla_def(id: &str, index: &str, name: &str) -> CardDef {
    serde_json::from_value(vanilla_json(id, index, name)).expect("fixture error: a vanilla def is a CardDef")
}

fn token_def() -> CardDef {
    let mut value = vanilla_json(SHEEP_TOKEN, "51.1", "Sheep Token");
    value["tags"] = json!(["Token"]);
    value["rarity"] = json!("Token");
    value["token"] = json!(true);
    serde_json::from_value(value).expect("fixture error: the token def is a CardDef")
}

/// The Dormant Starship as cataloged: no Token, Legendary, of a shipping set.
fn rule_made_def() -> CardDef {
    let mut value = vanilla_json(HULL, "T-dormant-starship", "Dormant Starship");
    value["set"] = json!("Stinkyscape");
    value["tags"] = json!(["Starship"]);
    value["rarity"] = json!("Legendary");
    value["cost"] = json!(3);
    serde_json::from_value(value).expect("fixture error: the hull def is a CardDef")
}

/// Every deckable id: `POOL_SIZE` from 1, skipping `CEASELESS_VOID`'s, which four decks of 25 reach.
pub static POOL_IDS: LazyLock<Vec<CardId>> = LazyLock::new(|| {
    (1..=POOL_SIZE + 1)
        .map(pool_id)
        .filter(|id| id != CEASELESS_VOID)
        .collect()
});

pub fn catalog() -> CatalogSnapshot {
    let mut cards: CardDefs = CardDefs::new();
    for id in POOL_IDS.iter() {
        let index = &id["core-".len()..];
        let name = match named(id) {
            Some(name) => name.to_string(),
            None => format!("Fixture Card {index}"),
        };
        cards.insert(id.clone(), vanilla_def(id, index, &name));
    }
    let token = token_def();
    cards.insert(token.id.clone(), token);
    let hull = rule_made_def();
    cards.insert(hull.id.clone(), hull);
    cards.insert(
        CEASELESS_VOID.to_string(),
        vanilla_def(CEASELESS_VOID, "100", "Ceaseless Void"),
    );
    CatalogSnapshot {
        version: CATALOG_VERSION.to_string(),
        cards,
        banned: Some(vec![CEASELESS_VOID.to_string()]),
    }
}

/// One of each deckable card, two of the L3-copies and L4 pair, one each of the token, the Starship, the
/// banned and the uncataloged id, so only their own rule fires.
pub fn collection() -> Collection {
    let mut owned: Collection = Collection::new();
    for id in POOL_IDS.iter() {
        owned.insert(id.clone(), 1);
    }
    owned.insert(HIT_JOB.to_string(), 2);
    owned.insert(JELLY_BEAN.to_string(), 2);
    owned.insert(SHEEP_TOKEN.to_string(), 1);
    owned.insert(HULL.to_string(), 1);
    owned.insert(CEASELESS_VOID.to_string(), 1);
    owned.insert(NOT_IN_CATALOG.to_string(), 1);
    owned
}

// Deck 2 takes the third pool block (core-041…) and Deck 3 the second, so Hit Job, Jelly Bean and
// Archivist sit in Decks 1, 2 and 3 as §9.4's messages read.
const BLOCK_ORDER: &[usize] = &[0, 2, 1];

/// The legal decks: LOADOUT_DECKS disjoint blocks of DECK_SIZE owned ids.
pub fn legal_decks() -> Vec<Vec<CardId>> {
    (0..LOADOUT_LEN)
        .map(|i| {
            let block = BLOCK_ORDER.get(i).copied().unwrap_or(i);
            let from = (block * DECK_LEN).min(POOL_IDS.len());
            let to = ((block + 1) * DECK_LEN).min(POOL_IDS.len());
            POOL_IDS[from..to].to_vec()
        })
        .collect()
}

pub fn legal_loadout() -> LoadoutInput {
    LoadoutInput {
        decks: legal_decks()
            .into_iter()
            .map(|cards| LoadoutDeck { name: None, cards })
            .collect(),
        catalog: catalog(),
        collection: collection(),
    }
}

// Injections: each breaks one rule of any legal loadout.

fn with_decks(input: &LoadoutInput, decks: Vec<LoadoutDeck>) -> LoadoutInput {
    LoadoutInput {
        decks,
        catalog: input.catalog.clone(),
        collection: input.collection.clone(),
    }
}

fn map_deck(input: &LoadoutInput, index: usize, f: impl Fn(&[CardId]) -> Vec<CardId>) -> LoadoutInput {
    with_decks(
        input,
        input
            .decks
            .iter()
            .enumerate()
            .map(|(i, deck)| {
                if i == index {
                    LoadoutDeck {
                        name: deck.name.clone(),
                        cards: f(&deck.cards),
                    }
                } else {
                    deck.clone()
                }
            })
            .collect(),
    )
}

fn substitute(cards: &[CardId], replacement: &str) -> Vec<CardId> {
    let at = cards.iter().position(|id| id != replacement);
    cards
        .iter()
        .enumerate()
        .map(|(i, id)| {
            if Some(i) == at {
                replacement.to_string()
            } else {
                id.clone()
            }
        })
        .collect()
}

fn deck_holding(input: &LoadoutInput, card_id: &str) -> usize {
    match input
        .decks
        .iter()
        .position(|deck| deck.cards.iter().any(|id| id == card_id))
    {
        Some(index) => index,
        None => panic!("fixture error: no deck holds {card_id}"),
    }
}

fn unused_ids(input: &LoadoutInput) -> Vec<CardId> {
    let used: IndexSet<&CardId> = input.decks.iter().flat_map(|deck| deck.cards.iter()).collect();
    POOL_IDS.iter().filter(|id| !used.contains(id)).cloned().collect()
}

/// L1: one deck short; its cards go unused, breaking nothing else.
pub fn drop_deck(input: &LoadoutInput) -> LoadoutInput {
    let keep = input.decks.len().saturating_sub(1);
    with_decks(input, input.decks[..keep].to_vec())
}

/// L1: one legal deck too many.
pub fn add_deck(input: &LoadoutInput) -> LoadoutInput {
    let spares: Vec<CardId> = unused_ids(input).into_iter().take(DECK_LEN).collect();
    if spares.len() < DECK_LEN {
        panic!("fixture error: not enough spares for one more deck");
    }
    let mut decks = input.decks.clone();
    decks.push(LoadoutDeck {
        name: None,
        cards: spares,
    });
    with_decks(input, decks)
}

/// L2: one card short, breaking nothing else.
pub fn drop_card(input: &LoadoutInput) -> LoadoutInput {
    map_deck(input, 0, |cards| cards.iter().skip(1).cloned().collect())
}

/// L2: an unused owned spare too many (an id already in would break L3, L4 and L5 too).
pub fn add_spare_card(input: &LoadoutInput) -> LoadoutInput {
    let Some(spare) = unused_ids(input).into_iter().next() else {
        panic!("fixture error: the loadout uses every pool card");
    };
    map_deck(input, 0, |cards| {
        let mut out = cards.to_vec();
        out.push(spare.clone());
        out
    })
}

/// L3: a second Jelly Bean in its deck; owned twice, so L5 stays quiet.
pub fn duplicate_in_deck(input: &LoadoutInput) -> LoadoutInput {
    map_deck(input, deck_holding(input, JELLY_BEAN), |cards| {
        substitute(cards, JELLY_BEAN)
    })
}

/// L3: a Token in the last deck, cataloged and owned: only the token rule fires.
pub fn insert_token(input: &LoadoutInput) -> LoadoutInput {
    match input.decks.len().checked_sub(1) {
        Some(last) => map_deck(input, last, |cards| substitute(cards, SHEEP_TOKEN)),
        None => with_decks(input, input.decks.clone()),
    }
}

/// L3 (R5497000): the Dormant Starship in the last deck, cataloged and owned: only the rule-made branch
/// fires.
pub fn insert_rule_made(input: &LoadoutInput) -> LoadoutInput {
    match input.decks.len().checked_sub(1) {
        Some(last) => map_deck(input, last, |cards| substitute(cards, HULL)),
        None => with_decks(input, input.decks.clone()),
    }
}

/// L4: Hit Job in a second deck too: 2 copies, both owned.
pub fn cross_deck(input: &LoadoutInput) -> LoadoutInput {
    let home = deck_holding(input, HIT_JOB);
    let other = (home + 1) % input.decks.len();
    map_deck(input, other, |cards| substitute(cards, HIT_JOB))
}

/// L5: the profile disowns the Archivist its loadout uses.
pub fn unown_card(input: &LoadoutInput) -> LoadoutInput {
    deck_holding(input, ARCHIVIST); // fixture guard: the card must be in play for L5 to fire
    let mut collection = input.collection.clone();
    collection.insert(ARCHIVIST.to_string(), 0);
    LoadoutInput {
        decks: input.decks.clone(),
        catalog: input.catalog.clone(),
        collection,
    }
}

/// L6: an id the snapshot lacks, "owned", so L5 stays quiet.
pub fn unknown_card(input: &LoadoutInput) -> LoadoutInput {
    map_deck(input, 0, |cards| substitute(cards, NOT_IN_CATALOG))
}

/// L6: a banned card, cataloged and owned: only the ban fires.
pub fn banned_card(input: &LoadoutInput) -> LoadoutInput {
    map_deck(input, 0, |cards| substitute(cards, CEASELESS_VOID))
}

pub struct Injection {
    pub rule: LoadoutRule,
    pub label: &'static str,
    pub apply: fn(&LoadoutInput) -> LoadoutInput,
}

/// Every single-rule injection, for the no-cascade table and property test.
pub const INJECTIONS: &[Injection] = &[
    Injection {
        rule: LoadoutRule::L1,
        label: "a missing deck",
        apply: drop_deck,
    },
    Injection {
        rule: LoadoutRule::L1,
        label: "a fourth deck",
        apply: add_deck,
    },
    Injection {
        rule: LoadoutRule::L2,
        label: "a deck one card short",
        apply: drop_card,
    },
    Injection {
        rule: LoadoutRule::L2,
        label: "a deck one card over",
        apply: add_spare_card,
    },
    Injection {
        rule: LoadoutRule::L3,
        label: "a second copy in one deck",
        apply: duplicate_in_deck,
    },
    Injection {
        rule: LoadoutRule::L3,
        label: "a Token card in a deck",
        apply: insert_token,
    },
    Injection {
        rule: LoadoutRule::L3,
        label: "a card only a rule makes in a deck",
        apply: insert_rule_made,
    },
    Injection {
        rule: LoadoutRule::L4,
        label: "a card in two decks",
        apply: cross_deck,
    },
    Injection {
        rule: LoadoutRule::L5,
        label: "a card the profile does not own",
        apply: unown_card,
    },
    Injection {
        rule: LoadoutRule::L6,
        label: "a card missing from the catalog",
        apply: unknown_card,
    },
    Injection {
        rule: LoadoutRule::L6,
        label: "a banned card",
        apply: banned_card,
    },
];
