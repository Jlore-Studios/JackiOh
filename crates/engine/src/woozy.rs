//! Woozy X (SPEC §6.1, Stinkyscape+ E5; R3548000–R3548001): a player's public counter (a stein beside Jade
//! and Credits). A Woozy X play adds X; it drops by `WOOZY_DECAY` at its owner's turn start, gone at 0. While
//! up, a card the player newly plays, summons or draws is stamped with its level and turn, and may blur a
//! number, keyword or name word on its owner's view alone, drawn from a seed stream, never the `Rng`, so a
//! reload or replay shows the same blur and `rng_cursor` never moves (R3548001).

use crate::config::{PERCENT, WOOZY_BLUR_CHANCE_CAP, WOOZY_BLUR_CHANCE_PER_STACK, WOOZY_DECAY};
use crate::script::EngineSink;
use crate::state::{CardInstance, GameState, WoozyCounter, WoozyStamp};
use crate::wire::{CardType, CounterKind, GameEvent, KeywordKind, PlayerId, WoozyBlur, Zone};

/// The blur stream's key. It keeps the keyword's old name, so a game from when it was Tipsy blurs alike on
/// replay (R5181000).
pub const WOOZY_BLUR_STREAM: &str = ":tipsy-blur";

/// R3548000: the stamp a card arriving for `player` carries while their counter is up (whose, how high, which
/// turn); `None` when sober.
pub fn stamp_for(state: &GameState, player: PlayerId) -> Option<WoozyStamp> {
    let counter = state.players[player].woozy?;
    Some(WoozyStamp {
        player,
        level: counter.count,
        turn: state.turn,
    })
}

/// R3548000: a Woozy X card's play adds X to its controller's counter (see `raise`).
pub fn add_on_play(sink: &mut EngineSink<'_>, player: PlayerId, card: &CardInstance) {
    let Some(added) = crate::tuning::numbered_sum(
        &crate::layers::card_keywords(sink.state, card),
        KeywordKind::Woozy,
    ) else {
        return;
    };
    raise(sink, player, added);
}

/// R3548000, R5238011: raise `player`'s counter by `amount`, reported as one `woozy` `counterChanged` on
/// `hero-<player>` with the amount, as Jade reports; a down counter starts this turn. 0 or less does nothing.
pub fn raise(sink: &mut EngineSink<'_>, player: PlayerId, amount: i32) {
    if amount <= 0 {
        return;
    }
    let counter = sink.state.players[player].woozy;
    let value = counter.map_or(amount, |held| held.count + amount);
    sink.state.players[player].woozy = Some(WoozyCounter {
        count: value,
        since: counter.map_or(sink.state.turn, |held| held.since),
    });
    sink.events.push(GameEvent::CounterChanged {
        instance_id: format!("hero-{player}"),
        counter: CounterKind::Woozy,
        value,
        placed: Some(amount),
    });
}

/// R3548000: at `player`'s turn start their counter drops by `WOOZY_DECAY`, reported as a `counterChanged` of
/// its new value (0 when gone).
pub fn decay_at_turn_start(sink: &mut EngineSink<'_>, player: PlayerId) {
    let Some(counter) = sink.state.players[player].woozy else {
        return;
    };
    let value = counter.count - WOOZY_DECAY;
    sink.state.players[player].woozy = if value <= 0 {
        None
    } else {
        Some(WoozyCounter {
            count: value,
            since: counter.since,
        })
    };
    sink.events.push(GameEvent::CounterChanged {
        instance_id: format!("hero-{player}"),
        counter: CounterKind::Woozy,
        value: value.max(0),
        placed: None,
    });
}

/// R3548001: the percent chance a card stamped at `level` blurs.
pub fn blur_chance(level: i32) -> i32 {
    (level.max(0) * WOOZY_BLUR_CHANCE_PER_STACK).min(WOOZY_BLUR_CHANCE_CAP)
}

/// What a stamped card may blur, in draw order: each word of its name, its cost, its attack and health if its
/// face has attack, then each distinct keyword kind.
fn blur_targets(state: &GameState, card: &CardInstance) -> Vec<WoozyBlur> {
    let mut targets: Vec<WoozyBlur> = Vec::new();
    let name = crate::catalog::def_of(Some(state), &card.def_id).name.clone();
    for (index, _) in name.split_whitespace().enumerate() {
        targets.push(WoozyBlur::Name { word: index as i32 });
    }
    targets.push(WoozyBlur::Cost);
    if crate::faces::card_type_of(state, card) == CardType::Unit {
        targets.push(WoozyBlur::Attack);
        targets.push(WoozyBlur::Health);
    }
    let mut kinds: Vec<KeywordKind> = Vec::new();
    for keyword in crate::layers::card_keywords(state, card) {
        if !kinds.contains(&keyword.kind()) {
            kinds.push(keyword.kind());
        }
    }
    for kind in kinds {
        targets.push(WoozyBlur::Keyword { keyword: kind });
    }
    targets
}

/// R3548001: what of a stamped card its viewer sees blurred, if anything: only the stamp's player, only in a
/// hand or on the field, and only while the stamping counter is up (a stamp older than its latest rise,
/// `since`, stays clear). Seeded by the card's id and its stamp's turn, what both players see, never the
/// hidden seed (R5720002), so reloads, replays and the AI's determinized worlds agree and the `Rng` is
/// untouched.
pub fn blur_for(state: &GameState, card: &CardInstance, viewer: PlayerId) -> Option<WoozyBlur> {
    let stamp = card.woozy?;
    if stamp.player != viewer {
        return None;
    }
    if !matches!(card.zone, Zone::Hand { .. } | Zone::Field { .. }) {
        return None;
    }
    let counter = state.players[stamp.player].woozy?;
    if stamp.turn < counter.since {
        return None;
    }
    let mut rng = crate::rng::Rng::new(&format!("{WOOZY_BLUR_STREAM}{}:{}", card.id, stamp.turn), 0);
    if rng.int(PERCENT) >= blur_chance(stamp.level) {
        return None;
    }
    let targets = blur_targets(state, card);
    let pick = rng.int(targets.len() as i32) as usize;
    targets.get(pick).cloned()
}
