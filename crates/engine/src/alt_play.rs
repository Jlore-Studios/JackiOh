//! Face-down plays as Traps: Cloaked (#783, R783004–R783010, R1040–R1046).
//!
//! A Unit, Spell or Field Spell with Cloaked in hand (printed, given or lent, §10.4 layer 5) may be set
//! face-down at its own price (R783005), a Field Trap or Trap hidden like any set Trap (R33, R1046), its text
//! dormant until its Reveal (`CLOAKED_REVEAL`). The form ends when it leaves the field (R78). Under Paranoia
//! a set Spell's text also resolves as it is set (R3806000).
//!
//! ME-ALTPLAY's timed reveals (`RevealAt::ALL`) are never offered; the wire keeps them for old records.

use crate::script::{AuraEntry, AuraHook, Effect, EngineSink, HookArgs, StatMod, TriggerDef};
use crate::state::{CardInstance, GameState, SetAs, find_instance, find_instance_mut};
use crate::wire::{CardType, GameEvent, Keyword, KeywordKind, PlayerId, RevealAt, Row, Zone, ZoneChoice};

/// What a face-down play sets: a Unit, a Spell, or (Cloaked, R783004) a Field Spell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SetKind {
    Unit,
    Spell,
    FieldSpell,
}

/// R783006: the id of a Cloaked set card's Reveal ability.
pub const CLOAKED_REVEAL: &str = "reveal";

/// R783004: whether the card has Cloaked where it is now, through the layers (§10.4) and hand auras
/// (R783007).
pub fn is_cloaked(state: &GameState, card: &CardInstance) -> bool {
    crate::layers::unit_has(state, card, KeywordKind::Cloaked)
}

/// R783006: a card set by its Cloaked, not yet revealing.
pub fn is_cloaked_set(card: &CardInstance) -> bool {
    card.set_as
        .is_some_and(|set| set.reveal == RevealAt::Cloaked && set.revealing != Some(true))
}

/// R783009: every definition printing Cloaked on a face neither Trap nor Field Trap, in catalog order: what
/// a hidden backrow card may be, whatever the board shows.
pub fn printed_cloaked_def_ids() -> Vec<String> {
    crate::catalog::query_whole(&crate::catalog::CatalogQueryArgs::default())
        .into_iter()
        .filter(|def| prints_cloaked(def))
        .map(|def| def.id.clone())
        .collect()
}

/// R783009: whether a definition prints Cloaked on a face that is no Trap.
pub fn prints_cloaked(def: &crate::wire::CardDef) -> bool {
    [&def.base, &def.radiant].into_iter().any(|face| {
        !crate::catalog::TRAP_TYPES.contains(&face.type_.unwrap_or(def.type_))
            && crate::wire::has_keyword(&face.keywords, KeywordKind::Cloaked)
    })
}

/// R783007, R783009: every definition an aura lends Cloaked to in this player's hand now, in catalog order;
/// skipped unless some aura carries Cloaked, so a board with none costs one walk.
pub fn lent_cloaked_def_ids(state: &GameState, player: PlayerId) -> Vec<String> {
    let lends = crate::layers::aura_sources_with(state, crate::texts::Feature::aura)
        .into_iter()
        .any(|source| {
            !source.vanilla
                && crate::scripts::script_of(state, source)
                    .aura
                    .as_ref()
                    .is_some_and(|aura| {
                        aura(HookArgs {
                            state,
                            self_: source,
                            radiant: source.radiant,
                        })
                        .iter()
                        .any(|entry| {
                            entry.mod_.keywords.as_ref().is_some_and(|keywords| {
                                crate::wire::has_keyword(keywords, KeywordKind::Cloaked)
                            })
                        })
                    })
        });
    if !lends {
        return Vec::new();
    }
    let mut next_id = state.next_id;
    crate::catalog::query_whole(&crate::catalog::CatalogQueryArgs::default())
        .into_iter()
        .filter(|def| {
            let probe = crate::state::new_instance(&mut next_id, &def.id, player, Zone::Hand { player });
            !crate::catalog::TRAP_TYPES.contains(&crate::faces::card_type_of_face(state, &def.id, false))
                && is_cloaked(state, &probe)
        })
        .map(|def| def.id.clone())
        .collect()
}

