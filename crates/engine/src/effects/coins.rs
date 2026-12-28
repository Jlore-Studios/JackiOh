//! Coin flips that buff a unit or grant a keyword (SPEC §8.1 #4, §10.4 layer 4, §10.7, R32, R130, R1440).
//!
//! Every flip is `flip_coin` (`ctx.rng.lucky_coin`), the only randomness §10.7 allows (CLAUDE.md rule 4,
//! SURFACE §3): no card file rolls itself. Totals go through `super::buff` (§10.4's layer 4). R1440 (over
//! R32/R130): at Lucky X (§6.1, R1438) a coin flips X more, heads if any.
//!
//! R2652001: each call reports its coins as one `rolled` batch just before what they decided; it takes no
//! place in R68's order, so no hash moves.
//!
//! THE FIZZLE IS TOTAL (determinism): `rngCursor` is state (§10.7), so a flip taken only with a target
//! present would tie later draws to the board and diverge replays (§9.3). The target resolves FIRST; a
//! missing one takes no draws.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::buff::{BuffAmount, buff, grant_keyword};
use super::targets::{TargetSpec, instance_of};
use crate::config::{ROLL_COIN_SIDES, ROLL_HEADS, ROLL_TAILS};
use crate::prelude::json_as;
use crate::script::{CoinWeight, Effect, EffectContext};
use crate::state::find_instance_mut;
use crate::texts::Feature;
use crate::wire::{GameEvent, Keyword, RollHit, RollKind, RollResult, Row, Zone};

/// R2652001: the first face `wanted` holds for, else the first drawn.
fn kept_first(faces: Vec<i32>, wanted: impl Fn(i32) -> bool) -> RollResult {
    let kept = faces.iter().position(|face| wanted(*face)).unwrap_or(0);
    RollResult {
        faces,
        kept: i32::try_from(kept).unwrap_or(0),
    }
}

/// R9983001: where a card that decides coins keeps that tails is next.
pub const TAILS_NEXT_KEY: &str = "tailsNext";

/// R9983001: what the first card, in R68's order, that decides this coin has it land on; `None` with none.
fn weighted_coin(ctx: &mut EffectContext<'_>) -> Option<bool> {
    let state = &*ctx.sink.state;
    let flipper = ctx.controller;
    let (weight, id) = crate::state::active_first(state).into_iter().find_map(|player| {
        crate::damage::acting_texts_with(state, player, Feature::weighs_coins)
            .into_iter()
            .filter_map(|card| Some((crate::scripts::flags_of(state, card).weighs_coins?, card)))
            .find(|(weight, card)| *weight == CoinWeight::InTurns || card.controller == flipper)
            .map(|(weight, card)| (weight, card.id.clone()))
    })?;
    if weight == CoinWeight::YoursHeads {
        return Some(true);
    }
    let card = find_instance_mut(ctx.sink.state, &id)?;
    let tails = card.memory.get(TAILS_NEXT_KEY).and_then(Value::as_bool) == Some(true);
    card.memory
        .insert(TAILS_NEXT_KEY.to_string(), Value::Bool(!tails));
    Some(!tails)
}

/// R1440, R2652001: one coin at Lucky `lucky` (1 + X draws, heads if any) with every face. R5236020: below 0,
/// 1 + |X|, tails if any. R9983001: a decided one draws nothing.
pub fn flip_coin(ctx: &mut EffectContext<'_>, lucky: i32) -> RollResult {
    if let Some(heads) = weighted_coin(ctx) {
        return kept_first(vec![if heads { ROLL_HEADS } else { ROLL_TAILS }], |_| true);
    }
    let mut faces = Vec::new();
    ctx.rng.lucky(
        lucky,
        |rng| {
            let heads = rng.coin();
            faces.push(if heads { ROLL_HEADS } else { ROLL_TAILS });
            heads
        },
        |a, b| a || b,
    );
    if lucky < 0 {
        return kept_first(faces, |face| face != ROLL_HEADS);
    }
    kept_first(faces, |face| face == ROLL_HEADS)
}

