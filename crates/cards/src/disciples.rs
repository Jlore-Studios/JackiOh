//! R9652001 (§6.3 Disciple of X): the add every Disciple's Cry opens with.

use jackioh_engine::prelude::*;

/// R9652001: a new `def_id` to its controller's hand, Radiant from a Radiant face, whatever copies the deck, hand or
/// graveyard holds.
pub(crate) fn add_new(def_id: &str, radiant: bool) -> Effect {
    add_to_hand(json_as(json!({ "defId": def_id, "radiant": radiant })))
}

/// R9652001: a Disciple of `heroic`'s Cry: her card first, then the effects of the card's own Cry.
pub(crate) fn disciple_cry(
    heroic: &'static str,
    radiant: bool,
    own: impl Fn(&mut EffectContext<'_>, bool) -> Vec<Effect> + Send + Sync + 'static,
) -> Hook {
    hook(move |ctx| {
        let mut effects = vec![add_new(heroic, radiant)];
        effects.extend(own(ctx, radiant));
        effects
    })
}