/// R783004, R10232002: the ways this hand card may be played into the backrow face-down now: set by its Cloaked,
/// or as the card an optional `replacesPlays` aura gives.
pub(crate) fn face_down_options(
    state: &GameState,
    card: &CardInstance,
    from_graveyard: bool,
) -> Vec<(SetKind, RevealAt)> {
    if from_graveyard {
        return Vec::new();
    }
    let mut ways = Vec::new();
    if is_cloaked(state, card) {
        ways.push(RevealAt::Cloaked);
    }
    if crate::play_rules::offered_replacement(state, card.controller, card).is_some() {
        ways.push(RevealAt::Replaced);
    }
    if ways.is_empty() {
        return Vec::new();
    }
    let kind = match crate::faces::card_type_of_face(state, &card.def_id, card.radiant) {
        CardType::Unit => SetKind::Unit,
        CardType::Spell => SetKind::Spell,
        CardType::FieldSpell => SetKind::FieldSpell,
        // Not TRAP_TYPES: this match is exhaustive, so a new kind fails to compile here rather than slip by.
        CardType::Trap | CardType::FieldTrap => return Vec::new(),
    };
    ways.into_iter().map(|way| (kind, way)).collect()
}

/// `card` as a face-down play prices it: set (R783005), or as it is in hand while it waits to be replaced (R10232002).
pub(crate) fn face_down_form(state: &GameState, card: &CardInstance, reveal: RevealAt) -> CardInstance {
    let mut form = card.clone();
    if reveal != RevealAt::Replaced {
        form.set_as = Some(SetAs {
            reveal,
            set_turn: state.turn,
            echo: None,
            revealing: None,
        });
    }
    form
}

/// The backrow zones a face-down play of `card`, in the form and at the embiggen it is priced (`face_down_form`),
/// may name: the open ones, for a GIGA set by its Cloaked only the anchors it fits (R3546000), and for a
/// replacement given Stack (R10232002) any that takes a Stack card and carries no Unit.
pub(crate) fn face_down_zones(
    state: &GameState,
    player: PlayerId,
    card: &CardInstance,
    reveal: RevealAt,
) -> Vec<ZoneChoice> {
    let stacks = reveal == RevealAt::Replaced
        && crate::play_rules::offered_replacement(state, player, card)
            .is_some_and(|replacement| crate::wire::has_keyword(&replacement.keywords, KeywordKind::Stack));
    if !stacks {
        let mut open = open_backrow_zones(state, player);
        // R10232002: what lands is the replacement, not this card.
        if reveal != RevealAt::Replaced {
            let size = crate::giga::entry_size(state, card, Row::Backrow);
            open.retain(|zone| {
                let anchor = crate::zones::ZoneSlot {
                    player,
                    row: zone.row,
                    lane: zone.lane,
                };
                size.fits(anchor, |slot| crate::zones::is_open(state, slot))
            });
        }
        return open;
    }
    crate::zones::slots_of(player, Row::Backrow)
        .into_iter()
        .filter(|slot| {
            crate::zones::accepts_stack_card(state, *slot, Default::default())
                && crate::zones::card_at(state, *slot)
                    .is_none_or(|top| !crate::zones::is_standing_unit(state, top))
        })
        .map(|slot| ZoneChoice {
            row: slot.row,
            lane: slot.lane,
            player: None,
        })
        .collect()
}

