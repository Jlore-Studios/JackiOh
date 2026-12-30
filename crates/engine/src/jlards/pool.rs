//! The cards a shop of Jlore Jlards is dealt from (§19.3), and how many copies each pile holds.
//!
//! A row names a card of a shipped set or of the mode's own by its definition id; its price is its printed cost,
//! read as the shop is dealt. Changing a table changes the shops of finished games, so raise `JLARDS_EDITION`
//! with it once the mode is open.

use crate::wire::Rarity;

/// One of the seven piles every shop has.
pub struct FixedPile {
    pub def_id: &'static str,
    pub copies: i32,
}

/// The Resource piles, cheapest first: Copper, Silver, Gold, Diamonds.
pub const RESOURCE_PILES: &[FixedPile] = &[
    FixedPile {
        def_id: "jlorejlards-001",
        copies: 30,
    },
    FixedPile {
        def_id: "jlorejlards-002",
        copies: 24,
    },
    FixedPile {
        def_id: "jlorejlards-003",
        copies: 18,
    },
    FixedPile {
        def_id: "jlorejlards-004",
        copies: 12,
    },
];

/// The Valor piles, cheapest first: Tix, Robux, Jlore.
pub const VALOR_PILES: &[FixedPile] = &[
    FixedPile {
        def_id: "jlorejlards-005",
        copies: 16,
    },
    FixedPile {
        def_id: "jlorejlards-006",
        copies: 12,
    },
    FixedPile {
        def_id: "jlorejlards-007",
        copies: 12,
    },
];

/// The draft pool: `deal::deal_draft` picks `JLARDS_DRAFT_PILES` of these by cost and type.
pub const DRAFT_POOL: &[&str] = &[
    // Up to (2).
    "jlorejlards-008", // Novice Acolyte
    "core-001",        // Big D-fender
    "core-003",        // Right-house defender
    "core-005",        // Stockpile
    "core-008",        // Mr. Vanilla
    "core-011",        // Tempo Timmy
    "core-015",        // Me and Mr Token
    "core-020",        // Pointmaster
    "core-041",        // Sheepish
    "core-058",        // Rush Token Farm
    "core-063",        // Plastic Surgery
    "core-068",        // Twisted Sorcerer
    "classic-013",     // Boots on the Ground
    "classic-017",     // Counterspell
    "classic-041",     // State of the Game
    "classic-073",     // Nurse Cleaver
    // (3) and (4).
    "jlorejlards-009", // Perish Priest
    "jlorejlards-010", // Prophet Injection
    "jlorejlards-011", // Mythmaker
    "jlorejlards-012", // Pomegranate
    "core-013",        // Jlockeed Shredder-10
    "core-014",        // Jlockeed's Weapons
    "core-016",        // Hit Job
    "core-019",        // Midrange Menace
    "core-025",        // 4-mana 7/7
    "core-043",        // Big Felinor
    "core-047",        // Fig of Life
    "core-053",        // Reno
    "classic-083",     // Flame Lance
    "classic-086",     // Genn
    // (5) and more.
    "core-049",             // Snom Bunny Mind Control
    "core-054",             // Straaza
    "stinkyscape-012",      // Otherworldly Nightmare
    "felinorsvshumans-013", // Mr. Small
];

/// A card of the Prophet Shop and its price in Prophet.
pub struct ProphetCard {
    pub def_id: &'static str,
    pub price: i32,
}

/// The Prophet pool: `JLARDS_PROPHET_PILES` of these a shop.
pub const PROPHET_POOL: &[ProphetCard] = &[
    ProphetCard {
        def_id: "core-092",
        price: 4,
    }, // Felinor Fiender
    ProphetCard {
        def_id: "core-052",
        price: 5,
    }, // Silly Silas
    ProphetCard {
        def_id: "meditative-065",
        price: 6,
    }, // Keymaster Keenus
    ProphetCard {
        def_id: "classic-056",
        price: 7,
    }, // Spell Tyrant
];

/// How many copies a draft pile holds, by its card's rarity.
pub fn draft_copies_of(rarity: Rarity) -> i32 {
    match rarity {
        Rarity::Common => 8,
        Rarity::Rare => 6,
        Rarity::Epic => 5,
        _ => 3,
    }
}

/// How many copies a Prophet pile holds, by its card's rarity.
pub fn prophet_copies_of(rarity: Rarity) -> i32 {
    match rarity {
        Rarity::Mythic => 1,
        _ => 2,
    }
}
