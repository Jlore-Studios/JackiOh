//! The damaging Crystals' one script: VG #53, #55, #57 and #58 (SPEC §8.16; R8784000).
//! No mod tests: proven by c053_crystal_bit.rs, c055_shatterglass.rs, c057_eclipse_prism.rs and c058_heavy_prism.rs.

use jackioh_engine::prelude::*;

const USES: i32 = 1;

/// `reaches`: the kinds its target may be, a use needing one on the field unless a hero is one; `uses`: its
/// uses a turn.
pub fn face(reaches: &[&str], uses: i32) -> Script {
    let zap = ActivationDecl {
        id: "zap".to_string(),
        label: "Deal damage".to_string(),
        uses: ActivationUses::Count(uses),
        cost: None,
        targets: vec![TargetDecl::target(1, 1, json!({ "of": reaches }))],
        modes: Vec::new(),
        can_activate: (!reaches.contains(&"hero")).then(|| {
            condition_hook(|c| {
                [PlayerId::P1, PlayerId::P2]
                    .into_iter()
                    .any(|player| !active_units_of(c.state, player).is_empty())
            })
        }),
        has: None,
        run: hook(|ctx| {
            vec![damage(json_as(json!({ "to": { "of": "chosen" }, "amount": param(&*ctx, "damage") })))]
        }),
    };
    Script {
        activations: vec![zap],
        static_flags: Some(json_as(json!({ "affectedBySpellDamage": true }))),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    let base = face(&["unit", "hero"], USES);
    let radiant = base.clone();
    CardScripts { base, radiant }
}