/// R1040, R1044, R783007: "Aura: Your <type>s have Cloaked." A card already set keeps its form when the aura
/// ends.
pub fn cloak_hand_aura(type_: CardType) -> AuraHook {
    crate::script::aura_hook(move |args| {
        let controller = args.self_.controller;
        let state = args.state;
        vec![AuraEntry {
            applies: Box::new(move |card: &CardInstance| {
                matches!(card.zone, Zone::Hand { player } if player == controller)
                    && crate::faces::card_type_of_face(state, &card.def_id, card.radiant) == type_
            }),
            mod_: StatMod {
                keywords: Some(vec![Keyword::Cloaked]),
                ..StatMod::default()
            },
        }]
    })
}

/// R1045: the largest Echo a card on this player's field adds to a Spell they reveal now; carried Units count
/// (R446, R1824000).
pub fn reveal_echo_bonus(state: &GameState, player: PlayerId) -> i32 {
    let mut out = 0;
    for source in crate::zones::acting_with(
        state,
        player,
        crate::zones::StandingAt::ItsLane,
        crate::texts::Feature::reveal_echo,
    ) {
        // R1487000: a face-down card's text sleeps until revealed or face-up.
        if source.controller != player || crate::preview::lasting_text_off(state, source) {
            continue;
        }
        let script = crate::scripts::script_of(state, source);
        let Some(hook) = script.reveal_echo.as_ref() else {
            continue;
        };
        out = out.max(hook(HookArgs {
            state,
            self_: source,
            radiant: source.radiant,
        }));
    }
    out
}

/// ME-ALTPLAY: the open backrow zones a face-down play may name.
pub(crate) fn open_backrow_zones(state: &GameState, player: PlayerId) -> Vec<ZoneChoice> {
    crate::zones::slots_of(player, Row::Backrow)
        .into_iter()
        .filter(|slot| crate::zones::is_open(state, *slot))
        .map(|slot| ZoneChoice {
            row: slot.row,
            lane: slot.lane,
            player: None,
        })
        .collect()
}

/// ME-ALTPLAY: what a set card counts as: a Field Trap for a set Unit or (R783004) Field Spell, else a Trap.
/// Reads the printed type, never `card_type_of` (no recursion).
pub fn set_type_of(state: &GameState, card: &CardInstance) -> Option<CardType> {
    card.set_as.as_ref()?;
    set_type_from(
        card,
        crate::faces::card_type_of_face(state, &card.def_id, card.radiant),
    )
}

/// `set_type_of`, for a card whose face prints `printed`.
pub(crate) fn set_type_from(card: &CardInstance, printed: CardType) -> Option<CardType> {
    card.set_as.as_ref()?;
    if printed == CardType::Unit || printed == CardType::FieldSpell {
        Some(CardType::FieldTrap)
    } else {
        Some(CardType::Trap)
    }
}

/// R783005, R1044: what a play pays as: a set card as the card it is in hand (so "Your Traps cost (0)" never
/// reaches a set Spell).
pub fn priced_type_of(state: &GameState, card: &CardInstance) -> CardType {
    if card.set_as.is_some() {
        return crate::faces::card_type_of_face(state, &card.def_id, card.radiant);
    }
    crate::faces::card_type_of(state, card)
}

/// ME-ALTPLAY: whether the card is set on the field and not yet revealing.
pub fn is_dormant(card: &CardInstance) -> bool {
    card.set_as.is_some()
        && card.set_as.as_ref().and_then(|set| set.revealing) != Some(true)
        && matches!(card.zone, Zone::Field { .. })
}

/// R783006: a set card's `@reveal` trigger, naming no event, so only its Reveal fires it.
pub(crate) fn reveal_triggers(card: &CardInstance) -> Vec<TriggerDef> {
    if card.set_as.is_none() {
        return Vec::new();
    }
    vec![TriggerDef::new("@reveal", &[], |_, _| vec![reveal_effect()])]
}

