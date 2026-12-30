//! S+ #80 No Turning Back, The Last Voyage until #9652 (SPEC §8.12 row S+ #80; §6.1, §6.3; R3539000–R3539002,
//! R6216004, R7203020, R9652003, R9652010, R1).
//! Since #6216 the blueprints are twenty (R6216004). Each launch takes a random Dormant one since #10343
//! (R10343002; `script_before_10343` the weakest);
//! `script_before_6216` keeps the ten and the random launch, `script_before_7368` Cold Sun's (6)
//! (R6510000, R7368001), `script_before_7203` the five each of (4) to (7) before #7203 gave eight hulls
//! Stinkyscape+ pieces (R7203020). Every one comes on its full loadout (R9652010), (6) to
//! (8) mana of pieces (R10343002; (6) each since #9994, R9994000; `script_before_9994`); the three weakest came
//! (3), (2) and (1) lighter in `script_before_9652` (R9131005) and (1) each in `script_before_9131` (R8846001).
//! R9652003: its cost hook asks the declared `steepCost` until its owner has launched the declared `launches`
//! Starships this game (`launch_count`), and never of a Created copy.
//! The board exile reaches Dormant cards (`exile_board`, R3539002) and spares only a card no effect
//! reaches; ten of the twenty Terminus Starships are summoned holding fixed loadouts (`summon_starships`,
//! R3539001), sealed against a launch by hand (R3539000). One free launch (R1852006) comes at once, and
//! `launch_random_starship` (kept by `for_rest_of_game`, R3539002, R1861002, R4440053) repeats: the base
//! face at the start of each of its caster's turns from the next on (R5482002), the Radiant face at the end
//! of each, this turn's included. Both faces exile their caster's graveyard last (R5691003). Kept scripts
//! (R767000): `script_before_5691`, `script_before_5482` (base face's end-of-turn
//! launches from the next turn, R4783030), `script_v0_6_13h` (none at once, end of the cast turn too),
//! `script_v0_6_9n` (start of turn), `script_v0_6_6h` (one at once on both faces), `script_v0_6_4c` (older
//! loadouts, 5 to 12 mana).

use jackioh_engine::effects::exile_matching;
use jackioh_engine::prelude::*;

use crate::scripts::stinkyscape_plus::t_terminus_starship_ark_of_ashes::{
    ID as ARK_ID, PIECES as ARK_PIECES, PIECES_BEFORE_9994 as ARK_PIECES_BEFORE_9994,
};
use crate::scripts::stinkyscape_plus::t_terminus_starship_ashen_skiff::{
    ID as SKIFF_ID, PIECES as SKIFF_PIECES, PIECES_BEFORE_10343 as SKIFF_PIECES_BEFORE_10343, PIECES_BEFORE_9994 as SKIFF_PIECES_BEFORE_9994, PIECES_BEFORE_7203 as SKIFF_PIECES_BEFORE_7203,
};
use crate::scripts::stinkyscape_plus::t_terminus_starship_cinder_barge::{
    ID as BARGE_ID, PIECES as BARGE_PIECES, PIECES_BEFORE_10343 as BARGE_PIECES_BEFORE_10343, PIECES_BEFORE_9994 as BARGE_PIECES_BEFORE_9994, PIECES_BEFORE_7203 as BARGE_PIECES_BEFORE_7203,
};
use crate::scripts::stinkyscape_plus::t_terminus_starship_cold_exodus::{
    ID as EXODUS_ID, PIECES as EXODUS_PIECES,
};
use crate::scripts::stinkyscape_plus::t_terminus_starship_cold_sun::{
    ID as SUN_ID, PIECES as SUN_PIECES, PIECES_BEFORE_10343 as SUN_PIECES_BEFORE_10343, PIECES_BEFORE_9994 as SUN_PIECES_BEFORE_9994, PIECES_BEFORE_7368 as SUN_PIECES_BEFORE_7368,
};
use crate::scripts::stinkyscape_plus::t_terminus_starship_dusk_tender::{
    ID as TENDER_ID, PIECES as TENDER_PIECES, PIECES_BEFORE_10343 as TENDER_PIECES_BEFORE_10343, PIECES_BEFORE_9994 as TENDER_PIECES_BEFORE_9994, PIECES_BEFORE_7203 as TENDER_PIECES_BEFORE_7203,
};
use crate::scripts::stinkyscape_plus::t_terminus_starship_dying_ember::{
    ID as EMBER_ID, PIECES as EMBER_PIECES,
};
use crate::scripts::stinkyscape_plus::t_terminus_starship_entropys_wake::{
    ID as ENTROPY_ID, PIECES as ENTROPY_PIECES, PIECES_BEFORE_7203 as ENTROPY_PIECES_BEFORE_7203,
};
use crate::scripts::stinkyscape_plus::t_terminus_starship_farthest_shore::{
    ID as SHORE_ID, PIECES as SHORE_PIECES,
};
use crate::scripts::stinkyscape_plus::t_terminus_starship_final_ferry::{
    ID as FERRY_ID, PIECES as FERRY_PIECES, PIECES_BEFORE_10343 as FERRY_PIECES_BEFORE_10343, PIECES_BEFORE_9994 as FERRY_PIECES_BEFORE_9994, PIECES_BEFORE_7203 as FERRY_PIECES_BEFORE_7203,
};
use crate::scripts::stinkyscape_plus::t_terminus_starship_final_harvest::{
    ID as HARVEST_ID, PIECES as HARVEST_PIECES, PIECES_BEFORE_10343 as HARVEST_PIECES_BEFORE_10343, PIECES_BEFORE_9994 as HARVEST_PIECES_BEFORE_9994,
};
use crate::scripts::stinkyscape_plus::t_terminus_starship_grave_horizon::{
    ID as HORIZON_ID, PIECES as HORIZON_PIECES, PIECES_BEFORE_10343 as HORIZON_PIECES_BEFORE_10343, PIECES_BEFORE_9994 as HORIZON_PIECES_BEFORE_9994,
};
use crate::scripts::stinkyscape_plus::t_terminus_starship_heat_death_pilgrim::{
    ID as PILGRIM_ID, PIECES as PILGRIM_PIECES,
};
use crate::scripts::stinkyscape_plus::t_terminus_starship_last_light::{
    ID as LIGHT_ID, PIECES as LIGHT_PIECES, PIECES_BEFORE_10343 as LIGHT_PIECES_BEFORE_10343, PIECES_BEFORE_9994 as LIGHT_PIECES_BEFORE_9994, PIECES_BEFORE_7203 as LIGHT_PIECES_BEFORE_7203,
};
use crate::scripts::stinkyscape_plus::t_terminus_starship_long_goodbye::{
    ID as GOODBYE_ID, PIECES as GOODBYE_PIECES, PIECES_BEFORE_10343 as GOODBYE_PIECES_BEFORE_10343, PIECES_BEFORE_9994 as GOODBYE_PIECES_BEFORE_9994,
};
use crate::scripts::stinkyscape_plus::t_terminus_starship_nightfall_covenant::{
    ID as COVENANT_ID, PIECES as COVENANT_PIECES, PIECES_BEFORE_10343 as COVENANT_PIECES_BEFORE_10343, PIECES_BEFORE_9994 as COVENANT_PIECES_BEFORE_9994, PIECES_BEFORE_7203 as COVENANT_PIECES_BEFORE_7203,
};
use crate::scripts::stinkyscape_plus::t_terminus_starship_omega_drift::{
    ID as DRIFT_ID, PIECES as DRIFT_PIECES, PIECES_BEFORE_9994 as DRIFT_PIECES_BEFORE_9994,
};
use crate::scripts::stinkyscape_plus::t_terminus_starship_red_giant_requiem::{
    ID as REQUIEM_ID, PIECES as REQUIEM_PIECES, PIECES_BEFORE_10343 as REQUIEM_PIECES_BEFORE_10343, PIECES_BEFORE_9994 as REQUIEM_PIECES_BEFORE_9994, PIECES_BEFORE_7203 as REQUIEM_PIECES_BEFORE_7203,
};
use crate::scripts::stinkyscape_plus::t_terminus_starship_starless_hymn::{
    ID as HYMN_ID, PIECES as HYMN_PIECES, PIECES_BEFORE_10343 as HYMN_PIECES_BEFORE_10343, PIECES_BEFORE_9994 as HYMN_PIECES_BEFORE_9994,
};
use crate::scripts::stinkyscape_plus::t_terminus_starship_vacuum_psalm::{
    ID as PSALM_ID, PIECES as PSALM_PIECES,
};

pub const ID: &str = "stinkyscapeplus-080";

/// R3539001, R6216004, R10343002: the twenty Terminus Starships, each hull with its fixed loadout of (6) to (8)
/// mana of Pieces.
pub const TERMINUS_STARSHIPS: [(&str, &[&str]); 20] = [
    (ARK_ID, ARK_PIECES),
    (DRIFT_ID, DRIFT_PIECES),
    (EXODUS_ID, EXODUS_PIECES),
    (EMBER_ID, EMBER_PIECES),
    (PILGRIM_ID, PILGRIM_PIECES),
    (SHORE_ID, SHORE_PIECES),
    (PSALM_ID, PSALM_PIECES),
    (ENTROPY_ID, ENTROPY_PIECES),
    (REQUIEM_ID, REQUIEM_PIECES),
    (COVENANT_ID, COVENANT_PIECES),
    (LIGHT_ID, LIGHT_PIECES),
    (HORIZON_ID, HORIZON_PIECES),
    (GOODBYE_ID, GOODBYE_PIECES),
    (SUN_ID, SUN_PIECES),
    (HARVEST_ID, HARVEST_PIECES),
    (HYMN_ID, HYMN_PIECES),
    (SKIFF_ID, SKIFF_PIECES),
    (FERRY_ID, FERRY_PIECES),
    (TENDER_ID, TENDER_PIECES),
    (BARGE_ID, BARGE_PIECES),
];

