//! The Starpiece Assemblers' one script: S++ #2 and #3, mk4 and mk5, by the summoned piece's cost (SPEC
//! §8.15; R8784000).
//! No mod tests: proven by c002_starpiece_assembler_mk4.rs and c003_starpiece_assembler_mk5.rs.

use jackioh_engine::effects::{forced_attacks, summon_random_with};
use jackioh_engine::prelude::*;

fn assemble(radiant: bool, uses: i32, piece_cost: i32, lucky: bool) -> Script {
    let label = if radiant {
        "Summon a random Radiant Starship Piece to attack an enemy Unit"
    } else {
        "Summon a random Starship Piece to attack an enemy Unit"
    };
    let activation = ActivationDecl {
        id: "assemble".to_string(),
        label: label.to_string(),
        uses: ActivationUses::Count(uses),
        cost: None,
        targets: vec![TargetDecl::target(
            1,
            1,
            json!({ "side": "enemy", "of": ["unit"] }),
        )],
        modes: Vec::new(),
        can_activate: Some(condition_hook(|c| {
            // R430, R5966000: the piece's whole fit, read for the whole pool before any draw.
            pool_summon_lands(c.state, c.controller)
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
                        "cost": param_or(&*ctx, "cost", piece_cost),
                        "keywords": [KeywordKind::StarshipPiece],
                        "notTags": [Tag::Weapon],
                    },
                    "player": "self",
                    "radiant": radiant,
                    "luckyAttack": lucky,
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

/// `lucky`: its Lucky keeps the piece with the highest Attack (R10742015).
pub fn script(uses: i32, piece_cost: i32, lucky: bool) -> CardScripts {
    CardScripts {
        base: assemble(false, uses, piece_cost, lucky),
        radiant: assemble(true, uses, piece_cost, lucky),
    }
}
