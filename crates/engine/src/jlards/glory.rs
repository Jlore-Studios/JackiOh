//! Valor, Prophet, the Glory rewards and the win at `JLARDS_GOAL` (§19.4, §19.5).

use std::cmp::Ordering;

use crate::config::{JLARDS_GLORY_THRESHOLDS, JLARDS_GOAL};
use crate::jlards::{rules_in, side_mut, valor_of};
use crate::script::EngineSink;
use crate::state::GameState;
use crate::wire::{GameEvent, PlayerId, Winner};

/// The Valor this game's Glory rewards are owed at: none at a level without Glory (§19.9).
pub fn thresholds_of(state: &GameState) -> &'static [i32] {
    if rules_in(state).glory {
        JLARDS_GLORY_THRESHOLDS
    } else {
        &[]
    }
}

/// The change made. Each threshold first reached is owed its reward.
pub fn change_valor(sink: &mut EngineSink<'_>, player: PlayerId, amount: i32) -> i32 {
    let thresholds = thresholds_of(sink.state);
    let Some(side) = side_mut(sink.state, player) else {
        return 0;
    };
    let before = side.valor;
    side.valor = before.saturating_add(amount).max(0);
    let total = side.valor;
    if total == before {
        return 0;
    }
    let reached = thresholds.iter().filter(|threshold| total >= **threshold).count() as i32;
    let had = side.glory;
    side.glory = had.max(reached);
    sink.events.push(GameEvent::ValorChanged {
        player,
        amount: total - before,
        total,
    });
    for threshold in thresholds
        .iter()
        .take(reached.max(0) as usize)
        .skip(had.max(0) as usize)
    {
        sink.events.push(GameEvent::GloryReached {
            player,
            threshold: *threshold,
        });
    }
    total - before
}

pub fn change_prophet(sink: &mut EngineSink<'_>, player: PlayerId, amount: i32) {
    let Some(side) = side_mut(sink.state, player) else {
        return;
    };
    let before = side.prophet;
    side.prophet = before.saturating_add(amount).max(0);
    let total = side.prophet;
    if total != before {
        sink.events.push(GameEvent::ProphetChanged {
            player,
            amount: total - before,
            total,
        });
    }
}

pub fn valor_leader(state: &GameState) -> Winner {
    match valor_of(state, PlayerId::P1).cmp(&valor_of(state, PlayerId::P2)) {
        Ordering::Greater => Winner::from(PlayerId::P1),
        Ordering::Less => Winner::from(PlayerId::P2),
        Ordering::Equal => Winner::Draw,
    }
}

pub fn valor_winner(state: &GameState) -> Option<Winner> {
    let most = valor_of(state, PlayerId::P1).max(valor_of(state, PlayerId::P2));
    (state.jlards.is_some() && most >= JLARDS_GOAL).then(|| valor_leader(state))
}
