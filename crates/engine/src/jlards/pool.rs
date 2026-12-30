//! The shop's pools (§19.3). Changing a table changes the shops of finished games, so raise `JLARDS_EDITION`
//! with it once the mode is open.

use crate::wire::Rarity;

pub struct FixedPile {
    pub def_id: &'static str,
    pub copies: i32,
}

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

pub const DRAFT_POOL: &[&str] = &[
    // Up to (2).
    "jlorejlards-008", // Novice Acolyte
    "jlorejlards-016",
    "jlorejlards-017",
    "jlorejlards-018",
    "jlorejlards-019",
    "jlorejlards-020",
    "jlorejlards-021",
    "jlorejlards-027",
    "jlorejlards-030", // Cult Recruiter
    "jlorejlards-032", // Kwzki Cultist
    "jlorejlards-033", // Harbinger
    "jlorejlards-036", // Ambush Bid
    "jlorejlards-037", // Clipped Wings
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
    "jlorejlards-014",
    "jlorejlards-022",
    "jlorejlards-023",
    "jlorejlards-024",
    "jlorejlards-025",
    "jlorejlards-026",
    "jlorejlards-028", // Baby Witch
    "jlorejlards-034", // Tilted Towers
    "jlorejlards-035", // Midnight Raid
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
    "jlorejlards-015",
    "jlorejlards-029",      // Mother Witch
    "jlorejlards-031",      // Cult Leader
    "jlorejlards-038",      // Temple Marketplace
    "core-049",             // Snom Bunny Mind Control
    "core-054",             // Straaza
    "stinkyscape-012",      // Otherworldly Nightmare
    "felinorsvshumans-013", // Mr. Small
];

pub struct ProphetCard {
    pub def_id: &'static str,
    pub price: i32,
}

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
    ProphetCard {
        def_id: "jlorejlards-039",
        price: 15,
    }, // Prophesized Jlore
    ProphetCard {
        def_id: "jlorejlards-040",
        price: 3,
    }, // The Unconcerned Lion
];

pub fn draft_copies_of(rarity: Rarity) -> i32 {
    match rarity {
        Rarity::Common => 8,
        Rarity::Rare => 6,
        Rarity::Epic => 5,
        _ => 3,
    }
}

pub fn prophet_copies_of(rarity: Rarity) -> i32 {
    match rarity {
        Rarity::Mythic => 1,
        _ => 2,
    }
}
