//! Vainglorious engine I's play rules (#7772, E31, E32; R7772004, R7772005).

use serde::{Deserialize, Serialize};

use crate::effects::{ForcedAttackArgs, GrantKeywordArgs, TargetSpec, forced_attack, grant_keyword};
use crate::script::{Effect, TriggerDef};
use crate::state::{CardInstance, GameState, find_instance};
use crate::wire::{CardType, GameEvent, GameEventType, Keyword, PlayerId, ZoneName, opponent_of};

/// R7772005.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct PlayReplacement {
    pub def_id: String,
    pub types: Vec<CardType>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keywords: Vec<Keyword>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant: Option<bool>,
}

/// R7772005: the acting replacements reaching this play; never a cast (R70).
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
    crate::damage::acting_texts_with(state, player, crate::texts::Feature::replaces_plays)
        .iter()
        .filter_map(|holder| crate::scripts::flags_of(state, holder).replaces_plays.clone())
        .filter(|replacement| {
            replacement.types.contains(&type_)
                && crate::catalog::identity_of(&replacement.def_id) != card.def_id
        })
        .collect()
}

fn played_as_unit(state: &GameState, id: &str) -> bool {
    let Some(card) = find_instance(state, id) else {
        return false;
    };
    let type_ = crate::alt_play::set_type_of(state, card)
        .unwrap_or_else(|| crate::faces::card_type_of_face(state, &card.def_id, card.radiant));
    type_ == CardType::Unit
}

/// R7772004, R98.
pub fn units_played_this_turn(state: &GameState, player: PlayerId) -> Vec<String> {
    crate::query::played_ids_this_turn(state, player)
        .into_iter()
        .filter(|id| played_as_unit(state, id))
        .collect()
}

/// R7772004: the opponent's first and second Units, as the second's play resolves.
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

/// R7772004 (VG #195): both given `keywords`, then the second attacks the first (R5238012).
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