/// R783006: whether a Cloaked set card can come out whole now: a Unit's zone (R64), a Spell's required picks
/// (R703) and play gate (R1851001).
pub fn reveal_can_complete(state: &GameState, card: &CardInstance) -> bool {
    let Some(at) = crate::zones::slot_of(state, card) else {
        return false;
    };
    match crate::faces::card_type_of_face(state, &card.def_id, card.radiant) {
        CardType::Unit => crate::animated::unit_zone_for(state, at.player, at.lane).is_some(),
        CardType::Spell => spell_text_can_resolve(state, card.controller, card),
        _ => true,
    }
}

/// R703, R1851001, R3806000: whether a set Spell's text can resolve now: a legal pick for each required
/// declaration, and its play gate.
pub fn spell_text_can_resolve(state: &GameState, player: PlayerId, card: &CardInstance) -> bool {
    let mut probe = card.clone();
    let set = probe.set_as.get_or_insert(SetAs {
        reveal: RevealAt::Cloaked,
        set_turn: state.turn,
        echo: None,
        revealing: None,
    });
    set.revealing = Some(true);
    crate::play_choices::play_allowed(state, player, &probe)
        && crate::play_choices::declared_targets(state, &probe)
            .iter()
            .all(|decl| {
                let offered = crate::play_choices::legal_selections_for(state, player, &probe, decl);
                !crate::play_choices::unmet_requirement(decl, offered.len())
            })
}

/// R3806000: whether a printed Spell this player sets now resolves as set (#99). Read as the set resolves
/// (§10.5 step 5).
pub fn resolves_as_set(state: &GameState, player: PlayerId, card: &CardInstance) -> bool {
    crate::faces::card_type_of_face(state, &card.def_id, card.radiant) == CardType::Spell
        && crate::zones::acting_with(
            state,
            player,
            crate::zones::StandingAt::ItsLane,
            crate::texts::Feature::resolves_set_spells,
        )
        .into_iter()
        .any(|source| {
            // R1487000: a face-down card's text sleeps until it is revealed or face-up.
            source.controller == player
                && !source.vanilla
                && !is_dormant(source)
                && !crate::preview::lasting_text_off(state, source)
                && crate::scripts::script_of(state, source).resolves_set_spells
        })
}

/// R3806000: a set Spell resolving as set, awake while face-down (a Reveal turns face-up first).
pub fn resolving_at_set(card: &CardInstance) -> bool {
    card.set_as.is_some_and(|set| set.revealing == Some(true)) && card.face_up != Some(true)
}

/// R3806000: end a set Spell's resolution as set: a dormant set Trap again.
pub(crate) fn end_set_resolution(state: &mut GameState, id: &str) {
    if let Some(stored) = find_instance_mut(state, id)
        && resolving_at_set(stored)
        && let Some(set) = stored.set_as.as_mut()
    {
        set.revealing = None;
    }
}

/// R3806000 (#99): under Paranoia a Cloaked set Spell resolves its text as set, as its Reveal will: prompts
/// (R467), a Trap's effects (R781001), its own Echo but not Radiant Paranoia's (R1045). It stays set and
/// dormant; "exile this" waits for its reveal. No play (R70). A text that cannot resolve now (R703, R1851001)
/// does nothing.
pub(crate) fn resolve_at_set(sink: &mut EngineSink<'_>, card: &CardInstance) {
    let Some(live) = find_instance(sink.state, &card.id).cloned() else {
        return;
    };
    let controller = live.controller;
    if !is_cloaked_set(&live)
        || !matches!(
            live.zone,
            Zone::Field {
                row: Row::Backrow,
                ..
            }
        )
        || !resolves_as_set(sink.state, controller, &live)
        || !spell_text_can_resolve(sink.state, controller, &live)
    {
        return;
    }
    if let Some(stored) = find_instance_mut(sink.state, &live.id)
        && let Some(set) = stored.set_as.as_mut()
    {
        set.revealing = Some(true);
    }
    let Some(live) = find_instance(sink.state, &card.id).cloned() else {
        return;
    };
    let repeats = crate::echo::printed_echo(&live, sink.state).max(0) as u32;
    crate::cry_trigger::reveal_set_spell(sink, &live, controller, repeats);
    // A prompt or a parked tail ends it later (`cry_trigger::run_cry_once`).
    if !crate::work::paused(sink) {
        end_set_resolution(sink.state, &live.id);
    }
}

