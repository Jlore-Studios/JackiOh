//! Disenchant (R7760020, R7760021): a free main-phase action moving a card with it from hand to its
//! owner's graveyard; no play, cast or discard. `why_disenchant_refused` alone judges one (§9.3).

use crate::script::{AuraEntry, AuraHook, EngineSink, StatMod};
use crate::state::{CardInstance, EngineError, GameState};
use crate::wire::{Enchantment, GameEvent, Keyword, KeywordKind, PlayerId, Zone};
use crate::zones::{OffFieldZone, move_to_zone, report_graveyard_landing};

/// R7760020: read through the layers (§10.4).
pub fn is_disenchantable(state: &GameState, card: &CardInstance) -> bool {
    crate::layers::unit_has(state, card, KeywordKind::Disenchant)
}

/// R7760020: "Your cards have Disenchant" (VG #133).
pub fn disenchant_hand_aura() -> AuraHook {
    crate::script::aura_hook(|args| {
        let controller = args.self_.controller;
        vec![AuraEntry {
            applies: Box::new(
                move |card: &CardInstance| matches!(card.zone, Zone::Hand { player } if player == controller),
            ),
            mod_: StatMod {
                keywords: Some(vec![Keyword::Disenchant]),
                ..StatMod::default()
            },
        }]
    })
}

/// R7760020: the card a `disenchanted` event names, for a trigger on it.
pub fn disenchanted_card(event: &GameEvent) -> Option<(PlayerId, &str)> {
    match event {
        GameEvent::Disenchanted {
            player, instance_id, ..
        } => Some((*player, instance_id.as_str())),
        _ => None,
    }
}

/// R7760020; R7760021: no unit token, which would cease (R11).
pub fn why_disenchant_refused(
    state: &GameState,
    player: PlayerId,
    instance_id: &str,
) -> Result<(), EngineError> {
    crate::trade::why_not_in_main_phase(state, player)?;
    let Some(card) = state.players[player]
        .hand
        .iter()
        .find(|card| card.id == instance_id)
    else {
        return Err(EngineError::new(format!("no card {instance_id} in your hand")));
    };
    let name = || crate::catalog::def_of(Some(state), &card.def_id).name.clone();
    if !is_disenchantable(state, card) {
        return Err(EngineError::new(format!("{} does not have Disenchant", name())));
    }
    if crate::zones::is_unit_token(state, card) {
        return Err(EngineError::new(format!(
            "{} is a Unit token, which would cease to exist instead of staying in your graveyard",
            name()
        )));
    }
    Ok(())
}

/// R7760020: to the graveyard, then `disenchanted` for its triggers.
pub fn apply_disenchant(
    sink: &mut EngineSink<'_>,
    player: PlayerId,
    instance_id: &str,
) -> Result<(), EngineError> {
    why_disenchant_refused(sink.state, player, instance_id)?;
    let Some(mut card) = sink.state.players[player]
        .hand
        .iter()
        .find(|card| card.id == instance_id)
        .cloned()
    else {
        return Err(EngineError::new(format!("no card {instance_id} in your hand")));
    };
    let moved = move_to_zone(sink.state, &mut card, OffFieldZone::Graveyard, Default::default());
    sink.events.push(GameEvent::Disenchanted {
        player,
        instance_id: card.id.clone(),
        def_id: card.def_id.clone(),
    });
    report_graveyard_landing(sink, &card, moved);
    discount_the_others(sink.state, player, &card);
    Ok(())
}

/// R7780004 (VG #99): the card's `DisenchantDiscount`s, off its group's others in the hand.
fn discount_the_others(state: &mut GameState, player: PlayerId, card: &CardInstance) {
    let discounts: Vec<(String, i32)> = crate::enchantments::enchantments_of(card)
        .iter()
        .filter_map(|entry| match entry {
            Enchantment::DisenchantDiscount { group, amount } => Some((group.clone(), *amount)),
            _ => None,
        })
        .collect();
    for (group, amount) in discounts {
        for other in state.players[player].hand.iter_mut() {
            let shares = crate::enchantments::enchantments_of(other)
                .iter()
                .any(|entry| matches!(entry, Enchantment::DisenchantDiscount { group: held, .. } if *held == group));
            if other.id != card.id && shares {
                other.cost_mod -= amount;
            }
        }
    }
}
