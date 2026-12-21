//! ME-PARETO (docs/meditative-set.md M5, MD-D28–MD-D30, R1125, R1126): the judge of "the AI optimal move" and
//! the Cane's attack. The judge is §10.7's scorer (`subsystems::scorer`), not the budgeted `crates/ai`
//! (CLAUDE.md rule 4), so server, WASM and replay agree; it scores plays from the concealed view, its verdict
//! in no view (§10.8). R1844001 (Stinkyscape #147, #147.2): the hint marks cards it would call optimal
//! (`pareto_hint_ids`), so hinted plays never set off an opposing Pareto Optimality.

use serde::{Deserialize, Serialize};

use crate::effects::combat::{ForcedAttackRandomArgs, forced_attack_random};
use crate::effects::targets::TargetSpec;
use crate::script::Effect;
use crate::state::{GameState, PlayJudgement, find_instance};
use crate::wire::{ActionBody, PlayerId, opponent_of};

/// Whether `player`'s opponent has a card judging their plays: one acting (MD-D28), or a Scout set face-down
/// (R7774010).
pub fn watching(state: &GameState, player: PlayerId) -> bool {
    crate::query::acting_with_flag(state, opponent_of(player), |flags| flags.judges_plays)
        || scouting(state, opponent_of(player))
}

/// R7774010 (VG #114, #115): whether `player` has a face-down backrow card whose text scouts plays, a fused
/// one's ingredient included; it reads while face-down, as a Trap's trigger listens.
pub fn scouting(state: &GameState, player: PlayerId) -> bool {
    state.players[player].backrow.iter().flatten().any(|card| {
        card.face_up != Some(true)
            && crate::scripts::texts_of(state, card)
                .iter()
                .any(|text| text.flags.scouts_plays == Some(true))
    })
}

/// R7774010: the hand cards of `viewer`'s opponent that `viewer`'s Scouts would reveal now: in the
/// opponent's main phase, every playable card `judge_play` calls optimal (`optimal_play_ids`). R8566011: in
/// `viewer`'s own main phase too, judged as if the opponent's main phase began now (`as_their_main_phase`),
/// so the Scout shows the card before its holder plays it. None otherwise.
pub fn scouted_ids(state: &GameState, viewer: PlayerId) -> Vec<String> {
    let player = opponent_of(viewer);
    if !scouting(state, viewer) {
        return Vec::new();
    }
    let mut ids = if state.active == player {
        optimal_play_ids(state, player)
    } else {
        as_their_main_phase(state, player).map_or_else(Vec::new, |theirs| optimal_play_ids(&theirs, player))
    };
    // R5865300, R7599000: a play from elsewhere (a Flashback card's graveyard) is no hand card to reveal.
    ids.retain(|id| state.players[player].hand.iter().any(|card| &card.id == id));
    ids
}

/// R8566011: `state` as `player`'s main phase would open on it: theirs to act, their mana refilled to its
/// most (§2.3). `None` while a prompt waits, a game is over or `player`'s opponent is outside their main
/// phase, when nothing is judged.
fn as_their_main_phase(state: &GameState, player: PlayerId) -> Option<GameState> {
    if state.result.is_some() || state.pending.is_some() || state.phase != crate::wire::Phase::Main {
        return None;
    }
    let mut theirs = state.clone();
    theirs.active = player;
    let mana = &mut theirs.players[player].mana;
    mana.current = mana.current.max(mana.max);
    Some(theirs)
}

/// R7774010, R5865300: after each action, the cards a Scout calls optimal in its controller's opponent's hand
/// are revealed to the Scout's controller one at a time, each until it leaves the hand: on either player's
/// turn (R8566011).
pub fn reveal_scouted(state: &mut GameState) {
    for player in crate::wire::PLAYER_IDS {
        let ids = scouted_ids(state, opponent_of(player));
        if ids.is_empty() {
            continue;
        }
        let mut held = state.players[player]
            .revealed_hand_cards
            .take()
            .unwrap_or_default();
        for id in ids {
            if !held.contains(&id) {
                held.push(id);
            }
        }
        state.players[player].revealed_hand_cards = Some(held);
    }
}

/// R7774010: whether `judge_play` called `instance_id` optimal this turn, as it was played; a card set
/// face-down is judged under its fresh id (R227, `zones::fresh_face_down_id`).
pub fn judged_optimal(state: &GameState, instance_id: &str) -> bool {
    judgement_of(state).is_some_and(|judgement| {
        judgement.optimal && judgement.turn == state.turn && judgement.instance_id == instance_id
    })
}