/// R767000: the twenty from issue #9994 until issue #10343, each on (6) mana of Pieces (R9994000).
pub const TERMINUS_STARSHIPS_BEFORE_10343: [(&str, &[&str]); 20] = [
    (ARK_ID, ARK_PIECES),
    (DRIFT_ID, DRIFT_PIECES),
    (EXODUS_ID, EXODUS_PIECES),
    (EMBER_ID, EMBER_PIECES),
    (PILGRIM_ID, PILGRIM_PIECES),
    (SHORE_ID, SHORE_PIECES),
    (PSALM_ID, PSALM_PIECES),
    (ENTROPY_ID, ENTROPY_PIECES),
    (REQUIEM_ID, REQUIEM_PIECES_BEFORE_10343),
    (COVENANT_ID, COVENANT_PIECES_BEFORE_10343),
    (LIGHT_ID, LIGHT_PIECES_BEFORE_10343),
    (HORIZON_ID, HORIZON_PIECES_BEFORE_10343),
    (GOODBYE_ID, GOODBYE_PIECES_BEFORE_10343),
    (SUN_ID, SUN_PIECES_BEFORE_10343),
    (HARVEST_ID, HARVEST_PIECES_BEFORE_10343),
    (HYMN_ID, HYMN_PIECES_BEFORE_10343),
    (SKIFF_ID, SKIFF_PIECES_BEFORE_10343),
    (FERRY_ID, FERRY_PIECES_BEFORE_10343),
    (TENDER_ID, TENDER_PIECES_BEFORE_10343),
    (BARGE_ID, BARGE_PIECES_BEFORE_10343),
];

/// R767000: the twenty from issue #7203 until issue #9994, two of (5), six of (6), eight of (7) and four of (8).
pub const TERMINUS_STARSHIPS_BEFORE_9994: [(&str, &[&str]); 20] = [
    (ARK_ID, ARK_PIECES_BEFORE_9994),
    (DRIFT_ID, DRIFT_PIECES_BEFORE_9994),
    (EXODUS_ID, EXODUS_PIECES),
    (EMBER_ID, EMBER_PIECES),
    (PILGRIM_ID, PILGRIM_PIECES),
    (SHORE_ID, SHORE_PIECES),
    (PSALM_ID, PSALM_PIECES),
    (ENTROPY_ID, ENTROPY_PIECES),
    (REQUIEM_ID, REQUIEM_PIECES_BEFORE_9994),
    (COVENANT_ID, COVENANT_PIECES_BEFORE_9994),
    (LIGHT_ID, LIGHT_PIECES_BEFORE_9994),
    (HORIZON_ID, HORIZON_PIECES_BEFORE_9994),
    (GOODBYE_ID, GOODBYE_PIECES_BEFORE_9994),
    (SUN_ID, SUN_PIECES_BEFORE_9994),
    (HARVEST_ID, HARVEST_PIECES_BEFORE_9994),
    (HYMN_ID, HYMN_PIECES_BEFORE_9994),
    (SKIFF_ID, SKIFF_PIECES_BEFORE_9994),
    (FERRY_ID, FERRY_PIECES_BEFORE_9994),
    (TENDER_ID, TENDER_PIECES_BEFORE_9994),
    (BARGE_ID, BARGE_PIECES_BEFORE_9994),
];

/// R767000, R6216004: the twenty from issue #6216 until issue #7203, five each of (4) to (7) (Cold Sun's (6)
/// until #7368 is `blueprints_before_7368`'s); the kept scripts here and in `c155_the_far_vagabond` summon
/// from it.
pub const TERMINUS_STARSHIPS_BEFORE_7203: [(&str, &[&str]); 20] = [
    (LIGHT_ID, LIGHT_PIECES_BEFORE_7203),
    (SKIFF_ID, SKIFF_PIECES_BEFORE_7203),
    (FERRY_ID, FERRY_PIECES_BEFORE_7203),
    (TENDER_ID, TENDER_PIECES_BEFORE_7203),
    (BARGE_ID, BARGE_PIECES_BEFORE_7203),
    (ARK_ID, ARK_PIECES_BEFORE_9994),
    (ENTROPY_ID, ENTROPY_PIECES_BEFORE_7203),
    (REQUIEM_ID, REQUIEM_PIECES_BEFORE_7203),
    (DRIFT_ID, DRIFT_PIECES_BEFORE_9994),
    (COVENANT_ID, COVENANT_PIECES_BEFORE_7203),
    (EMBER_ID, EMBER_PIECES),
    (PILGRIM_ID, PILGRIM_PIECES),
    (EXODUS_ID, EXODUS_PIECES),
    (SHORE_ID, SHORE_PIECES),
    (PSALM_ID, PSALM_PIECES),
    (HORIZON_ID, HORIZON_PIECES_BEFORE_9994),
    (GOODBYE_ID, GOODBYE_PIECES_BEFORE_9994),
    (SUN_ID, SUN_PIECES_BEFORE_9994),
    (HARVEST_ID, HARVEST_PIECES_BEFORE_9994),
    (HYMN_ID, HYMN_PIECES_BEFORE_9994),
];

/// R767000: the ten before #6216 (5 or 6 mana of Pieces); the kept scripts here and in `c155_the_far_vagabond`
/// summon from it.
pub const TERMINUS_STARSHIPS_BEFORE_6216: [(&str, &[&str]); 10] = [
    (ARK_ID, ARK_PIECES_BEFORE_9994),
    (EMBER_ID, EMBER_PIECES),
    (PILGRIM_ID, PILGRIM_PIECES),
    (ENTROPY_ID, ENTROPY_PIECES_BEFORE_7203),
    (REQUIEM_ID, REQUIEM_PIECES_BEFORE_7203),
    (EXODUS_ID, EXODUS_PIECES),
    (DRIFT_ID, DRIFT_PIECES_BEFORE_9994),
    (SHORE_ID, SHORE_PIECES),
    (COVENANT_ID, COVENANT_PIECES_BEFORE_7203),
    (PSALM_ID, PSALM_PIECES),
];

/// R767000: the loadouts through v0.6.4c (5 to 12 mana); `script_v0_6_4c` here and in
/// `c155_the_far_vagabond` summon from it.
pub const TERMINUS_STARSHIPS_V0_6_4C: [(&str, &[&str]); 10] = [
    (ARK_ID, ARK_PIECES_BEFORE_9994),
    (EMBER_ID, EMBER_PIECES),
    (
        PILGRIM_ID,
        &[
            "stinkyscape-108",
            "stinkyscape-107",
            "stinkyscape-043",
            "stinkyscape-122",
        ],
    ),
    (
        ENTROPY_ID,
        &[
            "stinkyscape-105",
            "stinkyscape-057",
            "stinkyscape-038",
            "stinkyscape-098",
        ],
    ),
    (
        REQUIEM_ID,
        &["stinkyscape-060", "stinkyscape-108", "stinkyscape-133"],
    ),
    (
        EXODUS_ID,
        &[
            "stinkyscape-175",
            "stinkyscape-104",
            "stinkyscape-132",
            "stinkyscape-054",
        ],
    ),
    (
        DRIFT_ID,
        &[
            "stinkyscape-058",
            "stinkyscape-106",
            "stinkyscape-136",
            "stinkyscape-107",
        ],
    ),
    (
        SHORE_ID,
        &[
            "stinkyscape-059",
            "stinkyscape-090",
            "stinkyscape-093",
            "stinkyscape-133",
            "stinkyscape-043",
        ],
    ),
    (
        COVENANT_ID,
        &[
            "stinkyscape-061",
            "stinkyscape-056",
            "stinkyscape-122",
            "stinkyscape-038",
            "stinkyscape-049",
        ],
    ),
    (
        PSALM_ID,
        &["stinkyscape-060", "stinkyscape-058", "stinkyscape-061"],
    ),
];

/// R8846001: how many, the weakest first, come lighter.
const LIGHTER_STARSHIPS: i32 = 3;

/// R8846001: each hull's loadout with (1) less mana of Pieces, in `TERMINUS_STARSHIPS`'s order: it leaves out
/// its last (1) Piece, or, with none or one other, a weapon is a mark lower (Vacuum Psalm: AP Rounds for Flak mk3).
pub const LIGHTER_LOADOUTS: [(&str, &[&str]); 20] = [
    (ARK_ID, &["stinkyscape-093", "stinkyscape-132"]),
    (DRIFT_ID, &["stinkyscape-054", "stinkyscape-106"]),
    (EXODUS_ID, &["stinkyscape-104", "stinkyscape-054"]),
    (
        EMBER_ID,
        &["stinkyscape-090", "stinkyscape-048", "stinkyscape-049"],
    ),
    (PILGRIM_ID, &["stinkyscape-108", "stinkyscape-107"]),
    (SHORE_ID, &["stinkyscape-059", "stinkyscape-133"]),
    (
        PSALM_ID,
        &["stinkyscape-052", "stinkyscape-050", "stinkyscape-100"],
    ),
    (ENTROPY_ID, &["stinkyscape-105", "stinkyscape-057"]),
    (REQUIEM_ID, &["stinkyscape-060", "stinkyscapeplus-150"]),
    (COVENANT_ID, &["stinkyscape-061", "stinkyscapeplus-152"]),
    (LIGHT_ID, &["stinkyscapeplusplus-033", "stinkyscapeplus-147"]),
    (HORIZON_ID, &["stinkyscapeplusplus-006", "stinkyscape-053"]),
    (GOODBYE_ID, &["stinkyscapeplusplus-035", "stinkyscape-052"]),
    (SUN_ID, &["stinkyscapeplusplus-038", "stinkyscape-054"]),
    (HARVEST_ID, &["stinkyscapeplusplus-017", "stinkyscape-056"]),
    (HYMN_ID, &["stinkyscape-108", "stinkyscape-055"]),
    (
        SKIFF_ID,
        &["stinkyscapeplusplus-005", "stinkyscape-093", "stinkyscapeplus-147"],
    ),
    (
        FERRY_ID,
        &["stinkyscapeplusplus-001", "stinkyscape-049", "stinkyscapeplus-011"],
    ),
    (
        TENDER_ID,
        &[
            "stinkyscapeplusplus-032",
            "stinkyscapeplus-153",
            "stinkyscapeplus-015",
        ],
    ),
    (
        BARGE_ID,
        &["stinkyscape-050", "stinkyscape-052", "stinkyscapeplus-151"],
    ),
];

