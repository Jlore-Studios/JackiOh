//! Trigger multipliers (docs/meditative-set.md M5, ME-TRIG; R820–R823, R3536003): extra runs of a player's
//! hooks of one kind, read off cards acting on their field: `TurnHooks` (Meditative #9, R821), `CryAndDeath`
//! (Meditative #10, R822, R823), `Evolutions` (replays before issue #7619, R3536003), and the hand buffs of
//! Stinkyscape+ #3 (R7619002). The highest holds, never stacking (R820), as Drakkari Enchanter and Brann
//! Bronzebeard.

use crate::config::TRIGGER_EXTRA_NONE;
use crate::script::{HookArgs, Script, TriggerExtraHook};
use crate::state::GameState;
use crate::texts::Feature;
use crate::wire::PlayerId;

/// Which hooks a multiplier reaches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Multiplied {
    /// Start and End of turn (R821).
    TurnHooks,
    /// Cry and Death (R822, R823).
    CryAndDeath,
    /// Death alone (R4589003, IA #118).
    Deaths,
    /// Reborn returns (R4589003, IA #118).
    Reborns,
    /// Evolve texts (R3536003).
    Evolutions,
    /// Stat gains on a card in a hand (R7619002).
    HandBuffs,
}

impl Multiplied {
    /// `hook_of`'s field.
    fn feature(self) -> Feature {
        match self {
            Multiplied::TurnHooks => Feature::turn_hook_extra,
            Multiplied::CryAndDeath => Feature::cry_death_extra,
            Multiplied::Deaths => Feature::death_extra,
            Multiplied::Reborns => Feature::reborn_extra,
            Multiplied::Evolutions => Feature::evolve_extra,
            Multiplied::HandBuffs => Feature::hand_buff_extra,
        }
    }

    fn hook_of(self, script: &Script) -> Option<&TriggerExtraHook> {
        match self {
            Multiplied::TurnHooks => script.turn_hook_extra.as_ref(),
            Multiplied::CryAndDeath => script.cry_death_extra.as_ref(),
            Multiplied::Deaths => script.death_extra.as_ref(),
            Multiplied::Reborns => script.reborn_extra.as_ref(),
            Multiplied::Evolutions => script.evolve_extra.as_ref(),
            Multiplied::HandBuffs => script.hand_buff_extra.as_ref(),
        }
    }
}

/// R820: the highest extra runs a card acting on `player`'s side gives (`zones::acting_on`: backrow Units,
/// R1081000, R1824000; not face-down, R1487000), else `TRIGGER_EXTRA_NONE`.
pub fn extra_runs(state: &GameState, player: PlayerId, kind: Multiplied) -> i32 {
    let standing = crate::zones::StandingAt::AmongUnits;
    let cards = crate::zones::acting_with(state, player, standing, kind.feature());
    let mut highest = TRIGGER_EXTRA_NONE;
    for card in cards {
        if crate::preview::lasting_text_off(state, card) {
            continue;
        }
        let script = crate::scripts::script_of(state, card);
        let Some(hook) = kind.hook_of(&script) else {
            continue;
        };
        let extra = hook(HookArgs {
            state,
            self_: card,
            radiant: card.radiant,
        });
        highest = highest.max(extra);
    }
    highest
}

/// R4589003: the higher of Cry-and-Death (R823) and Death-only (R820).
pub fn death_runs(state: &GameState, player: PlayerId) -> i32 {
    extra_runs(state, player, Multiplied::CryAndDeath).max(extra_runs(state, player, Multiplied::Deaths))
}

/// R4589003: any Reborn multiplier acting on `player`'s side.
pub fn reborns_doubled(state: &GameState, player: PlayerId) -> bool {
    extra_runs(state, player, Multiplied::Reborns) > 0
}