/// R783006: fire a Cloaked set card as its Reveal is activated, as a timed reveal fires (R1041, R1044).
pub fn fire_cloaked_reveal(sink: &mut EngineSink<'_>, card: &CardInstance, event: &GameEvent) {
    let reveal = crate::traps::TrapMatch {
        trap: card.clone(),
        triggers: reveal_triggers(card),
    };
    crate::traps::fire_trap(sink, &reveal, event, Some(card.controller));
}

/// R4590000 (IA #134): a revealed Unit's "When this is revealed" hook, after its Cry; resumable like
/// `prompts::run_evolve`. True when it all ran.
pub fn run_revealed(sink: &mut EngineSink<'_>, card: &CardInstance, controller: PlayerId) -> bool {
    if crate::scripts::script_of(sink.state, card).revealed.is_none() {
        return true;
    }
    crate::prompts::run_hook_resumable(
        sink,
        card,
        "revealed",
        crate::prompts::HookResumableOptions {
            controller: Some(controller),
            ..crate::prompts::HookResumableOptions::default()
        },
    )
}

/// ME-ALTPLAY: a reveal's effect: a Unit animates then cries, a Spell resolves; a Cloaked Field Spell
/// (R783006) runs its Cry where it stands.
fn reveal_effect() -> Effect {
    Effect::new("revealSet", move |ctx| {
        let Some(snapshot) = ctx.self_.clone() else {
            return;
        };
        let Some(card) = find_instance(ctx.state, &snapshot.id).cloned() else {
            return;
        };
        let Some(set) = card.set_as else {
            return;
        };
        let printed = crate::faces::card_type_of_face(ctx.state, &card.def_id, card.radiant);
        let controller = ctx.controller;
        if printed == CardType::Unit {
            let animated =
                crate::animated::animate_card(ctx, &card, crate::animated::AnimateOptions::default());
            if !animated {
                return;
            }
            // R4237000: sick from its reveal turn unless it has Rush or Charge (§4.1, R83, R171).
            let turn = ctx.state.turn;
            if let Some(stored) = find_instance_mut(ctx.state, &snapshot.id) {
                stored.set_as = None;
                stored.summoned_turn = Some(turn);
            }
            // R783010: a Crater Unit Locks the unit zone it came out into, before its Cry.
            crate::crater::lock_on_arrival(ctx, &snapshot.id);
            // R1041: unstamped above, as a stamped card reads as a Field Trap and its Cry never runs.
            let Some(live) = find_instance(ctx.state, &snapshot.id).cloned() else {
                return;
            };
            crate::cry_trigger::trigger_cry_of(ctx, &live, controller);
            // R4590000: the hook runs after the Cry, not when it paused (no C6 card has both).
            if !crate::work::paused(ctx) {
                run_revealed(ctx, &live, controller);
            }
        } else {
            // R1045: the stamped Echo plus Radiant Paranoia's now.
            let echo = set.echo.unwrap_or(0) + reveal_echo_bonus(ctx.state, controller);
            if let Some(stored) = find_instance_mut(ctx.state, &snapshot.id)
                && let Some(set) = stored.set_as.as_mut()
            {
                set.revealing = Some(true);
            }
            let Some(live) = find_instance(ctx.state, &snapshot.id).cloned() else {
                return;
            };
            let repeats = (crate::echo::printed_echo(&live, ctx.state) + echo).max(0) as u32;
            crate::cry_trigger::reveal_set_spell(ctx, &live, controller, repeats);
        }
    })
}
