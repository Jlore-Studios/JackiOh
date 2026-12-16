//! Vainglorious engine I (#7772, E31 and E32): play rules.
//!
//! - E31, VG #195 Black Hands (R7772004): a Field Trap (§5.1, R2657001) whose firing is the opponent's second
//!   Unit play of a turn resolving; it makes that Unit attack the first (`pit_first_two_units`), so its reveal
//!   and its later firings, its "Aura", are one trigger. `units_played_this_turn` and `second_unit_play` read it.
//! - E32, VG #196 Certified Throwcon (R7772005): `StaticFlags.replaces_plays`, an aura form of C #23's
//!   `replacePlays` (R449): a play of a listed type its controller makes is replaced at §10.5 step 3 by a new card
//!   given keywords, which resolves as that play (`play_steps::replace_played_card`).

use serde::{Deserialize, Serialize};

use crate::effects::{ForcedAttackArgs, GrantKeywordArgs, TargetSpec, forced_attack, grant_keyword};
use crate::script::{Effect, TriggerDef};
use crate::state::{CardInstance, GameState, find_instance};
use crate::wire::{CardType, GameEvent, GameEventType, Keyword, PlayerId, ZoneName, opponent_of};

/// R7772005: what an aura replaces its controller's plays with (`StaticFlags.replaces_plays`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct PlayReplacement {
    /// The card each play becomes.
    pub def_id: String,
    /// The played types it replaces (VG #196: Unit and Field Spell).
    pub types: Vec<CardType>,
    /// Keywords the new card is given (VG #196: Stack and Flexible).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keywords: Vec<Keyword>,
    /// The new card is Radiant (VG #196's Radiant face).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant: Option<bool>,
}

/// R7772005: the replacements acting for `player` that reach a play of `card`, in R68's order; never a cast
/// (R70), which no "you play" reaches.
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

/// R7772004: whether the card of `id` was played as a Unit: its face's type, or the type it was set as (R783005).
fn played_as_unit(state: &GameState, id: &str) -> bool {
    let Some(card) = find_instance(state, id) else {
        return false;
    };
    let type_ = crate::alt_play::set_type_of(state, card)
        .unwrap_or_else(|| crate::faces::card_type_of_face(state, &card.def_id, card.radiant));
    type_ == CardType::Unit
}

/// R7772004: the Units `player` has played this turn, in order (R98's play log; a cast is no play, R70).
pub fn units_played_this_turn(state: &GameState, player: PlayerId) -> Vec<String> {
    crate::query::played_ids_this_turn(state, player)
        .into_iter()
        .filter(|id| played_as_unit(state, id))
        .collect()
}

/// R7772004: when `event` is the resolving of `watcher`'s opponent's second Unit play this turn (§10.5 step 7's
/// `cardResolved`, after its Cry), the first Unit and the second, both on the field.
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

/// R7772004 (VG #195 Black Hands): "the first two Units your opponent plays each turn attack each other": as
/// the second resolves, each of the two is given `keywords` (Radiant: Fragile), then the second attacks the
/// first, a forced attack on an ally (R5238012). A Field Trap's trigger: its first firing reveals it, the later
/// ones are plain (R2657001).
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
