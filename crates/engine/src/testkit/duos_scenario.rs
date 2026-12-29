//! `duos_scenario` (#936 S4): a begun Duos game built from the wrapper's functions, decks from the registered
//! catalog.

use crate::duos::{DuosState, duos_begin, duos_create, duos_reduce};
use crate::setup::mulligan_prompt_for;
use crate::wire::{
    ActionBody, DUOS_SEATS, DuosAction, DuosActionBody, DuosCreateOptions, DuosDecks, DuosTeamRules, PerTeam,
};

/// A begun Duos game from decks A1, A2, B1, B2, every mulligan kept. Panics naming a refusing seat.
pub fn duos_scenario(seed: &str, decks: DuosDecks, teams: Option<PerTeam<DuosTeamRules>>) -> DuosState {
    let created = duos_create(&DuosCreateOptions {
        seed: seed.to_string(),
        decks,
        teams,
        ..DuosCreateOptions::default()
    });
    let mut state = duos_begin(&created).state;
    for seat in DUOS_SEATS {
        let Some(prompt) = mulligan_prompt_for(&state.duels[seat.duel()], seat.player()) else {
            continue;
        };
        let keep: Vec<String> = prompt.options.iter().map(|option| option.key.clone()).collect();
        let action = DuosAction {
            seat,
            nonce: format!("duos-scenario-mulligan-{seat}"),
            body: DuosActionBody::Duel {
                body: ActionBody::Mulligan { keep },
            },
            judged: Vec::new(),
        };
        let result = duos_reduce(&state, &action);
        if let Some(error) = result.error {
            panic!("duos_scenario: {seat}'s mulligan was refused: {error}");
        }
        state = result.state;
    }
    state
}
