//! Hidden Nerfs (Stinkyscape #123; R1845000, R1845001): Nerfs on a hand or deck card that no seat reads until
//! played.
//!
//! `degrade_secretly` raises `hiddenNerfs` silently (no event or view field; `redact` and `concealed_copy`
//! drop it, `state::forget_hidden_nerfs`), so no decision hangs on it (R1845000).
//!
//! `land_hidden_nerfs` (§10.5 step 3): on play, after replacements, Feng Shui, Gifted Program and the Garden,
//! the count becomes §6.3 Nerfs (`tune::degrade_as_played`, R3888000), reported as usual (R177, R440), after
//! step 2's price and Tribute (R1845001).

use indexmap::IndexSet;

use crate::layers::card_keywords;
use crate::resolve::{HookOptions, make_context};
use crate::script::{Effect, EffectContext, EngineSink};
use crate::state::{CardInstance, GameState, find_instance_mut};
use crate::wire::{TargetAim, ZoneName};

use super::card_scope::{CardScopeOptions, cards_in_card_scope};
use super::tune::{TuneArgs, degrade_as_played, named_card};

/// R1845000: a hand or deck card, never Immutable (R23, R386).
fn can_hide(state: &GameState, card: &CardInstance) -> bool {
    matches!(card.zone.z(), ZoneName::Hand | ZoneName::Library)
        && !crate::layers::immutable_by(state, card, &card_keywords(state, card))
}

/// R60, R129, R242: `random` distinct pool ids in pool order, or all, drawing nothing.
fn picked(ctx: &mut EffectContext<'_>, pool: Vec<String>, random: Option<i32>) -> Vec<String> {
    let Some(random) = random else {
        return pool;
    };
    let count = random.max(0) as usize;
    if count == 0 {
        return Vec::new();
    }
    if pool.len() <= count {
        return pool;
    }
    let chosen: IndexSet<String> = ctx.rng.shuffle(&pool).into_iter().take(count).collect();
    pool.into_iter().filter(|id| chosen.contains(id)).collect()
}

/// R1845000: `times` (default 1) hidden Nerfs on each card `args` reaches that can take one, randomly among
/// those only.
pub fn degrade_secretly(args: TuneArgs) -> Effect {
    Effect::new("degradeSecretly", move |ctx| {
        let times = args.times.unwrap_or(1).max(0);
        if times == 0 {
            return;
        }
        let pool: Vec<String> = match &args.scope {
            None => named_card(ctx, args.target.as_ref(), args.instance_id.as_deref())
                .filter(|card| can_hide(ctx.state, card))
                .map(|card| vec![card.id])
                .unwrap_or_default(),
            // MD-B1, R940: harmful, so tribal scopes pass immune cards.
            Some(scope) => cards_in_card_scope(
                ctx,
                scope,
                Some(&CardScopeOptions {
                    whole_hidden_piles: None,
                    aim: Some(TargetAim::Harm),
                }),
            )
            .into_iter()
            .filter(|entry| entry.matches && can_hide(ctx.state, &entry.card))
            .map(|entry| entry.card.id)
            .collect(),
        };
        for id in picked(ctx, pool, args.random) {
            if let Some(card) = find_instance_mut(ctx.state, &id) {
                card.hidden_nerfs = Some(card.hidden_nerfs.unwrap_or(0).saturating_add(times));
            }
        }
    })
}

/// R1845001: land the played card's hidden Nerfs as its controller's.
pub fn land_hidden_nerfs(sink: &mut EngineSink<'_>, instance_id: &str) {
    let Some(live) = find_instance_mut(sink.state, instance_id) else {
        return;
    };
    let Some(count) = live.hidden_nerfs.take() else {
        return;
    };
    let card = live.clone();
    let mut ctx = make_context(
        sink,
        Some(&card),
        HookOptions {
            controller: Some(card.controller),
            ..HookOptions::default()
        },
    );
    for _ in 0..count.max(0) {
        degrade_as_played(&mut ctx, &card);
    }
}
