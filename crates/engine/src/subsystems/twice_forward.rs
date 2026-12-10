//! C+ #74 Twice Forward One Step Backwards (SPEC §8.7 row 74, R425): an Animated Field Trap; on every
//! `plays`-th opponent's play since set, once it resolves, fuses a copy into itself (R831011, not R589's
//! card) and gains Brittle.
//!
//! The count (`memory.plays`, §10.1) survives the Fuse (R77; no `remember` note, so `work::reroot_remembered`
//! skips it). The predicate keeps it via `&mut`: §10.3 offers a trap each event once (`traps::fire_trap`,
//! R99) and only the predicate runs face-down (R33). Plays (`cardPlayed`, §10.5 step 4), as a cast resolves
//! first (R70).
//!
//! A predicate writing its own counter is the shortcut here; a watch-without-firing trigger kind in traps.rs
//! would replace it.

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::brittle_count::start_brittle_on_field;
use crate::effects::animate::{AnimateArgs, animate};
use crate::effects::brittle::gain_brittle;
use crate::effects::fuse::fuse_cards;
use crate::params::param;
use crate::prelude::json_as;
use crate::script::{Effect, EffectContext, TriggerDef};
use crate::state::{CardInstance, GameState, find_instance_mut};
use crate::wire::{GameEvent, GameEventType, ZoneName};

/// §10.1: plays counted (R425).
pub const TWICE_FORWARD_PLAYS_KEY: &str = "plays";
/// §10.1: named plays yet to resolve (R70).
const FUSE_ON_KEY: &str = "fuseOn";

/// `params` (R386): every N plays, Brittle per fuse.
const EVERY: &str = "plays";
const GAIN: &str = "brittleGain";

#[derive(Clone, Debug, PartialEq, Eq)]
struct Resolved {
    instance_id: String,
    def_id: String,
}

/// R425: plays counted so far.
pub fn twice_forward_plays(card: &CardInstance) -> i32 {
    match card.memory.get(TWICE_FORWARD_PLAYS_KEY).and_then(Value::as_f64) {
        Some(value) if value.is_finite() && value > 0.0 => value.trunc() as i32,
        _ => 0,
    }
}

/// Named plays unresolved.
fn owed(card: &CardInstance) -> Vec<String> {
    match card.memory.get(FUSE_ON_KEY) {
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(|id| id.as_str().map(str::to_string))
            .collect(),
        _ => Vec::new(),
    }
}

/// §10.5 step 7: an opponent's play or cast resolved (R70); never a countered one (R448).
fn opponents_play(ctx: &EffectContext<'_>, event: &GameEvent) -> Option<Resolved> {
    match event {
        GameEvent::CardResolved {
            player,
            instance_id,
            def_id,
            ..
        } if *player != ctx.controller => Some(Resolved {
            instance_id: instance_id.clone(),
            def_id: def_id.clone(),
        }),
        _ => None,
    }
}

/// R687: face-up, starting the printed Brittle its face-down arrival skipped; a card already gone was reset
/// (R78).
fn reveal_self(state: &mut GameState, self_id: &str) {
    let Some(live) = find_instance_mut(state, self_id) else {
        return;
    };
    if live.zone.z() != ZoneName::Field {
        return;
    }
    live.face_up = Some(true);
    let mut card = live.clone();
    // The count goes back by id.
    start_brittle_on_field(state, &mut card, false);
    if let Some(live) = find_instance_mut(state, self_id) {
        live.brittle = card.brittle;
    }
}

fn remember(state: &mut GameState, self_id: &str, key: &str, value: Value) {
    if let Some(card) = find_instance_mut(state, self_id) {
        card.memory.insert(key.to_string(), value);
    }
}

/// `when`: count a play, or admit a named one's resolution (R425, R99), always fusing (R831011).
fn watch(ctx: &mut EffectContext<'_>, event: &GameEvent) -> bool {
    let Some(self_) = ctx.live_self().cloned() else {
        return false;
    };
    if let GameEvent::CardPlayed {
        player, instance_id, ..
    } = event
        && *player != ctx.controller
    {
        let plays = twice_forward_plays(&self_) + 1;
        remember(ctx.sink.state, &self_.id, TWICE_FORWARD_PLAYS_KEY, json!(plays));
        // A zero step fuses nothing (`%` by zero would panic).
        let every = param(ctx, EVERY);
        if every != 0 && plays % every == 0 {
            let mut fuse_on = owed(&self_);
            fuse_on.push(instance_id.clone());
            remember(ctx.sink.state, &self_.id, FUSE_ON_KEY, json!(fuse_on));
        }
        return false;
    }
    let Some(play) = opponents_play(ctx, event) else {
        return false;
    };
    let fuse_on = owed(&self_);
    if !fuse_on.contains(&play.instance_id) {
        return false;
    }
    let rest: Vec<String> = fuse_on.into_iter().filter(|id| *id != play.instance_id).collect();
    remember(ctx.sink.state, &self_.id, FUSE_ON_KEY, json!(rest));
    true
}

/// `run`: reveal, fuse, Brittle, animate.
fn fire(radiant_copy: bool, ctx: &mut EffectContext<'_>, event: &GameEvent) -> Vec<Effect> {
    let Some(self_) = ctx.live_self().cloned() else {
        return Vec::new();
    };
    let Some(play) = opponents_play(ctx, event) else {
        return Vec::new();
    };
    // R687: printed Brittle starts before the gain lands.
    reveal_self(ctx.sink.state, &self_.id);
    let gain = gain_brittle(json_as(json!({ "instanceId": self_.id, "n": param(ctx, GAIN) })));
    // §6 Animated, R831011: last; a Unit stays put.
    let animated = animate(AnimateArgs::default());
    // R831011, R4353001: Immutable no longer bars the aim.
    let fused = fuse_cards(json_as(json!({
        "defIds": [play.def_id],
        "targetInstanceId": self_.id,
        "radiantIngredients": radiant_copy,
    })));
    vec![fused, gain, animated]
}

/// The trigger's JSON argument.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct TwiceForwardArgs {
    pub radiant_copy: bool,
}

/// R425: both faces' trigger; `radiant_copy` fuses Radiant (R831011).
pub fn twice_forward_trigger(args: TwiceForwardArgs) -> TriggerDef {
    let radiant_copy = args.radiant_copy;
    TriggerDef {
        id: "twice-forward".to_string(),
        on: vec![GameEventType::CardPlayed, GameEventType::CardResolved],
        when: Some(Arc::new(move |ctx: &mut EffectContext<'_>, event: &GameEvent| {
            watch(ctx, event)
        })),
        run: Arc::new(move |ctx: &mut EffectContext<'_>, event: &GameEvent| fire(radiant_copy, ctx, event)),
        even_if_gone: false,
        lowers_cost_on_float: false,
    }
}
