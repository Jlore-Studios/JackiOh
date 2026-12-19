//! Player modifiers and delayed effects, with their expiry (SPEC §2.2, §10.1, R62, R68; SURFACE §4).
//! `add_modifier` assigns ids; readers (`due_delayed`, …) return copies a caller writes back by id.

use crate::config::SETUP_TURN;
use crate::script::EngineSink;
use crate::state::{
    CardInstance, DelayedAt, DelayedEffect, GameState, ModifierExpiry, ModifierKind, Phase, PlayerModifier,
    Resume, find_instance,
};
use crate::wire::{GameEvent, PLAYER_IDS, PlayerId, ZoneName};

/// `sourceId`: only #79 Twinspell's rider has one.
fn source_id_of(modifier: &PlayerModifier) -> Option<&str> {
    match &modifier.kind {
        ModifierKind::EchoNextSpell { source_id, .. } => source_id.as_deref(),
        _ => None,
    }
}

pub fn add_modifier(
    sink: &mut EngineSink<'_>,
    player: PlayerId,
    expiry: ModifierExpiry,
    kind: ModifierKind,
) -> PlayerModifier {
    let with_id = PlayerModifier {
        id: format!("m{}", sink.state.next_seq),
        expiry,
        kind,
    };
    sink.state.next_seq += 1;
    sink.state.players[player].mods.push(with_id.clone());
    sink.events.push(GameEvent::ModifierChanged {
        player,
        modifier_id: with_id.id.clone(),
        added: true,
    });
    with_id
}

pub fn remove_modifier(sink: &mut EngineSink<'_>, player: PlayerId, id: &str) {
    let side = &mut sink.state.players[player];
    let before = side.mods.len();
    side.mods.retain(|modifier| modifier.id != id);
    if side.mods.len() != before {
        sink.events.push(GameEvent::ModifierChanged {
            player,
            modifier_id: id.to_string(),
            added: false,
        });
    }
}

/// Owned modifiers (`sourceId`, #79 Twinspell) follow their permanent's change of controller (§5.1, §8), ids
/// kept, reported as a removal and an addition (R169's badges).
pub fn move_sourced_modifiers(sink: &mut EngineSink<'_>, source_id: &str, from: PlayerId, to: PlayerId) {
    if from == to {
        return;
    }
    let side = &mut sink.state.players[from];
    let moving: Vec<PlayerModifier> = side
        .mods
        .iter()
        .filter(|modifier| source_id_of(modifier) == Some(source_id))
        .cloned()
        .collect();
    if moving.is_empty() {
        return;
    }
    side.mods
        .retain(|modifier| source_id_of(modifier) != Some(source_id));
    for modifier in moving {
        sink.events.push(GameEvent::ModifierChanged {
            player: from,
            modifier_id: modifier.id.clone(),
            added: false,
        });
        let id = modifier.id.clone();
        sink.state.players[to].mods.push(modifier);
        sink.events.push(GameEvent::ModifierChanged {
            player: to,
            modifier_id: id,
            added: true,
        });
    }
}

/// R209: an owned modifier (`sourceId`) is its permanent's lasting effect (§5.1), ending as it leaves
/// (#36, #88, #52, #34, #100, #22, #83, #85); a later card with that id installs its own (R174). Run by
/// the state check (§4.5, R59); removals reported (R169).
pub fn end_orphaned_modifiers(sink: &mut EngineSink<'_>) {
    for player in PLAYER_IDS {
        let mods: Vec<PlayerModifier> = sink.state.players[player].mods.clone();
        for modifier in &mods {
            let Some(source_id) = source_id_of(modifier) else {
                continue;
            };
            let on_field =
                find_instance(sink.state, source_id).is_some_and(|source| source.zone.z() == ZoneName::Field);
            if on_field {
                continue;
            }
            remove_modifier(sink, player, &modifier.id);
        }
    }
}

