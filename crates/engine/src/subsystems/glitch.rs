//! The Glitch Easter egg (SPEC §7, R673–R679): "… in the System" plays (R673, `SYSTEM_CARD_DEF_IDS`) set the
//! n/10000 odds a generated card is Glitch (`catalog::pick_generated`), whose `glitch` (R676) rolls one of
//! `GLITCH_OUTCOMES`: reset (`reset_match`, once the action settles), seat swap (R677, `state.seat_swaps`),
//! other games' boards (R678) or void (R679). Plain state, so a log folds alike (§9.3).

use crate::config::{GLITCH_OUTCOMES, SETUP_TURN, SYSTEM_CARD_DEF_IDS};
use crate::script::{Effect, EngineSink};
use crate::state::{
    CardInstance, CreateGameOptions, GameState, LastBoardEntry, create_game_for_reset, find_instance_mut,
    new_instance,
};
use crate::wire::{
    CardType, GameEvent, GameOverReason, GlitchOutcome, PLAYER_IDS, PerPlayerOpt, PlayerId, Row, Winner, Zone,
};
use crate::zones::BOTH_ROWS;

/// R673: count a "… in the System" play (a fusion once).
pub fn count_system_play(state: &mut GameState, card: &CardInstance) {
    if !crate::catalog::self_def_ids(Some(state), &card.def_id)
        .iter()
        .any(|id| SYSTEM_CARD_DEF_IDS.contains(&id.as_str()))
    {
        return;
    }
    state.system_plays = Some(state.system_plays.unwrap_or(0) + 1);
}

/// R677: an odd number of seat swaps.
pub fn seats_swapped(state: &GameState) -> bool {
    state.seat_swaps.unwrap_or(0) % 2 == 1
}

/// R677: the seat `seat`'s first account now plays.
pub fn seat_played_by(state: &GameState, seat: PlayerId) -> PlayerId {
    if !seats_swapped(state) {
        return seat;
    }
    if seat == PlayerId::P1 {
        PlayerId::P2
    } else {
        PlayerId::P1
    }
}

/// R676: one of four outcomes, by the match rng.
pub fn glitch() -> Effect {
    Effect::new("glitch", |ctx| {
        let at = ctx.sink.rng.int(GLITCH_OUTCOMES.len() as i32);
        let outcome = usize::try_from(at)
            .ok()
            .and_then(|at| GLITCH_OUTCOMES.get(at).copied())
            .unwrap_or(GlitchOutcome::Reset);
        ctx.sink.events.push(GameEvent::Glitched {
            player: ctx.controller,
            outcome,
        });
        match outcome {
            GlitchOutcome::Reset => ctx.sink.state.reset_owed = Some(true),
            GlitchOutcome::Swap => {
                ctx.sink.state.seat_swaps = Some(ctx.sink.state.seat_swaps.unwrap_or(0) + 1);
            }
            GlitchOutcome::Boards => place_glitch_boards(ctx.sink.state),
            GlitchOutcome::Void => {
                crate::game_over::end_game(&mut ctx.sink, Winner::Draw, GameOverReason::Voided)
            }
        }
    })
}

/// R678: both fields cease (R11), Locks go, each side filling its row left to right with its frozen board's
/// cards, entered this turn (R171), unsummoned, so nothing triggers.
fn place_glitch_boards(state: &mut GameState) {
    for player in PLAYER_IDS {
        for row in BOTH_ROWS {
            for slot in crate::zones::slots_of(player, row) {
                for mut card in crate::zones::zone_contents(state, slot) {
                    crate::zones::cease_to_exist(state, &mut card);
                }
                crate::zones::unlock_zone(state, slot);
            }
        }
    }
    for player in PLAYER_IDS {
        let entries = state
            .glitch_boards
            .as_ref()
            .and_then(|boards| boards.get(player))
            .cloned()
            .unwrap_or_default();
        for entry in &entries {
            place_glitch_entry(state, player, entry);
        }
    }
}

