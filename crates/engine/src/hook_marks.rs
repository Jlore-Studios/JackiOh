//! R2783000: the marker a hook emits as it begins (`hookResolving`, §10.3), anchoring the card's animation.
//! Presentation only: withheld from the trigger loop (R1361's way), unnumbered in R68's order, unhashed, and
//! hidden from seats that could not read the card (`view_for`).
//!
//! Each first run of a Cry, Death, turn hook, Whenever or Activate is marked once before its effects, fizzled
//! or not; a post-prompt continuation is not. A Cloaked face-down card (R1040) marks nothing.

use crate::script::{ACTIVATION_HOOK_PREFIX, EngineSink};
use crate::state::{CardInstance, find_instance};
use crate::wire::{GameEvent, HookKind, PlayerId};

/// A `Resume`'s hook kind, or `None` if unmarked (a delayed effect, `onPlayHook`, attack hooks, a prompt's
/// re-entry, …).
pub fn hook_kind_of(hook: &str) -> Option<HookKind> {
    match hook {
        "cry" => Some(HookKind::Cry),
        "death" => Some(HookKind::Death),
        "startOfTurn" | "startOfOpponentTurn" => Some(HookKind::StartOfTurn),
        "endOfTurn" => Some(HookKind::EndOfTurn),
        _ if hook.starts_with(ACTIVATION_HOOK_PREFIX) => Some(HookKind::Activate),
        _ => None,
    }
}

/// Emit `card`'s marker, read as it stands (as it died, for a Death snapshot), recording unreadable seats
/// (R177's `unreadable_by`). A card with dormant text (set by its Cloaked, R783004, R1040) marks nothing.
pub fn mark_hook(sink: &mut EngineSink<'_>, card: &CardInstance, controller: PlayerId, hook: HookKind) {
    if crate::alt_play::is_dormant(card) {
        return;
    }
    let live = find_instance(sink.state, &card.id).unwrap_or(card);
    let def_id = live.def_id.clone();
    let hidden = crate::effects::card_scope::unreadable_by(sink.state, live);
    push_marker(sink, card.id.clone(), def_id, controller, hook, hidden);
}

/// R127: a hook with no card as `self` (a graveyard Cry, R467; an Activate whose cost took its card).
/// R3182000: `sourceId` stays the hook's `card`, judged as its other events (R97); `""`, as on `rolled`
/// (R2652001), only for a cardless hook.
pub fn mark_cardless_hook(
    sink: &mut EngineSink<'_>,
    card: Option<&str>,
    def_id: &str,
    controller: PlayerId,
    hook: HookKind,
) {
    let hidden = card
        .and_then(|id| find_instance(sink.state, id))
        .map(|live| crate::effects::card_scope::unreadable_by(sink.state, live))
        .unwrap_or_default();
    push_marker(
        sink,
        card.unwrap_or_default().to_string(),
        def_id.to_string(),
        controller,
        hook,
        hidden,
    );
}

fn push_marker(
    sink: &mut EngineSink<'_>,
    source_id: String,
    def_id: String,
    controller: PlayerId,
    hook: HookKind,
    hidden: Vec<PlayerId>,
) {
    // R3925000: capped, no hook resolves.
    if crate::loop_cap::capped(sink) {
        return;
    }
    sink.events.push(GameEvent::HookResolving {
        source_id,
        def_id,
        controller,
        hook,
        hidden_from: (!hidden.is_empty()).then_some(hidden),
    });
    // R2783000: unanswerable, so off the frontier (R1361's way, as `rolled`'s).
    let at = sink.events.len() - 1;
    crate::triggers::withhold_report(sink, at);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn r2783000_names_the_hooks_a_marker_reports_and_no_other() {
        assert_eq!(hook_kind_of("cry"), Some(HookKind::Cry));
        assert_eq!(hook_kind_of("death"), Some(HookKind::Death));
        assert_eq!(hook_kind_of("startOfTurn"), Some(HookKind::StartOfTurn));
        assert_eq!(hook_kind_of("startOfOpponentTurn"), Some(HookKind::StartOfTurn));
        assert_eq!(hook_kind_of("endOfTurn"), Some(HookKind::EndOfTurn));
        assert_eq!(
            hook_kind_of(&crate::script::activation_hook("power#2")),
            Some(HookKind::Activate)
        );
        for other in [
            "delayed",
            "onPlayHook",
            "afterAttack",
            "resume",
            "startOfGame",
            "",
        ] {
            assert_eq!(hook_kind_of(other), None, "{other}");
        }
    }
}
