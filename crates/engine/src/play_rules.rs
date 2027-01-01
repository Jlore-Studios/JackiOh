//! Vainglorious engine I's play rules (#7772, E31, E32; R7772004, R7772005, R9686002).

use serde::{Deserialize, Serialize};

use crate::effects::{ForcedAttackArgs, GrantKeywordArgs, TargetSpec, forced_attack, grant_keyword};
use crate::script::{Effect, TriggerDef};
use crate::state::{CardInstance, GameState, find_instance};
use crate::wire::{CardType, GameEvent, GameEventType, Keyword, PLAYER_IDS, PlayerId, ZoneName, opponent_of};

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
    /// R10232002: only a play made face-down as `RevealAt::Replaced` is replaced.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub optional: Option<bool>,
}

/// R10232002: the first optional replacement reaching this hand card, fixed with the play.
pub fn offered_replacement(
    state: &GameState,
    player: PlayerId,
    card: &CardInstance,
) -> Option<PlayReplacement> {
    reaching(state, player, card)
        .into_iter()
        .find(|replacement| replacement.optional == Some(true))
}

/// R10742011: what `replacement` lands as, to ask its zones of.
pub(crate) fn replacement_probe(player: PlayerId, replacement: &PlayReplacement) -> CardInstance {
    let radiant = replacement.radiant == Some(true);
    let mut probe = crate::effects::face_probe(&replacement.def_id, player, radiant);
    for keyword in &replacement.keywords {
        crate::effects::buff::grant_onto(&mut probe, keyword);
    }
    probe
}

/// R7772005: the acting replacements forced on this play; never a cast (R70).
pub fn play_replacements_for(
    state: &GameState,
    player: PlayerId,
    card: &CardInstance,
    cast: bool,
) -> Vec<PlayReplacement> {
    if cast {
        return Vec::new();
    }
    let mut forced = reaching(state, player, card);
    forced.retain(|replacement| replacement.optional != Some(true));
    forced
}

fn reaching(state: &GameState, player: PlayerId, card: &CardInstance) -> Vec<PlayReplacement> {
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
    (stands_with(state, enemy, first) && stands_with(state, enemy, second))
        .then(|| (first.clone(), second.clone()))
}

/// R9686002: whether the game lists its summoned Units: once it has, or while a card reads the list.
fn counts_summons(state: &GameState) -> bool {
    PLAYER_IDS
        .into_iter()
        .any(|player| state.players[player].turn_log.summoned_units.is_some())
        || crate::state::every_instance(state).any(|card| {
            let scripts = crate::scripts::scripts_ref(state, &card.def_id);
            [&scripts.base, &scripts.radiant]
                .into_iter()
                .any(|script| script.flags().counts_summons == Some(true))
        })
}

pub(crate) fn note_summoned(state: &mut GameState, event: &GameEvent) {
    let GameEvent::Summoned {
        player, instance_id, ..
    } = event
    else {
        return;
    };
    let is_unit = find_instance(state, instance_id)
        .is_some_and(|card| crate::faces::card_type_of(state, card) == CardType::Unit);
    if !is_unit || !counts_summons(state) {
        return;
    }
    let listed = state.players[*player]
        .turn_log
        .summoned_units
        .get_or_insert_with(Vec::new);
    if !listed.contains(instance_id) {
        listed.push(instance_id.clone());
    }
}

pub fn units_summoned_this_turn(state: &GameState, player: PlayerId) -> &[String] {
    state.players[player]
        .turn_log
        .summoned_units
        .as_deref()
        .unwrap_or(&[])
}

/// R9686002: the opponent's first and second summoned Units, as the second's play resolves or it arrives.
pub fn second_unit_summon(
    state: &GameState,
    watcher: PlayerId,
    event: &GameEvent,
) -> Option<(String, String)> {
    let instance_id = match event {
        GameEvent::CardResolved {
            permanent: true,
            instance_id,
            ..
        }
        | GameEvent::Summoned {
            instance_id,
            exits_from: None,
            ..
        } => instance_id,
        _ => return None,
    };
    let enemy = opponent_of(watcher);
    let [first, second, ..] = units_summoned_this_turn(state, enemy) else {
        return None;
    };
    if second != instance_id {
        return None;
    }
    (stands_with(state, enemy, first) && stands_with(state, enemy, second))
        .then(|| (first.clone(), second.clone()))
}

fn stands_with(state: &GameState, player: PlayerId, id: &str) -> bool {
    find_instance(state, id).is_some_and(|card| card.zone.z() == ZoneName::Field && card.controller == player)
}

type FirstTwo = fn(&GameState, PlayerId, &GameEvent) -> Option<(String, String)>;

/// R7772004, R767000 (VG #195 before #9686): the first two played.
pub fn pit_first_two_units(keywords: Vec<Keyword>) -> TriggerDef {
    pit_first_two(keywords, &[GameEventType::CardResolved], second_unit_play)
}

/// R9686002 (VG #195): the first two summoned.
pub fn pit_first_two_summoned(keywords: Vec<Keyword>) -> TriggerDef {
    pit_first_two(
        keywords,
        &[GameEventType::CardResolved, GameEventType::Summoned],
        second_unit_summon,
    )
}

/// R7772004 (VG #195): both given `keywords`, then the second attacks the first (R5238012).
fn pit_first_two(keywords: Vec<Keyword>, on: &[GameEventType], first_two: FirstTwo) -> TriggerDef {
    TriggerDef::new("pit-first-two-units", on, move |ctx, event| {
        let Some(me) = ctx.live_self() else {
            return Vec::new();
        };
        let Some((first, second)) = first_two(ctx.state, me.controller, event) else {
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
    })
    .with_when(move |ctx, event| {
        ctx.live_self()
            .is_some_and(|me| first_two(ctx.state, me.controller, event).is_some())
    })
}