/// R209, R169: a lasting effect comes from the permanent on the field, not a Cry (#79 Twinspell prints no
/// "Cry:", §8; Cries fire from hand, §6.2): each `staticFlags.echoGrant` permanent owns one `echoNextSpell`
/// rider on its side, however it arrived (#22, #95, #98; a Fuse: #85, R77). Run beside
/// `end_orphaned_modifiers` and by `echo::granted_echo`; an existing rider stays, its badge id kept (R169).
pub fn install_lasting_modifiers(sink: &mut EngineSink<'_>) {
    for player in PLAYER_IDS {
        // R446, R1824000: carried Units too. Copied: the walk adds riders.
        let cards: Vec<CardInstance> =
            crate::zones::acting_on(sink.state, player, crate::zones::StandingAt::ItsLane)
                .into_iter()
                .cloned()
                .collect();
        for card in cards {
            // R1487000: face-down text sleeps.
            if crate::preview::lasting_text_off(sink.state, &card) {
                continue;
            }
            let amount = crate::scripts::flags_of(sink.state, &card)
                .echo_grant
                .unwrap_or(0)
                .max(0);
            if amount <= 0 {
                continue;
            }
            let owned = sink.state.players[player].mods.iter().any(|modifier| {
                matches!(&modifier.kind, ModifierKind::EchoNextSpell { source_id: Some(source), .. } if *source == card.id)
            });
            if owned {
                continue;
            }
            add_modifier(
                sink,
                player,
                // §2.2: not turn-scoped; it waits for a Spell (R30).
                ModifierExpiry::Used,
                ModifierKind::EchoNextSpell {
                    amount,
                    source_id: Some(card.id.clone()),
                },
            );
        }
    }
}

/// Cleanup at `player`'s turn end: "this turn" modifiers go, and those lasting through it (Professor
/// Curvature, R48).
pub fn expire_modifiers(sink: &mut EngineSink<'_>, player: PlayerId) {
    let turn = sink.state.turn;
    for side in PLAYER_IDS {
        let keeps: Vec<bool> = sink.state.players[side]
            .mods
            .iter()
            .map(|modifier| match &modifier.expiry {
                // §2.2: one made after cleanup (a trigger on its events, R62) ends at the next, dead from the
                // next turn (`modifier_is_live`).
                ModifierExpiry::ThisTurn { turn: made } => *made > turn,
                // R48: it covers the *next* turn, so survives its own.
                ModifierExpiry::NextTurnOf {
                    player: of,
                    from_turn,
                } => !(*of == player && turn > *from_turn),
                // R5865305: through that many of its player's turns.
                ModifierExpiry::ThroughOwnTurn {
                    player: of,
                    turns_started,
                } => !(*of == player && sink.state.players[player].turns_started >= *turns_started),
                _ => true,
            })
            .collect();
        let mods = std::mem::take(&mut sink.state.players[side].mods);
        let mut kept: Vec<PlayerModifier> = Vec::with_capacity(mods.len());
        for (modifier, keep) in mods.into_iter().zip(keeps) {
            if keep {
                kept.push(modifier);
            } else {
                sink.events.push(GameEvent::ModifierChanged {
                    player: side,
                    modifier_id: modifier.id.clone(),
                    added: false,
                });
            }
        }
        sink.state.players[side].mods = kept;
    }
}

pub fn schedule_delayed(
    sink: &mut EngineSink<'_>,
    owner: PlayerId,
    at: DelayedAt,
    resume: Resume,
    watch: Option<String>,
    not_before: Option<i32>,
) -> DelayedEffect {
    let effect = DelayedEffect {
        id: format!("d{}", sink.state.next_seq),
        seq: sink.state.next_seq,
        owner,
        at,
        not_before,
        resume,
        watch,
        hand_watch: None,
        due_own_turn: None,
        label: None,
    };
    sink.state.next_seq += 1;
    sink.state.delayed.push(effect.clone());
    effect
}

