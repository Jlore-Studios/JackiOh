//! Vainglorious engine I's play rules (#7772): E31, VG #195's Field Trap (R7772004, §5.1, R2657001) pitting the
//! opponent's first two Units; E32, VG #196's aura form of C #23's `replacePlays` (R7772005, R449), applied at
//! §10.5 step 3.

use serde::{Deserialize, Serialize};

use crate::effects::{ForcedAttackArgs, GrantKeywordArgs, TargetSpec, forced_attack, grant_keyword};
use crate::script::{Effect, TriggerDef};
use crate::state::{CardInstance, GameState, find_instance};
use crate::wire::{CardType, GameEvent, GameEventType, Keyword, PlayerId, ZoneName, opponent_of};

/// R7772005: what an aura replaces its controller's plays with.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct PlayReplacement {
    /// The card each play becomes.
    pub def_id: String,
    /// The played types it replaces.
    pub types: Vec<CardType>,
    /// Keywords the new card is given.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keywords: Vec<Keyword>,
    /// The new card is Radiant (VG #196).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant: Option<bool>,
}

/// R7772005: `player`'s replacements reaching a play of `card`, in R68's order; none for a cast (R70).
pub fn play_replacements_for(
    state: &GameState,
    player: PlayerId,
    card: &CardInstance,
    cast: bool,
) -> Vec<PlayReplacement> {
    if cast {
        return Vec::new();
    }
    let type_ = crate::faces::card_type_of(state, card);
    crate::damage::acting_texts_of(state, player)
        .iter()
        .filter_map(|holder| crate::scripts::flags_of(state, holder).replaces_plays)
        .filter(|replacement| replacement.types.contains(&type_) && replacement.def_id != card.def_id)
        .collect()
}

/// R7772004: whether `id` was played as a Unit, or set as one (R783005).
fn played_as_unit(state: &GameState, id: &str) -> bool {
    let Some(card) = find_instance(state, id) else {
        return false;
    };
    let type_ = crate::alt_play::set_type_of(state, card)
        .unwrap_or_else(|| crate::faces::card_type_of_face(state, &card.def_id, card.radiant));
    type_ == CardType::Unit
}

/// R7772004: the Units `player` played this turn, in order (R98; casts excluded, R70).
pub fn units_played_this_turn(state: &GameState, player: PlayerId) -> Vec<String> {
    crate::query::played_ids_this_turn(state, player)
        .into_iter()
        .filter(|id| played_as_unit(state, id))
        .collect()
}

/// R7772004: on the opponent's second Unit play resolving (§10.5 step 7), both Units if on the field.
pub fn second_unit_play(state: &GameState, watcher: PlayerId, event: &GameEvent) -> Option<(String, String)> {
    let GameEvent::CardResolved {
        permanent: true,
        instance_id,
        ..
    } = event
    else {
        return None;
    };
    if crate::query::played_type_of(state, event) != Some(CardType::Unit) {
        return None;
    }
    let enemy = opponent_of(watcher);
    let units = units_played_this_turn(state, enemy);
    let [first, second] = units.as_slice() else {
        return None;
    };
    if second != instance_id {
        return None;
    }
    let on_field = |id: &str| {
        find_instance(state, id)
            .is_some_and(|card| card.zone.z() == ZoneName::Field && card.controller == enemy)
    };
    (on_field(first) && on_field(second)).then(|| (first.clone(), second.clone()))
}

/// R7772004 (VG #195): as the second resolves, both are given `keywords` and the second attacks the first
/// (R5238012); a Field Trap's trigger (R2657001).
pub fn pit_first_two_units(keywords: Vec<Keyword>) -> TriggerDef {
    TriggerDef::new(
        "pit-first-two-units",
        &[GameEventType::CardResolved],
        move |ctx, event| {
            let Some(me) = ctx.live_self() else {
                return Vec::new();
            };
            let Some((first, second)) = second_unit_play(ctx.state, me.controller, event) else {
                return Vec::new();
            };
            let instance = |id: &str| TargetSpec::Instance {
                instance_id: id.to_string(),
            };
            let mut effects: Vec<Effect> = Vec::new();
            for keyword in &keywords {
                for id in [&first, &second] {
                    effects.push(grant_keyword(GrantKeywordArgs {
                        target: instance(id),
                        keyword: keyword.clone(),
                    }));
                }
            }
            effects.push(forced_attack(ForcedAttackArgs {
                attacker: instance(&second),
                target: instance(&first),
                allies: Some(true),
            }));
            effects
        },
    )
    .with_when(|ctx, event| {
        ctx.live_self()
            .is_some_and(|me| second_unit_play(ctx.state, me.controller, event).is_some())
    })
}
