//! The mode's four complexity levels (§19.9, R10807000): what each plays with, and which draft cards it holds.
//!
//! Changing a row or a list re-deals its level's shops, so it raises `JLARDS_EDITION`, as a pool's change does.

use serde::Serialize;

use crate::config::{
    JLARDS_ACOLYTE_DEF_ID, JLARDS_COMPLEXITY_DEFAULT, JLARDS_DRAFT_MYTHIC_DEF_ID, JLARDS_RECRUITER_DEF_ID,
};
use crate::jlards::pool::DRAFT_POOL;

/// What one level plays with. The shop, the rewards, the view, the AI and the client all read this row.
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct LevelRules {
    pub complexity: u8,
    /// The starting deck's other card, beside its Coppers.
    pub starter: &'static str,
    /// Traps and Field Spells, and so the shop's minimum of one.
    pub permanents: bool,
    pub glory: bool,
    /// Radiant copies, in the shop and as the last Glory prize.
    pub radiant: bool,
    pub prophet: bool,
    /// The Calls to Chaos among the last Glory prizes.
    pub chaos: bool,
    /// The engine's rare rolls (R8190000), which make a Rush Token GIGA (R8190003) or a Drone Core the XXX
    /// (R8566018): cards no list of a level names.
    pub rare_rolls: bool,
}

pub const LEVELS: &[LevelRules] = &[
    LevelRules {
        complexity: 1,
        starter: JLARDS_RECRUITER_DEF_ID,
        permanents: false,
        glory: false,
        radiant: false,
        prophet: false,
        chaos: false,
        rare_rolls: false,
    },
    LevelRules {
        complexity: 2,
        starter: JLARDS_RECRUITER_DEF_ID,
        permanents: true,
        glory: true,
        radiant: false,
        prophet: false,
        chaos: false,
        rare_rolls: false,
    },
    LevelRules {
        complexity: 3,
        starter: JLARDS_RECRUITER_DEF_ID,
        permanents: true,
        glory: true,
        radiant: true,
        prophet: false,
        chaos: false,
        rare_rolls: false,
    },
    EVERYTHING,
];

/// Level 4: the whole mode, and any game recorded before there were levels.
const EVERYTHING: LevelRules = LevelRules {
    complexity: JLARDS_COMPLEXITY_DEFAULT,
    starter: JLARDS_ACOLYTE_DEF_ID,
    permanents: true,
    glory: true,
    radiant: true,
    prophet: true,
    chaos: true,
    rare_rolls: true,
};

/// `None` for a level there is not.
pub fn find_rules(complexity: u8) -> Option<&'static LevelRules> {
    LEVELS.iter().find(|rules| rules.complexity == complexity)
}

/// A game's level was checked as it was made, so an unknown one plays everything.
pub fn rules_of(complexity: u8) -> &'static LevelRules {
    find_rules(complexity).unwrap_or(&EVERYTHING)
}

/// The lowest level that deals `def_id` in a draft pile. A card in no list is level 4's alone, so one added to
/// the pool later is held back until somebody places it.
pub fn draft_level_of(def_id: &str) -> u8 {
    let lists = [(1, LEVEL_1), (2, LEVEL_2), (3, LEVEL_3)];
    lists
        .into_iter()
        .find(|(_, ids)| ids.contains(&def_id))
        .map_or(JLARDS_COMPLEXITY_DEFAULT, |(complexity, _)| complexity)
}

/// The cards `complexity`'s draft piles, and its Glory Discover, are taken from. Below level 4 Prophesized Jlore
/// is one, as it has no Prophet pile to be in and no other Mythic could be dealt.
pub fn draft_pool(complexity: u8) -> Vec<&'static str> {
    let prophet = rules_of(complexity).prophet;
    DRAFT_POOL
        .iter()
        .copied()
        .filter(|def_id| prophet || draft_level_of(def_id) <= complexity)
        .chain((!prophet).then_some(JLARDS_DRAFT_MYTHIC_DEF_ID))
        .collect()
}