/// R68: due at `phase`, in creation order. R458: "your *next* turn" waits for it (`notBefore`). R1181000: "in
/// N turns" waits for its player's Nth turn (`dueOwnTurn`).
pub fn due_delayed(state: &GameState, phase: Phase, player: PlayerId) -> Vec<DelayedEffect> {
    let mut due: Vec<DelayedEffect> = state
        .delayed
        .iter()
        .filter(|effect| {
            effect.at.phase == phase
                && effect.at.player == player
                && effect
                    .not_before
                    .is_none_or(|not_before| state.turn >= not_before)
                && own_turn_reached(state, effect)
        })
        .cloned()
        .collect();
    due.sort_by_key(|a| a.seq);
    due
}

/// R1181000: an "in N turns" entry's turn has come (`DelayedEffect.dueOwnTurn`); any other's has.
pub fn own_turn_reached(state: &GameState, effect: &DelayedEffect) -> bool {
    effect
        .due_own_turn
        .is_none_or(|due| state.players[effect.at.player].turns_started >= due)
}

/// R1181000, R169: an "in N turns" entry with a caption shows a countdown badge.
pub fn has_countdown(effect: &DelayedEffect) -> bool {
    effect.due_own_turn.is_some() && effect.label.is_some()
}

// Activate and turn (B5 E10, E28)

/// A `PlayerModifier` whose kind is `TurnEnds`.
pub type TurnEndsModifier = PlayerModifier;

/// B5 E10, R456: `player`'s "your turn ends" rider this turn.
pub fn turn_ends_of(state: &GameState, player: PlayerId) -> Option<&TurnEndsModifier> {
    for modifier in &state.players[player].mods {
        if !matches!(modifier.kind, ModifierKind::TurnEnds { .. }) {
            continue;
        }
        if let ModifierExpiry::ThisTurn { turn } = modifier.expiry
            && turn != state.turn
        {
            continue;
        }
        return Some(modifier);
    }
    None
}

/// R7767007: `player`'s frozen hero, by its source, while one is live.
pub fn hero_frozen_of(state: &GameState, player: PlayerId) -> Option<Option<String>> {
    state.players[player]
        .mods
        .iter()
        .find_map(|modifier| match &modifier.kind {
            ModifierKind::HeroFrozen { by_instance_id } => Some(by_instance_id.clone()),
            _ => None,
        })
}

/// B5 E10, R456: end `player`'s turn after `actionsLeft` more main-phase actions (0: after the current one),
/// on their own turn only and before it ends; a second rider keeps the sooner end and names its card.
pub fn cut_turn_short(
    sink: &mut EngineSink<'_>,
    player: PlayerId,
    actions_left: i32,
    by_instance_id: Option<String>,
) {
    let state = &*sink.state;
    if state.turn == SETUP_TURN
        || state.active != player
        || state.phase == Phase::End
        || state.result.is_some()
    {
        return;
    }
    let left = actions_left.max(0);
    let turn = state.turn;
    if let Some(existing) = turn_ends_of(state, player).map(|modifier| modifier.id.clone()) {
        let found = sink.state.players[player]
            .mods
            .iter_mut()
            .find(|modifier| modifier.id == existing);
        if let Some(PlayerModifier {
            kind:
                ModifierKind::TurnEnds {
                    actions_left: current,
                    by_instance_id: by,
                },
            ..
        }) = found
            && left < *current
        {
            *current = left;
            *by = by_instance_id;
        }
        return;
    }
    add_modifier(
        sink,
        player,
        ModifierExpiry::ThisTurn { turn },
        ModifierKind::TurnEnds {
            actions_left: left,
            by_instance_id,
        },
    );
}

/// MD-B22, R946: Showdown's (Meditative #98, Radiant) `thisTurn` watcher: a card of `player`'s entering their
/// `lane`.
pub fn add_lane_watch(
    sink: &mut EngineSink<'_>,
    player: PlayerId,
    lane: i32,
    resume: Resume,
    label: &str,
) -> PlayerModifier {
    add_modifier(
        sink,
        player,
        ModifierExpiry::ThisTurn {
            turn: sink.state.turn,
        },
        ModifierKind::LaneWatch {
            lane,
            resume,
            label: label.to_string(),
        },
    )
}

