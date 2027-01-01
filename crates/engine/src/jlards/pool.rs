//! The shop's pools (§19.3). Changing a table changes the shops of finished games, so raise `JLARDS_EDITION`
//! with it once the mode is open.

use super::{Pile, PileKind};
use crate::state::GameState;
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

/// The draft pool: the mode's own cards, then card-game cards chosen by hand (R10373000). §19.3 names them in
/// this order, and `jlards_pools_are_listed_in_the_spec` (crates/scans) prints the lines a change needs.
pub const DRAFT_POOL: &[&str] = &[
    // Jlore Jlards: a new card of the mode's own goes here, in the order of its number.
    "jlorejlards-008",
    "jlorejlards-009",
    "jlorejlards-010",
    "jlorejlards-011",
    "jlorejlards-012",
    "jlorejlards-014",
    "jlorejlards-015",
    "jlorejlards-016",
    "jlorejlards-017",
    "jlorejlards-018",
    "jlorejlards-019",
    "jlorejlards-020",
    "jlorejlards-021",
    "jlorejlards-022",
    "jlorejlards-023",
    "jlorejlards-024",
    "jlorejlards-025",
    "jlorejlards-026",
    "jlorejlards-027",
    "jlorejlards-028",
    "jlorejlards-029",
    "jlorejlards-030",
    "jlorejlards-031",
    "jlorejlards-032",
    "jlorejlards-033",
    "jlorejlards-034",
    "jlorejlards-035",
    "jlorejlards-036",
    "jlorejlards-037",
    "jlorejlards-038",
    // Core.
    "core-005",
    "core-006", // Mana Well: its mana comes every turn, whatever the hand gives
    "core-007", // Jewelosco Scarab: a second Buy in all but name
    "core-008",
    "core-009",
    "core-011",
    "core-012",
    "core-013",
    "core-014",
    "core-015",
    "core-016",
    "core-018", // Bread and Butter: unspent mana is Float, and most turns leave some
    "core-019",
    "core-020",
    "core-022",
    "core-026",
    "core-028", // Knockoff Temu Glowy Jelly Bean: Coppers in the library may turn Radiant
    "core-030",
    "core-032",
    "core-036",
    "core-037", // Gravedigger: takes back the best of what the deck has played
    "core-041",
    "core-043",
    "core-049",
    "core-050",
    "core-054",
    "core-056",
    "core-058",
    "core-060",
    "core-061",
    "core-062",
    "core-066",
    "core-067",
    "core-068",
    "core-069", // Call to Arms: Recruits the starting Acolytes
    "core-080", // Zao Gao: the hand is lost at the end of the turn anyway, so its discard is cheap
    "core-081",
    "core-086",
    "core-092",
    // Classic.
    "classic-005",
    "classic-006",
    "classic-010",
    "classic-013",
    "classic-016",
    "classic-017",
    "classic-019", // Lizard's Breath: the graveyard is often the largest pile here
    "classic-020",
    "classic-031", // Cookie Guild: Recruits the starting Acolytes
    "classic-032",
    "classic-040",
    "classic-045", // Nature Titan: an Acolyte pays its Tribute, and it draws
    "classic-051",
    "classic-073",
    "classic-081",
    "classic-082",
    "classic-083",
    // Classic+.
    "classicplus-001",
    "classicplus-002",
    "classicplus-006",
    "classicplus-010",
    "classicplus-012",
    "classicplus-020",
    "classicplus-025",
    "classicplus-028",
    "classicplus-038",
    "classicplus-046",
    "classicplus-056",
    "classicplus-057",
    "classicplus-059",
    "classicplus-064",
    "classicplus-067",
    "classicplus-068",
    "classicplus-078",
    // Meditative.
    "meditative-001",
    "meditative-002",
    "meditative-010",
    "meditative-013",
    "meditative-016",
    "meditative-024",
    "meditative-047",
    "meditative-056",
    "meditative-058",
    "meditative-061",
    "meditative-064",
    "meditative-066",
    "meditative-074",
    "meditative-092",
    "meditative-093",
    "meditative-094",
    // Meditative+.
    "meditativeplus-008",
    // Stinkyscape.
    "stinkyscape-001",
    "stinkyscape-002",
    "stinkyscape-003",
    "stinkyscape-029",
    "stinkyscape-031",
    "stinkyscape-072",
    "stinkyscape-073",
    "stinkyscape-085",
    "stinkyscape-091",
    "stinkyscape-135",
    "stinkyscape-158",
    "stinkyscape-168",
    // Training Grounds.
    "traininggrounds-002",
    "traininggrounds-003",
    "traininggrounds-004",
    "traininggrounds-006",
    "traininggrounds-009",
    "traininggrounds-010",
    "traininggrounds-011",
    "traininggrounds-012",
    "traininggrounds-013",
    "traininggrounds-014",
    "traininggrounds-015",
    "traininggrounds-016",
    "traininggrounds-017",
    "traininggrounds-018",
    "traininggrounds-019",
    "traininggrounds-021",
    "traininggrounds-023",
    "traininggrounds-026",
    "traininggrounds-027",
    "traininggrounds-031",
    "traininggrounds-032",
    "traininggrounds-033",
    "traininggrounds-034",
    "traininggrounds-035",
    "traininggrounds-036",
    "traininggrounds-038",
    // Stinkyscape+.
    "stinkyscapeplus-004",
    "stinkyscapeplus-021",
    "stinkyscapeplus-025",
    "stinkyscapeplus-027",
    "stinkyscapeplus-040",
    "stinkyscapeplus-064",
    "stinkyscapeplus-065",
    "stinkyscapeplus-073",
    "stinkyscapeplus-114",
    "stinkyscapeplus-119",
    "stinkyscapeplus-123",
    "stinkyscapeplus-125",
    "stinkyscapeplus-128",
    "stinkyscapeplus-130",
    // Felinors vs Humans.
    "felinorsvshumans-001",
    "felinorsvshumans-006",
    "felinorsvshumans-013",
    "felinorsvshumans-014",
    "felinorsvshumans-035",
    "felinorsvshumans-043",
    "felinorsvshumans-053",
    "felinorsvshumans-055",
    "felinorsvshumans-056",
    "felinorsvshumans-058",
    "felinorsvshumans-061",
    "felinorsvshumans-062",
    "felinorsvshumans-063",
    "felinorsvshumans-065",
    "felinorsvshumans-066",
    "felinorsvshumans-067",
    "felinorsvshumans-069",
    "felinorsvshumans-071",
    "felinorsvshumans-075",
    "felinorsvshumans-077",
    "felinorsvshumans-080",
    "felinorsvshumans-089",
    "felinorsvshumans-093",
    "felinorsvshumans-108",
    "felinorsvshumans-116",
    "felinorsvshumans-120",
    "felinorsvshumans-124",
    "felinorsvshumans-129",
    "felinorsvshumans-133",
    "felinorsvshumans-134", // Plagiarized: Second Draft: a bad hand for a new one, Resources cast as they are drawn
    "felinorsvshumans-136",
    "felinorsvshumans-137",
    "felinorsvshumans-138",
    "felinorsvshumans-148",
    "felinorsvshumans-149",
    "felinorsvshumans-162",
    "felinorsvshumans-172",
    "felinorsvshumans-177",
    "felinorsvshumans-178",
    "felinorsvshumans-193",
    "felinorsvshumans-195",
    "felinorsvshumans-197",
    // Stinkyscape++.
    "stinkyscapeplusplus-010",
    "stinkyscapeplusplus-043",
    // Vainglorious.
    "vainglorious-013",
    "vainglorious-017",
    "vainglorious-020",
    "vainglorious-022",
    "vainglorious-023",
    "vainglorious-024",
    "vainglorious-025",
    "vainglorious-032",
    "vainglorious-033",
    "vainglorious-034",
    "vainglorious-040",
    "vainglorious-068",
    "vainglorious-074",
    "vainglorious-084",
    "vainglorious-094",
    "vainglorious-130",
    "vainglorious-132",
    "vainglorious-203",
    "vainglorious-204",
    "vainglorious-206",
    // Vainglorious+.
    "vaingloriousplus-001",
    "vaingloriousplus-008",
    "vaingloriousplus-013",
    "vaingloriousplus-018",
    "vaingloriousplus-020",
];

