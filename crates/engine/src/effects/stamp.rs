//! R5865303, R5865304: numbers printed on a card as it is made (`CardInstance.stamped`). R8973000: a copy keeps
//! them, and an X-cost copy's stamped cost is its set X.

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

use super::targets::{TargetSpec, instance_of};
use crate::config::X_CEILING;
use crate::script::{Effect, EffectContext};
use crate::state::{CardInstance, GameState, find_instance, find_instance_mut};

/// R5865303: numbers by name, as `CardInstance.stamped` holds them.
pub type StampedNumbers = IndexMap<String, i32>;

/// R8973000: the numbers a copy of `card` keeps; none in an older version's fold (R767000).
pub fn numbers_of(card: &CardInstance) -> Option<StampedNumbers> {
    card.stamped
        .clone()
        .filter(|_| crate::catalog::copies_keep_numbers())
}

/// R8973000: the numbers a copy made as `def_id` keeps from the card it copies; none when that card is gone, or
/// is no longer (or never was) that definition.
pub fn copied_numbers(state: &GameState, instance_id: &str, def_id: &str) -> Option<StampedNumbers> {
    find_instance(state, instance_id)
        .filter(|card| card.def_id == def_id)
        .and_then(numbers_of)
}

/// R8973000: the X (R1848003) an X-cost copy with these numbers is set at: their `cost`. A fused card sets none.
pub(crate) fn copied_x(state: &GameState, def_id: &str, numbers: Option<&StampedNumbers>) -> Option<i32> {
    let cost = *numbers?.get("cost")?;
    let sets = crate::catalog::copies_keep_numbers()
        && crate::catalog::def_of(Some(state), def_id).cost == crate::wire::CardCost::X
        && crate::catalog::fused_id_parts(Some(state), def_id).is_none();
    sets.then(|| cost.clamp(0, X_CEILING))
}

/// R8973000: `numbers` printed on `copy`, with the X they set.
pub(crate) fn print_on_copy(state: &GameState, copy: &mut CardInstance, numbers: Option<StampedNumbers>) {
    if numbers.is_none() {
        return;
    }
    copy.fixed_x = copied_x(state, &copy.def_id, numbers.as_ref());
    copy.stamped = numbers;
}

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

/// R5865303, R5865304: print `numbers`, and `random`'s pick unless fixed (one draw; `count` 1 draws none).
pub fn stamp_card(
    ctx: &mut EffectContext<'_>,
    instance_id: &str,
    numbers: Option<&IndexMap<String, i32>>,
    random: Option<&StampRandom>,
) {
    let Some(card) = find_instance(ctx.state, instance_id) else {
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

/// R5865303, R5865304: stamp a card already made.
pub fn stamp(args: StampArgs) -> Effect {
    Effect::new("stamp", move |ctx: &mut EffectContext<'_>| {
        let spec = args.target.clone().unwrap_or(TargetSpec::SelfCard);
        let Some(card) = instance_of(ctx, &spec) else {
            return;
        };
        stamp_card(ctx, &card.id, args.numbers.as_ref(), args.random.as_ref());
    })
}
