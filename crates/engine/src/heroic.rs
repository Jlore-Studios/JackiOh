//! Heroic (Vainglorious, tracker #5865; `docs/vainglorious-set.md` E3, R5865020): a card offering three or
//! four Heroic options, a mode declaration (R81) holding `MIGHTY` beside them. Played at its normal price its
//! player picks one option; played Mighty, its dearer price (the card's Embiggen price, §2.3), the declaration
//! offers `MIGHTY` alone and the card runs every option, in the order printed. A premium other than mana
//! (Overload, a card given away) is the Mighty script's own effect, paid as it resolves, at a Mighty price equal
//! to the normal one.

use crate::script::EffectContext;
use crate::state::CardInstance;
use crate::wire::{ModeDecl, PromptKind};

/// R5865020: the mode option a Mighty play declares.
pub const MIGHTY: &str = "mighty";

/// R5865020: a Heroic card's mode declaration: its options, then `MIGHTY`.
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

/// R5865020: a declaration holding `MIGHTY` as the play sees it: `MIGHTY` alone at the Mighty (embiggened)
/// price, every other option at the normal price. Any other declaration is unchanged.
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

/// R5865020: whether the card resolves Mighty: Embiggened, by its dearer price or Mountaintop Garden's stamp
/// (R5109000); a cast never is.
pub fn mighty(ctx: &EffectContext<'_>) -> bool {
    ctx.embiggened
}

/// R5865020: the Heroic options this play runs, in the order printed: every one when Mighty, else the one
/// declared.
pub fn heroic_options(ctx: &EffectContext<'_>, options: &[&str]) -> Vec<String> {
    let mighty = mighty(ctx);
    options
        .iter()
        .filter(|option| mighty || ctx.modes.iter().any(|mode| mode == *option))
        .map(|option| option.to_string())
        .collect()
}
