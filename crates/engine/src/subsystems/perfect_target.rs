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

/// What a play leaves, best highest: how the game stands, then the board and the heroes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Worth {
    outlook: Outlook,
    /// Units' stats and hero Health, the viewer's less the enemy's.
    swing: i32,
    /// Between equal boards (a Freeze): the target's own stats.
    target: i32,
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
        let Some((id, size)) = play_fields(&action)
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
            swing: strength(&trial, viewer) - strength(&trial, opponent_of(viewer)),
            target: size,
        };
        // The first of equals: `dry_run_plays`' order, heroes and enemy Units before the viewer's own.
        if best.as_ref().is_none_or(|(held, _)| worth > *held) {
            best = Some((worth, id));
        }
    }
    best.map(|(_, id)| id)
}

fn named(state: &GameState, target: &Selection) -> Option<(String, i32)> {
    match target {
        Selection::Hero { player } => Some((format!("{}{player}", crate::combat::HERO_TARGET_PREFIX), 0)),
        Selection::Instance { instance_id } => {
            let card = find_instance(state, instance_id)?;
            let size = if card.zone.z() == crate::wire::ZoneName::Field {
                size_of(state, card)
            } else {
                0
            };
            Some((instance_id.clone(), size))
        }
        _ => None,
    }
}

fn size_of(state: &GameState, unit: &CardInstance) -> i32 {
    let view = crate::layers::unit_view(state, unit);
    view.attack + view.health
}

fn strength(state: &GameState, player: PlayerId) -> i32 {
    let units: i32 = crate::zones::active_units_of(state, player)
        .into_iter()
        .map(|unit| size_of(state, unit))
        .sum();
    units + crate::duos_life::effective_life(state, player)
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
