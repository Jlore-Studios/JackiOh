//! What JJ #21, #22, #25 and #26 share (SPEC §8.20): the Currency cards by id, and one refining of the graveyard.
//! No mod tests: proven by c021_simple_refining.rs and c022_advanced_refining.rs.

use jackioh_engine::prelude::*;

pub const COPPER: &str = "jlorejlards-001"; // Copper
pub const SILVER: &str = "jlorejlards-002"; // Silver
pub const GOLD: &str = "jlorejlards-003"; // Gold
pub const DIAMONDS: &str = "jlorejlards-004"; // Diamonds

/// The `def_id` cards in the running card's controller's graveyard, Radiant ones too, oldest first.
pub fn in_graveyard(ctx: &EffectContext<'_>, def_id: &str) -> Vec<CardInstance> {
    let graveyard = zone_cards(ctx.state, ctx.controller, OffFieldZone::Graveyard);
    graveyard.into_iter().filter(|card| card.def_id == def_id).collect()
}

/// Transforms the `count` oldest `from` cards there into `to`, each keeping its face.
pub fn refine(ctx: &EffectContext<'_>, from: &str, to: &str, count: i32) -> Vec<Effect> {
    let found = in_graveyard(ctx, from);
    found
        .iter()
        .take(count.max(0) as usize)
        .map(|card| {
            transform(json_as(json!({ "instanceId": card.id, "defId": to, "radiant": card.radiant })))
        })
        .collect()
}
