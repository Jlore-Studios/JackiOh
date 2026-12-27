//! What every play leaves to be counted (docs/classic-sets.md B5 E4, R451); `query.rs` reads it.
//!
//! §10.5 step 4 counts a play as it places the card (`turnLog.playedIds`, `cardsPlayed`, R213's `costsPaid`,
//! R55's `played`) and here: per turn, plays by type played as (B2.7, Classic+ #37 Wardrum); per game, plays
//! by tag in `gameLog`, never reset (Classic+ #64 Mulch Muncher's Fruit); the last Spell (Classic #57 Echo,
//! `state.lastSpell`) and each player's last face-up play (`gameLog.lastFaceUpPlay`), never cleared.
//!
//! A cast counts (R70); a countered play never reaches step 4 (R448); an Echo repeat is no play (§6.2).

use indexmap::{IndexMap, IndexSet};

use crate::catalog::{fused_id_parts, is_card};
use crate::config::LAST_FACE_UP_SKIPPED_TAGS;
use crate::faces::card_type_of;
use crate::script::HookArgs;
use crate::state::{CardInstance, FaceUpRecord, GameLog, GameState, PlayRecord};
use crate::wire::{CardType, HELD_SINGLE_PLAYER_SETS, PlayerId, SINGLE_PLAYER_SETS, SetName, Tag};

/// R451: the card, or what its `recordsPlayAs` hook names (Classic #57 Echo; null records nothing). A fused
/// card records itself (R102).
pub fn play_record_of(state: &GameState, card: &CardInstance) -> Option<PlayRecord> {
    let own = PlayRecord {
        def_id: card.def_id.clone(),
        radiant: card.radiant,
    };
    if fused_id_parts(Some(state), &card.def_id).is_some() {
        return Some(own);
    }
    let script = crate::scripts::script_of(state, card);
    let Some(hook) = script.records_play_as.as_ref() else {
        return Some(own);
    };
    let named = hook(HookArgs {
        state,
        self_: card,
        radiant: card.radiant,
    })?;
    Some(PlayRecord {
        def_id: named.def_id,
        radiant: named.radiant,
    })
}

/// Set face-down (§3.2, R33), so never a face-up play (R451).
pub(crate) fn played_face_down(type_: CardType) -> bool {
    crate::catalog::TRAP_TYPES.contains(&type_)
}

/// §10.5 step 4, B5 E4: count one play of `card` by `player`, as placed (after step 3's Radiant).
pub fn record_play(state: &mut GameState, player: PlayerId, card: &CardInstance) {
    let type_ = card_type_of(state, card);
    // MD-B15, R923: tags as played, granted ones included.
    let tags: Vec<Tag> = crate::query::tags_of(state, card);
    // R4593000: the single-player set (held ones included), logged only in a game holding an Infinite Assault
    // card (`recursion_log::kept`, R4589000), so no other game's state moves.
    let set = crate::recursion_log::kept(state)
        .then(|| crate::catalog::find_def(Some(&*state), &card.def_id).map(|def| def.set))
        .flatten()
        .filter(|set| SINGLE_PLAYER_SETS.contains(set) || HELD_SINGLE_PLAYER_SETS.contains(set));

    {
        let side = &mut state.players[player];
        let mut types: IndexMap<CardType, i32> = side.turn_log.played_by_type.clone().unwrap_or_default();
        *types.entry(type_).or_insert(0) += 1;
        side.turn_log.played_by_type = Some(types);

        let mut by_tag: IndexMap<Tag, i32> = side
            .game_log
            .as_ref()
            .map(|log| log.played_by_tag.clone())
            .unwrap_or_default();
        let distinct: IndexSet<Tag> = tags.iter().copied().collect();
        for tag in distinct {
            *by_tag.entry(tag).or_insert(0) += 1;
        }
        let mut by_set: Option<IndexMap<SetName, i32>> =
            side.game_log.as_ref().and_then(|log| log.played_by_set.clone());
        if let Some(set) = set {
            *by_set.get_or_insert_with(IndexMap::new).entry(set).or_insert(0) += 1;
        }
        let log = GameLog {
            played_by_tag: by_tag,
            played_by_set: by_set,
            last_face_up_play: side
                .game_log
                .as_ref()
                .and_then(|log| log.last_face_up_play.clone()),
            last_element: side.game_log.as_ref().and_then(|log| log.last_element),
            mana_discounted: side.game_log.as_ref().and_then(|log| log.mana_discounted),
            played_costs: side.game_log.as_ref().and_then(|log| log.played_costs.clone()),
            play_before_last: side
                .game_log
                .as_ref()
                .and_then(|log| log.play_before_last.clone()),
        };
        side.game_log = Some(log);
    }
    // R982: the last element, before R451's skip (MD-C7); `record_element` skips face-down plays itself.
    crate::subsystems::feng_shui::record_element(state, player, card);
    // R7771005: the played rank, for VG #212's memory, after step 3 judged this play against the last.
    crate::ranks::remember_played(state, player, card);

    let Some(record) = play_record_of(state, card) else {
        return;
    };
    // R1300: a Chinese card's record is Chinese (T-AI-5's copy too), and R8973000: a stamped one's holds its
    // numbers; a `records_play_as` card records the other as printed.
    let (chinese, stamped) = if record.def_id == card.def_id {
        (card.chinese, crate::effects::stamp::numbers_of(card))
    } else {
        (None, None)
    };
    // R4589000: Recursion cards are AI cards, which the record below skips, so log first; face-down plays
    // never log (R451). R4592000: Scraper cards read it, copies keeping the Chinese.
    if !played_face_down(type_) {
        crate::recursion_log::note_play(state, player, &record, type_, chinese, stamped.clone());
    }
    if type_ == CardType::Spell {
        state.last_spell = Some(record.clone());
    }
    // R451, R1121000: skip Traps (nothing hidden is recorded) and `LAST_FACE_UP_SKIPPED_TAGS` (AI cards), on
    // the recorded card's printed tags too, since a play can record another (Classic #57 Echo, R399).
    let recorded_skipped = crate::catalog::find_def(Some(&*state), &record.def_id)
        .is_some_and(|def| def.tags.iter().any(|tag| LAST_FACE_UP_SKIPPED_TAGS.contains(tag)));
    if played_face_down(type_)
        || tags.iter().any(|tag| LAST_FACE_UP_SKIPPED_TAGS.contains(tag))
        || recorded_skipped
    {
        return;
    }
    let keeps_before = crate::scripts::flags_of(state, card).reads_play_before == Some(true);
    if let Some(log) = state.players[player].game_log.as_mut() {
        if keeps_before {
            log.play_before_last = log.last_face_up_play.clone();
        }
        log.last_face_up_play = Some(FaceUpRecord {
            def_id: record.def_id,
            radiant: record.radiant,
            type_,
            chinese,
            stamped,
        });
    }
}

