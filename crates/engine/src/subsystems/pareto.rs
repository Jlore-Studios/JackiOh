//! ME-PARETO (docs/meditative-set.md M5, MD-D28–MD-D30, R1125, R1126): the judge of "the AI optimal move" and
//! the Cane's attack. The judge is §10.7's scorer (`subsystems::scorer`) on the AI's value of a position
//! (R9991000), its verdict in the action's log row, so server, WASM and replay agree (R9991001); it scores plays
//! from the concealed view, its verdict in no view (§10.8). R1844001 (Stinkyscape #147, #147.2): the hint marks cards it would call optimal
//! (`pareto_hint_ids`), so hinted plays never set off an opposing Pareto Optimality.

use std::borrow::Cow;

use serde::{Deserialize, Serialize};

use crate::config::PARETO_CLOSE;
use crate::effects::combat::{ForcedAttackRandomArgs, forced_attack_random};
use crate::effects::targets::TargetSpec;
use crate::script::Effect;
use crate::state::{CardInstance, GameState, PlayJudgement, find_instance};
use crate::subsystems::judge::ask;
use crate::subsystems::scorer::Scored;
use crate::texts::Feature;
use crate::wire::{ActionBody, JudgeVerdict, PlayerId, opponent_of};

/// Whether `player`'s opponent has a card judging their plays: one acting (MD-D28), or a Scout set face-down
/// (R7774010).
pub fn watching(state: &GameState, player: PlayerId) -> bool {
    crate::query::acting_with_flag(
        state,
        opponent_of(player),
        crate::texts::Feature::judges_plays,
        |flags| flags.judges_plays,
    ) || scouting(state, opponent_of(player))
}

/// R7774010 (VG #114, #115): whether `player` has a face-down backrow card whose text scouts plays, a fused
/// one's ingredient included; it reads while face-down, as a Trap's trigger listens.
pub fn scouting(state: &GameState, player: PlayerId) -> bool {
    state.may_have(Feature::scouts_plays)
        && state.players[player].backrow.iter().flatten().any(|card| {
            card.face_up != Some(true)
                && crate::scripts::texts_of(state, card)
                    .iter()
                    .any(|text| text.flags.scouts_plays == Some(true))
        })
}

/// R7774010: the hand cards of `viewer`'s opponent that `viewer`'s Scouts would reveal now: in the
/// opponent's main phase, every playable card `judge_play` calls optimal (`optimal_play_ids`). R8566011: in
/// `viewer`'s own main phase too (`as_their_main_phase`). None otherwise.
pub fn scouted_ids(state: &GameState, viewer: PlayerId) -> Vec<String> {
    let player = opponent_of(viewer);
    if !scouting(state, viewer) {
        return Vec::new();
    }
    as_their_main_phase(state, player).map_or_else(Vec::new, |theirs| optimal_hand_ids(&theirs, player))
}

/// R5865300, R7599000: a play from elsewhere (a Flashback card's graveyard) is no hand card to reveal.
fn optimal_hand_ids(theirs: &GameState, player: PlayerId) -> Vec<String> {
    let mut ids = optimal_play_ids(theirs, player);
    ids.retain(|id| theirs.players[player].hand.iter().any(|card| &card.id == id));
    ids
}

/// The state a Scout judges `player`'s hand on: their main phase, or R8566011's stand-in for it.
fn as_their_main_phase(state: &GameState, player: PlayerId) -> Option<Cow<'_, GameState>> {
    if state.result.is_some() || state.pending.is_some() || state.phase != crate::wire::Phase::Main {
        return None;
    }
    if state.active == player {
        return Some(Cow::Borrowed(state));
    }
    let mut theirs = state.clone();
    theirs.active = player;
    let mana = &mut theirs.players[player].mana;
    mana.current = mana.current.max(mana.max);
    Some(Cow::Owned(theirs))
}

/// R7774010, R5865300, R8566011: after each action, a Scout's optimal picks are revealed, one at a time.
pub fn reveal_scouted(state: &mut GameState) {
    for player in crate::wire::PLAYER_IDS {
        if !scouting(state, crate::wire::opponent_of(player)) {
            continue;
        }
        let ids = ask(
            state,
            |verdict| match verdict {
                JudgeVerdict::Scouted { ids } => Some(ids.clone()),
                _ => None,
            },
            |state| unseen_scouted_ids(state, player),
            |ids| JudgeVerdict::Scouted { ids: ids.clone() },
        );
        if !ids.is_empty() {
            crate::revealed_hand::note_seen(state, player, ids.iter().map(String::as_str));
        }
    }
}

