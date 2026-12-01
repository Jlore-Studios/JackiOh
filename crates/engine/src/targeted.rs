//! Meditative+ #17 Dogpile (R1180005): "After another Spell of yours that targeted an enemy resolves, cast
//! this at it" from hand or deck.
//!
//! 1. **Targets.** A resolving Spell notes its enemy targets (`TARGETED_KEY`): declared (§10.5 step 5), Echo
//!    (step 6), prompts (§10.6); only while an answering card is held, so other games' hashes hold (D9).
//! 2. **Answer.** At §10.5 step 7 `cardResolved` names the answering card (`answer`, hidden, so no view
//!    forwards it, §10.8); its hand and deck triggers (R464) cast it at that enemy (`effects::cast` with
//!    `aimOnly`).
//! 3. **Bound** (R1180006): a self-refilling deck could answer forever, so `answerChain` stops at
//!    SPELL_ANSWER_CHAIN_CAP.

use serde_json::Value;

use crate::config::SPELL_ANSWER_CHAIN_CAP;
use crate::state::{AnswerChain, CardInstance, GameState, find_instance, find_instance_mut};
use crate::wire::{CardType, PlayerId, Selection, SpellAnswer, Zone, opponent_of};

/// R1180005: noted enemies (§10.1).
pub const TARGETED_KEY: &str = "@targeted";

/// R1180005: this card answers from where it lies.
fn answers(state: &GameState, card: &CardInstance) -> bool {
    crate::scripts::flags_of(state, card).answers_targeted_spells == Some(true)
}

/// R1180005: `player` holds an answerer.
pub fn listens_for_targeted_spells(state: &GameState, player: PlayerId) -> bool {
    let side = &state.players[player];
    side.hand
        .iter()
        .chain(side.library.iter())
        .any(|card| answers(state, card))
}

/// R1180005: `pick` is the opponent's hero or a Unit on their side now.
pub fn is_enemy_target(state: &GameState, player: PlayerId, pick: &Selection) -> bool {
    match pick {
        Selection::Hero { player: hero } => *hero != player,
        Selection::Instance { instance_id } => crate::zones::active_units_of(state, opponent_of(player))
            .iter()
            .any(|unit| unit.id == *instance_id),
        _ => false,
    }
}

/// R1180005: note new enemies of `picks` on the resolving Spell `card_id`, if a Spell there.
pub fn note_spell_targets(state: &mut GameState, card_id: &str, picks: &[Selection]) {
    if picks.is_empty() {
        return;
    }
    let Some(card) = find_instance(state, card_id) else {
        return;
    };
    let Zone::Resolving { player } = card.zone else {
        return;
    };
    if crate::faces::card_type_of(state, card) != CardType::Spell
        || !listens_for_targeted_spells(state, player)
    {
        return;
    }
    let mut noted: Vec<Selection> = noted_targets(card);
    for pick in picks {
        if is_enemy_target(state, player, pick) && !noted.contains(pick) {
            noted.push(pick.clone());
        }
    }
    if noted.is_empty() {
        return;
    }
    let value = serde_json::to_value(&noted).unwrap_or(Value::Null);
    if let Some(card) = find_instance_mut(state, card_id) {
        card.memory.insert(TARGETED_KEY.to_string(), value);
    }
}

fn noted_targets(card: &CardInstance) -> Vec<Selection> {
    card.memory
        .get(TARGETED_KEY)
        .and_then(|value| serde_json::from_value(value.clone()).ok())
        .unwrap_or_default()
}

/// R1180005, §10.5 step 7: take the notes before R78 resets them.
pub fn take_spell_targets(state: &mut GameState, card_id: &str) -> Vec<Selection> {
    let Some(card) = find_instance_mut(state, card_id) else {
        return Vec::new();
    };
    let noted = noted_targets(card);
    card.memory.shift_remove(TARGETED_KEY);
    noted
}

/// R1180005: the answerer (leftmost in hand, else top of deck) and the first `targeted` still an enemy.
pub fn spell_answer_for(
    state: &GameState,
    player: PlayerId,
    resolved_id: &str,
    targeted: &[Selection],
) -> Option<SpellAnswer> {
    let at = targeted
        .iter()
        .find(|pick| is_enemy_target(state, player, pick))?;
    let side = &state.players[player];
    let by = side
        .hand
        .iter()
        .chain(side.library.iter())
        .find(|card| card.id != resolved_id && answers(state, card))?;
    Some(SpellAnswer {
        by: by.id.clone(),
        at: at.clone(),
    })
}

/// R1180005, R1180006: name the answer; the last-named card's resolution continues the chain, others restart
/// it, capped at SPELL_ANSWER_CHAIN_CAP.
pub fn name_spell_answer(
    state: &mut GameState,
    player: PlayerId,
    resolved_id: &str,
    targeted: &[Selection],
) -> Option<SpellAnswer> {
    let depth = match &state.players[player].answer_chain {
        Some(chain) if chain.by == resolved_id => chain.depth,
        _ => 0,
    };
    let answer = if targeted.is_empty() || depth >= SPELL_ANSWER_CHAIN_CAP {
        None
    } else {
        spell_answer_for(state, player, resolved_id, targeted)
    };
    state.players[player].answer_chain = answer.as_ref().map(|named| AnswerChain {
        by: named.by.clone(),
        depth: depth + 1,
    });
    answer
}

/// R1180005, R946: `option` matches an aimed cast's pick, by id or `prompts::option_key`.
pub fn aims_at_pick(option: &Selection, aimed: &str) -> bool {
    matches!(option, Selection::Instance { instance_id } if instance_id == aimed)
        || crate::prompts::option_key(option) == aimed
}
