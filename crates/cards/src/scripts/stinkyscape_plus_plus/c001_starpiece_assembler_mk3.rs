//! SPEC §8.15 S++ #1 Starpiece Assembler mk3 (R384, R64, R53, R5236010): a Fragile (1) piece attacks.

use jackioh_engine::effects::{forced_attacks, summon_random_with};
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-001";

const USES: i32 = 1;

/// The printed price of the piece the Activate summons.
const PIECE_COST: i32 = 1;

fn assemble(radiant: bool) -> Script {
    let label = if radiant {
        "Summon a random Radiant Starship Piece with Fragile to attack an enemy Unit"
    } else {
        "Summon a random Starship Piece with Fragile to attack an enemy Unit"
    };
    let activation = ActivationDecl {
        id: "assemble".to_string(),
        label: label.to_string(),
        uses: ActivationUses::Count(USES),
        cost: None,
        targets: vec![TargetDecl::target(1, 1, json!({ "side": "enemy", "of": ["unit"] }))],
        modes: Vec::new(),
        can_activate: Some(condition_hook(|c| {
            first_entry_zone(c.state, c.controller, Row::Units).is_some()
                && !active_units_of(c.state, opponent_of(c.controller)).is_empty()
        })),
        has: None,
        run: hook(move |ctx| {
            if ctx.targets.is_empty() {
                return Vec::new();
            }
            vec![
                summon_random_with(json_as(json!({
                    "query": {
                        "type": "Unit",
                        "cost": PIECE_COST,
                        "keywords": [KeywordKind::StarshipPiece],
                        "notTags": [Tag::Weapon],
                    },
                    "player": "self",
                    "radiant": radiant,
                    "keywords": [{ "kind": "Fragile" }],
                }))),
                forced_attacks(json_as(json!({
                    "attackers": { "side": "self", "summonedThisScript": true },
                    "target": { "spec": { "of": "chosen" } },
                }))),
            ]
        }),
    };
    Script {
        activations: vec![activation],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: assemble(false),
        radiant: assemble(true),
    }
}