/// §6.1, R2652001: a d`sides` at Lucky `lucky` (1 + X draws), keeping the first face `wanted` holds for, else
/// the first. R5236020: below 0, the first it fails.
pub fn roll_die(
    ctx: &mut EffectContext<'_>,
    sides: i32,
    lucky: i32,
    wanted: impl Fn(i32) -> bool,
) -> RollResult {
    let mut faces = Vec::new();
    ctx.rng.lucky(
        lucky,
        |rng| {
            let face = rng.int(sides) + 1;
            faces.push(face);
            face
        },
        |best, _| best,
    );
    if lucky < 0 {
        return kept_first(faces, |face| !wanted(face));
    }
    kept_first(faces, wanted)
}

/// R5681004: a d`sides` at Lucky `lucky` keeping the first highest face, below 0 the lowest (R5236020).
pub fn roll_die_highest(ctx: &mut EffectContext<'_>, sides: i32, lucky: i32) -> RollResult {
    let mut faces = Vec::new();
    let kept = ctx.rng.lucky(
        lucky,
        |rng| {
            let face = rng.int(sides) + 1;
            faces.push(face);
            face
        },
        i32::max,
    );
    kept_first(faces, |face| face == kept)
}

/// R2652000, R2652001: report `rolls` as one `rolled` batch of the running card (`""` once gone, R436),
/// withheld from the trigger loop. `faceDown` decides who reads it. R4707000: `hit` goes to the game record.
pub fn emit_rolled(
    ctx: &mut EffectContext<'_>,
    kind: RollKind,
    sides: i32,
    rolls: Vec<RollResult>,
    hit: Option<RollHit>,
) {
    if rolls.is_empty() {
        return;
    }
    let card = ctx.live_self().cloned();
    let (instance_id, def_id) = match &card {
        Some(card) => (card.id.clone(), card.def_id.clone()),
        None => (String::new(), ctx.def_id.clone().unwrap_or_default()),
    };
    let face_down = card
        .as_ref()
        .is_some_and(|card| {
            matches!(
                card.zone,
                Zone::Field {
                    row: Row::Backrow,
                    ..
                }
            ) && crate::preview::is_face_down(&*ctx.sink.state, card)
        })
        .then_some(true);
    let player = ctx.controller;
    // R5865402: each coin kept tails, each checked die kept off its faces, is an Unlucky outcome.
    let missed = rolls
        .iter()
        .filter(|roll| match (kind, hit) {
            (RollKind::Coin, _) => !roll.heads(),
            (_, Some(hit)) => !hit.holds(roll.kept_face()),
            _ => false,
        })
        .count();
    for _ in 0..missed {
        crate::unlucky::note_unlucky(&mut ctx.sink, player, card.as_ref());
    }
    // R8850002: a single draw has no worst.
    let worst_kept =
        (flipper_lucky(ctx) < 0 && rolls.iter().any(|roll| roll.faces.len() > 1)).then_some(true);
    ctx.sink.events.push(GameEvent::Rolled {
        player,
        instance_id,
        def_id,
        kind,
        sides,
        rolls,
        face_down,
        hit,
        worst_kept,
    });
    let at = ctx.sink.events.len() - 1;
    crate::triggers::withhold_report(&mut ctx.sink, at);
}

/// R2652001: `emit_rolled` as an effect, for a hook's own draws.
pub fn report_rolls(kind: RollKind, sides: i32, rolls: Vec<RollResult>) -> Effect {
    Effect::new("reportRolls", move |ctx| {
        emit_rolled(ctx, kind, sides, rolls.clone(), None)
    })
}

