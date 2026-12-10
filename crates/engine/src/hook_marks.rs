//! R2783000: the marker a hook emits as it begins (`hookResolving`, §10.3), anchoring the card's animation.
//! Presentation only: withheld from the trigger loop (R1361's way), unnumbered in R68's order, unhashed, and
//! hidden from seats that could not read the card (`view_for`).
//!
//! Each first run of a Cry, Death, turn hook, Whenever or Activate is marked once before its effects, fizzled
//! or not; a post-prompt continuation is not. A Cloaked face-down card (R1040) marks nothing.
//!
//! R5189000 marks the rest: an `onPlayHook`, a start-of-game and an enters-hand clause by name here, an
//! attack's five hooks in `combat::run_engine_hook`, and a delayed effect at its R62 point through
//! `ResumeOptions.mark` (`turn::run_resume_for`). Their markers take no room in the loop cap's count
//! (`loop_cap::leave_uncounted`), so a capped loop trips where it did before.

use crate::script::{ACTIVATION_HOOK_PREFIX, EngineSink};
use crate::state::{CardInstance, GameState, every_instance, find_instance};
use crate::wire::{GameEvent, HookKind, PLAYER_IDS, PlayerId};

/// A `Resume`'s hook kind, or `None` for one no marker names (a prompt's re-entered step, `revealed`, …).
/// R5189000: an attack's hooks are marked by `combat::run_engine_hook` (no `Resume`), a delayed effect
/// through `ResumeOptions.mark`.
pub fn hook_kind_of(hook: &str) -> Option<HookKind> {
    match hook {
        "cry" => Some(HookKind::Cry),
        "death" => Some(HookKind::Death),
        "startOfTurn" | "startOfOpponentTurn" => Some(HookKind::StartOfTurn),
        "endOfTurn" => Some(HookKind::EndOfTurn),
        "onPlayHook" => Some(HookKind::OnPlayHook),
        "startOfGame" => Some(HookKind::StartOfGame),
        "entersHand" => Some(HookKind::EntersHand),
        _ if hook.starts_with(ACTIVATION_HOOK_PREFIX) => Some(HookKind::Activate),
        _ => None,
    }
}

/// R5189000: whether `hook` is one of R2783000's six, whose markers the loop cap counts; those of the hooks
/// R5189000 added take no room (`loop_cap::leave_uncounted`).
pub fn first_marked(hook: HookKind) -> bool {
    matches!(
        hook,
        HookKind::Cry
            | HookKind::Death
            | HookKind::StartOfTurn
            | HookKind::EndOfTurn
            | HookKind::Whenever
            | HookKind::Activate
    )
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
/// (R2652001), only for a cardless hook. R5189000: that one (a rest-of-game effect's, R458) names its
/// definition alone, so it is withheld from a seat for whom that is a hidden card's alone
/// (`unread_definition`): the name would tell of the hidden card (R97).
pub fn mark_cardless_hook(
    sink: &mut EngineSink<'_>,
    card: Option<&str>,
    def_id: &str,
    controller: PlayerId,
    hook: HookKind,
) {
    let hidden = match card {
        Some(id) => find_instance(sink.state, id)
            .map(|live| crate::effects::card_scope::unreadable_by(sink.state, live))
            .unwrap_or_default(),
        None => unread_definition(sink.state, def_id),
    };
    push_marker(
        sink,
        card.unwrap_or_default().to_string(),
        def_id.to_string(),
        controller,
        hook,
        hidden,
    );
}

/// R5189000: the seats for whom `def_id` is a hidden card's alone: some card of it stands where the seat
/// cannot read it (R177's `unreadable_by`), and none where it can. `view_for` asks again as the cards stand
/// when the view is made.
pub fn unread_definition(state: &GameState, def_id: &str) -> Vec<PlayerId> {
    let (mut read, mut unread) = (Vec::new(), Vec::new());
    for card in every_instance(state).filter(|card| card.def_id == def_id) {
        let hidden = crate::effects::card_scope::unreadable_by(state, card);
        for seat in PLAYER_IDS {
            if hidden.contains(&seat) {
                unread.push(seat);
            } else {
                read.push(seat);
            }
        }
    }
    PLAYER_IDS
        .into_iter()
        .filter(|seat| unread.contains(seat) && !read.contains(seat))
        .collect()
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
    // R5189000: and a marker of a hook it added leaves the loop cap's count as it was.
    if !first_marked(hook) {
        crate::loop_cap::leave_uncounted(sink);
    }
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
        for other in ["delayed", "afterAttack", "resume", ""] {
            assert_eq!(hook_kind_of(other), None, "{other}");
        }
    }

    /// R5189000: the three hooks a `Resume` runs by name are marked by it; an attack's hooks and a
    /// delayed effect are marked where they run, and only R2783000's six are counted by the loop cap.
    #[test]
    fn r5189000_names_the_hooks_a_resume_marks() {
        assert_eq!(hook_kind_of("onPlayHook"), Some(HookKind::OnPlayHook));
        assert_eq!(hook_kind_of("startOfGame"), Some(HookKind::StartOfGame));
        assert_eq!(hook_kind_of("entersHand"), Some(HookKind::EntersHand));
        for other in [
            "whenAttacks",
            "afterAttack",
            "afterAttacked",
            "allyAttacked",
            "allyAttack",
            "delayed",
        ] {
            assert_eq!(hook_kind_of(other), None, "{other}");
        }
        let first: Vec<HookKind> = HookKind::ALL
            .iter()
            .copied()
            .filter(|kind| first_marked(*kind))
            .collect();
        assert_eq!(first, HookKind::ALL[..6]);
    }
}
