//! The targeting point (docs/classic-sets.md B5 E5, E9; R450), as a card is targeted, in order:
//! 1. A cost (Classic #89 Paul Allen's Ghost) on either player: random discards (R682) at §10.5 step 2
//!    (`pay_targeting_discards`) or before a prompt answer goes on.
//! 2. An interception (Classic #33 Joro): the answerer (`targeting::interceptor_for`) is summoned (R64) and
//!    takes the first pick it answers, if legal there (Spellbender); a paid cost stays paid.
//!
//! Attacks (§4.2 step 2) call `intercept_targeting` with `what: "attack"`; prompt answers pass
//! `prompts::take_answer` (R122, SURFACE §6.6).

use serde_json::json;

use crate::prelude::json_as;
use crate::prompts::OpenPromptArgs;
use crate::script::EngineSink;
use crate::state::{CardInstance, EngineError, GameState, PendingChoice, PromptOption, find_instance};
use crate::wire::{CardType, GameEvent, PlayerId, PromptKind, RedirectWhat, Selection, ZoneName};

/// A redirected target, or attack (§4.2 step 2).
pub type RedirectKind = RedirectWhat;

/// `InterceptArgs.accepts`.
pub type InterceptorFilter<'a> = dyn Fn(&GameState, &CardInstance, usize) -> bool + 'a;

/// `accepts` gets the current state (the caller's is this sink).
pub struct InterceptArgs<'a> {
    pub chooser: PlayerId,
    /// The picks, in order.
    pub picks: Vec<Selection>,
    /// Which picks target; all when absent.
    pub targeting: Option<&'a dyn Fn(usize) -> bool>,
    /// Whether the interceptor may be pick `index`; always when absent.
    pub accepts: Option<&'a InterceptorFilter<'a>>,
    pub what: Option<RedirectKind>,
    /// The source's type; none for an attack (R651).
    pub source: Option<CardType>,
}

/// Classic #33 Joro, R450: summon the answerer (§6.3: no Cry, sick) and move its first answered pick to it.
pub fn intercept_targeting(sink: &mut EngineSink<'_>, args: InterceptArgs<'_>) -> Vec<Selection> {
    let mut picks = args.picks.clone();
    for index in 0..picks.len() {
        if let Some(targeting) = args.targeting
            && !targeting(index)
        {
            continue;
        }
        let Selection::Instance { instance_id } = &picks[index] else {
            continue;
        };
        let Some(targeted) = find_instance(sink.state, instance_id).cloned() else {
            continue;
        };
        let Some(interceptor) =
            crate::targeting::interceptor_for(sink.state, args.chooser, &targeted, args.source).cloned()
        else {
            continue;
        };
        if let Some(accepts) = args.accepts
            && !accepts(sink.state, &interceptor, index)
        {
            continue;
        }

        let owner = interceptor.controller;
        {
            let mut ctx = crate::resolve::make_context(
                sink,
                Some(&interceptor),
                crate::resolve::HookOptions {
                    controller: Some(owner),
                    ..crate::resolve::HookOptions::default()
                },
            );
            let effect = crate::effects::summon::summon(json_as(json!({
                "instance": { "of": "instance", "instanceId": interceptor.id }
            })));
            (effect.apply)(&mut ctx);
        }
        let on_field =
            find_instance(sink.state, &interceptor.id).is_some_and(|card| card.zone.z() == ZoneName::Field);
        if !on_field {
            return picks;
        }
        picks[index] = Selection::Instance {
            instance_id: interceptor.id.clone(),
        };
        sink.events.push(GameEvent::Redirected {
            what: args.what.unwrap_or(RedirectWhat::Target),
            from_id: targeted.id.clone(),
            to_id: interceptor.id.clone(),
            by_instance_id: Some(interceptor.id.clone()),
        });
        return picks;
    }
    picks
}

/// R450, R682, §6.3 Discard: `count` random discards from outside `keep`, fewer if the hand runs out.
pub fn pay_targeting_discards(sink: &mut EngineSink<'_>, player: PlayerId, count: i32, keep: &[String]) {
    for _ in 0..count.max(0) {
        let hand: Vec<CardInstance> = sink.state.players[player]
            .hand
            .iter()
            .filter(|card| !keep.contains(&card.id))
            .cloned()
            .collect();
        if hand.is_empty() {
            return;
        }
        let Some(card) = sink.rng.pick(&hand).cloned() else {
            return;
        };
        crate::effects::move_::discard_from_hand(sink, &card);
    }
}

// A prompt's answer (R450): cost, then interception

/// R450: a `target` answer costing more than its chooser holds.
pub fn why_target_answer_refused(
    state: &GameState,
    pending: &PendingChoice,
    picks: &[Selection],
) -> Result<(), EngineError> {
    if pending.kind != PromptKind::Target {
        return Ok(());
    }
    let cost = crate::targeting::targeting_discards_for(state, picks, None);
    let hand = state.players[pending.player_id].hand.len() as i32;
    if cost > hand {
        return Err(EngineError::new(format!(
            "targeting those costs {cost} discards, and you hold {hand} cards"
        )));
    }
    Ok(())
}

/// R651: the prompt's source type.
fn source_of(state: &GameState, instance_id: Option<&str>) -> Option<CardType> {
    let source = find_instance(state, instance_id?)?;
    Some(crate::faces::card_type_of(state, source))
}

/// R450, R682: a validated `target` answer: discards, then interception.
pub fn target_answer(
    sink: &mut EngineSink<'_>,
    pending: &PendingChoice,
    picks: &[Selection],
) -> Vec<Selection> {
    if pending.kind != PromptKind::Target {
        return picks.to_vec();
    }
    let chooser = pending.player_id;
    let cost = crate::targeting::targeting_discards_for(sink.state, picks, None);
    if cost > 0 {
        pay_targeting_discards(sink, chooser, cost, &[]);
    }
    let source = source_of(sink.state, pending.resume.instance_id.as_deref());
    intercept_targeting(
        sink,
        InterceptArgs {
            chooser,
            picks: picks.to_vec(),
            targeting: None,
            accepts: None,
            what: Some(RedirectWhat::Target),
            source,
        },
    )
}

/// R450, E35: the prompt's options minus the unpayable, Immune to a Spell, or Immutable in play for a Spell,
/// Field Spell or Field Trap (R781001).
pub fn targetable_options(state: &GameState, args: &OpenPromptArgs) -> Vec<PromptOption> {
    if args.kind != PromptKind::Target {
        return args.options.to_vec();
    }
    let source = args
        .resume
        .instance_id
        .as_deref()
        .and_then(|id| find_instance(state, id));
    let spell_source = source.filter(|card| crate::faces::card_type_of(state, card) == CardType::Spell);
    args.options
        .iter()
        .filter(|option| {
            let Selection::Instance { instance_id } = &option.selection else {
                return true;
            };
            let Some(card) = find_instance(state, instance_id) else {
                return true;
            };
            if card.zone.z() != ZoneName::Field {
                return true;
            }
            // R1839000: nobody targets a Dormant card.
            !crate::slumber::is_slumbering(card)
                && !crate::restrictions::evasive_bars(state, source, card)
                // R5237010: immune to the source's tag.
                && !crate::restrictions::tag_cannot_reach(state, source, card)
                && crate::targeting::may_target(state, args.player, spell_source, card, None)
        })
        .cloned()
        .collect()
}