/// R9131005: each hull's loadout with (2) less mana, in the same order: pieces left out or a mark lower, rounds for
/// the last of a weapon with no lower mark.
pub const LOADOUTS_2_LIGHTER: [(&str, &[&str]); 20] = [
    (ARK_ID, &["stinkyscape-093", "stinkyscape-098"]),
    (DRIFT_ID, &["stinkyscape-050", "stinkyscape-106"]),
    (EXODUS_ID, &["stinkyscape-175", "stinkyscape-054"]),
    (EMBER_ID, &["stinkyscape-090", "stinkyscape-049"]),
    (PILGRIM_ID, &["stinkyscape-108", "stinkyscape-122"]),
    (SHORE_ID, &["stinkyscape-055", "stinkyscape-133"]),
    (PSALM_ID, &["stinkyscape-052", "stinkyscape-050"]),
    (ENTROPY_ID, &["stinkyscape-057", "stinkyscapeplus-149"]),
    (REQUIEM_ID, &["stinkyscape-060", "stinkyscape-133"]),
    (COVENANT_ID, &["stinkyscape-061", "stinkyscape-122"]),
    (LIGHT_ID, &["stinkyscapeplusplus-033", "stinkyscapeplus-146"]),
    (HORIZON_ID, &["stinkyscape-057", "stinkyscape-049"]),
    (GOODBYE_ID, &["stinkyscapeplusplus-035", "stinkyscape-100"]),
    (SUN_ID, &["stinkyscapeplusplus-038", "stinkyscape-050"]),
    (HARVEST_ID, &["stinkyscapeplusplus-017", "stinkyscape-052"]),
    (HYMN_ID, &["stinkyscape-108", "stinkyscape-051"]),
    (SKIFF_ID, &["stinkyscapeplusplus-005", "stinkyscapeplus-148"]),
    (FERRY_ID, &["stinkyscapeplusplus-001", "stinkyscapeplus-011", "stinkyscapeplus-012"]),
    (TENDER_ID, &["stinkyscapeplusplus-032", "stinkyscape-100", "stinkyscapeplus-153"]),
    (BARGE_ID, &["stinkyscape-050", "stinkyscapeplus-151", "stinkyscapeplus-014"]),
];

pub const LOADOUTS_3_LIGHTER: [(&str, &[&str]); 20] = [
    (ARK_ID, &["stinkyscape-098", "stinkyscape-133"]),
    (DRIFT_ID, &["stinkyscape-106", "stinkyscape-100"]),
    (EXODUS_ID, &["stinkyscape-175", "stinkyscape-104"]),
    (EMBER_ID, &["stinkyscape-090", "stinkyscape-048"]),
    (PILGRIM_ID, &["stinkyscape-107", "stinkyscape-122"]),
    (SHORE_ID, &["stinkyscape-051", "stinkyscape-133"]),
    (PSALM_ID, &["stinkyscape-052", "stinkyscape-100"]),
    (ENTROPY_ID, &["stinkyscape-105", "stinkyscapeplus-149"]),
    (REQUIEM_ID, &["stinkyscape-056", "stinkyscape-133"]),
    (COVENANT_ID, &["stinkyscape-057", "stinkyscape-122"]),
    (LIGHT_ID, &["stinkyscapeplusplus-033", "stinkyscape-098"]),
    (HORIZON_ID, &["stinkyscape-053", "stinkyscape-049"]),
    (GOODBYE_ID, &["stinkyscape-056", "stinkyscape-100"]),
    (SUN_ID, &["stinkyscapeplusplus-038", "stinkyscape-100"]),
    (HARVEST_ID, &["stinkyscapeplusplus-017", "stinkyscape-100"]),
    (HYMN_ID, &["stinkyscape-108", "stinkyscape-100"]),
    (SKIFF_ID, &["stinkyscapeplusplus-005", "stinkyscapeplus-147"]),
    (FERRY_ID, &["stinkyscapeplusplus-001", "stinkyscapeplus-011"]),
    (TENDER_ID, &["stinkyscapeplusplus-032", "stinkyscapeplus-153"]),
    (BARGE_ID, &["stinkyscape-050", "stinkyscapeplus-151"]),
];

/// The twenty on their full loadouts.
pub fn blueprints() -> Vec<StarshipBlueprint> {
    blueprints_of(&TERMINUS_STARSHIPS)
}

/// R767000: the twenty until issue #10343 (R10343002).
pub fn blueprints_before_10343() -> Vec<StarshipBlueprint> {
    blueprints_of(&TERMINUS_STARSHIPS_BEFORE_10343)
}

/// R767000: the twenty until issue #9994 (R9994000).
pub fn blueprints_before_9994() -> Vec<StarshipBlueprint> {
    blueprints_of(&TERMINUS_STARSHIPS_BEFORE_9994)
}

/// R8846001: with the lighter loadouts too.
fn blueprints_with_lighter() -> Vec<StarshipBlueprint> {
    blueprints_before_9994()
        .into_iter()
        .zip(blueprints_of(&LIGHTER_LOADOUTS))
        .map(|(full, light)| StarshipBlueprint {
            lighter: Some(light.pieces),
            weakened: None,
            ..full
        })
        .collect()
}

fn blueprints_weakened() -> Vec<StarshipBlueprint> {
    let lighter = [&LOADOUTS_3_LIGHTER, &LOADOUTS_2_LIGHTER, &LIGHTER_LOADOUTS].map(|table| blueprints_of(table));
    blueprints_before_9994()
        .into_iter()
        .enumerate()
        .map(|(at, full)| StarshipBlueprint {
            weakened: Some(lighter.iter().map(|table| table[at].pieces.clone()).collect()),
            ..full
        })
        .collect()
}

/// R767000: the ten before #6216.
pub fn blueprints_before_6216() -> Vec<StarshipBlueprint> {
    blueprints_of(&TERMINUS_STARSHIPS_BEFORE_6216)
}

/// R767000: the twenty until issue #7203 (R7203020).
pub fn blueprints_before_7203() -> Vec<StarshipBlueprint> {
    blueprints_of(&TERMINUS_STARSHIPS_BEFORE_7203)
}

/// R767000: the twenty until issue #7368, Cold Sun holding Beam mk4.
pub fn blueprints_before_7368() -> Vec<StarshipBlueprint> {
    let mut table = TERMINUS_STARSHIPS_BEFORE_7203;
    for entry in &mut table {
        if entry.0 == SUN_ID {
            entry.1 = SUN_PIECES_BEFORE_7368;
        }
    }
    blueprints_of(&table)
}

pub fn blueprints_of(table: &[(&str, &[&str])]) -> Vec<StarshipBlueprint> {
    table
        .iter()
        .map(|(id, pieces)| StarshipBlueprint {
            def_id: (*id).to_string(),
            pieces: pieces.iter().map(|piece| (*piece).to_string()).collect(),
            lighter: None,
            weakened: None,
        })
        .collect()
}

/// Every hull of the twenty, which holds the ten before #6216 too; the twenty before #7203 are the same hulls.
fn hull_ids() -> Vec<String> {
    TERMINUS_STARSHIPS
        .iter()
        .map(|(id, _)| (*id).to_string())
        .collect()
}

/// R3539000: both faces print Dormant, the hull and the seal: it can't be launched by hand.
pub fn terminus_hull() -> CardScripts {
    let face = Script {
        static_flags: Some(StaticFlags {
            slumber: Some(SlumberText::default()),
            starship_hull: Some(true),
            no_hand_launch: Some(true),
            ..StaticFlags::default()
        }),
        ..Script::default()
    };
    CardScripts {
        base: face.clone(),
        radiant: face,
    }
}

/// The badge of the end-of-turn launch.
const BADGE: &str = "End of turn: Launch a random Terminus Starship.";
/// The badge of a start-of-turn launch (base face since #5482, R5482002; both faces through v0.6.9n).
const BADGE_START: &str = "Start of turn: Launch a random Terminus Starship.";
/// R6216004: the badges of the weakest-first launches.
const BADGE_WEAKEST: &str = "End of turn: Launch your weakest Terminus Starship.";
const BADGE_WEAKEST_START: &str = "Start of turn: Launch your weakest Terminus Starship.";

/// R4783030: the key of the turn the base face was cast on, carried in its rest-of-game launch's data.
const CAST_TURN: &str = "castTurn";

/// When the rest-of-game launch comes: every end of turn, every end of turn after the cast turn (R4783030),
/// or every start of turn from the next on (R5482002).
#[derive(Clone, Copy)]
enum Launches {
    EndOfTurn,
    EndOfLaterTurns,
    StartOfTurn,
}