/// R4593000, B5 E4: this game's plays from single-player set `set` (Infinite Assault #195 Power Law), never
/// reset; 0 where none is logged.
pub fn played_this_game_from_set(state: &GameState, player: PlayerId, set: SetName) -> i32 {
    state.players[player]
        .game_log
        .as_ref()
        .and_then(|log| log.played_by_set.as_ref())
        .and_then(|by_set| by_set.get(&set))
        .copied()
        .unwrap_or(0)
}

/// R7619003: whether this game logs play discounts: once logged, or while a `reads_play_discounts` card is
/// anywhere, so no other game's state moves (R767000).
fn discounts_kept(state: &GameState) -> bool {
    let logged = |player: PlayerId| {
        state.players[player]
            .game_log
            .as_ref()
            .is_some_and(|log| log.mana_discounted.is_some())
    };
    logged(PlayerId::P1)
        || logged(PlayerId::P2)
        || crate::state::every_instance(state)
            .any(|card| crate::scripts::flags_of(state, card).reads_play_discounts == Some(true))
}

/// R7619003: log a play from a hand's discount, its printed cost (`mana::printed_cost`, R65) less
/// `cost_paid`; nothing for a discount of 0 or less.
pub fn record_discount(state: &mut GameState, player: PlayerId, card: &CardInstance, cost_paid: i32) {
    let discount = crate::mana::printed_cost(state, card).saturating_sub(cost_paid);
    if discount <= 0 || !discounts_kept(state) {
        return;
    }
    let log = state.players[player]
        .game_log
        .get_or_insert_with(GameLog::default);
    log.mana_discounted = Some(log.mana_discounted.unwrap_or(0).saturating_add(discount));
}

/// R7619003: the mana `player`'s plays from a hand were discounted this game; 0 where none is logged.
pub fn mana_discounted_this_game(state: &GameState, player: PlayerId) -> i32 {
    state.players[player]
        .game_log
        .as_ref()
        .and_then(|log| log.mana_discounted)
        .unwrap_or(0)
}

/// R9663070: once logged, or while a `reads_played_costs` card is anywhere (R767000).
fn costs_kept(state: &GameState) -> bool {
    let logged = |player: PlayerId| {
        state.players[player]
            .game_log
            .as_ref()
            .is_some_and(|log| log.played_costs.is_some())
    };
    logged(PlayerId::P1)
        || logged(PlayerId::P2)
        || crate::state::every_instance(state)
            .any(|card| crate::scripts::flags_of(state, card).reads_played_costs == Some(true))
}

/// R9663070: log the Cost a play paid (R213's: a cast's is 0, R70), once a Cost.
pub fn record_played_cost(state: &mut GameState, player: PlayerId, cost_paid: i32) {
    if !costs_kept(state) {
        return;
    }
    let costs = state.players[player]
        .game_log
        .get_or_insert_with(GameLog::default)
        .played_costs
        .get_or_insert_with(Vec::new);
    if !costs.contains(&cost_paid) {
        costs.push(cost_paid);
    }
}

pub fn different_costs_played(state: &GameState, player: PlayerId) -> &[i32] {
    state.players[player]
        .game_log
        .as_ref()
        .and_then(|log| log.played_costs.as_deref())
        .unwrap_or_default()
}

/// R7780006; R9455000: `def_id` fused into is its own play still.
pub fn face_up_play_before(state: &GameState, player: PlayerId, def_id: &str) -> Option<FaceUpRecord> {
    let log = state.players[player].game_log.as_ref()?;
    match &log.last_face_up_play {
        Some(last) if is_card(&last.def_id, def_id) => log.play_before_last.clone(),
        last => last.clone(),
    }
}
