//! Heroic (R5865020): a mode declaration (R81) of options and `MIGHTY`, Mighty at the Embiggen price.

use crate::script::EffectContext;
use crate::state::CardInstance;
use crate::wire::{ModeDecl, PromptKind};

pub const MIGHTY: &str = "mighty";

/// The options, then `MIGHTY`.
pub fn heroic_modes(options: &[&str]) -> ModeDecl {
    ModeDecl {
        kind: PromptKind::Mode,
        options: options
            .iter()
            .map(|option| option.to_string())
            .chain(std::iter::once(MIGHTY.to_string()))
            .collect(),
    }
}

/// `MIGHTY` alone when embiggened, the rest otherwise; a declaration without it is unchanged.
pub fn as_declared(decl: ModeDecl, card: &CardInstance) -> ModeDecl {
    if !decl.options.iter().any(|option| option == MIGHTY) {
        return decl;
    }
    let mighty = card.embiggened == Some(true);
    ModeDecl {
        options: decl
            .options
            .into_iter()
            .filter(|option| (option == MIGHTY) == mighty)
            .collect(),
        ..decl
    }
}

/// Embiggened, Mountaintop Garden's stamp included (R5109000).
pub fn mighty(ctx: &EffectContext<'_>) -> bool {
    ctx.embiggened
}

/// Every option when Mighty, else the one declared, in printed order.
pub fn heroic_options(ctx: &EffectContext<'_>, options: &[&str]) -> Vec<String> {
    let mighty = mighty(ctx);
    options
        .iter()
        .filter(|option| mighty || ctx.modes.iter().any(|mode| mode == *option))
        .map(|option| option.to_string())
        .collect()
}