/// R4707000: `report_rolls` recording whether each die hit, not its face.
pub fn report_die_hits(sides: i32, rolls: Vec<RollResult>, hit: RollHit) -> Effect {
    Effect::new("reportRolls", move |ctx| {
        emit_rolled(ctx, RollKind::Die, sides, rolls.clone(), Some(hit))
    })
}

/// R1438, R1440: the running card's Lucky; 0 with none.
fn flipper_lucky(ctx: &EffectContext<'_>) -> i32 {
    // R987: plus the controller's Luck.
    ctx.live_self()
        .map_or(0, |card| crate::query::lucky_on(&*ctx.sink.state, card))
        + crate::query::luck_of(&*ctx.sink.state, ctx.controller)
}

/// Which stat `total_for` sums.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stat {
    Attack,
    Health,
}

/// Heads × per-heads plus tails × per-tails.
fn total_for(heads: i32, tails: i32, per_heads: &BuffAmount, per_tails: &BuffAmount, key: Stat) -> i32 {
    let of = |amount: &BuffAmount| match key {
        Stat::Attack => amount.attack.unwrap_or(0),
        Stat::Health => amount.health.unwrap_or(0),
    };
    heads * of(per_heads) + tails * of(per_tails)
}

/// `flip_coins`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct FlipCoinsArgs {
    pub target: TargetSpec,
    pub coins: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub per_heads: Option<BuffAmount>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub per_tails: Option<BuffAmount>,
}

/// §8.1 #4: `coins` coins as ONE layer-4 buff of `perHeads`/`perTails` per face (one `buffed` event, §10.10).
pub fn flip_coins(args: FlipCoinsArgs) -> Effect {
    Effect::new("flipCoins", move |ctx| {
        // Resolved before a draw: the fizzle note above.
        let Some(unit) = instance_of(ctx, &args.target) else {
            return;
        };

        let lucky = flipper_lucky(ctx);
        let coins = args.coins.max(0);
        let rolls: Vec<RollResult> = (0..coins).map(|_flip| flip_coin(ctx, lucky)).collect();
        let heads = rolls.iter().filter(|roll| roll.heads()).count() as i32;
        let tails = coins - heads;
        // R2652001: coins shown before the buff.
        emit_rolled(ctx, RollKind::Coin, ROLL_COIN_SIDES, rolls, None);

        let nothing = BuffAmount::default();
        let per_heads = args.per_heads.as_ref().unwrap_or(&nothing);
        let per_tails = args.per_tails.as_ref().unwrap_or(&nothing);
        let effect = buff(json_as(json!({
            "target": { "of": "instance", "instanceId": unit.id },
            "attack": total_for(heads, tails, per_heads, per_tails, Stat::Attack),
            "health": total_for(heads, tails, per_heads, per_tails, Stat::Health),
        })));
        (effect.apply)(ctx);
    })
}

/// `flip_coin_keyword`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct FlipCoinKeywordArgs {
    pub target: TargetSpec,
    pub heads_keyword: Keyword,
    pub tails_keyword: Keyword,
}

/// §8.1 #4: one coin (R1440) grants `headsKeyword` on heads, `tailsKeyword` on tails.
pub fn flip_coin_keyword(args: FlipCoinKeywordArgs) -> Effect {
    Effect::new("flipCoinKeyword", move |ctx| {
        // Resolved before the draw: the fizzle note above.
        let Some(unit) = instance_of(ctx, &args.target) else {
            return;
        };

        let lucky = flipper_lucky(ctx);
        let coin = flip_coin(ctx, lucky);
        let heads = coin.heads();
        // R2652001: shown before the keyword.
        emit_rolled(ctx, RollKind::Coin, ROLL_COIN_SIDES, vec![coin], None);
        let keyword = if heads {
            args.heads_keyword.clone()
        } else {
            args.tails_keyword.clone()
        };
        let effect = grant_keyword(json_as(json!({
            "target": { "of": "instance", "instanceId": unit.id },
            "keyword": keyword,
        })));
        (effect.apply)(ctx);
    })
}