/// One face: `radiant` also exiles the opponent's board, `graveyard` its caster's graveyard, `launch_now`
/// launches one at once, `launches` is when the rest-of-game launch comes, `weakest` launches the weakest
/// each time (R6216004) rather than any.
fn voyage(
    radiant: bool,
    graveyard: bool,
    launch_now: bool,
    launches: Launches,
    blueprints: fn() -> Vec<StarshipBlueprint>,
    weakest: bool,
) -> Script {
    let (badge, badge_start) = if weakest {
        (BADGE_WEAKEST, BADGE_WEAKEST_START)
    } else {
        (BADGE, BADGE_START)
    };
    Script {
        cry: Some(hook(move |ctx| {
            let starships = param(ctx, "starships");
            let mut effects = vec![
                exile_hand(json_as(json!({}))),
                exile_bottom_of_library(json_as(json!({
                    "count": zone_cards(&*ctx.state, ctx.controller, OffFieldZone::Library).len(),
                }))),
                exile_board(json_as(json!({}))),
            ];
            if radiant {
                effects.push(exile_board(json_as(json!({ "player": "enemy" }))));
            }
            if graveyard {
                effects.push(exile_matching(json_as(
                    json!({ "zones": ["graveyard"], "player": "self" }),
                )));
            }
            let blueprints = blueprints();
            let lighter = blueprints
                .iter()
                .any(|blueprint| blueprint.lighter.is_some() || blueprint.weakened.is_some())
                .then_some(LIGHTER_STARSHIPS);
            effects.push(summon_starships(SummonStarshipsArgs {
                blueprints,
                count: starships,
                lighter,
                ..SummonStarshipsArgs::default()
            }));
            if launch_now {
                effects.push(launch_random_starship(json_as(json!({
                    "hulls": hull_ids(),
                    "weakest": weakest,
                }))));
            }
            effects.push(for_rest_of_game(json_as(match launches {
                Launches::EndOfTurn => json!({ "step": "launch", "label": badge, "atEnd": true }),
                Launches::EndOfLaterTurns => json!({
                    "step": "launch",
                    "label": badge,
                    "atEnd": true,
                    "data": { "castTurn": ctx.state.turn },
                }),
                Launches::StartOfTurn => json!({ "step": "launch", "label": badge_start }),
            })));
            effects
        })),
        // R4783030: an end of turn on the turn the base face was cast on launches nothing.
        delayed: Some(hook(move |ctx| {
            if ctx.data.get(CAST_TURN).and_then(Value::as_i64) == Some(i64::from(ctx.state.turn)) {
                return Vec::new();
            }
            vec![launch_random_starship(json_as(json!({
                "hulls": hull_ids(),
                "weakest": weakest,
            })))]
        })),
        ..Script::default()
    }
}

/// R9652003: whether it is at its printed cost.
fn at_printed_cost(state: &GameState, instance: &CardInstance, owner: PlayerId) -> bool {
    is_created(instance) || launch_count(state, owner) >= param(&args_of(state, instance), "launches")
}

fn args_of<'a>(state: &'a GameState, instance: &'a CardInstance) -> HookArgs<'a> {
    HookArgs { state, self_: instance, radiant: instance.radiant }
}

/// R9652003: `steepCost` in the hand, or a graveyard it can be played from, until then.
fn steep_cost() -> CostHook {
    cost_hook(|CostArgs { state, instance }| {
        let printed = query_cost(def_of(Some(state), ID));
        let at = &instance.zone;
        let for_play = matches!(at, Zone::Hand { .. })
            || (matches!(at, Zone::Graveyard { .. }) && playable_from_graveyard(state, instance));
        if !for_play || at_printed_cost(state, instance, at.player()) {
            return printed;
        }
        param(&args_of(state, instance), "steepCost")
    })
}

/// R9023000: the launches it still asks for; a Created copy asks for none.
fn launches_shown() -> PreviewHook {
    crate::live_counts::in_hand(|ctx| {
        (!is_created(ctx.self_)).then(|| {
            crate::live_counts::of_goal(
                "you've launched",
                launch_count(ctx.state, ctx.controller),
                param(ctx, "launches"),
            )
        })
    })
}

/// R9652003, R9023000: its steep cost and the launches it asks for.
fn priced(face: Script) -> Script {
    Script {
        cost: Some(steep_cost()),
        static_flags: Some(StaticFlags { counts_launches: Some(true), ..StaticFlags::default() }),
        preview: Some(launches_shown()),
        ..face
    }
}

/// R5482002: the base face launches one now and one at the start of each of its caster's turns; R6216004: the
/// weakest each time when `weakest`, a random one otherwise (R10343002).
fn voyages(blueprints: fn() -> Vec<StarshipBlueprint>, weakest: bool) -> CardScripts {
    CardScripts {
        base: voyage(false, true, true, Launches::StartOfTurn, blueprints, weakest),
        radiant: voyage(true, true, true, Launches::EndOfTurn, blueprints, weakest),
    }
}

pub fn script() -> CardScripts {
    let CardScripts { base, radiant } = voyages(blueprints, false);
    CardScripts { base: priced(base), radiant: priced(radiant) }
}

/// R767000: before #10343, (6) mana of pieces each and the weakest launched (R10343002).
pub fn script_before_10343() -> CardScripts {
    let CardScripts { base, radiant } = voyages(blueprints_before_10343, true);
    CardScripts { base: priced(base), radiant: priced(radiant) }
}

/// R767000: before #9994, the loadouts of (5) to (8) (R9994000).
pub fn script_before_9994() -> CardScripts {
    let CardScripts { base, radiant } = script_before_8846();
    CardScripts { base: priced(base), radiant: priced(radiant) }
}

/// R767000: before #9652, the first three to launch weakened (R9131005), at its printed cost.
pub fn script_before_9652() -> CardScripts {
    CardScripts {
        // R5482002: the base face launches one now and one at the start of each of its caster's turns;
        // R6216004: of the twenty, the weakest each time.
        base: voyage(
            false,
            true,
            true,
            Launches::StartOfTurn,
            blueprints_weakened,
            true,
        ),
        radiant: voyage(
            true,
            true,
            true,
            Launches::EndOfTurn,
            blueprints_weakened,
            true,
        ),
    }
}

/// R767000: before #9131, each (1) lighter (R8846001).
pub fn script_before_9131() -> CardScripts {
    CardScripts {
        // R5482002: the base face launches one now and one at the start of each of its caster's turns;
        // R6216004: of the twenty, the weakest each time.
        base: voyage(
            false,
            true,
            true,
            Launches::StartOfTurn,
            blueprints_with_lighter,
            true,
        ),
        radiant: voyage(
            true,
            true,
            true,
            Launches::EndOfTurn,
            blueprints_with_lighter,
            true,
        ),
    }
}

/// R767000: before #8846, and its Cry again from #9652 to #9994 (R9652010).
pub fn script_before_8846() -> CardScripts {
    voyages(blueprints_before_9994, true)
}

/// R767000: until issue #7203, five hulls each of (4) to (7) (R7203020).
pub fn script_before_7203() -> CardScripts {
    CardScripts {
        base: voyage(false, true, true, Launches::StartOfTurn, blueprints_before_7203, true),
        radiant: voyage(true, true, true, Launches::EndOfTurn, blueprints_before_7203, true),
    }
}

/// R767000: until issue #7368, Cold Sun holding (6) (R7368001).
pub fn script_before_7368() -> CardScripts {
    CardScripts {
        base: voyage(false, true, true, Launches::StartOfTurn, blueprints_before_7368, true),
        radiant: voyage(true, true, true, Launches::EndOfTurn, blueprints_before_7368, true),
    }
}

/// R767000: before #6216: the ten, a random one launched each time.
pub fn script_before_6216() -> CardScripts {
    CardScripts {
        base: voyage(
            false,
            true,
            true,
            Launches::StartOfTurn,
            blueprints_before_6216,
            false,
        ),
        radiant: voyage(
            true,
            true,
            true,
            Launches::EndOfTurn,
            blueprints_before_6216,
            false,
        ),
    }
}

/// R767000: before #5691.
pub fn script_before_5691() -> CardScripts {
    CardScripts {
        base: voyage(
            false,
            false,
            true,
            Launches::StartOfTurn,
            blueprints_before_6216,
            false,
        ),
        radiant: voyage(
            true,
            false,
            true,
            Launches::EndOfTurn,
            blueprints_before_6216,
            false,
        ),
    }
}

/// R767000: replays through #5482, whose base face launched at once and at each end of turn after the cast
/// turn (R4783030).
pub fn script_before_5482() -> CardScripts {
    CardScripts {
        base: voyage(
            false,
            false,
            true,
            Launches::EndOfLaterTurns,
            blueprints_before_6216,
            false,
        ),
        radiant: voyage(
            true,
            false,
            true,
            Launches::EndOfTurn,
            blueprints_before_6216,
            false,
        ),
    }
}

/// R767000: replays after v0.6.9n through v0.6.13h: no launch at once, one at each end of turn, the cast
/// turn's included (R4783030).
pub fn script_v0_6_13h() -> CardScripts {
    CardScripts {
        base: voyage(
            false,
            false,
            false,
            Launches::EndOfTurn,
            blueprints_before_6216,
            false,
        ),
        radiant: voyage(
            true,
            false,
            true,
            Launches::EndOfTurn,
            blueprints_before_6216,
            false,
        ),
    }
}

/// R767000: replays after v0.6.6h through v0.6.9n: a launch at each start of turn from the next.
pub fn script_v0_6_9n() -> CardScripts {
    CardScripts {
        base: voyage(
            false,
            false,
            false,
            Launches::StartOfTurn,
            blueprints_before_6216,
            false,
        ),
        radiant: voyage(
            true,
            false,
            true,
            Launches::StartOfTurn,
            blueprints_before_6216,
            false,
        ),
    }
}

