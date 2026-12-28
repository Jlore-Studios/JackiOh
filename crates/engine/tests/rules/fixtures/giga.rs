//! Test-only cards for GIGA (#3546, R3546000–R3546004), a Crater one (R4693000), Tribute (R391) and a Fuse's
//! growth (R5359000, R5359001), as the engine never imports `crates/cards`. Ids `giga-` from 35460.

use jackioh_engine::effects::damage;
use jackioh_engine::testkit::*;

use super::harness::both;

/// (0) 2/6 Unit with GIGA.
pub const GIGA_UNIT: &str = "giga-unit";
/// (0) Field Spell with GIGA.
pub const GIGA_FIELD: &str = "giga-field";
/// (0) 1/3 vanilla Unit.
pub const PLAIN: &str = "giga-plain";
/// (0) 3/8 Unit with Cleave.
pub const CLEAVER: &str = "giga-cleaver";
/// (0) 1/1 Unit with Stack.
pub const STACKER: &str = "giga-stacker";
/// (0) 1/5 Unit only Units in its lane may attack.
pub const LANE_ONLY: &str = "giga-lane-only";
/// (0) 1/1 Unit with GIGA and Reborn.
pub const REBORN_GIGA: &str = "giga-reborn";
/// (0 embiggen 1) 2/2 Unit, GIGA only embiggened.
pub const GROWER: &str = "giga-grower";
/// (0) face-down Trap with GIGA: the FaceDown view branch (R3546004).
pub const GIGA_TRAP: &str = "giga-trap";
/// (0) 1/1 Unit with GIGA, Crater and Reborn: R4693000's Crater footprint.
pub const CRATER_GIGA: &str = "giga-crater";
/// (1 embiggen 0) 2/2 Unit, GIGA only embiggened: the embiggened price is the cheaper, which a discount
/// reaching it alone leaves (R363).
pub const CHEAP_GROWER: &str = "giga-cheap-grower";
/// (0) Field Spell with GIGA and Tribute 1, S+ #52 Airblast Drill's shape (R391).
pub const TRIBUTE_GIGA: &str = "giga-tribute-field";
/// (0) 3/3 Unit with Tribute 1 (R391).
pub const TRIBUTE_PLAIN: &str = "giga-tribute-plain";
/// (0) 3/3 Unit with Stack and Tribute 1 (R391, R9699000).
pub const TRIBUTE_STACKER: &str = "giga-tribute-stacker";
/// (0) 1/3 Unit with Indestructible, "Death: deal 1 damage to the enemy hero" (R5359001).
pub const DEATH_WARDEN: &str = "giga-death-warden";
/// (0) textless Trap (R5359001).
pub const PLAIN_TRAP: &str = "giga-plain-trap";
/// (0) 1/1 Unit token (R5359001, R11).
pub const UNIT_TOKEN: &str = "giga-unit-token";
/// (0) 2/6 wide Unit (R5865215).
pub const WIDE_UNIT: &str = "giga-wide";
/// (0) 1/1 wide Unit with Reborn.
pub const REBORN_WIDE: &str = "giga-wide-reborn";
/// (0) 2/6 wide Unit with GIGA (R9762000).
pub const SIDE_UNIT: &str = "giga-side";
/// (0) 1/1 wide Unit with GIGA and Reborn (R9762001).
pub const REBORN_SIDE: &str = "giga-side-reborn";
/// `DEATH_WARDEN`'s Death damage to the enemy hero, were it run.
pub const WARDEN_DEATH_HIT: i32 = 1;

fn card(
    index: u32,
    id: &str,
    type_: &str,
    stats: Option<(i32, i32)>,
    keywords: Value,
    cost: Value,
) -> CardDef {
    let (base, radiant) = match stats {
        Some((attack, health)) => (
            json!({ "attack": attack, "health": health, "keywords": keywords, "text": id }),
            json!({ "attack": 2 * attack, "health": 2 * health, "keywords": keywords, "text": id }),
        ),
        None => (
            json!({ "keywords": keywords, "text": id }),
            json!({ "keywords": keywords, "text": id }),
        ),
    };
    json_as(json!({
        "id": id,
        "index": index.to_string(),
        "name": format!("{id} (giga fixture)"),
        "set": "Core",
        "type": type_,
        "tags": [],
        "rarity": "Common",
        "token": false,
        "cost": cost,
        "base": base,
        "radiant": radiant,
    }))
}

/// "Tribute 1" (R391), read off staticFlags.tribute.
fn tribute_1() -> Script {
    Script {
        static_flags: Some(StaticFlags {
            tribute: Some(1),
            ..StaticFlags::default()
        }),
        ..Script::default()
    }
}

/// R5865215: it stands in three unit zones.
fn wide() -> Script {
    Script {
        static_flags: Some(StaticFlags {
            stands_wide: Some(true),
            ..StaticFlags::default()
        }),
        ..Script::default()
    }
}