/// True when `instance_id` scores at least every other playable card (ties optimal, MD-D28) or stands alone,
/// so no trigger fires unearned.
pub fn judge_play(state: &GameState, player: PlayerId, instance_id: &str) -> bool {
    let Some(mut base) = crate::subsystems::scorer::dry_run_base(state, player) else {
        return true;
    };
    // Not the last verdict: trials run `run_play_steps`, never `reduce`, which would overwrite it.
    base.play_judgement = None;
    let mut candidates: Vec<String> = Vec::new();
    for action in crate::reduce::legal_actions(state, player) {
        if let ActionBody::Play { instance_id: id, .. } = action
            && !candidates.contains(&id)
        {
            candidates.push(id);
        }
    }
    let Some(mine) = crate::subsystems::scorer::score_instance(state, player, instance_id, Some(&mut base))
    else {
        return true;
    };
    for id in &candidates {
        if id == instance_id {
            continue;
        }
        let Some(other) = crate::subsystems::scorer::score_instance(state, player, id, Some(&mut base))
        else {
            continue;
        };
        if other.score > mine.score {
            return false;
        }
    }
    true
}

/// R1844001: whether `player` sees the hint: on their turn when shown, or while their hinting card acts.
pub fn pareto_hint_active(state: &GameState, player: PlayerId) -> bool {
    state.active == player
        && (state.players[player].pareto_hint == Some(state.turn)
            || crate::query::acting_with_flag(state, player, |flags| flags.hints_plays))
}

/// R1844001: `optimal_play_ids` while the hint is on; none while off.
pub fn pareto_hint_ids(state: &GameState, player: PlayerId) -> Vec<String> {
    if !pareto_hint_active(state, player) {
        return Vec::new();
    }
    optimal_play_ids(state, player)
}

/// R1844001, R7774010: the playable cards of `player` that `judge_play` calls optimal, in `legal_actions`'
/// order; none outside their main phase. Scored under the game's pool hold (R2201001), as the judge is inside
/// its step: `view_for` runs outside any.
pub fn optimal_play_ids(state: &GameState, player: PlayerId) -> Vec<String> {
    crate::catalog::with_pool_hold(state, || {
        let Some(mut base) = crate::subsystems::scorer::dry_run_base(state, player) else {
            return Vec::new();
        };
        // As in `judge_play`.
        base.play_judgement = None;
        let mut scored: Vec<(String, f64)> = Vec::new();
        for action in crate::reduce::legal_actions(state, player) {
            if let ActionBody::Play { instance_id: id, .. } = action
                && !scored.iter().any(|(held, _)| *held == id)
                && let Some(card) =
                    crate::subsystems::scorer::score_instance(state, player, &id, Some(&mut base))
            {
                scored.push((id, card.score));
            }
        }
        let best = scored
            .iter()
            .map(|(_, score)| *score)
            .fold(f64::NEG_INFINITY, f64::max);
        scored
            .into_iter()
            .filter(|(_, score)| *score >= best)
            .map(|(id, _)| id)
            .collect()
    })
}

/// The last stored verdict.
pub fn judgement_of(state: &GameState) -> Option<&PlayJudgement> {
    state.play_judgement.as_ref()
}

/// `cane_strike`'s argument: the Cane's id.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CaneArgs {
    pub cane: String,
}

/// MD-D30, R1126: the Cane's attack, if it acts and is its controller's: from the backrow it animates (R383,
/// home reserved), else no attack; then one forced attack on a random enemy (R53).
pub fn cane_strike(args: CaneArgs) -> Effect {
    Effect::new("caneStrike", move |ctx| {
        let Some(cane) = find_instance(ctx.state, &args.cane).cloned() else {
            return;
        };
        if cane.controller != ctx.controller {
            return;
        }
        if !crate::zones::acts_on_field(ctx.state, &cane) {
            return;
        }
        if !crate::animated::animate_card(ctx, &cane, crate::animated::AnimateOptions { position: None }) {
            return;
        }
        let effect = forced_attack_random(ForcedAttackRandomArgs {
            attacker: TargetSpec::Instance {
                instance_id: cane.id.clone(),
            },
            among: None,
            times: None,
        });
        (effect.apply)(ctx);
    })
}

/// MD-D30, R1126: after the state check the Cane goes home, unless it is its controller's turn.
pub fn cane_return(args: CaneArgs) -> Effect {
    Effect::new("caneReturn", move |ctx| {
        if ctx.state.active == ctx.controller {
            return;
        }
        let Some(cane) = find_instance(ctx.state, &args.cane).cloned() else {
            return;
        };
        if cane.controller != ctx.controller {
            return;
        }
        let _ = crate::animated::return_home(ctx, &cane);
    })
}
