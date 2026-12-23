//! A fresh copy of a dead card (R8817000): its definition, the face it died on (R409, R4577002) and, for a
//! unit token, the X/X and Armor X it was summoned with (R57, R175), so its copy is no printed 0/0.

use serde::{Deserialize, Serialize};

use crate::effects::add_to_hand::AddToHandArgs;
use crate::effects::shuffle_into::ShuffleIntoArgs;
use crate::effects::summon::{StatsOverride, SummonArgs};
use crate::recursion_log::DeathRecord;
use crate::state::{CardInstance, GameState};
use crate::wire::GameEvent;
use crate::zones::TokenFace;

/// What a copy of a dead card keeps. Without a token's face it is `{ defId, radiant }`, the shape memories and
/// owed work held before R8817000.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DeadCopy {
    pub def_id: String,
    pub radiant: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token_face: Option<TokenFace>,
}

impl From<&DeathRecord> for DeadCopy {
    fn from(death: &DeathRecord) -> Self {
        DeadCopy {
            def_id: death.def_id.clone(),
            radiant: death.radiant,
            token_face: death.token_face,
        }
    }
}

impl DeadCopy {
    /// The card a `destroyed` reports; `None` for any other event.
    pub fn of_event(event: &GameEvent) -> Option<Self> {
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

    /// A card read while it still stood, before R78's reset.
    pub fn of_card(state: &GameState, card: &CardInstance) -> Self {
        DeadCopy {
            def_id: card.def_id.clone(),
            radiant: card.radiant,
            token_face: crate::zones::copied_token_face(state, card),
        }
    }

    /// The same card on the Radiant face if `radiant`, else on the face it died on.
    pub fn or_radiant(mut self, radiant: bool) -> Self {
        self.radiant |= radiant;
        self
    }

    fn face(&self) -> TokenFace {
        self.token_face.unwrap_or_default()
    }

    /// `summon`'s arguments for the copy.
    pub fn summon_args(&self) -> SummonArgs {
        let face = self.face();
        SummonArgs {
            def_id: Some(self.def_id.clone()),
            radiant: self.radiant.then_some(true),
            stats_override: face.stats_override.map(|stats| StatsOverride {
                attack: stats.attack,
                health: stats.health,
            }),
            armor_override: face.armor_override,
            ..SummonArgs::default()
        }
    }

    /// `addToHand`'s arguments for the copy.
    pub fn add_to_hand_args(&self) -> AddToHandArgs {
        let face = self.face();
        AddToHandArgs {
            def_id: Some(self.def_id.clone()),
            radiant: self.radiant.then_some(true),
            stats_override: face.stats_override,
            armor_override: face.armor_override,
            ..AddToHandArgs::default()
        }
    }

    /// `shuffleInto`'s arguments for one copy.
    pub fn shuffle_into_args(&self) -> ShuffleIntoArgs {
        let face = self.face();
        ShuffleIntoArgs {
            def_id: self.def_id.clone(),
            count: 1,
            radiant: self.radiant.then_some(true),
            stats_override: face.stats_override,
            armor_override: face.armor_override,
            ..ShuffleIntoArgs::default()
        }
    }
}