/// R767000: replays after v0.6.4c through v0.6.6h: the base face also launched one at once.
pub fn script_v0_6_6h() -> CardScripts {
    CardScripts {
        base: voyage(
            false,
            false,
            true,
            Launches::StartOfTurn,
            blueprints_before_6216,
            false,
        ),
        radiant: voyage(
            true,
            false,
            true,
            Launches::StartOfTurn,
            blueprints_before_6216,
            false,
        ),
    }
}

pub fn blueprints_v0_6_4c() -> Vec<StarshipBlueprint> {
    blueprints_of(&TERMINUS_STARSHIPS_V0_6_4C)
}

/// R767000: replays through v0.6.4c, with their loadouts.
pub fn script_v0_6_4c() -> CardScripts {
    CardScripts {
        base: voyage(
            false,
            false,
            true,
            Launches::StartOfTurn,
            blueprints_v0_6_4c,
            false,
        ),
        radiant: voyage(
            true,
            false,
            true,
            Launches::StartOfTurn,
            blueprints_v0_6_4c,
            false,
        ),
    }
}

/// R3539001: the shared proof of the ten Terminus Starships, run from each token's file: a ship holding
/// `pieces` is Dormant and sealed against a launch by hand (Radiant pieces on its Radiant face).
#[cfg(test)]
pub(crate) fn assert_terminus(id: &str, pieces: &[&str], radiant: bool) {
    use crate::testing::*;
    use jackioh_engine::effects::{StarshipBlueprint, SummonStarshipsArgs, summon_starships};

    let mut s = scenario(json!({ "seed": "terminus", "p1": {}, "p2": {} }));
    crate::run_as(
        &mut s,
        summon_starships(SummonStarshipsArgs {
            blueprints: vec![StarshipBlueprint {
                def_id: id.to_string(),
                pieces: pieces.iter().map(|piece| (*piece).to_string()).collect(),
                lighter: None,
                weakened: None,
            }],
            count: 1,
            radiant: if radiant { Some(true) } else { None },
            ..SummonStarshipsArgs::default()
        }),
        PlayerId::P1,
    );
    let ship = dormant_starship_of(s.state(), PlayerId::P1)
        .cloned()
        .expect("a Terminus Starship");
    assert!(is_dormant_starship(&ship));
    assert_eq!(hull_def_of(s.state(), &ship.def_id), id);
    let records = starship_pieces_of(&ship);
    let held: Vec<String> = records.iter().map(|record| record.def_id.clone()).collect();
    assert_eq!(held, pieces);
    for record in &records {
        assert_eq!(record.radiant, if radiant { Some(true) } else { None });
    }
    assert!(
        !legal_actions(s.state(), PlayerId::P1).iter().any(|action| {
            matches!(action, ActionBody::Activate { instance_id, .. } if instance_id == &ship.id)
        }),
        "no launch by hand"
    );
}

#[cfg(test)]
mod tests {
    use super::{
        BADGE, BADGE_START, BADGE_WEAKEST, BADGE_WEAKEST_START, ID, LIGHTER_LOADOUTS, LOADOUTS_2_LIGHTER,
        LOADOUTS_3_LIGHTER, TERMINUS_STARSHIPS, TERMINUS_STARSHIPS_BEFORE_6216, TERMINUS_STARSHIPS_BEFORE_7203,
        TERMINUS_STARSHIPS_BEFORE_9994, TERMINUS_STARSHIPS_BEFORE_10343,
        blueprints, hull_ids, script_before_5482, script_before_5691, script_before_6216, script_before_7203,
        script_before_8846, script_before_9131, script_before_9652, script_before_9994, script_before_10343, script_v0_6_6h, script_v0_6_9n, script_v0_6_13h,
    };
    use crate::testing::*;
    use jackioh_engine::effects::{SummonStarshipsArgs, launch_random_starship, summon_starships};

    const VOYAGE: &str = ID;

    fn ships(s: &Scenario) -> Vec<CardInstance> {
        let side = &s.state().players.p1;
        side.units
            .iter()
            .flatten()
            .flatten()
            .chain(side.backrow.iter().flatten())
            .cloned()
            .collect()
    }

    fn launched_count(s: &Scenario) -> usize {
        ships(s).iter().filter(|card| is_launched_starship(card)).count()
    }

    /// p1's Dormant Starship built from one AP Rounds holding Voyage and a filler, against p2's vanilla and
    /// Dormant vanilla; turns never end by themselves.
    fn voyaging(radiant: bool) -> (Scenario, String, String, Vec<String>, String, String, String) {
        voyaging_from("voyage", radiant)
    }

    fn voyaging_from(
        seed: &str,
        radiant: bool,
    ) -> (Scenario, String, String, Vec<String>, String, String, String) {
        let hand = if radiant {
            json!([card_spec(VOYAGE, true), FILLER])
        } else {
            json!([VOYAGE, FILLER])
        };
        let (s, ship) = built_starship(
            seed,
            json!([{ "def": AP_ROUNDS, "lane": 2 }]),
            json!({ "hand": hand, "mana": 10 }),
            json!({ "field": [VANILLA, { "def": VANILLA, "lane": 2, "slumber": { "turns": 2 } }] }),
        );
        let voyage_id = s
            .hand(P1)
            .into_iter()
            .find(|card| card.def_id == VOYAGE)
            .expect("Voyage in hand")
            .id;
        let filler_id = s
            .hand(P1)
            .into_iter()
            .find(|card| card.def_id == FILLER)
            .expect("a filler in hand")
            .id;
        let library_ids: Vec<String> = s.pile(P1, "library").into_iter().map(|card| card.id).collect();
        let vanilla_id = s.unit(P2, 1).expect("p2's vanilla fills lane 1").id;
        let dormant_id = s.unit(P2, 2).expect("p2's Dormant vanilla fills lane 2").id;
        (s, voyage_id, filler_id, library_ids, ship, vanilla_id, dormant_id)
    }

    /// The mana a loadout's pieces print (`query_cost`), as `pieces_mana` sums it (R6216004).
    fn loadout_mana(pieces: &[&str]) -> i32 {
        pieces
            .iter()
            .map(|piece| query_cost(&crate::card_def(piece)))
            .sum()
    }

    /// A Starship's held mana, its pieces' printed costs summed.
    fn ship_mana(card: &CardInstance) -> i32 {
        starship_pieces_of(card)
            .iter()
            .map(|record| query_cost(&crate::card_def(&record.def_id)))
            .sum()
    }

    /// R3539001: every hull's printed text names the loadout it is summoned holding, on both faces.
    #[test]
    fn r3539001_each_hulls_text_names_its_loadout_on_both_faces() {
        crate::register_all();
        let listed = |names: Vec<String>| match names.split_last() {
            Some((last, [])) => last.clone(),
            Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
            None => String::new(),
        };
        for (id, pieces) in TERMINUS_STARSHIPS {
            let names: Vec<String> = pieces.iter().map(|piece| crate::card_def(piece).name).collect();
            let radiant: Vec<String> = names.iter().map(|name| format!("Radiant {name}")).collect();
            let def = crate::card_def(id);
            for (text, list) in [(&def.base.text, listed(names)), (&def.radiant.text, listed(radiant))] {
                let wanted = format!("Dormant until launched, never by hand. Holds {list}.");
                assert!(text.contains(&wanted), "{id}: {text:?} names {wanted:?}");
            }
        }
    }

    /// R3539001, R6216004, R7368001, R7203020: the twenty loadouts are of (5) to (8) mana of shipped
    /// Stinkyscape, Stinkyscape+ and Stinkyscape++ Starship Pieces, two of (5), six of (6), eight of (7) and
    /// four of (8), listed weakest first, and the ten #6216 added hold some of Stinkyscape++'s.
    #[test]
    fn r3539001_r6216004_r7203020_the_twenty_loadouts_hold_5_to_8_mana_until_9994() {
        const LADDER: [(i32, usize); 4] = [(5, 2), (6, 6), (7, 8), (8, 4)];
        let totals: Vec<i32> = TERMINUS_STARSHIPS_BEFORE_9994
            .iter()
            .map(|(_, pieces)| loadout_mana(pieces))
            .collect();
        for (mana, count) in LADDER {
            assert_eq!(
                totals.iter().filter(|total| **total == mana).count(),
                count,
                "{count} of ({mana})"
            );
        }
        let sun = TERMINUS_STARSHIPS_BEFORE_9994
            .iter()
            .position(|(id, _)| *id == crate::scripts::stinkyscape_plus::t_terminus_starship_cold_sun::ID)
            .expect("Cold Sun");
        assert_eq!(totals[sun], 7, "Cold Sun, Chancemaker (3) and Beam mk5 (4)");
        assert!(
            totals.windows(2).all(|pair| pair[0] <= pair[1]),
            "weakest first: {totals:?}"
        );
    }

    #[test]
    fn r9994000_r767000_all_twenty_held_6_mana_until_10343() {
        crate::register_all();
        for (id, pieces) in TERMINUS_STARSHIPS_BEFORE_10343 {
            assert_eq!(loadout_mana(pieces), 6, "{id}");
        }
    }

