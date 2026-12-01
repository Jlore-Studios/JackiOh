//! ME-SECRET (Meditative MB05, R860–R865; docs/meditative-set.md): Mind Games files its mode as a secret on
//! the caster, which a Fortify Mind's guess plays rock, paper, scissors against. Only its owner sees it
//! (R860); the AI's `redact` drops it, `determinize` samples it (R865).

use crate::play_steps;
use crate::state::{GameState, Resume, SecretRecord};
use crate::wire::{PlayerId, PredictOutcome, SecretChoice, SecretView};

/// Key of the secret's id in `delayed`/`memory` (R861, R862).
pub const SECRET_KEY: &str = "secret";

/// The secret `id` names.
pub fn secret_of<'a>(state: &'a GameState, id: &str) -> Option<&'a SecretRecord> {
    state.secrets.as_ref()?.iter().find(|secret| secret.id == id)
}

/// R864: Attack beats Greed beats Defend beats Attack.
pub fn judge(guess: SecretChoice, choice: SecretChoice) -> PredictOutcome {
    if guess == choice {
        return PredictOutcome::Same;
    }
    let won = matches!(
        (guess, choice),
        (SecretChoice::Attack, SecretChoice::Greed)
            | (SecretChoice::Greed, SecretChoice::Defend)
            | (SecretChoice::Defend, SecretChoice::Attack)
    );
    if won {
        PredictOutcome::Won
    } else {
        PredictOutcome::Lost
    }
}

/// R865: plays of `def_id` keep modes secret.
pub fn plays_secretly(state: &GameState, def_id: &str) -> bool {
    let scripts = crate::scripts::script_of(state, def_id);
    scripts.base.secret_modes || scripts.radiant.secret_modes
}

/// R865: blank a `secret_modes` play's modes the seat may not read.
pub fn scrub_secret_modes(state: &GameState, resume: &mut Resume, seat: PlayerId) {
    let Some(mut run) = play_steps::run_of(resume) else {
        return;
    };
    if run.player == seat || !plays_secretly(state, &run.def_id) {
        return;
    }
    run.modes.clear();
    if let Some(repeat) = run.repeat.as_mut() {
        repeat.modes.clear();
    }
    resume.data.insert(
        play_steps::RUN_KEY.to_string(),
        serde_json::to_value(&run).expect("a play run is plain JSON (§10.1)"),
    );
}

/// R860: `player`'s secrets as `viewer` sees them (choice for the owner or once revealed); `None` if none
/// (D14).
pub fn secret_views(state: &GameState, player: PlayerId, viewer: PlayerId) -> Option<Vec<SecretView>> {
    let secrets = state.secrets.as_ref()?;
    let shown: Vec<SecretView> = secrets
        .iter()
        .filter(|secret| secret.owner == player)
        .map(|secret| SecretView {
            id: secret.id.clone(),
            choice: if player == viewer || secret.revealed == Some(true) {
                secret.choice
            } else {
                None
            },
        })
        .collect();
    if shown.is_empty() { None } else { Some(shown) }
}
