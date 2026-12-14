//! Numbers printed on a card as it is made (R5865303, R5865304; VG #62.1 Second Jolt, #75 Stable Potion, #80.3
//! to #80.5 Mechanic Break): `CardInstance.stamped`, shown on the card wherever its face is (`CardView.stamped`)
//! and read by its script through `query::stamped_number`.

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

use super::targets::{TargetSpec, instance_of};
use crate::script::{Effect, EffectContext};
use crate::state::find_instance_mut;

/// R5865304: one of `count` effects (0 to `count` − 1) fixed under `key` at random, unless already fixed.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct StampRandom {
    pub key: String,
    pub count: i32,
}

/// `stamp`'s arguments (default target: the running card).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct StampArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<TargetSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub numbers: Option<IndexMap<String, i32>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub random: Option<StampRandom>,
}

/// R5865303, R5865304: print `numbers` on the card (replacing those keys) and fix `random`'s pick if it has none
/// yet; the pick draws the match rng once, a `count` of 1 or less drawing nothing.
pub fn stamp_card(
    ctx: &mut EffectContext<'_>,
    instance_id: &str,
    numbers: Option<&IndexMap<String, i32>>,
    random: Option<&StampRandom>,
) {
    let Some(card) = crate::state::find_instance(ctx.state, instance_id) else {
        return;
    };
    let mut stamped = card.stamped.clone().unwrap_or_default();
    for (key, value) in numbers.into_iter().flatten() {
        stamped.insert(key.clone(), *value);
    }
    if let Some(random) = random
        && random.count > 0
        && !stamped.contains_key(&random.key)
    {
        let pick = if random.count == 1 {
            0
        } else {
            let options: Vec<i32> = (0..random.count).collect();
            ctx.rng.pick(&options).copied().unwrap_or(0)
        };
        stamped.insert(random.key.clone(), pick);
    }
    if stamped.is_empty() {
        return;
    }
    if let Some(live) = find_instance_mut(ctx.state, instance_id) {
        live.stamped = Some(stamped);
    }
}

/// R5865303, R5865304: stamp a card already made (a drawn one's "When this enters your hand", or a play that
/// found none fixed).
pub fn stamp(args: StampArgs) -> Effect {
    Effect::new("stamp", move |ctx: &mut EffectContext<'_>| {
        let spec = args.target.clone().unwrap_or(TargetSpec::SelfCard);
        let Some(card) = instance_of(ctx, &spec) else {
            return;
        };
        stamp_card(ctx, &card.id, args.numbers.as_ref(), args.random.as_ref());
    })
}