    /// R10343002: eight of (6), eight of (7) and four of (8).
    #[test]
    fn r10343002_the_twenty_hold_6_to_8_mana_of_shipped_starship_pieces() {
        const LADDER: [(i32, usize); 3] = [(6, 8), (7, 8), (8, 4)];
        crate::register_all();
        for (mana, count) in LADDER {
            let holding = TERMINUS_STARSHIPS.iter().filter(|(_, pieces)| loadout_mana(pieces) == mana);
            assert_eq!(holding.count(), count, "{count} of ({mana})");
        }
        for (_, pieces) in TERMINUS_STARSHIPS {
            for piece in pieces {
                let def = crate::card_def(piece);
                assert!(
                    matches!(
                        def.set,
                        SetName::Stinkyscape | SetName::StinkyscapePlus | SetName::StinkyscapePlusPlus
                    ),
                    "{piece} is a Stinkyscape set's"
                );
                assert!(!def.token, "{piece} is no token");
                assert!(
                    has_keyword(&def.base.keywords, KeywordKind::StarshipPiece),
                    "{piece} prints Starship Piece"
                );
            }
        }
        let new: Vec<&(&str, &[&str])> = TERMINUS_STARSHIPS
            .iter()
            .filter(|(id, _)| !TERMINUS_STARSHIPS_BEFORE_6216.iter().any(|(old, _)| old == id))
            .collect();
        assert_eq!(new.len(), 10);
        assert!(new.iter().any(|(_, pieces)| {
            pieces
                .iter()
                .any(|piece| crate::card_def(piece).set == SetName::StinkyscapePlusPlus)
        }));
        let mut hulls: Vec<&str> = TERMINUS_STARSHIPS.iter().map(|(id, _)| *id).collect();
        hulls.sort_unstable();
        hulls.dedup();
        assert_eq!(hulls.len(), 20, "twenty different hulls");
    }

    /// R8846001, R9131005: a lighter loadout is its hull's with (1), (2) or (3) less mana of shipped Starship Pieces.
    #[test]
    fn r8846001_r9131005_each_lighter_loadout_holds_1_2_or_3_less_mana_of_starship_pieces() {
        for (table, less) in [(&LIGHTER_LOADOUTS, 1), (&LOADOUTS_2_LIGHTER, 2), (&LOADOUTS_3_LIGHTER, 3)] {
            loadouts_hold_less(table, less);
        }
    }

    fn loadouts_hold_less(table: &[(&str, &[&str]); 20], less: i32) {
        crate::register_all();
        for ((id, full), (light_id, light)) in TERMINUS_STARSHIPS_BEFORE_9994.iter().zip(table.iter().copied()) {
            assert_eq!(*id, light_id, "the same hulls in the same order");
            assert_eq!(loadout_mana(light), loadout_mana(full) - less, "{id}");
            assert!(light.len() >= 2, "{id}: still a fleet's ship, not one Piece");
            for piece in light {
                let def = crate::card_def(piece);
                assert!(!def.token, "{piece} is no token");
                assert!(
                    has_keyword(&def.base.keywords, KeywordKind::StarshipPiece),
                    "{piece} prints Starship Piece"
                );
            }
        }
    }

