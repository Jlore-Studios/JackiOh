//! A copy of a dead card (R8817000): its definition, its face and, for a token, the X/X and Armor X it was
//! summoned with; no buff, damage, granted keyword or later Set Stats (R1185002, R4577002).

use serde::{Deserialize, Serialize};

use crate::effects::add_to_hand::AddToHandArgs;
use crate::effects::shuffle_into::ShuffleIntoArgs;
use crate::effects::summon::SummonArgs;
use crate::effects::targets::PlayerSpec;
use crate::recursion_log::DeathRecord;
use crate::state::{CardInstance, GameState};
use crate::wire::{AttackHealth, GameEvent};
use crate::zones::{TokenFace, copied_token_face};

/// What a copy of a dead card is made of. Plain JSON, `{ defId, radiant }` but for a token with a summoned
/// face, so what a card remembers or a combat owes keeps its shape. `token_face` holds the raw X, which a
/// Radiant Ghoul Token wears doubled (R349).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DeadCopy {
    pub def_id: String,
    pub radiant: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token_face: Option<TokenFace>,
}

impl From<&DeathRecord> for DeadCopy {
    fn from(death: &DeathRecord) -> DeadCopy {
        DeadCopy {
            def_id: death.def_id.clone(),
            radiant: death.radiant,
            token_face: death.token_face,
        }
    }
}

impl DeadCopy {
    /// Of the card a `destroyed` names; `None` for any other event.
    pub fn of_event(event: &GameEvent) -> Option<DeadCopy> {
        let GameEvent::Destroyed {
            def_id,
            radiant,
            token_face,
            ..
        } = event
        else {
            return None;
        };
        Some(DeadCopy {
            def_id: def_id.clone(),
            radiant: *radiant == Some(true),
            token_face: *token_face,
        })
    }

    /// Of a Unit read while it stood.
    pub fn of_unit(state: &GameState, unit: &CardInstance) -> DeadCopy {
        DeadCopy {
            def_id: unit.def_id.clone(),
            radiant: unit.radiant,
            token_face: copied_token_face(state, unit),
        }
    }

    /// Without the token's face unless `keeps`: the scripts kept from before R8817000 (R767000).
    pub fn keeping_face(self, keeps: bool) -> DeadCopy {
        DeadCopy {
            token_face: self.token_face.filter(|_| keeps),
            ..self
        }
    }

    /// Radiant too when `radiant`.
    pub fn or_radiant(self, radiant: bool) -> DeadCopy {
        DeadCopy {
            radiant: self.radiant || radiant,
            ..self
        }
    }

    fn stats(&self) -> Option<AttackHealth> {
        self.token_face.and_then(|face| face.stats_override)
    }

    fn armor(&self) -> Option<i32> {
        self.token_face.and_then(|face| face.armor_override)
    }

    pub fn summon_args(&self) -> SummonArgs {
        SummonArgs {
            def_id: Some(self.def_id.clone()),
            radiant: self.radiant.then_some(true),
            stats_override: self.stats(),
            armor_override: self.armor(),
            ..SummonArgs::default()
        }
    }

    pub fn hand_args(&self) -> AddToHandArgs {
        AddToHandArgs {
            def_id: Some(self.def_id.clone()),
            radiant: self.radiant.then_some(true),
            stats_override: self.stats(),
            armor_override: self.armor(),
            ..AddToHandArgs::default()
        }
    }

    /// One copy into its controller's library.
    pub fn shuffle_args(&self) -> ShuffleIntoArgs {
        ShuffleIntoArgs {
            def_id: self.def_id.clone(),
            count: 1,
            player: Some(PlayerSpec::SelfSide),
            radiant: self.radiant.then_some(true),
            stats_override: self.stats(),
            armor_override: self.armor(),
            ..ShuffleIntoArgs::default()
        }
    }
}
