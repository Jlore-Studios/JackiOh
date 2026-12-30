//! R9965000: what a card gives for good in a skirmish. The skirmish ends with its board, so its caller reads
//! `Skirmish::lasting` and pays it out.

use serde::{Deserialize, Serialize};

use crate::effects::buff::{BuffArgs, buff};
use crate::effects::targets::TargetSpec;
use crate::script::{Effect, EffectContext};
use crate::starship::is_launched_starship;
use crate::wire::{AttackHealth, PlayerId};
use crate::zones::acting_units_of;

/// Whose a gain is.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum LastingTo {
    Unit {
        instance_id: String,
    },
    /// A tribe, by the name `Skirmish::kin` has for it: those that fell too.
    Kin {
        name: String,
    },
    Starship,
}

/// One player's gains for one of them, added up.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct Lasting {
    pub player: PlayerId,
    pub to: LastingTo,
    pub gained: AttackHealth,
}

/// Notes the controller's gain; nothing outside a skirmish. What it does to the Units on the board is the card's own
/// `buff`: a skirmish knows no tribes.
pub fn keep_for_good(to: LastingTo, gained: AttackHealth) -> Effect {
    Effect::new("keepForGood", move |ctx| note(ctx, &to, gained))
}

fn note(ctx: &mut EffectContext<'_>, to: &LastingTo, gained: AttackHealth) {
    let player = ctx.controller;
    let Some(skirmish) = ctx.sink.state.skirmish.as_mut() else {
        return;
    };
    let kept = &mut skirmish.lasting;
    match kept
        .iter_mut()
        .find(|kept| kept.player == player && kept.to == *to)
    {
        Some(kept) => add(&mut kept.gained, gained),
        None => kept.push(Lasting {
            player,
            to: to.clone(),
            gained,
        }),
    }
}

/// R9965002: the controller's Starship has it from now on: one that waits as it launches, one that flies at once.
pub fn grow_starship(gained: AttackHealth) -> Effect {
    Effect::new("growStarship", move |ctx| {
        note(ctx, &LastingTo::Starship, gained);
        let player = ctx.controller;
        if let Some(skirmish) = ctx.sink.state.skirmish.as_mut() {
            add(&mut skirmish.starships[player].gained, gained);
        }
        let flying: Vec<String> = acting_units_of(ctx.sink.state, player)
            .into_iter()
            .filter(|unit| is_launched_starship(unit))
            .map(|unit| unit.id.clone())
            .collect();
        for instance_id in flying {
            let grown = buff(BuffArgs {
                target: TargetSpec::Instance { instance_id },
                attack: Some(gained.attack),
                health: Some(gained.health),
            });
            (grown.apply)(ctx);
        }
    })
}

fn add(total: &mut AttackHealth, more: AttackHealth) {
    total.attack += more.attack;
    total.health += more.health;
}
