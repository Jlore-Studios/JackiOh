//! Counters on an instance, locks on a zone (§6.3). Plague Counters (`crate::plague`, R471) clear as the card
//! leaves the field (R78); a Lock outlives occupants. Also R429's play count (R1185001).

use serde::{Deserialize, Serialize};

use super::targets::{PlayerSpec, TargetSpec, instance_of, player_of};
use crate::plague::{place_plague_on, remove_plague};
use crate::script::{Effect, EffectContext};
use crate::state::{CardInstance, GameState, find_instance_mut};
use crate::wire::{GameEvent, PLAYER_IDS, PlayerId, Row};
use crate::zones::{ZoneSlot, is_locked, lock_zone, row_size, slot_of, unlock_zone};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct PlagueArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<TargetSpec>,
    pub amount: i32,
}

/// #91: place Plague Counters as one placement (R471); a negative amount removes them, floor 0.
pub fn plague(args: PlagueArgs) -> Effect {
    Effect::new("plague", move |ctx| {
        let this = TargetSpec::SelfCard;
        let Some(card) = instance_of(ctx, args.target.as_ref().unwrap_or(&this)) else {
            return;
        };
        let amount = args.amount;
        if amount > 0 {
            place_plague_on(ctx, &card, amount);
        } else {
            remove_plague(ctx, &card, -amount);
        }
    })
}

/// Which zone a Lock names: this card's, a named card's (#36 locks before its destroy), or a lane (§3.1).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(tag = "of", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum ZoneSpec {
    #[serde(rename = "self")]
    SelfCard,
    Chosen {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        index: Option<usize>,
    },
    Lane {
        row: Row,
        lane: i32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        player: Option<PlayerSpec>,
    },
}

fn zone_for(ctx: &EffectContext<'_>, spec: &ZoneSpec) -> Option<ZoneSlot> {
    match spec {
        ZoneSpec::Lane { row, lane, player } => {
            if *lane < 1 || *lane > row_size(*row) {
                return None;
            }
            Some(ZoneSlot {
                player: player_of(ctx, player.unwrap_or(PlayerSpec::SelfSide)),
                row: *row,
                lane: *lane,
            })
        }
        ZoneSpec::SelfCard => ctx.live_self().and_then(|card| slot_of(ctx.state, card)),
        ZoneSpec::Chosen { index } => {
            let card = instance_of(ctx, &TargetSpec::Chosen { index: *index })?;
            slot_of(ctx.state, &card)
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct LockArgs {
    pub zone: ZoneSpec,
}

/// §3.2: the zone takes no plays until `unlock` (B5 E20), though a summon, move or return enters (R688,
/// R5380000).
pub fn lock(args: LockArgs) -> Effect {
    Effect::new("lock", move |ctx| {
        let Some(slot) = zone_for(ctx, &args.zone) else {
            return;
        };
        if is_locked(ctx.state, slot) {
            return;
        }
        lock_zone(&mut *ctx.state, slot);
        ctx.events.push(GameEvent::Locked {
            player: slot.player,
            row: slot.row,
            lane: slot.lane,
        });
    })
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct UnlockArgs {
    pub zone: ZoneSpec,
}

/// B5 E20: a Locked zone accepts plays again (R688).
pub fn unlock(args: UnlockArgs) -> Effect {
    Effect::new("unlock", move |ctx| {
        let Some(slot) = zone_for(ctx, &args.zone) else {
            return;
        };
        if !is_locked(ctx.state, slot) {
            return;
        }
        unlock_zone(&mut *ctx.state, slot);
        ctx.events.push(GameEvent::Unlocked {
            player: slot.player,
            row: slot.row,
            lane: slot.lane,
        });
    })
}

/// `raiseTimesPlayed`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct RaiseTimesPlayedArgs {
    pub def_id: String,
    pub amount: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
}

/// Every card of `def_id` `player` owns, in `find_instance`'s order.
fn owned_copies(state: &GameState, player: PlayerId, def_id: &str) -> Vec<CardInstance> {
    let mut out: Vec<CardInstance> = Vec::new();
    for side in PLAYER_IDS {
        let cards = &state.players[side];
        let field = cards
            .units
            .iter()
            .flatten()
            .flatten()
            .chain(cards.backrow.iter().flatten())
            .chain(cards.backrow_piles.iter().flatten().flatten())
            .chain(cards.carried.iter().flatten().flatten());
        let all = cards
            .hand
            .iter()
            .chain(cards.library.iter())
            .chain(cards.graveyard.iter())
            .chain(cards.exile.iter())
            .chain(field)
            .chain(cards.resolving.iter());
        out.extend(
            all.filter(|card| card.owner == player && crate::catalog::is_card(&card.def_id, def_id))
                .cloned(),
        );
    }
    out
}

/// R1185001 (M+ #1.1): `amount` more on R429's play count of every card of `defId` the player owns that
/// counts plays (M #8, R840). No play, so no win (R850); a later copy starts at 0 (R57); each reports
/// `numberChanged`, hidden as its zone is (R97).
pub fn raise_times_played(args: RaiseTimesPlayedArgs) -> Effect {
    Effect::new("raiseTimesPlayed", move |ctx| {
        if args.amount <= 0 {
            return;
        }
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        for card in owned_copies(ctx.state, player, &args.def_id) {
            if crate::scripts::script_of(ctx.state, &card).flags().counts_plays != Some(true) {
                continue;
            }
            let count = crate::times_played::times_played_of(&card) + args.amount;
            let hidden_from = super::card_scope::unreadable_by(ctx.state, &card);
            if let Some(live) = find_instance_mut(ctx.state, &card.id) {
                live.times_played = Some(count);
            }
            ctx.events.push(GameEvent::NumberChanged {
                instance_id: card.id.clone(),
                def_id: card.def_id.clone(),
                key: "timesPlayed".to_string(),
                value: count,
                hidden_from: if hidden_from.is_empty() {
                    None
                } else {
                    Some(hidden_from)
                },
            });
        }
    })
}