/// Level 1's draft cards, in `DRAFT_POOL`'s order, and Prophesized Jlore.
const LEVEL_1: &[&str] = &[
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
    "jlorejlards-035",
    "core-005",
    "core-008",
    "core-011",
    "core-012",
    "core-013",
    "core-015",
    "core-016",
    "core-019",
    "core-020",
    "core-030",
    "core-032",
    "core-037",
    "core-043",
    "core-049",
    "core-061",
    "core-062",
    "core-068",
    "classic-019",
    "classic-032",
    "classic-040",
    "classicplus-020",
    "classicplus-025",
    "classicplus-056",
    "classicplus-057",
    "classicplus-059",
    "meditative-094",
    "traininggrounds-002",
    "traininggrounds-004",
    "traininggrounds-006",
    "traininggrounds-009",
    "traininggrounds-011",
    "traininggrounds-015",
    "traininggrounds-017",
    "traininggrounds-023",
    "traininggrounds-026",
    "traininggrounds-032",
    "traininggrounds-033",
    "traininggrounds-034",
    "felinorsvshumans-013",
    "felinorsvshumans-035",
    "felinorsvshumans-043",
    "felinorsvshumans-055",
    "felinorsvshumans-063",
    "felinorsvshumans-067",
    "felinorsvshumans-069",
    "felinorsvshumans-077",
    "felinorsvshumans-093",
    "felinorsvshumans-108",
    "felinorsvshumans-116",
    "felinorsvshumans-120",
    "felinorsvshumans-134",
    "felinorsvshumans-172",
    "felinorsvshumans-177",
    "stinkyscapeplusplus-010",
    "vainglorious-203",
    "vainglorious-204",
    "vainglorious-206",
    "vaingloriousplus-013",
    "jlorejlards-039",
];

/// What level 2 adds.
const LEVEL_2: &[&str] = &[
    "jlorejlards-034",
    "jlorejlards-036",
    "jlorejlards-037",
    "core-006",
    "core-009",
    "core-014",
    "core-018",
    "core-022",
    "core-036",
    "core-041",
    "core-050",
    "core-058",
    "core-060",
    "core-069",
    "core-080",
    "core-086",
    "core-092",
    "classic-005",
    "classic-006",
    "classic-010",
    "classic-013",
    "classic-016",
    "classic-017",
    "classic-020",
    "classic-031",
    "classic-045",
    "classic-051",
    "classic-073",
    "classic-081",
    "classic-082",
    "classic-083",
    "classicplus-006",
    "classicplus-010",
    "classicplus-028",
    "classicplus-046",
    "classicplus-064",
    "meditative-001",
    "meditative-002",
    "meditative-013",
    "meditative-024",
    "meditative-056",
    "meditative-064",
    "meditative-066",
    "meditative-092",
    "meditative-093",
    "meditativeplus-008",
    "stinkyscape-001",
    "stinkyscape-002",
    "stinkyscape-003",
    "stinkyscape-029",
    "stinkyscape-031",
    "stinkyscape-072",
    "stinkyscape-073",
    "stinkyscape-091",
    "stinkyscape-135",
    "stinkyscape-158",
    "stinkyscape-168",
    "traininggrounds-003",
    "traininggrounds-010",
    "traininggrounds-012",
    "traininggrounds-013",
    "traininggrounds-014",
    "traininggrounds-016",
    "traininggrounds-018",
    "traininggrounds-019",
    "traininggrounds-021",
    "traininggrounds-035",
    "stinkyscapeplus-021",
    "stinkyscapeplus-025",
    "stinkyscapeplus-027",
    "stinkyscapeplus-040",
    "stinkyscapeplus-114",
    "stinkyscapeplus-119",
    "stinkyscapeplus-123",
    "stinkyscapeplus-125",
    "felinorsvshumans-001",
    "felinorsvshumans-006",
    "felinorsvshumans-014",
    "felinorsvshumans-053",
    "felinorsvshumans-056",
    "felinorsvshumans-058",
    "felinorsvshumans-075",
    "felinorsvshumans-124",
    "felinorsvshumans-129",
    "felinorsvshumans-133",
    "felinorsvshumans-136",
    "felinorsvshumans-137",
    "felinorsvshumans-138",
    "felinorsvshumans-148",
    "felinorsvshumans-149",
    "felinorsvshumans-162",
    "felinorsvshumans-178",
    "felinorsvshumans-195",
    "felinorsvshumans-197",
    "stinkyscapeplusplus-043",
    "vainglorious-017",
    "vainglorious-020",
    "vainglorious-024",
    "vainglorious-025",
    "vainglorious-032",
    "vainglorious-033",
    "vainglorious-034",
    "vainglorious-040",
    "vainglorious-068",
    "vainglorious-084",
    "vaingloriousplus-018",
    "vaingloriousplus-020",
];

/// What level 3 adds.
const LEVEL_3: &[&str] = &[
    "core-026",
    "core-028",
    "core-066",
    "core-081",
    "meditative-061",
    "meditative-074",
    "traininggrounds-027",
    "traininggrounds-031",
];