    fn loadout_in<'a>(table: &[(&str, &'a [&'a str])], s: &Scenario, ship: &CardInstance) -> &'a [&'a str] {
        let hull = hull_def_of(s.state(), &ship.def_id);
        table
            .iter()
            .find(|(id, _)| *id == hull)
            .map(|(_, pieces)| *pieces)
            .expect("a Terminus Starship")
    }

    fn held(ship: &CardInstance) -> Vec<String> {
        starship_pieces_of(ship)
            .into_iter()
            .map(|record| record.def_id)
            .collect()
    }

    #[test]
    fn r9131005_r767000_the_script_kept_before_9652s_three_weakest_come_3_2_and_1_lighter_and_launch_in_that_order() {
        crate::under_kept(ID, script_before_9652(), three_weakest_3_2_and_1_lighter);
    }

    fn three_weakest_3_2_and_1_lighter() {
        for radiant in [false, true] {
            let (mut s, ..) = voyaging(radiant);
            s.play(VOYAGE, json!({}));
            let fleet = ships(&s);
            assert_eq!(fleet.len(), 10);
            // R6216004: weakest first by full loadout, the one summoned first among those tied.
            let mut order: Vec<&CardInstance> = fleet.iter().collect();
            order.sort_by_key(|ship| {
                let made = ship.id.trim_start_matches('c').parse::<u32>().expect("a card id");
                (loadout_mana(loadout_in(&TERMINUS_STARSHIPS_BEFORE_9994, &s, ship)), made)
            });
            for (at, ship) in order.iter().enumerate() {
                let table = match at {
                    0 => &LOADOUTS_3_LIGHTER,
                    1 => &LOADOUTS_2_LIGHTER,
                    2 => &LIGHTER_LOADOUTS,
                    _ => &TERMINUS_STARSHIPS_BEFORE_9994,
                };
                assert_eq!(held(ship), loadout_in(table, &s, ship), "radiant {radiant}: launch {at}");
            }
            let first: Vec<String> = order.iter().take(3).map(|ship| ship.id.clone()).collect();
            for launched in 1..=3 {
                while launched_count(&s) < launched {
                    s.end_turn();
                }
                let flown = ships(&s)
                    .into_iter()
                    .filter(|ship| first[..launched].contains(&ship.id) && is_launched_starship(ship))
                    .count();
                assert_eq!(flown, launched, "radiant {radiant}");
            }
        }
    }

    #[test]
    fn r8846001_r767000_the_kept_scripts_three_weakest_come_1_lighter_and_launch_first() {
        crate::under_kept(ID, script_before_9131(), three_weakest_1_lighter);
    }

    fn three_weakest_1_lighter() {
        for radiant in [false, true] {
            let (mut s, ..) = voyaging(radiant);
            s.play(VOYAGE, json!({}));
            let fleet = ships(&s);
            assert_eq!(fleet.len(), 10);
            let (light, full): (Vec<&CardInstance>, Vec<&CardInstance>) = fleet
                .iter()
                .partition(|ship| held(ship) == loadout_in(&LIGHTER_LOADOUTS, &s, ship));
            assert_eq!(light.len(), 3, "radiant {radiant}");
            for ship in &full {
                assert_eq!(held(ship), loadout_in(&TERMINUS_STARSHIPS_BEFORE_9994, &s, ship), "radiant {radiant}");
                for lighter in &light {
                    let usual = loadout_mana(loadout_in(&TERMINUS_STARSHIPS_BEFORE_9994, &s, lighter));
                    assert!(usual <= ship_mana(ship), "radiant {radiant}: a weaker one came full");
                }
            }
            let lighter: Vec<String> = light.iter().map(|ship| ship.id.clone()).collect();
            while launched_count(&s) < 3 {
                s.end_turn();
            }
            let launched: Vec<String> = ships(&s)
                .into_iter()
                .filter(is_launched_starship)
                .map(|ship| ship.id)
                .collect();
            assert_eq!(launched.len(), 3, "radiant {radiant}");
            assert!(launched.iter().all(|id| lighter.contains(id)), "radiant {radiant}");
        }
    }

    fn all_on_loadouts_of(table: &[(&str, &[&str])]) {
        for radiant in [false, true] {
            let (mut s, ..) = voyaging(radiant);
            s.play(VOYAGE, json!({}));
            let fleet = ships(&s);
            assert_eq!(fleet.len(), 10);
            for ship in &fleet {
                assert_eq!(held(ship), loadout_in(table, &s, ship));
            }
        }
    }

    #[test]
    fn r9652010_every_one_comes_on_its_full_loadout() {
        all_on_loadouts_of(&TERMINUS_STARSHIPS);
    }

    #[test]
    fn r9994000_r767000_the_script_kept_before_10343_summons_6_mana_each() {
        crate::under_kept(ID, script_before_10343(), || all_on_loadouts_of(&TERMINUS_STARSHIPS_BEFORE_10343));
    }

    #[test]
    fn r9994000_r767000_the_script_kept_before_9994_summons_the_loadouts_of_5_to_8() {
        crate::under_kept(ID, script_before_9994(), || all_on_loadouts_of(&TERMINUS_STARSHIPS_BEFORE_9994));
    }

    #[test]
    fn r8846001_r767000_the_script_kept_for_before_8846_summons_every_one_on_its_full_loadout() {
        crate::under_kept(ID, script_before_8846(), || all_on_loadouts_of(&TERMINUS_STARSHIPS_BEFORE_9994));
    }

    const PRINTED: i32 = 5;
    const STEEP: i32 = 10;

    fn cost_in_hand(s: &Scenario) -> i32 {
        let card = s.hand(P1).into_iter().find(|card| card.def_id == ID).expect("in hand");
        jackioh_engine::mana::effective_cost(s.state(), &card, Default::default())
    }

    /// p1's Dormant Starship launched by hand each time, at 0 launches, 1 and 2.
    #[test]
    fn r9652003_it_costs_10_until_you_have_launched_two_starships() {
        for radiant in [false, true] {
            let (mut s, _, _, _, ship, ..) = voyaging(radiant);
            assert_eq!(cost_in_hand(&s), STEEP);
            s.activate(ship.as_str(), json!({ "ability": STARSHIP_LAUNCH_ABILITY }));
            assert_eq!(launch_count(s.state(), P1), 1);
            assert_eq!(cost_in_hand(&s), STEEP, "one launch is not two");
            run_as(&mut s, summon_starships(SummonStarshipsArgs {
                blueprints: blueprints(),
                count: 1,
                ..SummonStarshipsArgs::default()
            }), P2);
            run_as(&mut s, launch_random_starship(json_as(json!({ "hulls": hull_ids() }))), P2);
            assert_eq!((launch_count(s.state(), P2), cost_in_hand(&s)), (1, STEEP), "the opponent's count for them");
            run_as(&mut s, summon_starships(SummonStarshipsArgs {
                blueprints: blueprints(),
                count: 1,
                ..SummonStarshipsArgs::default()
            }), P1);
            run_as(&mut s, launch_random_starship(json_as(json!({ "hulls": hull_ids() }))), P1);
            assert_eq!((launch_count(s.state(), P1), cost_in_hand(&s)), (2, PRINTED));
        }
    }

    #[test]
    fn r9652003_a_created_one_costs_its_printed_5() {
        let (mut s, ..) = voyaging(false);
        run_as(&mut s, jackioh_engine::effects::add_to_hand(json_as(json!({ "defId": ID }))), P1);
        let costs: Vec<i32> = s
            .hand(P1)
            .iter()
            .filter(|card| card.def_id == ID)
            .map(|card| jackioh_engine::mana::effective_cost(s.state(), card, Default::default()))
            .collect();
        assert_eq!(costs, [STEEP, PRINTED]);
    }

    /// R9652003: a game no card counts launches in keeps no count, so its state hashes as before.
    #[test]
    fn r9652003_a_game_without_it_counts_no_launches() {
        let (mut s, ship) = built_starship("voyage", json!([{ "def": AP_ROUNDS, "lane": 2 }]), json!({ "mana": 10 }), json!({}));
        s.activate(ship.as_str(), json!({ "ability": STARSHIP_LAUNCH_ABILITY }));
        assert_eq!(s.state().players.p1.launches, None);
    }

    /// R767000, R7203020: from #6216 until #7203 the twenty were five each of (4) to (7), the same hulls as now,
    /// and the eight #7203 filled out kept their pieces of then first.
    #[test]
    fn r7203020_the_twenty_before_issue_7203_were_five_each_of_4_to_7() {
        for mana in 4..=7 {
            let count = TERMINUS_STARSHIPS_BEFORE_7203
                .iter()
                .filter(|(_, pieces)| loadout_mana(pieces) == mana)
                .count();
            assert_eq!(count, 5, "five of ({mana})");
        }
        let mut grown = 0;
        for (id, old) in TERMINUS_STARSHIPS_BEFORE_7203 {
            let (_, now) = TERMINUS_STARSHIPS_BEFORE_9994
                .iter()
                .find(|(hull, _)| *hull == id)
                .expect("the same twenty hulls");
            assert!(now.starts_with(old), "{id} keeps its pieces of then");
            if now.len() > old.len() {
                grown += 1;
                for piece in &now[old.len()..] {
                    assert_eq!(
                        crate::card_def(piece).set,
                        SetName::StinkyscapePlus,
                        "{id}: {piece}"
                    );
                }
            }
        }
        assert_eq!(grown, 8, "eight hulls gained pieces");
    }

    /// R767000, R7203020: the script kept before #7203 summons each hull holding its loadout of then.
    #[test]
    fn r7203020_the_script_kept_before_issue_7203_summons_the_loadouts_of_then() {
        crate::under_kept(ID, script_before_7203(), || {
            let (mut s, _, _, _, _, _, _) = voyaging(false);
            s.play(VOYAGE, json!({}));
            let dormant = dormant_starships_of(s.state(), P1);
            assert_eq!(dormant.len(), 9, "ten summoned, one launched");
            for ship in dormant {
                let hull = hull_def_of(s.state(), &ship.def_id);
                let (_, pieces) = TERMINUS_STARSHIPS_BEFORE_7203
                    .iter()
                    .find(|(id, _)| *id == hull)
                    .expect("a hull of then");
                let held: Vec<String> = starship_pieces_of(ship)
                    .iter()
                    .map(|record| record.def_id.clone())
                    .collect();
                assert_eq!(held, *pieces, "{hull}");
            }
        });
    }

    /// R767000, R3539001: the ten before #6216 were 5 or 6 mana each.
    #[test]
    fn r3539001_the_ten_before_6216_were_5_or_6_mana_of_stinkyscape_pieces() {
        for (id, pieces) in TERMINUS_STARSHIPS_BEFORE_6216 {
            let total = loadout_mana(pieces);
            assert!((5..=6).contains(&total), "{id} holds {total} mana of pieces");
            for piece in pieces {
                assert_eq!(crate::card_def(piece).set, SetName::Stinkyscape, "{piece}");
            }
        }
    }

    #[test]
    fn r3539001_r6216004_the_ten_are_ten_different_starships_of_the_twenty() {
        let (mut s, _, _, _, _, _, _) = voyaging(false);
        s.play(VOYAGE, json!({}));
        let mut defs: Vec<String> = ships(&s)
            .into_iter()
            .map(|card| hull_def_of(s.state(), &card.def_id))
            .collect();
        defs.sort();
        defs.dedup();
        assert_eq!(defs.len(), 10, "ten different hulls: {defs:?}");
        let hulls: Vec<String> = blueprints()
            .into_iter()
            .map(|blueprint| blueprint.def_id)
            .collect();
        assert_eq!(hulls.len(), 20);
        assert!(defs.iter().all(|def| hulls.contains(def)), "{defs:?}");
    }

    /// R6216004: each launch, the one at once and each later one, takes a weakest of those still Dormant, so
    /// the fleet launches from weakest to strongest.
    #[test]
    fn r6216004_the_script_kept_before_9994_launches_the_weakest_first_and_on_up() {
        crate::under_kept(ID, script_before_9994(), weakest_first_and_on_up);
    }

    #[test]
    fn r9994000_r767000_the_script_kept_before_10343_launches_one_of_6_mana_each_time() {
        crate::under_kept(ID, script_before_10343(), || {
            weakest_first_and_on_up();
            let (mut s, ..) = voyaging(false);
            s.play(VOYAGE, json!({}));
            assert!(ships(&s).iter().all(|ship| ship_mana(ship) == 6));
            assert_eq!(badge(&s), Some((BADGE_WEAKEST_START.to_string(), None)));
            let (mut s, ..) = voyaging(true);
            s.play(VOYAGE, json!({}));
            assert_eq!(badge(&s), Some((BADGE_WEAKEST.to_string(), Some(true))));
        });
    }

    /// R10343002: over many casts a launch takes a ship that is not the weakest still Dormant.
    #[test]
    fn r10343002_each_launch_takes_a_random_one_not_the_weakest() {
        const CASTS: usize = 20;
        for radiant in [false, true] {
            let stronger = (0..CASTS)
                .filter(|cast| {
                    let (mut s, ..) = voyaging_from(&format!("voyage-{cast}"), radiant);
                    s.play(VOYAGE, json!({}));
                    s.end_turn().end_turn();
                    let (launched, dormant): (Vec<_>, Vec<_>) = ships(&s).into_iter().partition(is_launched_starship);
                    assert_eq!(launched.len(), 2, "radiant {radiant}: one now, one more a turn later");
                    let weakest = dormant.iter().map(ship_mana).min().expect("Dormant ships are left");
                    launched.iter().any(|ship| ship_mana(ship) > weakest)
                })
                .count();
            assert!(stronger > 0, "radiant {radiant}");
        }
    }

    fn weakest_first_and_on_up() {
        for radiant in [false, true] {
            let (mut s, _, _, _, _, _, _) = voyaging(radiant);
            s.play(VOYAGE, json!({}));
            let mut last = i32::MIN;
            let mut seen: Vec<String> = Vec::new();
            for launch in 1..=4 {
                let launched: Vec<CardInstance> =
                    ships(&s).into_iter().filter(is_launched_starship).collect();
                assert_eq!(launched.len(), launch, "radiant {radiant}: launch {launch}");
                let newest = launched
                    .iter()
                    .find(|card| !seen.contains(&card.id))
                    .expect("the newly launched ship");
                let mana = ship_mana(newest);
                seen.push(newest.id.clone());
                let dormant: Vec<i32> = dormant_starships_of(s.state(), P1)
                    .into_iter()
                    .map(ship_mana)
                    .collect();
                assert!(
                    dormant.iter().all(|held| *held >= mana),
                    "radiant {radiant}: launch {launch} took {mana}, the Dormant hold {dormant:?}"
                );
                assert!(mana >= last, "radiant {radiant}: weakest to strongest");
                last = mana;
                s.end_turn().end_turn();
            }
        }
    }

    /// R767000: the script kept before #6216 summons the ten of then and launches a random one.
    #[test]
    fn r767000_the_script_kept_before_issue_6216_summons_the_ten_of_then() {
        crate::under_kept(ID, script_before_6216(), || {
            let (mut s, _, _, _, _, _, _) = voyaging(false);
            s.play(VOYAGE, json!({}));
            let mut defs: Vec<String> = ships(&s)
                .into_iter()
                .map(|card| hull_def_of(s.state(), &card.def_id))
                .collect();
            defs.sort();
            let mut ten: Vec<String> = TERMINUS_STARSHIPS_BEFORE_6216
                .iter()
                .map(|(id, _)| (*id).to_string())
                .collect();
            ten.sort();
            assert_eq!(defs, ten);
            assert_eq!(badge(&s), Some((BADGE_START.to_string(), None)));
        });
    }

    /// R4783030: the base face launches one at once again.
    #[test]
    fn r3539002_r4783030_exiles_hand_deck_and_board_dormant_included_summons_ten_and_launches_one_now() {
        let (mut s, voyage_id, filler_id, library_ids, ship, vanilla_id, dormant_id) = voyaging(false);
        s.play(VOYAGE, json!({}));
        assert!(s.hand(P1).is_empty(), "the hand is exiled");
        assert!(s.pile(P1, "library").is_empty(), "the deck is exiled");
        let exile: Vec<String> = s.pile(P1, "exile").into_iter().map(|card| card.id).collect();
        assert!(exile.contains(&filler_id), "the old hand reaches exile");
        for id in &library_ids {
            assert!(exile.contains(id), "the old deck reaches exile");
        }
        assert!(exile.contains(&ship), "the old Dormant board reaches exile");
        let graves: Vec<String> = s.pile(P1, "graveyard").into_iter().map(|card| card.id).collect();
        assert!(
            graves.contains(&voyage_id),
            "the Spell itself resolves to its graveyard"
        );
        assert_eq!(
            ships(&s).len(),
            10,
            "ten Starships fill 5 backrow and 5 unit zones"
        );
        assert_eq!(launched_count(&s), 1, "one launches now");
        assert_eq!(dormant_starships_of(s.state(), P1).len(), 9);
        assert_eq!(
            s.unit(P2, 1).map(|unit| unit.id),
            Some(vanilla_id),
            "p2's board is untouched"
        );
        assert_eq!(
            s.unit(P2, 2).map(|unit| unit.id),
            Some(dormant_id),
            "p2's Dormant card is untouched too"
        );
    }

    /// The exile of hand and deck is its caster's alone, on both faces: the opponent's stay as they were.
    #[test]
    fn neither_face_touches_the_opponents_hand_or_library() {
        crate::register_all();
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "p1": {
                    "hand": [card_spec(VOYAGE, radiant), FILLER],
                    "library": crate::filler(4),
                    "mana": 10,
                },
                "p2": { "hand": [FILLER, VANILLA], "library": crate::filler(4) },
            }));
            s.state_mut().players.p1.auto_end_turn = Some(false);
            let ids = |s: &Scenario, zone: &str| -> Vec<String> {
                s.pile(P2, zone).into_iter().map(|card| card.id).collect()
            };
            let (hand, library) = (ids(&s, "hand"), ids(&s, "library"));
            assert_eq!((hand.len(), library.len()), (2, 4));
            s.play(VOYAGE, json!({}));
            assert_eq!(ids(&s, "hand"), hand, "radiant {radiant}: p2's hand");
            assert_eq!(ids(&s, "library"), library, "radiant {radiant}: p2's library");
        }
    }

    fn graves_after_a_cast(radiant: bool) -> (Vec<String>, Vec<String>, String, String) {
        let mut s = scenario(json!({
            "p1": {
                "hand": [card_spec(VOYAGE, radiant), FILLER],
                "graveyard": [VANILLA],
                "library": crate::filler(4),
                "mana": 10,
            },
            "p2": { "hand": [FILLER], "graveyard": [VANILLA], "library": crate::filler(4) },
        }));
        let mine = s.pile(P1, "graveyard")[0].id.clone();
        let theirs = s.pile(P2, "graveyard")[0].id.clone();
        s.state_mut().players.p1.auto_end_turn = Some(false);
        s.play(VOYAGE, json!({}));
        let ids = |s: &Scenario, player| {
            s.pile(player, "graveyard")
                .into_iter()
                .map(|card| card.id)
                .collect()
        };
        (ids(&s, P1), ids(&s, P2), mine, theirs)
    }

    #[test]
    fn r5691003_both_faces_exile_their_casters_graveyard_and_not_the_opponents() {
        for radiant in [false, true] {
            let (mine, theirs, my_card, their_card) = graves_after_a_cast(radiant);
            assert!(
                !mine.contains(&my_card),
                "radiant {radiant}: p1's graveyard is exiled: {mine:?}"
            );
            assert_eq!(
                mine.len(),
                1,
                "radiant {radiant}: only the Voyage itself: {mine:?}"
            );
            assert_eq!(
                theirs,
                vec![their_card],
                "radiant {radiant}: p2's graveyard is untouched"
            );
        }
    }

    #[test]
    fn r5691003_the_script_kept_before_issue_5691_leaves_the_graveyard() {
        crate::under_kept(ID, script_before_5691(), || {
            let (mine, _, my_card, _) = graves_after_a_cast(false);
            assert!(mine.contains(&my_card), "{mine:?}");
        });
    }

    fn badge(s: &Scenario) -> Option<(String, Option<bool>)> {
        s.state().players[P1]
            .mods
            .iter()
            .find_map(|modifier| match &modifier.kind {
                ModifierKind::StartOfTurnEffect { label, at_end, .. } => Some((label.clone(), *at_end)),
                _ => None,
            })
    }

    /// R5482002: the base face launches one now, then one at each start of its caster's turns from the next;
    /// its badge says so.
    #[test]
    fn r5482002_the_base_face_launches_one_now_and_one_at_the_start_of_each_of_its_casters_turns() {
        let (mut s, _, _, _, _, _, _) = voyaging(false);
        s.play(VOYAGE, json!({}));
        assert_eq!(launched_count(&s), 1, "one as it is cast");
        assert_eq!(badge(&s), Some((BADGE_START.to_string(), None)));
        s.end_turn();
        assert_eq!(
            launched_count(&s),
            1,
            "none at the end of the turn it was cast on, or at the opponent's start"
        );
        s.end_turn();
        assert_eq!(launched_count(&s), 2, "one at its caster's next start");
        s.end_turn();
        assert_eq!(
            launched_count(&s),
            2,
            "none at its caster's end of turn, or at the opponent's start"
        );
        s.end_turn();
        assert_eq!(
            launched_count(&s),
            3,
            "and another at its caster's start after that"
        );
    }

    /// R767000, R4783030: through #5482 the base face launched one now and one at each end of its caster's
    /// turns after the cast turn; its badge was the Radiant face's.
    #[test]
    fn r767000_r4783030_the_script_kept_from_before_issue_5482_skips_the_end_of_the_turn_it_is_cast_on() {
        crate::under_kept(ID, script_before_5482(), || {
            let (mut s, _, _, _, _, _, _) = voyaging(false);
            s.play(VOYAGE, json!({}));
            assert_eq!(launched_count(&s), 1, "one as it is cast");
            assert_eq!(badge(&s), Some((BADGE.to_string(), Some(true))));
            s.end_turn();
            assert_eq!(
                launched_count(&s),
                1,
                "none at the end of the turn it was cast on"
            );
            s.end_turn();
            assert_eq!(
                launched_count(&s),
                1,
                "none at the opponent's end of turn, or at its caster's start"
            );
            s.end_turn();
            assert_eq!(launched_count(&s), 2, "one at its caster's next end of turn");
        });
    }

    /// R4440053, R1861002: the rest-of-game launch comes at each end of its caster's turns (Radiant: the cast
    /// turn included), none at the opponent's; the badge says so.
    #[test]
    fn r4440053_radiant_launches_one_at_each_end_of_its_casters_turn_this_one_included() {
        let (mut s, _, _, _, _, _, _) = voyaging(true);
        s.play(VOYAGE, json!({}));
        assert_eq!(launched_count(&s), 1, "one as it is cast");
        assert_eq!(badge(&s), Some((BADGE.to_string(), Some(true))));
        s.end_turn();
        assert_eq!(launched_count(&s), 2, "one at the end of the turn it was cast on");
        s.end_turn();
        assert_eq!(
            launched_count(&s),
            2,
            "none at the opponent's end of turn, or at its caster's start"
        );
        s.end_turn();
        assert_eq!(
            launched_count(&s),
            3,
            "and another at its caster's next end of turn"
        );
    }

    /// R767000, R4440053: after v0.6.9n through v0.6.13h none at once, one at each end of turn, the cast
    /// turn's included.
    #[test]
    fn r767000_r4440053_the_script_kept_for_v0_6_13h_launches_none_now_and_one_at_the_end_of_the_cast_turn() {
        crate::under_kept(ID, script_v0_6_13h(), || {
            let (mut s, _, _, _, _, _, _) = voyaging(false);
            s.play(VOYAGE, json!({}));
            assert_eq!(launched_count(&s), 0, "none as it is cast");
            assert_eq!(dormant_starships_of(s.state(), P1).len(), 10);
            assert_eq!(badge(&s), Some((BADGE.to_string(), Some(true))));
            s.end_turn();
            assert_eq!(launched_count(&s), 1, "one at the end of the turn it was cast on");
            s.end_turn();
            assert_eq!(launched_count(&s), 1);
            s.end_turn();
            assert_eq!(
                launched_count(&s),
                2,
                "and another at its caster's next end of turn"
            );
        });
    }

    /// R767000: after v0.6.6h through v0.6.9n one at each start of its caster's turns from the next.
    #[test]
    fn r767000_the_script_kept_for_v0_6_9n_launches_one_at_each_start_of_its_casters_turn_only() {
        crate::under_kept(ID, script_v0_6_9n(), || {
            let (mut s, _, _, _, _, _, _) = voyaging(false);
            s.play(VOYAGE, json!({}));
            assert_eq!(launched_count(&s), 0);
            s.end_turn();
            assert_eq!(launched_count(&s), 0, "no launch at the opponent's start");
            s.end_turn();
            assert_eq!(launched_count(&s), 1, "one at its caster's next start");
        });
    }

    /// R767000: through v0.6.6h the base face also launched one at once.
    #[test]
    fn r767000_the_script_kept_for_v0_6_6h_launches_one_now_on_the_base_face() {
        crate::under_kept(ID, script_v0_6_6h(), || {
            let (mut s, _, _, _, _, _, _) = voyaging(false);
            s.play(VOYAGE, json!({}));
            assert_eq!(launched_count(&s), 1, "one launches now");
            assert_eq!(dormant_starships_of(s.state(), P1).len(), 9);
            s.end_turn().end_turn();
            assert_eq!(launched_count(&s), 2, "another at its caster's next start");
        });
    }

    #[test]
    fn radiant_also_exiles_the_opponents_board_dormant_included() {
        let (mut s, _, _, _, _, vanilla_id, dormant_id) = voyaging(true);
        s.play(VOYAGE, json!({}));
        assert!(s.unit(P2, 1).is_none(), "p2's board is exiled too");
        assert!(s.unit(P2, 2).is_none(), "p2's Dormant card with it");
        let exile: Vec<String> = s.pile(P2, "exile").into_iter().map(|card| card.id).collect();
        assert!(exile.contains(&vanilla_id));
        assert!(exile.contains(&dormant_id));
        assert_eq!(ships(&s).len(), 10);
        assert_eq!(launched_count(&s), 1, "one launches now");
        s.end_turn();
        assert_eq!(
            launched_count(&s),
            2,
            "another at the end of the turn it was cast on (R4440053)"
        );
    }
}
