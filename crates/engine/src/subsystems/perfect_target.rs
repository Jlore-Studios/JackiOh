//! R9663091 (VG+ #2): "You see the perfect target for it": the target §10.7's dry run finds best, shown in its
//! holder's view alone (§10.8). Any legal target may still be chosen.

use crate::rng::Rng;
use crate::script::EngineSink;
use crate::state::{CardInstance, GameState, find_instance};
use crate::subsystems::scorer::{
    DRY_RUN_SEED, dry_run_base, dry_run_plays, play_fields, projected_board_damage,
};
use crate::wire::{PlayerId, Selection, Winner, opponent_of};

pub const PERFECT_TARGET_KEY: &str = "perfectTarget";

/// What a play leaves, best highest: how the game stands, then the judge's value (R9991000).
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
struct Worth {
    outlook: Outlook,
    value: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Outlook {
    Lost,
    Open,
    Lethal,
    Won,
}

/// As an attack names it: `hero-p1` or an instance id.
pub fn perfect_target_of(state: &GameState, card: &CardInstance, viewer: PlayerId) -> Option<String> {
    if !card.memory.contains_key(PERFECT_TARGET_KEY) || card.owner != viewer {
        return None;
    }
    let base = dry_run_base(state, viewer)?;
    let mut best: Option<(Worth, String)> = None;
    for action in dry_run_plays(&base, viewer, card) {
        let Some(id) = play_fields(&action)
            .first_target
            .and_then(|target| named(&base, target))
        else {
            continue;
        };
        let mut trial = base.clone();
        crate::texts::index_texts(&mut trial);
        let mut events = Vec::new();
        let mut rng = Rng::new(DRY_RUN_SEED, 0);
        let mut sink = EngineSink::new(&mut trial, &mut events, &mut rng);
        sink.dry_running = true;
        if crate::play_steps::run_play_steps(&mut sink, viewer, &action).is_err() {
            continue;
        }
        crate::triggers::settle(&mut sink, crate::triggers::SettleOptions::default());
        let worth = Worth {
            outlook: outlook(&trial, viewer),
            value: crate::subsystems::judge::value(&trial, viewer),
        };
        // The first of equals: `dry_run_plays`' order, heroes and enemy Units before the viewer's own.
        if best.as_ref().is_none_or(|(held, _)| worth > *held) {
            best = Some((worth, id));
        }
    }
    best.map(|(_, id)| id)
}

fn named(state: &GameState, target: &Selection) -> Option<String> {
    match target {
        Selection::Hero { player } => Some(format!("{}{player}", crate::combat::HERO_TARGET_PREFIX)),
        Selection::Instance { instance_id } => find_instance(state, instance_id).map(|card| card.id.clone()),
        _ => None,
    }
}

fn outlook(state: &GameState, viewer: PlayerId) -> Outlook {
    let enemy = opponent_of(viewer);
    match &state.result {
        Some(result) if result.winner == Winner::from(viewer) => Outlook::Won,
        Some(_) => Outlook::Lost,
        None if crate::state::can_lose(state, enemy)
            && crate::duos_life::effective_life(state, enemy) <= projected_board_damage(state, viewer) =>
        {
            Outlook::Lethal
        }
        None => Outlook::Open,
    }
}