/// `scouted_ids` of `player`'s hand, or none, unjudged, when no card there is both playable and unseen:
/// `note_seen` skips a marked one. With one unseen, all are judged: its verdict depends on their scores.
fn unseen_scouted_ids(state: &GameState, player: PlayerId) -> Vec<String> {
    if !scouting(state, opponent_of(player)) {
        return Vec::new();
    }
    let unseen: Vec<&CardInstance> = state.players[player]
        .hand
        .iter()
        .filter(|card| !crate::revealed_hand::is_marked(state, player, &card.id))
        .collect();
    if unseen.is_empty() {
        return Vec::new();
    }
    let Some(theirs) = as_their_main_phase(state, player) else {
        return Vec::new();
    };
    // R2201001: `optimal_play_ids`' hold.
    let playable = crate::catalog::with_pool_hold(&theirs, || {
        unseen
            .iter()
            .any(|card| !crate::play_choices::play_actions_for(&theirs, player, card).is_empty())
    });
    if playable {
        optimal_hand_ids(&theirs, player)
    } else {
        Vec::new()
    }
}

/// R7774010: whether `judge_play` called `instance_id` optimal this turn, as it was played; a card set
/// face-down is judged under its fresh id (R227, `zones::fresh_face_down_id`).
pub fn judged_optimal(state: &GameState, instance_id: &str) -> bool {
    judgement_of(state).is_some_and(|judgement| {
        judgement.optimal && judgement.turn == state.turn && judgement.instance_id == instance_id
    })
}

/// R1125: `player`'s cards judged, each playable one and `also`, with their scores, in `legal_actions`' order;
/// `None` outside their main phase.
fn scored_plays(state: &GameState, player: PlayerId, also: Option<&str>) -> Option<Vec<(String, Scored)>> {
    let mut base = crate::subsystems::scorer::dry_run_base(state, player)?;
    // Not the last verdict: trials run `run_play_steps`, never `reduce`, which would overwrite it.
    base.play_judgement = None;
    let mut ids: Vec<String> = Vec::new();
    for action in crate::reduce::legal_actions(state, player) {
        if let ActionBody::Play { instance_id: id, .. } = action
            && !ids.contains(&id)
        {
            ids.push(id);
        }
    }
    if let Some(also) = also
        && !ids.iter().any(|id| id == also)
    {
        ids.push(also.to_string());
    }
    Some(
        ids.into_iter()
            .filter_map(|id| {
                let score = crate::subsystems::scorer::score_instance(state, player, &id, &base)?;
                Some((id, score))
            })
            .collect(),
    )
}

/// R9991002: optimal is the best card's priority (§10.7) and a value within `PARETO_CLOSE` of its own.
fn optimal_of(scored: &[(String, Scored)]) -> Vec<String> {
    let Some(best) = scored.iter().map(|(_, score)| score).min_by(|a, b| a.against(b)) else {
        return Vec::new();
    };
    scored
        .iter()
        .filter(|(_, score)| score.priority == best.priority && score.score >= best.score - PARETO_CLOSE)
        .map(|(id, _)| id.clone())
        .collect()
}

/// True when `instance_id` is among the optimal plays (R9991002) or was never scored, so no trigger fires
/// unearned.
pub fn judge_play(state: &GameState, player: PlayerId, instance_id: &str) -> bool {
    // A dry run judges no play: its verdict would read a judgement inside a judgement.
    if crate::subsystems::scorer::dry_running(state) {
        return true;
    }
    let Some(scored) = scored_plays(state, player, Some(instance_id)) else {
        return true;
    };
    !scored.iter().any(|(id, _)| id == instance_id) || optimal_of(&scored).iter().any(|id| id == instance_id)
}

/// R1844001: whether `player` sees the hint: on their turn when shown, or while their hinting card acts.
pub fn pareto_hint_active(state: &GameState, player: PlayerId) -> bool {
    state.active == player
        && (state.players[player].pareto_hint == Some(state.turn)
            || crate::query::acting_with_flag(state, player, crate::texts::Feature::hints_plays, |flags| {
                flags.hints_plays
            }))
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
        scored_plays(state, player, None).map_or_else(Vec::new, |scored| optimal_of(&scored))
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