/// R5237000: KY's Unification Mandate's (FvH #4) `never` watcher: each card of `player`'s entering their
/// zones (Units only with `units_only`).
pub fn add_summon_watch(
    sink: &mut EngineSink<'_>,
    player: PlayerId,
    resume: Resume,
    label: &str,
    units_only: Option<bool>,
) -> PlayerModifier {
    add_modifier(
        sink,
        player,
        ModifierExpiry::Never,
        ModifierKind::SummonWatch {
            resume,
            label: label.to_string(),
            units_only,
        },
    )
}

/// R1863000: Great Paperclip Theory's (Stinkyscape #44) `never` watcher: `player`'s first resolved play of
/// each of `def_ids`.
pub fn add_play_watch(
    sink: &mut EngineSink<'_>,
    player: PlayerId,
    def_ids: Vec<String>,
    resume: Resume,
    label: &str,
) -> PlayerModifier {
    add_modifier(
        sink,
        player,
        ModifierExpiry::Never,
        ModifierKind::PlayWatch {
            def_ids,
            resume,
            label: label.to_string(),
        },
    )
}

/// R1882004: Call to Chaos (Stinky Edition)'s (Stinkyscape #150, entry 8) `never` watcher: each death of a
/// card printing `tag`.
pub fn add_death_watch(
    sink: &mut EngineSink<'_>,
    player: PlayerId,
    tag: crate::wire::Tag,
    resume: Resume,
    label: &str,
) -> PlayerModifier {
    add_modifier(
        sink,
        player,
        ModifierExpiry::Never,
        ModifierKind::DeathWatch {
            tag,
            resume,
            label: label.to_string(),
        },
    )
}

/// R3570004: Call to Chaos (Mindustrial-Swarm Edition)'s (Stinkyscape+ #142, entry 8) `never` watcher:
/// `player`'s Starship launches.
pub fn add_launch_watch(
    sink: &mut EngineSink<'_>,
    player: PlayerId,
    resume: Resume,
    label: &str,
) -> PlayerModifier {
    add_modifier(
        sink,
        player,
        ModifierExpiry::Never,
        ModifierKind::LaunchWatch {
            resume,
            label: label.to_string(),
        },
    )
}

/// R7783003.
pub fn add_disenchant_watch(
    sink: &mut EngineSink<'_>,
    player: PlayerId,
    resume: Resume,
    label: &str,
) -> PlayerModifier {
    add_modifier(
        sink,
        player,
        ModifierExpiry::Never,
        ModifierKind::DisenchantWatch {
            resume,
            label: label.to_string(),
        },
    )
}

pub fn add_crit_watch(
    sink: &mut EngineSink<'_>,
    player: PlayerId,
    resume: Resume,
    label: &str,
) -> PlayerModifier {
    add_modifier(
        sink,
        player,
        ModifierExpiry::Never,
        ModifierKind::CritWatch {
            resume,
            label: label.to_string(),
            turn: None,
            answered: None,
        },
    )
}

/// B5 E28, R458: "For the rest of the game: at the start of your turn, …": re-enters `resume` each of
/// `player`'s turn starts (`turn.rs`'s delayed stage), or ends with `at_end` (R1861002). `seq` numbers its id
/// (`add_modifier`): R68's creation order.
pub fn add_start_of_turn_effect(
    sink: &mut EngineSink<'_>,
    player: PlayerId,
    resume: Resume,
    label: &str,
    at_end: bool,
) -> PlayerModifier {
    let seq = sink.state.next_seq;
    add_modifier(
        sink,
        player,
        ModifierExpiry::Never,
        ModifierKind::StartOfTurnEffect {
            seq,
            resume,
            label: label.to_string(),
            ran_turn: None,
            at_end: at_end.then_some(true),
        },
    )
}