pub struct ProphetCard {
    pub def_id: &'static str,
    pub price: i32,
}

const fn prophet(def_id: &'static str, price: i32) -> ProphetCard {
    ProphetCard { def_id, price }
}

/// The Prophet pool, cheapest first. The card still costs its mana to play.
pub const PROPHET_POOL: &[ProphetCard] = &[
    prophet("jlorejlards-040", 3),
    prophet("core-097", 3), // Zephrys: the perfect card for now, then it is gone
    prophet("core-053", 4),
    prophet("stinkyscape-088", 4),
    prophet("meditative-063", 5), // Skull of J'Nari: Units left in the hand take the field instead of the graveyard
    prophet("felinorsvshumans-078", 5),
    prophet("felinorsvshumans-070", 5),
    prophet("classicplus-019", 5),
    prophet("vainglorious-004", 5),
    prophet("stinkyscape-070", 6), // Z'Zoth: every Death the deck has had
    prophet("stinkyscape-071", 7), // A'Zoth: every Cry the deck has had, the Acolytes' Invokes among them
    prophet("stinkyscape-037", 7),
    prophet("classic-080", 7),
    prophet("meditative-007", 8),
    prophet("felinorsvshumans-192", 8),
    prophet("stinkyscapeplus-131", 9),
    prophet("felinorsvshumans-194", 10),
    prophet("stinkyscape-074", 11),
    prophet("jlorejlards-039", 15),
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

/// R10743000: the copies `deal_shop` dealt for `pile`, `None` when it names no dealt pile. Fixed piles
/// read their table; draft and Prophet piles read their card's rarity, as the dealing did.
pub fn dealt_copies_of(state: &GameState, pile: &Pile) -> Option<i32> {
    match pile.kind {
        PileKind::Resource => RESOURCE_PILES
            .iter()
            .find(|row| row.def_id == pile.def_id)
            .map(|row| row.copies),
        PileKind::Valor => VALOR_PILES
            .iter()
            .find(|row| row.def_id == pile.def_id)
            .map(|row| row.copies),
        PileKind::Draft => {
            crate::catalog::find_def(Some(state), &pile.def_id).map(|card| draft_copies_of(card.rarity))
        }
        PileKind::Prophet => {
            crate::catalog::find_def(Some(state), &pile.def_id).map(|card| prophet_copies_of(card.rarity))
        }
    }
}
