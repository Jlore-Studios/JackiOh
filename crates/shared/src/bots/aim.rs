//! A ladder bot's aim arrow (SPEC §9.5, R738, R639000; #639): the aim a person's client would send
//! the opponent while making a move, so targeted plays and attacks show an arrow as a person's do.
//! Every end is a public handle, and only a move with a declared target aims, never a simple placement.
//! The relay judges aim visibility against the receiver's view (`aim_is_public`). The machine shows it
//! (`host/duel.rs`) a beat before the move, only for a bot that passes for a person (R1452).

use jackioh_engine::{
    ActionBody, Aim, AimEnd, DamageTarget, GameState, PlayerId, RANDOM_ATTACK_TARGET, Selection,
    attack_target_of, find_instance, slot_of,
};

fn field_end(state: &GameState, instance_id: &str) -> Option<AimEnd> {
    let instance = find_instance(state, instance_id)?;
    let slot = slot_of(state, instance)?;
    Some(AimEnd::Zone {
        player: slot.player,
        row: slot.row,
        lane: slot.lane,
    })
}

/// The end one declared target names: a hero, a zone, or the zone of a field card (`None` off the field).
fn target_end(state: &GameState, selection: &Selection) -> Option<Option<AimEnd>> {
    match selection {
        Selection::Hero { player } => Some(Some(AimEnd::Hero { player: *player })),
        Selection::Zone { player, row, lane } => Some(Some(AimEnd::Zone {
            player: *player,
            row: *row,
            lane: *lane,
        })),
        Selection::Instance { instance_id } => Some(field_end(state, instance_id)),
        Selection::Mode { .. } | Selection::Craft { .. } | Selection::None => None,
    }
}

/// A card in `seat`'s hand, by its place there.
fn hand_end(state: &GameState, seat: PlayerId, instance_id: &str) -> Option<AimEnd> {
    let index = state.players[seat]
        .hand
        .iter()
        .position(|card| card.id == instance_id)?;
    Some(AimEnd::Hand { player: seat, index })
}

fn declared(state: &GameState, source: AimEnd, targets: Option<&Vec<Selection>>) -> Option<Aim> {
    let target = targets?
        .iter()
        .filter_map(|selection| target_end(state, selection))
        .next_back()?;
    Some(Aim { source, target })
}

/// R639000, R738: the aim `seat` shows before `body`, on `state` as the bot decided it, or `None` for a
/// move a person's client shows no aim for (a random-target attack, a play, an Activate or a hero power
/// with no declared target).
pub fn bot_aim(state: &GameState, seat: PlayerId, body: &ActionBody) -> Option<Aim> {
    match body {
        ActionBody::Attack {
            attacker_id,
            target_id,
        } => {
            if target_id == RANDOM_ATTACK_TARGET {
                return None;
            }
            // R9663030: or a Unit attacking from the hand.
            let source = field_end(state, attacker_id).or_else(|| hand_end(state, seat, attacker_id))?;
            let target = match attack_target_of(state, target_id)? {
                DamageTarget::Hero { player } => AimEnd::Hero { player },
                DamageTarget::Unit { instance } => field_end(state, &instance.id)?,
            };
            Some(Aim {
                source,
                target: Some(target),
            })
        }
        ActionBody::Play {
            instance_id, targets, ..
        } => declared(state, hand_end(state, seat, instance_id)?, targets.as_ref()),
        ActionBody::Activate {
            instance_id, targets, ..
        } => declared(state, field_end(state, instance_id)?, targets.as_ref()),
        ActionBody::ActivatePower { instance_id, targets } => {
            let source = field_end(state, instance_id).unwrap_or(AimEnd::Hero { player: seat });
            declared(state, source, targets.as_ref())
        }
        _ => None,
    }
}
