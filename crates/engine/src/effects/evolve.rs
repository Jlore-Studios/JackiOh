//! Evolve and "evolve all cards in your deck" (SPEC §6.3's "Evolve" row, R1849001, R3536000, R3536002;
//! Stinkyscape #91, #92). A card's `evolve` hook runs only via this verb, resumably (`prompts::run_evolve`),
//! once per instance.

use serde::{Deserialize, Serialize};

use super::targets::{PlayerSpec, TargetSpec, instance_of, player_of};
use crate::script::Effect;

/// `evolve`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct EvolveArgs {
    pub target: TargetSpec,
}

/// R1849001, R3536000: run the target's `evolve` hook once per instance, extra runs queued behind
/// (`evolution::evolve_now`).
pub fn evolve(args: EvolveArgs) -> Effect {
    Effect::new("evolve", move |ctx| {
        let Some(card) = instance_of(ctx, &args.target) else {
            return;
        };
        crate::evolution::evolve_now(ctx, &card);
    })
}

/// `evolveDeck`'s arguments: `player` defaults to "self".
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct EvolveDeckArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
}

/// R3536002: mark `player`'s library cards with an Evolve text to enter evolved (`evolution::mark_library`).
pub fn evolve_deck(args: EvolveDeckArgs) -> Effect {
    Effect::new("evolveDeck", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        crate::evolution::mark_library(ctx, player);
    })
}