/// R678: one frozen entry onto `player`'s row at its leftmost open zone, or, for a card entering GIGA, its
/// leftmost open four-zone fit (R3546000, R5966000), as a cast on draw seeks it. Skipped when its def cannot
/// be rebuilt, it is a Spell or nothing fits: the card is a local until `place_on_field` takes it, so a
/// skipped one is never in state.
fn place_glitch_entry(state: &mut GameState, player: PlayerId, entry: &LastBoardEntry) {
    if crate::subsystems::fuse::rebuild_fused_def(state, &entry.def_id, player).is_none() {
        return;
    }
    // Made before its row is read, so the ids after it stay where they were (§9.3).
    let mut card = new_instance(state, &entry.def_id, player, Zone::Resolving { player });
    card.radiant = entry.radiant;
    let card_type = crate::catalog::def_of(Some(state), &entry.def_id).type_;
    if card_type == CardType::Spell {
        return;
    }
    let row = if card_type == CardType::Unit {
        Row::Units
    } else {
        Row::Backrow
    };
    let Some(slot) = crate::giga::open_anchor(state, player, &card, row) else {
        return;
    };
    if !crate::zones::place_on_field(state, &mut card, slot, Default::default()) {
        return;
    }
    let turn = state.turn;
    if let Some(placed) = find_instance_mut(state, &card.id) {
        placed.summoned_turn = Some(turn);
        if card_type == CardType::FieldSpell {
            placed.face_up = Some(true);
        }
    }
}

/// R676: a new game from the opening decks, keeping handicaps, boards, swaps and nonce log, ids on their own
/// stream (R223); no opening record, nothing.
pub fn reset_match(sink: &mut EngineSink<'_>) {
    sink.state.reset_owed = None;
    if sink.state.result.is_some() {
        return;
    }
    let Some(opening) = sink.state.opening.clone() else {
        return;
    };
    let old = &*sink.state;
    let resets = old.resets.unwrap_or(0) + 1;
    let mut handicaps = PerPlayerOpt::default();
    // R4595000: and each deck's sets.
    let mut deck_sets = PerPlayerOpt::default();
    for player in PLAYER_IDS {
        if let Some(handicap) = old.players[player].handicap {
            *handicaps.slot(player) = Some(handicap);
        }
        if let Some(sets) = &old.players[player].deck_sets {
            *deck_sets.slot(player) = Some(sets.clone());
        }
    }
    let options = CreateGameOptions {
        seed: old.seed.clone(),
        decks: opening.decks.clone(),
        // §19.1: Jlore Jlards takes neither of these, and deals its own decks and shop again.
        handicaps: opening.jlards.is_none().then_some(handicaps),
        jlards: opening.jlards,
        dealt: opening.dealt.clone(),
        // R923000: the setup flag carries over.
        sandbox: old.sandbox,
        // R2702000: marked cards dealt again.
        deck_marks: opening.deck_marks.clone(),
        // R3049000: the handed snapshot.
        win_rates: old.win_rates.clone(),
        deck_sets: opening.jlards.is_none().then_some(deck_sets),
        // R6369000: the game's format.
        format: old.format,
        ..CreateGameOptions::default()
    };
    let mut fresh = create_game_for_reset(&options, old.next_id, resets);
    fresh.next_seq = old.next_seq;
    fresh.applied = old.applied.clone();
    fresh.resets = Some(resets);
    if old.last_boards.is_some() {
        fresh.last_boards = old.last_boards.clone();
    }
    if old.glitch_boards.is_some() {
        fresh.glitch_boards = old.glitch_boards.clone();
    }
    if old.seat_swaps.is_some() {
        fresh.seat_swaps = old.seat_swaps;
    }
    fresh.turn = SETUP_TURN;
    // R9991001: the reset is part of the action that asked for it.
    fresh.judged = std::mem::take(&mut sink.state.judged);
    *sink.state = fresh;
    crate::setup::begin_setup(sink);
}
