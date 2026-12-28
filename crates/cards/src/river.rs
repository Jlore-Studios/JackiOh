//! R9663014: the three Support options that are secretly River's one time in ten: VG #171 Swear Roll's Roll Lock:
//! Support, C+ #19 League of Losers' Support Loser and VG #4 Mobile Losers' Support Mobile Loser. No card's text
//! says so: it is an easter egg, stated by the spec alone. The roll is no Luck's, and is not shown.

use jackioh_engine::prelude::*;

/// The chance a Support option is River's instead.
pub const RIVER_SWAP_CHANCE: f64 = 0.1;

/// Whether this Support option is River's: one draw.
pub fn river_swaps(ctx: &mut EffectContext<'_>) -> bool {
    ctx.rng.chance(RIVER_SWAP_CHANCE)
}

/// Summon `support` into `lane`, or `river` in its place by the swap, drawn as the summon's turn comes; no Cry (R1).
pub fn summon_support_or_river(
    support: &'static str,
    river: &'static str,
    lane: i32,
    radiant: bool,
) -> Effect {
    for_each_card(ForEachCardArgs {
        cards: Arc::new(move |ctx: &mut EffectContext<'_>| {
            let def_id = if river_swaps(ctx) { river } else { support };
            vec![def_id.to_string()]
        }),
        each: Arc::new(move |def_id: &str| {
            summon(json_as(
                json!({ "defId": def_id, "lane": lane, "radiant": radiant }),
            ))
        }),
    })
}