pub fn scripts() -> IndexMap<String, CardScripts> {
    let entries: Vec<(&str, Script)> = vec![
        (
            LANE_ONLY,
            Script {
                static_flags: Some(StaticFlags {
                    attacked_only_from_lane: Some(true),
                    ..StaticFlags::default()
                }),
                ..Script::default()
            },
        ),
        (
            GROWER,
            Script {
                conditional_keywords: Some(read_hook(|a| {
                    if a.self_.embiggened == Some(true) {
                        vec![Keyword::Giga]
                    } else {
                        vec![]
                    }
                })),
                ..Script::default()
            },
        ),
        (
            CHEAP_GROWER,
            Script {
                conditional_keywords: Some(read_hook(|a| {
                    if a.self_.embiggened == Some(true) {
                        vec![Keyword::Giga]
                    } else {
                        vec![]
                    }
                })),
                ..Script::default()
            },
        ),
        (TRIBUTE_GIGA, tribute_1()),
        (TRIBUTE_PLAIN, tribute_1()),
        (TRIBUTE_STACKER, tribute_1()),
        (WIDE_UNIT, wide()),
        (REBORN_WIDE, wide()),
        (SIDE_UNIT, wide()),
        (REBORN_SIDE, wide()),
        (
            DEATH_WARDEN,
            Script {
                death: Some(hook(|_| {
                    vec![damage(json_as(
                        json!({ "to": { "of": "enemyHero" }, "amount": WARDEN_DEATH_HIT }),
                    ))]
                })),
                ..Script::default()
            },
        ),
    ];
    let mut all: IndexMap<String, CardScripts> = entries
        .into_iter()
        .map(|(id, script)| (id.to_string(), both(script)))
        .collect();
    for id in [
        GIGA_UNIT,
        GIGA_FIELD,
        PLAIN,
        CLEAVER,
        STACKER,
        REBORN_GIGA,
        GIGA_TRAP,
        CRATER_GIGA,
        PLAIN_TRAP,
        UNIT_TOKEN,
    ] {
        all.insert(id.to_string(), both(Script::default()));
    }
    all
}

pub fn defs() -> Vec<CardDef> {
    vec![
        card(
            35460,
            GIGA_UNIT,
            "Unit",
            Some((2, 6)),
            json!([{ "kind": "GIGA" }]),
            json!(0),
        ),
        card(
            35461,
            GIGA_FIELD,
            "Field Spell",
            None,
            json!([{ "kind": "GIGA" }]),
            json!(0),
        ),
        card(
            35468,
            GIGA_TRAP,
            "Trap",
            None,
            json!([{ "kind": "GIGA" }]),
            json!(0),
        ),
        card(35462, PLAIN, "Unit", Some((1, 3)), json!([]), json!(0)),
        card(
            35463,
            CLEAVER,
            "Unit",
            Some((3, 8)),
            json!([{ "kind": "Cleave" }]),
            json!(0),
        ),
        card(
            35464,
            STACKER,
            "Unit",
            Some((1, 1)),
            json!([{ "kind": "Stack" }]),
            json!(0),
        ),
        card(35465, LANE_ONLY, "Unit", Some((1, 5)), json!([]), json!(0)),
        card(
            35466,
            REBORN_GIGA,
            "Unit",
            Some((1, 1)),
            json!([{ "kind": "GIGA" }, { "kind": "Reborn" }]),
            json!(0),
        ),
        card(
            35470,
            CRATER_GIGA,
            "Unit",
            Some((1, 1)),
            json!([{ "kind": "GIGA" }, { "kind": "Crater" }, { "kind": "Reborn" }]),
            json!(0),
        ),
        card(
            35467,
            GROWER,
            "Unit",
            Some((2, 2)),
            json!([]),
            json!({ "base": 0, "embiggen": 1 }),
        ),
        card(
            35469,
            CHEAP_GROWER,
            "Unit",
            Some((2, 2)),
            json!([]),
            json!({ "base": 1, "embiggen": 0 }),
        ),
        card(
            35471,
            TRIBUTE_GIGA,
            "Field Spell",
            None,
            json!([{ "kind": "GIGA" }]),
            json!(0),
        ),
        card(35472, TRIBUTE_PLAIN, "Unit", Some((3, 3)), json!([]), json!(0)),
        card(
            35473,
            DEATH_WARDEN,
            "Unit",
            Some((1, 3)),
            json!([{ "kind": "Indestructible" }]),
            json!(0),
        ),
        card(35474, PLAIN_TRAP, "Trap", None, json!([]), json!(0)),
        card(
            35476,
            TRIBUTE_STACKER,
            "Unit",
            Some((3, 3)),
            json!([{ "kind": "Stack" }]),
            json!(0),
        ),
        card(35477, WIDE_UNIT, "Unit", Some((2, 6)), json!([]), json!(0)),
        card(
            35478,
            REBORN_WIDE,
            "Unit",
            Some((1, 1)),
            json!([{ "kind": "Reborn" }]),
            json!(0),
        ),
        card(
            35479,
            SIDE_UNIT,
            "Unit",
            Some((2, 6)),
            json!([{ "kind": "GIGA" }]),
            json!(0),
        ),
        card(
            35480,
            REBORN_SIDE,
            "Unit",
            Some((1, 1)),
            json!([{ "kind": "GIGA" }, { "kind": "Reborn" }]),
            json!(0),
        ),
        CardDef {
            token: true,
            ..card(35475, UNIT_TOKEN, "Unit", Some((1, 1)), json!([]), json!(0))
        },
    ]
}

/// `harness::setup_catalog` plus these.
pub fn register_giga_fixtures() {
    super::harness::setup_catalog();
    let mut catalog: CardDefs = registered_catalog().clone();
    for def in defs() {
        catalog.insert(def.id.clone(), def);
    }
    register_catalog(catalog);
    let mut merged: IndexMap<String, CardScripts> = registered_scripts().clone();
    merged.extend(scripts());
    register_scripts(merged);
}
