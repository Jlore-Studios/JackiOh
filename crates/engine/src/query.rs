//! The read-only board queries a card script asks with (BUILD M3-T1, SPEC §10.9), beside `zones.rs` and
//! `layers.rs` (§10.4).
//!
//! §10.9 forbids a hook writing state, and BUILD M3-T1 bars card files from `state.players[…]`: every
//! function returns a value or a fresh copy. `catalog::query` asks §5.1's card pool, this module the board.

use indexmap::IndexSet;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::combat::{AttackTarget, attack_target_of};
use crate::config::{BRITTLE_FIRST_TICK_TURNS, CHINESE_TAG, HAND_CAP, LIBRARY_CAP, STATE_CHECK_PASS_CAP};
use crate::damage::{DamageTarget, ProjectedPools};
use crate::duos_life::effective_life;
use crate::layers::{AuraTable, face_of, unit_has, unit_view};
use crate::script::{EffectContext, FlagOrCount, StaticFlags};
use crate::state::{
    CardInstance, FaceUpRecord, GameState, ModifierKind, PlayRecord, active_first, can_lose, find_instance,
    find_instance_mut,
};
use crate::subsystems::lethal::{
    StruckUnit, falls_to_first_strike, is_lethal, projected_damage, projected_damage_with, swept_units,
};
use crate::texts::Feature;
use crate::wire::{
    ActionBody, AttackHealth, CardType, GameEvent, Keyword, KeywordKind, PLAYER_IDS, PlayerId, Row, Tag,
    Zone, ZoneName, has_keyword, opponent_of,
};
use crate::zones::{BOTH_ROWS, OffFieldZone, active_units_of, card_at, slot_of, stands_in_backrow};

/// A hero's block (§10.1), copied so a script cannot write through it.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub struct HeroView {
    pub health: i32,
    pub armor: i32,
}

/// A card, its instance id, or no card (`played_earlier`, `was_played_this_turn`).
#[derive(Clone, Copy, Debug)]
pub enum CardOrId<'a> {
    Card(&'a CardInstance),
    Id(&'a str),
    Nothing,
}

impl<'a> From<&'a CardInstance> for CardOrId<'a> {
    fn from(card: &'a CardInstance) -> CardOrId<'a> {
        CardOrId::Card(card)
    }
}

impl<'a> From<&'a str> for CardOrId<'a> {
    fn from(id: &'a str) -> CardOrId<'a> {
        CardOrId::Id(id)
    }
}

impl<'a> From<&'a String> for CardOrId<'a> {
    fn from(id: &'a String) -> CardOrId<'a> {
        CardOrId::Id(id)
    }
}

impl<'a> From<Option<&'a CardInstance>> for CardOrId<'a> {
    fn from(card: Option<&'a CardInstance>) -> CardOrId<'a> {
        match card {
            Some(card) => CardOrId::Card(card),
            None => CardOrId::Nothing,
        }
    }
}

/// §10.1's hero block (`health` is what §2.6's loss check reads; `armor` the field §4.4 step 2 subtracts).
pub fn hero_of(state: &GameState, player: PlayerId) -> HeroView {
    let hero = &state.players[player].hero;
    HeroView {
        health: hero.health,
        armor: hero.armor,
    }
}

/// R290, R180, R4831000: this hero's starting health: a Duos seat's own HP, else its handicap `heroHealth`,
/// else HERO_HEALTH (R1866002; IA #71, R4587004); in Jlore Jlards JLARDS_HERO_HEALTH (R10379000).
pub fn starting_health_of(state: &GameState, player: PlayerId) -> i32 {
    if state.jlards.is_some() {
        return crate::config::JLARDS_HERO_HEALTH;
    }
    let side = &state.players[player];
    match side.duos {
        Some(life) => life.own_start.unwrap_or(crate::config::DUOS_OWN_HEALTH),
        None => crate::state::starting_hero_health(side.handicap.as_ref()),
    }
}

/// The live pile, private: a card file could `push` into it; every export copies.
fn pile_of(state: &GameState, player: PlayerId, zone: OffFieldZone) -> &Vec<CardInstance> {
    let side = &state.players[player];
    match zone {
        OffFieldZone::Hand => &side.hand,
        OffFieldZone::Library => &side.library,
        OffFieldZone::Graveyard => &side.graveyard,
        _ => &side.exile,
    }
}

/// A copy of a player's off-field pile, in zone order (`library[0]` the top, §3).
pub fn zone_cards(state: &GameState, player: PlayerId, zone: OffFieldZone) -> Vec<CardInstance> {
    pile_of(state, player, zone).clone()
}

pub fn zone_count(state: &GameState, player: PlayerId, zone: OffFieldZone) -> i32 {
    pile_of(state, player, zone).len() as i32
}

/// §2.4, R4, R1143: the most cards this player's hand holds before an arrival is burned. Public (§10.8).
pub fn hand_cap_of(state: &GameState, player: PlayerId) -> i32 {
    state.players[player].hand_cap.unwrap_or(HAND_CAP)
}

/// §2.4, R4, R80, R1143: how many more cards `pile` takes before the next is burned or turned away, the one
/// test of a full pile; never below 0 (R1143), `i32::MAX` for an uncapped pile. Public (§10.8).
pub fn room_in(state: &GameState, player: PlayerId, pile: OffFieldZone) -> i32 {
    let cap = match pile {
        OffFieldZone::Hand => hand_cap_of(state, player),
        OffFieldZone::Library => LIBRARY_CAP,
        OffFieldZone::Graveyard | OffFieldZone::Exile => return i32::MAX,
    };
    (cap - zone_count(state, player, pile)).max(0)
}

/// R5865303, R5865304: a number printed on the card as it was made (`CardInstance.stamped`).
pub fn stamped_number(card: &CardInstance, key: &str) -> Option<i32> {
    card.stamped
        .as_ref()
        .and_then(|stamped| stamped.get(key).copied())
}

/// R5865308 (VG #59, #60, #65): a number "Improved by Spell Damage" that is not damage (a cost step, a cost
/// limit, a count): `base` plus its player's Spell Damage (§4.4 step 0's sum), never below 0.
pub fn improved_by_spell_damage(state: &GameState, player: PlayerId, base: i32) -> i32 {
    base.saturating_add(crate::damage::spell_damage_of(state, player))
        .max(0)
}

/// R5865307 (VG #87.1 Reforger): the random pool of cards sharing a tag with `card` (any of its tags as it
/// stands, given ones included), never its own definition; `None` for a card with no tag, which draws nothing.
pub fn shares_a_tag_query(
    state: &GameState,
    card: &CardInstance,
) -> Option<crate::catalog::CatalogQueryArgs> {
    let tags = tags_of(state, card);
    if tags.is_empty() {
        return None;
    }
    Some(crate::catalog::CatalogQueryArgs {
        any_tags: Some(tags),
        exclude_def_id: Some(crate::wire::OneOrMany::One(card.def_id.clone())),
        ..Default::default()
    })
}

/// R5865302 (VG #47, #48, #51): "per missing card in your hand": the hand size less the cards held, never
/// below 0 (`room_in`'s hand).
pub fn missing_cards_in_hand(state: &GameState, player: PlayerId) -> i32 {
    room_in(state, player, OffFieldZone::Hand)
}

/// R2250000: whether this player's hand holds a card of one of these definitions.
pub fn hand_holds_any(state: &GameState, player: PlayerId, def_ids: &[&str]) -> bool {
    state.players[player]
        .hand
        .iter()
        .any(|card| def_ids.contains(&crate::catalog::identity_of(&card.def_id)))
}

/// R2250000: copies of the Resources in this player's hand; ask it of a hook's own controller (§10.8).
pub fn resources_in_hand_of(state: &GameState, player: PlayerId) -> Vec<CardInstance> {
    state.players[player]
        .hand
        .iter()
        .filter(|card| crate::resources::is_resource_card(state, card))
        .cloned()
        .collect()
}

/// R3558000: which end of a hand an added card takes (§3). No player reorders a hand.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum HandSide {
    Left,
    #[default]
    Right,
}

/// R3558000: `id`'s owner and hand index (0 the leftmost, §3), or `None` when in no hand.
pub fn hand_index(state: &GameState, id: &str) -> Option<(PlayerId, usize)> {
    for player in PLAYER_IDS {
        if let Some(at) = state.players[player].hand.iter().position(|card| card.id == id) {
            return Some((player, at));
        }
    }
    None
}

/// R3558000: whether `id` is the leftmost card of its hand.
pub fn is_leftmost_in_hand(state: &GameState, id: &str) -> bool {
    hand_index(state, id).is_some_and(|(_, at)| at == 0)
}

/// R5237005: where `id` sits in `player`'s hand, read as the announce takes the card out.
pub fn hand_place_of(state: &GameState, player: PlayerId, id: &str) -> Option<crate::wire::HandPlace> {
    let hand = &state.players[player].hand;
    let index = hand.iter().position(|card| card.id == id)?;
    Some(crate::wire::HandPlace {
        index: i32::try_from(index).ok()?,
        of: i32::try_from(hand.len()).ok()?,
    })
}

/// R5237005 (FvH #60.2): whether a `cardPlayed` is a play of its hand's leftmost card (`fromHand`).
pub fn played_leftmost(event: &GameEvent) -> bool {
    matches!(
        event,
        GameEvent::CardPlayed {
            from_hand: Some(place),
            ..
        } if place.index == 0
    )
}

/// R5237005 (FvH #60.1): `played_leftmost` for the rightmost card.
pub fn played_rightmost(event: &GameEvent) -> bool {
    matches!(
        event,
        GameEvent::CardPlayed {
            from_hand: Some(place),
            ..
        } if place.index == place.of - 1
    )
}

/// R5237002 (FvH #16.2): the mana `player` left unspent at the end of their last turn; 0 before one.
/// R7186000: before `last_float` is kept, the `turnLog.unspentAtEnd` every cleanup writes, so a Felinors
/// card arriving mid-game reads the Float before it.
pub fn float_last_turn(state: &GameState, player: PlayerId) -> i32 {
    let side = &state.players[player];
    side.last_float.or(side.turn_log.unspent_at_end).unwrap_or(0)
}

/// R1881007: whether a card of these definitions is mid-resolution (§10.5's `resolving`) for this player.
pub fn is_resolving(state: &GameState, player: PlayerId, def_ids: &[&str]) -> bool {
    state.players[player]
        .resolving
        .iter()
        .any(|card| def_ids.contains(&crate::catalog::identity_of(&card.def_id)))
}

/// R1861001: whether the card's Brittle count is spent, read off a Death snapshot taken before R78's reset
/// (R441).
pub fn brittle_spent(card: &CardInstance) -> bool {
    crate::brittle_count::active_brittle_count(card) == Some(0)
}

/// R385, R638: whether the Brittle count ticks at the start of its controller's turn `turn` (from t +
/// `BRITTLE_FIRST_TICK_TURNS`); the AI asks it of the next start (R3793000).
pub fn brittle_due_by(card: &CardInstance, turn: i32) -> bool {
    card.brittle
        .is_some_and(|brittle| turn >= brittle.since + BRITTLE_FIRST_TICK_TURNS)
}

/// R1840005: this player's Credits, 0 until first gained. Public (§10.8).
pub fn market_credits_of(state: &GameState, player: PlayerId) -> i32 {
    state.players[player].market_credits.unwrap_or(0)
}

/// This player's unspent mana, as `turnEnded.unspentMana` records it (R62, R280). Public (§10.8).
pub fn unspent_mana_of(state: &GameState, player: PlayerId) -> i32 {
    state.players[player].mana.current
}

/// §10.5 step 4's count of this player's plays this turn, the card being played included (§6.2, #38).
pub fn cards_played_this_turn(state: &GameState, player: PlayerId) -> i32 {
    state.players[player].turn_log.cards_played
}

/// The ids this player has played this turn, in order (R98).
pub fn played_ids_this_turn(state: &GameState, player: PlayerId) -> Vec<String> {
    state.players[player].turn_log.played_ids.clone()
}

/// R3800003: `played_ids_this_turn` as this turn's end began (§2.2), leaving off the end's own plays.
pub fn played_ids_before_this_end(state: &GameState, player: PlayerId) -> Vec<String> {
    let log = &state.players[player].turn_log;
    let before = log
        .played_before_end
        .map_or(log.played_ids.len(), |count| usize::try_from(count).unwrap_or(0));
    log.played_ids.iter().take(before).cloned().collect()
}

/// §6.2 Combo X: how many cards this player played this turn before this card's play (§10.5 step 4, §8 #10).
/// A cast (R70) comes after; a twice-played card counts from its latest play; no card (R127) is the latest.
pub fn played_earlier<'a>(state: &GameState, player: PlayerId, card: impl Into<CardOrId<'a>>) -> i32 {
    let log = &state.players[player].turn_log;
    let (id, instance): (&str, Option<&CardInstance>) = match card.into() {
        CardOrId::Nothing => return (log.cards_played - 1).max(0),
        CardOrId::Card(card) => (card.id.as_str(), Some(card)),
        CardOrId::Id(id) => (id, find_instance(state, id)),
    };
    if instance.is_some_and(|instance| matches!(instance.zone, Zone::Hand { .. })) {
        return log.cards_played;
    }
    match log.played_ids.iter().rposition(|played| played == id) {
        Some(at) => at as i32,
        None => log.cards_played,
    }
}

/// Whether this player, owner or not, played this card this turn (§5.1's "add this back" spells, R68).
pub fn was_played_this_turn<'a>(state: &GameState, player: PlayerId, card: impl Into<CardOrId<'a>>) -> bool {
    let id = match card.into() {
        CardOrId::Card(card) => card.id.as_str(),
        CardOrId::Id(id) => id,
        CardOrId::Nothing => return false,
    };
    state.players[player]
        .turn_log
        .played_ids
        .iter()
        .any(|played| played == id)
}

/// R429, R766: the climb a `returnKeepsPrice` Spell has had from its returns (§10.5 step 7, R155); else 0.
pub fn return_price_of(card: &CardInstance) -> i32 {
    card.memory
        .get(crate::resolve::RETURN_PRICE_KEY)
        .and_then(Value::as_i64)
        .map_or(0, |price| price as i32)
}

/// R427, R174: whether the card a `cardResolved` names has since left the field to an answer to the play
/// (§10.3).
pub fn left_field_since_resolved(state: &GameState, event: &GameEvent) -> bool {
    match event {
        GameEvent::CardResolved {
            exits_from: Some(mark),
            instance_id,
            ..
        } => crate::stays::left_field_after(state, *mark, instance_id),
        _ => false,
    }
}

/// R2179002: whether a `cardPlayed` or `cardResolved` reports a cast on draw, which is no play.
pub fn cast_on_draw_event(event: &GameEvent) -> bool {
    matches!(
        event,
        GameEvent::CardPlayed {
            on_draw: Some(true),
            ..
        } | GameEvent::CardResolved {
            on_draw: Some(true),
            ..
        }
    )
}

/// R783005, R1040, R1044: the type a play counts as (§10.5 step 4): a Cloaked set card's Trap, else its
/// face's type (B2.7, R383), off the field its printed card (R783008). Scripts read this, not `def_of`.
pub fn played_type_of(state: &GameState, event: &GameEvent) -> Option<CardType> {
    let (instance_id, def_id, radiant) = match event {
        GameEvent::CardPlayed {
            instance_id, def_id, ..
        } => (instance_id, def_id, None),
        GameEvent::CardResolved {
            instance_id,
            def_id,
            radiant,
            ..
        } => (instance_id, def_id, *radiant),
        _ => return None,
    };
    let live = find_instance(state, instance_id);
    if let Some(set) = live.and_then(|card| crate::alt_play::set_type_of(state, card)) {
        return Some(set);
    }
    let radiant = radiant.or_else(|| live.map(|card| card.radiant)).unwrap_or(false);
    Some(crate::faces::card_type_of_face(state, def_id, radiant))
}

/// R9234000: no other `name` card died this turn before `id` (at all, if `id` has not).
pub fn first_of_name_to_die(state: &GameState, name: &str, id: &str) -> bool {
    let Some(record) = state.named_deaths.as_ref().and_then(|named| named.get(name)) else {
        return true;
    };
    if record.turn != state.turn {
        return true;
    }
    let before = match record.ids.iter().rposition(|died| died == id) {
        Some(at) => &record.ids[..at],
        None => &record.ids[..],
    };
    before.iter().all(|died| died == id)
}

/// R4423000: whether a `destroyed` is a Unit's death, by its face's type unless `diedAs` says otherwise
/// (R3777000, R783008; an animated card in a unit zone, R383). Scripts read this, not `def_of`.
pub fn is_unit_death(state: &GameState, event: &GameEvent) -> bool {
    let GameEvent::Destroyed {
        def_id,
        radiant,
        died_as,
        ..
    } = event
    else {
        return false;
    };
    died_as.unwrap_or_else(|| crate::faces::card_type_of_face(state, def_id, *radiant == Some(true)))
        == CardType::Unit
}

/// R174, R2199007: the field's departures so far, a mark for `left_field_since_mark`.
pub fn field_exit_mark(state: &GameState) -> u32 {
    crate::stays::exit_mark(state)
}

/// R174: whether `instance_id` has left the field since `mark`, a Reborn body under the same id included.
pub fn left_field_since_mark(state: &GameState, mark: u32, instance_id: &str) -> bool {
    crate::stays::left_field_after(state, mark, instance_id)
}

/// What the running card remembers under `key` (§10.1): fused ingredients apart (R102), a Fuse's keeper where
/// it moved (R77).
pub fn recalled(ctx: &EffectContext<'_>, key: &str) -> Option<Value> {
    // The live `ctx.self`, so an earlier effect's write is read here.
    let card = ctx.live_self()?;
    card.memory
        .get(&crate::work::part_memory_key(&ctx.data, key))
        .cloned()
}

/// R42, R361: the Unit that destroyed a card, from its last-known state (R78) keeping R42's credit, while a
/// Unit atop its pile (R13). Read-only to card files (CLAUDE.md rule 5).
pub fn killer_of<'a>(state: &'a GameState, card: Option<&CardInstance>) -> Option<&'a CardInstance> {
    let id = card?.last_damaged_by.as_ref()?;
    let killer = find_instance(state, id)?;
    // R1081000: a killer standing in the backrow is a Unit acting on the field.
    if !crate::zones::in_units_row_or_standing(state, killer) {
        return None;
    }
    if crate::faces::card_type_of(state, killer) != CardType::Unit {
        return None;
    }
    let at = slot_of(state, killer)?;
    if card_at(state, at).map(|top| top.id.clone()) != Some(killer.id.clone()) {
        return None;
    }
    Some(killer)
}

// Board facts by workstream: generation (B5 E19, R471)
// Plague Counters (`plague.rs`); permanents in R68's order, Dormant ones left out when unreachable
// (R4322000).
pub use crate::plague::{
    permanents_on_field, plague_multiplier_of, plague_on, plague_on_field, reachable_permanents_on_field,
};

// Burn and Toxic (Stinkyscape+ E2, R3540000), ruled by `afflictions.rs`.
pub use crate::afflictions::{burn_on, converts_to, hero_burn_of, hero_toxic_of, riders_of, toxic_on};

// Readers: play pipeline A (B5 E1 announces, E4 play counters, R448, R451)

/// B5 E4: this turn's plays of these types by this player, as played (B2.7), casts included (R70), countered
/// plays never (R448); a Field Trap is a Trap (§5.1).
pub fn played_this_turn_of_type(state: &GameState, player: PlayerId, types: &[CardType]) -> i32 {
    let counts = state.players[player].turn_log.played_by_type.as_ref();
    let wanted: IndexSet<CardType> = types.iter().copied().collect();
    wanted
        .iter()
        .map(|card_type| {
            counts
                .and_then(|counts| counts.get(card_type))
                .copied()
                .unwrap_or(0)
        })
        .sum()
}

/// MD-B15, R923, R1176000: every tag a card instance carries: its definition's, then granted ones, then CN
/// (R1300). Catalog pools never see a granted tag.
pub fn tags_of(state: &GameState, card: &CardInstance) -> Vec<Tag> {
    let mut tags: Vec<Tag> = crate::catalog::def_of(Some(state), &card.def_id).tags.clone();
    if let Some(granted) = card.granted_tags.as_deref() {
        for tag in granted {
            if !tags.contains(tag) {
                tags.push(*tag);
            }
        }
    }
    if card.chinese == Some(true) && !tags.contains(&CHINESE_TAG) {
        tags.push(CHINESE_TAG);
    }
    tags
}

/// Whether `tags_of` holds `tag`, with no list built.
pub fn has_tag(state: &GameState, card: &CardInstance, tag: Tag) -> bool {
    crate::catalog::def_of(Some(state), &card.def_id)
        .tags
        .contains(&tag)
        || card
            .granted_tags
            .as_deref()
            .is_some_and(|granted| granted.contains(&tag))
        || (card.chinese == Some(true) && tag == CHINESE_TAG)
}

/// §6.1, R1438: a card's Lucky X: its face's print (B3.4) plus every Lucky given (B5 E38). R5236020: less
/// every Unlucky, so below 0 rolls as the worst of the extra rolls. R6554000: the two cancel.
pub fn lucky_on(state: &GameState, card: &CardInstance) -> i32 {
    // R5865312: infinite luck outweighs every Unlucky.
    if has_infinite_luck(state, card.controller) {
        return crate::config::INFINITE_LUCK_ROLLS;
    }
    let keywords = crate::layers::card_keywords(state, card);
    let lucky = crate::tuning::numbered_sum(&keywords, KeywordKind::Lucky).unwrap_or(0);
    let unlucky = crate::tuning::numbered_sum(&keywords, KeywordKind::Unlucky).unwrap_or(0);
    lucky - unlucky + player_lucky_of(state, card.controller)
}

/// R7783000: the Lucky the player's modifiers give their cards.
pub fn player_lucky_of(state: &GameState, player: PlayerId) -> i32 {
    state.players[player]
        .mods
        .iter()
        .map(|modifier| match modifier.kind {
            crate::state::ModifierKind::PlayerLucky { amount } => amount,
            _ => 0,
        })
        .sum()
}

/// R5865312 (VG #80.5): whether the player has infinite luck for the game.
pub fn has_infinite_luck(state: &GameState, player: PlayerId) -> bool {
    state.players[player]
        .mods
        .iter()
        .any(|modifier| matches!(modifier.kind, crate::state::ModifierKind::InfiniteLuck))
}

/// §6.1, R1438: only the Lucky a card was given (B5 E38), added to a fixed roll that tuning never reaches
/// (D14). R6554000: what is left of it after it cancelled any Unlucky.
pub fn given_lucky_on(card: &CardInstance) -> i32 {
    crate::tuning::numbered_sum(&card.granted_keywords, KeywordKind::Lucky).unwrap_or(0)
}

/// R6554000: the Lucky cancellation took off the face, for a fixed roll (D14) to take off too.
pub fn face_lucky_cancelled(card: &CardInstance) -> i32 {
    crate::luck::face_offsets(card).0
}

/// MD-B6, R943: whether the card was minted after the decks were built.
pub fn is_created(card: &CardInstance) -> bool {
    card.created == Some(true)
}

/// MD-B6, R943: the ids of the Created cards in the player's library, top first.
pub fn created_in_library(state: &GameState, player: PlayerId) -> Vec<String> {
    state.players[player]
        .library
        .iter()
        .filter(|card| is_created(card))
        .map(|card| card.id.clone())
        .collect()
}

/// B5 E4: this game's plays carrying `tag` by this player, casts included (R70), countered plays never
/// (R448).
pub fn played_this_game_with_tag(state: &GameState, player: PlayerId, tag: Tag) -> i32 {
    state.players[player]
        .game_log
        .as_ref()
        .and_then(|log| log.played_by_tag.get(&tag))
        .copied()
        .unwrap_or(0)
}

/// R4593001 (IA #196): how many turns `player` has started this game, the current one included (R845).
pub fn turns_started_of(state: &GameState, player: PlayerId) -> i32 {
    state.players[player].turns_started
}

/// B5 E4, R451: a copy of the last Spell either player played.
pub fn last_spell_played(state: &GameState) -> Option<PlayRecord> {
    state.last_spell.clone()
}

/// B5 E4, R451: a copy of this player's last face-up play, less `LAST_FACE_UP_SKIPPED_TAGS`, or `None`.
pub fn last_face_up_played(state: &GameState, player: PlayerId) -> Option<FaceUpRecord> {
    state.players[player]
        .game_log
        .as_ref()
        .and_then(|log| log.last_face_up_play.clone())
}

/// R1850003, R1865000, R2476000: copies of the cards held beneath `holder` this stay. Taken in public, so a
/// preview may name them.
pub fn held_beneath(state: &GameState, holder: &CardInstance) -> Vec<CardInstance> {
    state
        .held
        .iter()
        .flatten()
        .filter(|held| {
            held.holder_id == holder.id
                && !crate::stays::left_field_after(state, held.holder_mark, &holder.id)
        })
        .map(|held| held.card.clone())
        .collect()
}

/// R1855003, R2476000: `player`'s missed Anomaly scans; a miss is silent, so a preview stays in their hand.
pub fn anomaly_misses_of(state: &GameState, player: PlayerId) -> i32 {
    state.players[player].anomaly_misses.unwrap_or(0)
}

/// R3536004: how many of `player`'s cards evolved this game.
pub fn evolutions_of(state: &GameState, player: PlayerId) -> i32 {
    state.players[player].evolutions.unwrap_or(0)
}

/// R1849004, R2476000: what `card`'s own-turn redirect may still take this turn, its `cap` (R386) less use.
pub fn own_turn_redirect_left(state: &GameState, card: &CardInstance) -> Option<i32> {
    let redirect = crate::scripts::flags_of(state, card).own_turn_redirect?;
    let cap = crate::params::declared_or(state, card, "cap", redirect.cap).max(0);
    Some((cap - crate::damage::own_turn_redirect_moved(state, card)).max(0))
}

/// R3550004: what `card`'s damage pool may still soak this turn, its `pool` (R386) less use.
pub fn damage_pool_left(state: &GameState, card: &CardInstance) -> Option<i32> {
    Some((damage_pool_cap(state, card)? - crate::damage::damage_pool_used(state, card)).max(0))
}

/// R3550004: `card`'s whole damage pool (R386), as it refills.
fn damage_pool_cap(state: &GameState, card: &CardInstance) -> Option<i32> {
    let pool = crate::scripts::flags_of(state, card).damage_pool?;
    Some(crate::params::declared_or(state, card, "pool", pool).max(0))
}

/// R4064000: what `player`'s damage pools (R3550004) may soak between them (§4.4 step 3b), or `refilled`
/// whole.
pub fn damage_pool_of(state: &GameState, player: PlayerId, refilled: bool) -> i32 {
    crate::damage::acting_texts_with(state, player, crate::texts::Feature::damage_pool)
        .iter()
        .filter_map(|card| {
            if refilled {
                damage_pool_cap(state, card)
            } else {
                damage_pool_left(state, card)
            }
        })
        .sum()
}

/// R3572002: the game-wide Warhero Token worth before doubling (R3548002). Public, so a preview hides
/// nothing.
pub fn warhero_worth(state: &GameState) -> i32 {
    state.warhero_worth.unwrap_or(0)
}

/// R3560000: whether this player has used the once-a-game first `key` (S+ #120, #121).
pub fn once_a_game_used(state: &GameState, player: PlayerId, key: &str) -> bool {
    state.players[player]
        .once_a_game
        .as_ref()
        .is_some_and(|used| used.iter().any(|seen| seen == key))
}

/// R3560005: whether an `exileBelow` (E7) summon may land on `slot` (its slashed half, no void, Dormant pile
/// or reserved zone).
pub fn exiling_summon_lands(state: &GameState, source: &CardInstance, slot: crate::zones::ZoneSlot) -> bool {
    crate::geometry::lane_in_half(state, slot.lane, crate::geometry::half_of_card(state, source))
        && !crate::geometry::is_void(state, slot)
        && !crate::zones::zone_contents(state, slot)
            .iter()
            .any(crate::slumber::is_slumbering)
        && !crate::zones::is_reserved(state, slot)
}

/// R4238000: the card a `recruit` of `args` would take now, by the verb's own scan ((X)-cost ones last,
/// R690).
pub fn recruit_takes(ctx: &EffectContext<'_>, args: &crate::effects::RecruitArgs) -> Option<CardInstance> {
    crate::effects::summon::recruit_target(ctx, args)
}

/// R3560006: whether a card of `def_id` stands on either field; no `unit_view`, so `conditional_keywords` may
/// call it.
pub fn def_on_field(state: &GameState, def_id: &str) -> bool {
    crate::wire::PLAYER_IDS.iter().any(|player| {
        crate::zones::active_units_of(state, *player)
            .iter()
            .any(|card| crate::catalog::is_card(&card.def_id, def_id))
    })
}

/// R3550000: the enemy Unit this event brings onto the field: a summon, or a play once resolved (§10.5 step
/// 4), as R1875003's.
pub fn enemy_unit_arrival(state: &GameState, controller: PlayerId, event: &GameEvent) -> Option<String> {
    match event {
        GameEvent::Summoned {
            player,
            row,
            exits_from,
            instance_id,
            ..
        } => {
            if *player == controller || exits_from.is_some() {
                return None;
            }
            // R1081000: a Unit summoned standing in a backrow zone is a summoned Unit too.
            let unit = find_instance(state, instance_id)?;
            (*row == Row::Units || stands_in_backrow(state, unit)).then(|| instance_id.clone())
        }
        GameEvent::CardResolved {
            permanent,
            instance_id,
            ..
        } => {
            // R783005: the play as it counts, so a Unit set face-down by its Cloaked is no arriving Unit.
            if !*permanent || played_type_of(state, event) != Some(CardType::Unit) {
                return None;
            }
            let unit = find_instance(state, instance_id)?;
            (unit.zone.z() == ZoneName::Field && unit.controller != controller).then(|| instance_id.clone())
        }
        _ => None,
    }
}

/// R781004, R4991000: whether `event` brings the running card onto the field: a `summoned`, or a field
/// Transform's `transformed` making it (R4816000).
pub fn self_arrived_on_field(ctx: &EffectContext<'_>, event: &GameEvent) -> bool {
    let Some(me) = ctx.live_self() else {
        return false;
    };
    match event {
        GameEvent::Summoned { instance_id, .. } => *instance_id == me.id,
        GameEvent::Transformed {
            instance_id,
            new_instance_id,
            ..
        } => {
            *new_instance_id == me.id
                && instance_id != new_instance_id
                && crate::zones::acts_on_field(ctx.state, me)
        }
        _ => false,
    }
}

/// R3550009: every enemy permanent once: acting units, backrow, cards lying on unit zones (R4665000); no
/// Dormant one (R4322000).
pub fn enemy_permanents(state: &GameState, player: PlayerId) -> Vec<CardInstance> {
    let enemy = opponent_of(player);
    let backrow: Vec<CardInstance> = crate::zones::slots_of(enemy, Row::Backrow)
        .iter()
        .flat_map(|slot| card_at(state, slot).cloned())
        .filter(|card| !crate::slumber::is_slumbering(card))
        .collect();
    let mut permanents: Vec<CardInstance> = active_units_of(state, enemy).into_iter().cloned().collect();
    // R1081000: a Unit standing in the backrow is already among the units.
    let backrow: Vec<CardInstance> = backrow
        .into_iter()
        .filter(|card| !permanents.iter().any(|unit| unit.id == card.id))
        .collect();
    permanents.extend(backrow);
    // R4665000: then cards lying on their unit zones, after the backrow.
    permanents.extend(
        crate::zones::lying_on_unit_zones_of(state, enemy)
            .into_iter()
            .filter(|card| !crate::slumber::is_slumbering(card))
            .cloned(),
    );
    permanents
}

/// R3550008: how the opponent's announced play meets the secret pick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SecretPickHit {
    Chosen,
    OtherSeen,
}

/// R3550008: the opponent's announced play against the card's secret pick, if seen.
pub fn secret_pick_hit(card: &CardInstance, event: &GameEvent) -> Option<SecretPickHit> {
    let GameEvent::CardAnnounced {
        player, instance_id, ..
    } = event
    else {
        return None;
    };
    if *player == card.controller {
        return None;
    }
    let note = card.memory.get(crate::effects::secret_pick::SECRET_PICK_KEY)?;
    if note.get("chosen").and_then(Value::as_str) == Some(instance_id.as_str()) {
        return Some(SecretPickHit::Chosen);
    }
    let seen = note.get("seen").and_then(Value::as_array)?;
    seen.iter()
        .any(|id| id.as_str() == Some(instance_id.as_str()))
        .then_some(SecretPickHit::OtherSeen)
}

/// R3550002: whether the event is a `marked` adding Frozen on this Unit, a re-freeze included.
pub fn is_frozen_event(event: &GameEvent, instance_id: &str) -> bool {
    matches!(
        event,
        GameEvent::Marked {
            instance_id: id,
            mark,
            added: true,
            ..
        } if id.as_str() == instance_id && mark.as_str() == crate::config::FROZEN_MARK.mark
    )
}

// Readers for the Classic #1–#45 cards (card-specific)

/// §2.3's max mana, which the refresh fills current mana to (SPEC §8.6 row 36). Public (§10.8).
pub fn max_mana_of(state: &GameState, player: PlayerId) -> i32 {
    state.players[player].mana.max
}

/// R1064: every point of Armor on the field, Units' through the §10.4 layers, heroes' per §4.4 step 2 (R124).
/// Public (§10.8).
pub fn armor_on_field(state: &GameState) -> i32 {
    crate::wire::PLAYER_IDS
        .iter()
        .map(|&player| {
            crate::damage::hero_armor_of(state, player)
                + active_units_of(state, player)
                    .into_iter()
                    .map(|unit| crate::layers::unit_view(state, unit).armor)
                    .sum::<i32>()
        })
        .sum()
}

// The yellow glow's facts for the cards R195 left out (R662)

/// Every permanent acting for this player (R446, R1824000, §3.2), in `zones::acting_on`'s order.
fn permanents_held_by(state: &GameState, player: PlayerId) -> Vec<CardInstance> {
    crate::zones::acting_on(state, player, crate::zones::StandingAt::ItsLane)
        .into_iter()
        .cloned()
        .collect()
}

/// R662: whether a card played now from this player's hand would take a granted Combo branch. §10.5 step 5
/// resolves both after earlier plays, so one is in place and a card has been played.
pub fn granted_combo_live(state: &GameState, player: PlayerId) -> bool {
    if cards_played_this_turn(state, player) < 1 {
        return false;
    }
    let granted = permanents_held_by(state, player).iter().any(|held| {
        // R1487000: a face-down card's text sleeps until it is revealed or face-up.
        if crate::preview::lasting_text_off(state, held) {
            return false;
        }
        match crate::scripts::flags_of(state, held).quickstriker {
            Some(FlagOrCount::Flag(flag)) => flag,
            Some(FlagOrCount::Count(count)) => count > 0,
            None => false,
        }
    });
    if granted {
        return true;
    }
    state.players[player].mods.iter().any(|modifier| {
        crate::mana::modifier_is_live(state, modifier)
            && match &modifier.kind {
                ModifierKind::QuickstrikerDamage => true,
                ModifierKind::ComboDraw { amount } => *amount > 0,
                _ => false,
            }
    })
}

/// R662, R213: whether #64 would make this card Radiant if played now (§10.5 step 3, at today's cost, R56).
pub fn gifted_would_make_radiant(state: &GameState, player: PlayerId, card: &CardInstance) -> bool {
    if card.radiant {
        return false;
    }
    crate::play_choices::gifted_makes_radiant(state, player, crate::mana::play_cost(state, card))
}

/// R662, R44: the enemy units whose attack on this hero would be lethal now by #96's projection (R4032000),
/// declarable or not.
pub fn lethal_attackers_of(state: &GameState, player: PlayerId) -> Vec<CardInstance> {
    let target = DamageTarget::Hero { player };
    active_units_of(state, opponent_of(player))
        .into_iter()
        .filter(|&unit| crate::subsystems::lethal::is_lethal(state, unit, &target))
        .cloned()
        .collect()
}

/// R987: the player's Luck from "Luck X" auras on their side (§3.2, R386); 0 with none, as before (D14).
pub fn luck_of(state: &GameState, player: PlayerId) -> i32 {
    // R5865312: infinite luck.
    if has_infinite_luck(state, player) {
        return crate::config::INFINITE_LUCK_ROLLS;
    }
    let mut sum = 0;
    for card in crate::damage::acting_texts_with(state, player, crate::texts::Feature::luck) {
        for text in crate::scripts::texts_of(state, card) {
            let Some(printed) = text.flags.luck else {
                continue;
            };
            sum += crate::params::declared_or(state, card, "luck", printed);
        }
    }
    sum
}

/// R1180003: the factor of a heal of this player's side: `HEAL_MULTIPLIER` per text on their side (§3.2),
/// multiplied; 1 with none (D9).
pub fn heal_multiplier_of(state: &GameState, player: PlayerId) -> i32 {
    let mut multiple: i32 = 1;
    for card in crate::damage::acting_texts_with(state, player, crate::texts::Feature::doubles_healing) {
        for text in crate::scripts::texts_of(state, card) {
            if text.flags.doubles_healing == Some(true) {
                multiple = multiple.saturating_mul(crate::config::HEAL_MULTIPLIER);
            }
        }
    }
    multiple
}

/// R662: the permanents #85 could fuse onto: every one acting for this player but `except`, not Immutable
/// (R23).
pub fn fusable_permanents_of(state: &GameState, player: PlayerId, except: Option<&str>) -> Vec<CardInstance> {
    permanents_held_by(state, player)
        .into_iter()
        .filter(|held| Some(held.id.as_str()) != except && !crate::layers::is_immutable(state, held))
        .collect()
}

/// Whether a card acting for this player carries the picked static flag (face-down texts sleep, R33,
/// R1487000), for MD-D28, MD-D29, R1125, R1127.
pub fn acting_with_flag(
    state: &GameState,
    player: PlayerId,
    feature: Feature,
    pick: fn(&StaticFlags) -> Option<bool>,
) -> bool {
    crate::damage::acting_texts_with(state, player, feature)
        .iter()
        .any(|card| pick(&crate::scripts::flags_of(state, card)) == Some(true))
}

/// MD-D29, R1127: whether an acting card of the opponent hears emotes, so an `Emote` action is legal.
pub fn emotes_heard(state: &GameState, player: PlayerId) -> bool {
    acting_with_flag(state, opponent_of(player), Feature::hears_emotes, |flags| {
        flags.hears_emotes
    })
}

/// MD-D19, R1122: the Units beside the attacker a redirect may re-aim it at: §4.2 step 2 applies, not step 3.
pub fn redirect_neighbours(state: &GameState, attacker: &CardInstance) -> Vec<CardInstance> {
    // R3546001: beside a GIGA in either of its lanes, in both; a GIGA beside the attacker is met once.
    let mut met: Vec<String> = vec![attacker.id.clone()];
    let mut out: Vec<CardInstance> = Vec::new();
    for slot in crate::giga::adjacent_slots(state, attacker) {
        let Some(unit) = crate::giga::occupant_at(state, slot).cloned() else {
            continue;
        };
        if met.contains(&unit.id) {
            continue;
        }
        met.push(unit.id.clone());
        // R1081000: beside a Unit standing in the backrow, only a Unit standing there is adjacent.
        if crate::zones::is_adjacent_card(state, attacker, &unit)
            && crate::zones::acts_on_field(state, &unit)
            && !crate::zones::is_carried(state, &unit)
            && crate::restrictions::attack_restriction(
                state,
                attacker,
                &DamageTarget::Unit {
                    instance: unit.clone(),
                },
            )
            .is_ok()
        {
            out.push(unit);
        }
    }
    out
}

/// §3.1, R2198003: the permanents beside `card` on the field in its row and side (R4665000, R3546001), for the
/// effects and the AI (R6714002).
pub fn permanents_beside(state: &GameState, card: &CardInstance) -> Vec<CardInstance> {
    cards_beside(state, card, true)
}

/// `permanents_beside`, or with `permanents` false the Units beside `card` (R1081000).
pub(crate) fn cards_beside(state: &GameState, card: &CardInstance, permanents: bool) -> Vec<CardInstance> {
    if card.zone.z() != ZoneName::Field {
        return Vec::new();
    }
    let mut out: Vec<CardInstance> = Vec::new();
    let mut met: Vec<String> = vec![card.id.clone()];
    for neighbour in crate::giga::adjacent_slots(state, card) {
        let Some(found) = crate::giga::occupant_at(state, neighbour) else {
            continue;
        };
        if met.contains(&found.id) {
            continue;
        }
        met.push(found.id.clone());
        let adjacent = if permanents {
            crate::zones::is_adjacent_permanent(state, card, found)
        } else {
            crate::zones::is_adjacent_card(state, card, found)
        };
        if adjacent {
            out.push(found.clone());
        }
    }
    out
}

/// §4.4 step 10, §3.1: the units an attack on `defender` strikes: it, then with Cleave each adjacent unit on
/// its side, none dormant (R13) or Dormant (§3.2, R1839000, R4290000). R3546001: a GIGA is met once;
/// R1081000: a backrow Unit's neighbour stands there. One walk for the forecast (R4290000) and AI (R4257000).
pub fn cleave_struck(
    state: &GameState,
    attacker: &CardInstance,
    defender: &CardInstance,
) -> Vec<CardInstance> {
    cleave_struck_in(state, &unit_view(state, attacker).keywords, defender)
}

/// `cleave_struck` over the attacker's layered keywords, already read.
pub fn cleave_struck_in(
    state: &GameState,
    keywords: &[Keyword],
    defender: &CardInstance,
) -> Vec<CardInstance> {
    if !has_keyword(keywords, KeywordKind::Cleave) {
        return vec![defender.clone()];
    }
    // R3546001: beside a GIGA in either of its lanes, in both; a GIGA beside the target is met once.
    let mut struck = vec![defender.clone()];
    for slot in crate::giga::adjacent_slots(state, defender) {
        if let Some(card) = crate::giga::occupant_at(state, slot)
            && !struck.iter().any(|met| met.id == card.id)
            && crate::zones::is_adjacent_card(state, defender, card)
            && crate::zones::acts_on_field(state, card)
        {
            struck.push(card.clone());
        }
    }
    struck
}

/// R901: the highest R396 `cost_now` among this player's acting permanents (R13, R1824000, R351), or `None`.
pub fn highest_permanent_cost(state: &GameState, player: PlayerId) -> Option<i32> {
    permanents_held_by(state, player)
        .iter()
        .map(|held| crate::mana::cost_now(state, held))
        .max()
}

/// R1181: §10.4 layer 1, the face's `statsOverride` (R349) or X or printed stats; `face_of` less tuning
/// (layer 4).
pub fn base_stats_of(state: &GameState, card: &CardInstance) -> AttackHealth {
    let face = face_of(state, card);
    let tuning = card.tuning.as_ref();
    AttackHealth {
        attack: face.attack - tuning.and_then(|tuning| tuning.attack).unwrap_or(0),
        health: face.health - tuning.and_then(|tuning| tuning.health).unwrap_or(0),
    }
}

/// R1220: whether this card carries Untributable, through the layers as the sacrifice sites read it.
pub fn is_untributable(state: &GameState, card: &CardInstance) -> bool {
    is_untributable_in(&AuraTable::lazy(state), card)
}

/// `is_untributable` read through a sweep's `AuraTable` (#892).
pub fn is_untributable_in(auras: &AuraTable<'_>, card: &CardInstance) -> bool {
    auras.unit_has(card, KeywordKind::Untributable)
}

/// R1225: whether this player borrowed mana this turn (a spend went past their current mana).
pub fn credit_used_this_turn(state: &GameState, player: PlayerId) -> bool {
    state.players[player].turn_log.mana_borrowed.unwrap_or(0) > 0
}

/// R831008: whether both players' unit and backrow zones of this lane are empty; a face-down card fills one.
pub fn lane_is_empty(state: &GameState, lane: i32) -> bool {
    // R3546001: a lane a GIGA covers is no empty lane (`zones::is_empty` reads the cover).
    [PlayerId::P1, PlayerId::P2].into_iter().all(|player| {
        BOTH_ROWS
            .into_iter()
            .all(|row| crate::zones::is_empty(state, crate::zones::ZoneSlot { player, row, lane }))
    })
}

/// R1850004: the Spell `event` announces when all its targets are its player's own side, else `None`.
pub fn beneficial_on_own_side(state: &GameState, event: &GameEvent) -> Option<String> {
    let GameEvent::CardAnnounced {
        player,
        instance_id,
        card_type,
        targets,
        face_down,
        ..
    } = event
    else {
        return None;
    };
    if *card_type != CardType::Spell || *face_down == Some(true) || targets.is_empty() {
        return None;
    }
    let own_hero = format!("hero-{player}");
    let own_side = |id: &String| {
        *id == own_hero
            || find_instance(state, id)
                .is_some_and(|card| matches!(card.zone, Zone::Field { .. }) && card.controller == *player)
    };
    if targets.iter().all(own_side) {
        Some(instance_id.clone())
    } else {
        None
    }
}

// The combat forecast: what each attack a seat may declare would do (SPEC §9.10, R3100000)

/// One attack a seat may declare, as the board shows it (R3100000): `dealt` after §4.4's stops, `taken` the
/// strike back (§4.3), `kills`, `survives`, `pops` a Divine Shield. A unit's size is Attack plus Health.
/// R4290000: `splash` per Cleave (§4.4 step 10), `overflow` Trample (step 9).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct AttackForecast {
    /// The `attack` action's own ids, so a caller finds the entry of an action it holds.
    pub attacker_id: String,
    pub target_id: String,
    pub dealt: i32,
    pub taken: i32,
    pub kills: bool,
    pub survives: bool,
    pub pops: bool,
    pub attacker_size: i32,
    pub target_size: i32,
    /// R4290000: the Cleave hit on each unit beside the target, in the combat's order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub splash: Vec<SplashHit>,
    /// R4290000: the attack's Trample excess on the target's hero, every hit's added up.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub overflow: Option<TrampleOverflow>,
}

/// R4290000: one Cleave hit beside an attack's target (§4.4 step 10).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct SplashHit {
    pub instance_id: String,
    pub dealt: i32,
    pub kills: bool,
    pub pops: bool,
}

/// R4290000: what an attack on a unit tramples on to its hero (§4.4 step 9), through Armor and caps (R176).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct TrampleOverflow {
    pub hero_id: String,
    pub dealt: i32,
    pub kills: bool,
}

/// The forecast of one seat's turn so far: every attack, and whether those on the enemy hero finish it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct CombatForecast {
    /// One entry per `attack` in `legal_actions(state, seat)`, in its order.
    pub attacks: Vec<AttackForecast>,
    /// Whether the units that may attack the enemy hero deal it its whole life; unseen answers do not count.
    pub lethal: bool,
}

/// R4379000: the units each pass of §4.5's check after one attack takes off, in R68's order, exiles first
/// (MD-D31); Reborn ones too (R83).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AttackDeaths {
    pub passes: Vec<Vec<String>>,
}

impl AttackDeaths {
    /// Every unit a pass takes off, in the passes' order.
    pub fn gone(&self) -> impl Iterator<Item = &String> {
        self.passes.iter().flatten()
    }

    /// Whether a pass takes off the unit `id`.
    pub fn goes(&self, id: &str) -> bool {
        self.gone().any(|gone| gone == id)
    }
}

/// R4379000: a unit an attack's hits reach, and whether they destroy or exile it (R1124).
struct Reached {
    id: String,
    dealt: i32,
    destroyed: bool,
    exiled: bool,
}

/// R3100000: the forecast of every attack `seat` may declare now. It reads only what the board shows and
/// changes nothing; each damage is the pipeline's own (§4.4 steps 1 to 4, `damage::project_hit`, R4032000),
/// so it cannot disagree with the hit. `lethal` spends each enemy pool once. R4379000: kills count every pass
/// of the state check; damage reads the board as it stands, since hits land before any check (R59), never a
/// dormant card (R13).
pub fn combat_forecast(state: &GameState, seat: PlayerId) -> CombatForecast {
    // R5238001: the seat sees what it is shown, so a secret grant's target and decoys read alike (recurses
    // once).
    if crate::effects::secret_grant::any_secret_grant(state) {
        let mut believed = state.clone();
        crate::effects::secret_grant::believe_secret_grants(&mut believed, seat);
        return combat_forecast(&believed, seat);
    }
    let enemy = opponent_of(seat);
    let mut attacks = Vec::new();
    let mut hitters: IndexSet<String> = IndexSet::new();
    let mut hero_damage = 0;
    let mut pools = ProjectedPools::default();
    for action in crate::reduce::legal_actions(state, seat) {
        let ActionBody::Attack {
            attacker_id,
            target_id,
        } = action
        else {
            continue;
        };
        let (Some(attacker), Some(target)) = (
            find_instance(state, &attacker_id),
            attack_target_of(state, &target_id),
        ) else {
            continue;
        };
        let (forecast, _) = forecast_attack(state, attacker, &target);
        let on_enemy_hero = matches!(target, DamageTarget::Hero { player } if player == enemy);
        if on_enemy_hero && hitters.insert(attacker_id.clone()) {
            hero_damage += projected_damage_with(state, attacker, &target, &mut pools);
        }
        attacks.push(AttackForecast {
            attacker_id,
            target_id,
            ..forecast
        });
    }
    let lethal = !hitters.is_empty() && can_lose(state, enemy) && hero_damage >= effective_life(state, enemy);
    CombatForecast { attacks, lethal }
}

/// R4379000: the state check's passes after an attack (§4.5), as the forecast counts them; no dormant card
/// (R13), hook or trap.
pub fn attack_deaths(state: &GameState, attacker: &CardInstance, target: &AttackTarget) -> AttackDeaths {
    forecast_attack(state, attacker, target).1
}

/// One attack's forecast and its state check (R4379000); an exiling blow removes as Poisonous does (R1124,
/// R4111000).
fn forecast_attack(
    state: &GameState,
    attacker: &CardInstance,
    target: &AttackTarget,
) -> (AttackForecast, AttackDeaths) {
    // R5865217: as the declaration leaves it.
    if let Some(ridden) = crate::items::as_ridden(state, attacker)
        && let Some(live) = find_instance(&ridden, &attacker.id).cloned()
    {
        return forecast_attack(&ridden, &live, target);
    }
    let rider_damage = attacker
        .attack_rider
        .as_ref()
        .and_then(|rider| rider.damage)
        .unwrap_or(0);
    let mut mine = unit_view(state, attacker);
    let attacker_size = mine.attack + mine.health;
    mine.attack += crate::items::next_ramp_bonus(state, attacker);
    let DamageTarget::Unit { instance: defender } = target else {
        // A hero never strikes back: R44's projection of the blow is the whole of it.
        let kills = is_lethal(state, attacker, target);
        let mut deaths = settle_deaths(state, &hero_sweep(state, attacker, target));
        // §4.5 step 2: a blow that ends the game ends it after the check's first pass.
        if kills {
            deaths.passes.truncate(1);
        }
        let forecast = AttackForecast {
            attacker_id: String::new(),
            target_id: String::new(),
            dealt: projected_damage(state, attacker, target),
            taken: 0,
            kills,
            survives: !deaths.goes(&attacker.id),
            pops: false,
            attacker_size,
            target_size: 0,
            splash: Vec::new(),
            overflow: None,
        };
        return (forecast, deaths);
    };
    let theirs = unit_view(state, defender);
    // R7771002: VG #209's fight by rank comes first; a loser that falls to it ends the attack.
    if let crate::ranks::FightCall::Loser(loser) = crate::ranks::fight_call(state, attacker, defender) {
        let view = if loser == attacker.id { &mine } else { &theirs };
        if !has_keyword(&view.keywords, KeywordKind::Indestructible) {
            let deaths = settle_deaths(
                state,
                &[Reached {
                    id: loser,
                    dealt: 0,
                    destroyed: true,
                    exiled: false,
                }],
            );
            let forecast = AttackForecast {
                attacker_id: String::new(),
                target_id: String::new(),
                dealt: 0,
                taken: 0,
                kills: deaths.goes(&defender.id),
                survives: !deaths.goes(&attacker.id),
                pops: false,
                attacker_size,
                target_size: theirs.attack + theirs.health,
                splash: Vec::new(),
                overflow: None,
            };
            return (forecast, deaths);
        }
    }
    let bonus = crate::combat::attack_mod_for(state, attacker, defender);
    let hit = (mine.attack + bonus.attack) * crate::combat::lane_multiplier_for(state, attacker, defender);
    let hit = hit + crate::damage::strike_raise(state, attacker, hit) + rider_damage;
    // R4156000: a strike back takes lane strike's multiplier alone, never a sweep's weight.
    let back_multiplier = crate::combat::strike_back_multiplier_for(state, defender, attacker);
    let back = theirs.attack * back_multiplier;
    let back = back + crate::damage::strike_raise(state, defender, back);
    let strikes_back = crate::combat::takes_strike_back(state, attacker, defender);
    // §4.3 step 1: a First Strike defender that destroys or exiles first takes no blow (R1124, R4111000,
    // R4823000).
    let falls = strikes_back && falls_to_first_strike(state, attacker, defender, back_multiplier);
    let mut dealt = if falls {
        0
    } else {
        strike_on_unit(state, attacker, defender, hit)
    };
    // §4.4 step 5: a Trample hit deals no more than its target's health; the rest goes on to the hero.
    if has_keyword(&mine.keywords, KeywordKind::Trample) {
        dealt = dealt.min(theirs.health.max(0));
    }
    let poisons = bonus.poisonous || has_keyword(&mine.keywords, KeywordKind::Poisonous);
    // R5236010: a Fragile defender falls to any hit that lowers its Health, as to a Poisonous one.
    let kills = dealt > 0
        && (poisons
            || has_keyword(&theirs.keywords, KeywordKind::Fragile)
            || exiles_on_damage(state, attacker)
            || dealt >= theirs.health);
    // One First Strike attacker that destroys its target is not struck back (§4.3 step 1).
    let strikes_first = has_keyword(&mine.keywords, KeywordKind::FirstStrike)
        && !has_keyword(&theirs.keywords, KeywordKind::FirstStrike);
    let taken = if !strikes_back || (strikes_first && kills) {
        0
    } else {
        hit_on_unit(state, defender, attacker, back)
    };
    // R10343021: a Two-Man rear's front takes the strike back.
    let front = crate::zones::front_of(state, attacker);
    let facing = front.map(|front| unit_view(state, front));
    let facing = facing.as_ref().unwrap_or(&mine);
    let holds = taken <= 0
        || (taken < facing.health
            && !has_keyword(&theirs.keywords, KeywordKind::Poisonous)
            && !has_keyword(&facing.keywords, KeywordKind::Fragile)
            && !exiles_on_damage(state, defender));
    let survives = front.is_some() || holds;
    let (mut splash, besides, overflow) = if falls {
        // R176: an attacker that falls first strikes nothing, so its Cleave never runs.
        (Vec::new(), Vec::new(), None)
    } else {
        let attack = mine.attack + bonus.attack;
        // R7619006: its Cleave and sweep hits are raised as its strike is (R5865945), as the lethal sum reads.
        let attack = attack + crate::damage::strike_raise(state, attacker, attack);
        let (splash, besides) = splash_of(state, attacker, defender, attack, poisons);
        (splash, besides, overflow_of(state, attacker, target))
    };
    // R4379000: the check after every hit has landed (R59); the standing board decided the strike back (§4.3
    // step 1).
    let mut reached = vec![
        Reached {
            id: defender.id.clone(),
            dealt,
            destroyed: kills,
            exiled: dealt > 0 && exiles_on_damage(state, attacker),
        },
        Reached {
            id: front.unwrap_or(attacker).id.clone(),
            dealt: taken,
            destroyed: !holds,
            exiled: taken > 0 && exiles_on_damage(state, defender),
        },
    ];
    reached.extend(besides);
    let mut deaths = settle_deaths(state, &reached);
    // §4.5 step 2: a Trample excess that ends the game ends it after the check's first pass.
    if overflow.as_ref().is_some_and(|overflow| overflow.kills) {
        deaths.passes.truncate(1);
    }
    for hit in &mut splash {
        hit.kills |= deaths.goes(&hit.instance_id);
    }
    let forecast = AttackForecast {
        attacker_id: String::new(),
        target_id: String::new(),
        dealt,
        taken,
        kills: kills || deaths.goes(&defender.id),
        survives: survives && !deaths.goes(&attacker.id),
        pops: !falls && hit > 0 && is_shielded(state, attacker, defender),
        attacker_size,
        target_size: theirs.attack + theirs.health,
        splash,
        overflow,
    };
    (forecast, deaths)
}

/// R4290000, §4.4 step 10: the Cleave hit of `attack` beside `defender`, after the blow spent its pool
/// (R4032000). It lands through a stopped blow (R63) and from a Ranged attacker (R783001), once on a GIGA
/// (R3546001); `kills` counts a later sweep hit (R4290001). R4379000: every other unit reached.
fn splash_of(
    state: &GameState,
    attacker: &CardInstance,
    defender: &CardInstance,
    attack: i32,
    poisons: bool,
) -> (Vec<SplashHit>, Vec<Reached>) {
    let pools = &mut ProjectedPools::default();
    let struck = crate::subsystems::lethal::struck_units(state, attacker, defender, attack, pools);
    let on_hero = DamageTarget::Hero {
        player: defender.controller,
    };
    let swept = swept_units(state, attacker, Some(defender), attack, &struck, &on_hero, pools);
    let exiles = exiles_on_damage(state, attacker);
    let mut reached: Vec<Reached> = Vec::new();
    let splash = struck
        .iter()
        .filter(|hit| hit.unit.id != defender.id)
        .map(|hit| {
            let view = unit_view(state, &hit.unit);
            let health = view.health;
            // R5236010: a Fragile unit falls to any hit that lowers its Health, as to a Poisonous one.
            let fragile = has_keyword(&view.keywords, KeywordKind::Fragile);
            let destroys = |dealt: i32| dealt > 0 && (poisons || exiles || fragile);
            // R4290001: a sweeping Cleaver's sweep hits the unit again after its Cleave hit (R3554008).
            let after = swept
                .iter()
                .find(|swept| swept.unit.id == hit.unit.id)
                .map_or(0, |swept| swept.dealt);
            let kills = destroys(hit.dealt)
                || destroys(after)
                || (hit.dealt + after > 0 && hit.dealt + after >= health);
            reached.push(Reached {
                id: hit.unit.id.clone(),
                dealt: hit.dealt + after,
                destroyed: kills,
                exiled: hit.dealt + after > 0 && exiles,
            });
            SplashHit {
                kills,
                pops: attack > 0 && is_shielded(state, attacker, &hit.unit),
                instance_id: hit.unit.id.clone(),
                dealt: hit.dealt,
            }
        })
        .collect();
    reached.extend(
        swept
            .iter()
            .filter(|hit| !struck.iter().any(|met| met.unit.id == hit.unit.id))
            .map(|hit| swept_reach(state, attacker, hit, poisons)),
    );
    (splash, reached)
}

/// R4379000, R3554008: a sweep's hit on a unit nothing else struck, read as a Cleave hit (R1124, R5236010).
fn swept_reach(state: &GameState, attacker: &CardInstance, hit: &StruckUnit, poisons: bool) -> Reached {
    let dealt = hit.dealt;
    let exiled = dealt > 0 && exiles_on_damage(state, attacker);
    let view = unit_view(state, &hit.unit);
    let fragile = has_keyword(&view.keywords, KeywordKind::Fragile);
    Reached {
        id: hit.unit.id.clone(),
        dealt,
        destroyed: dealt > 0 && (poisons || exiled || fragile || dealt >= view.health),
        exiled,
    }
}

/// R4379000, R3554008: the units a sweeper's attack on a hero sweeps, after its blow's pool spend (R4032000).
fn hero_sweep(state: &GameState, attacker: &CardInstance, target: &AttackTarget) -> Vec<Reached> {
    if crate::scripts::flags_of(state, attacker).sweep_lane.is_none() {
        return Vec::new();
    }
    let attack = unit_view(state, attacker).attack + crate::items::next_ramp_bonus(state, attacker);
    let pools = &mut ProjectedPools::default();
    crate::damage::project_hit(state, Some(attacker), target, attack, pools);
    let poisons = unit_has(state, attacker, KeywordKind::Poisonous);
    swept_units(state, attacker, None, attack, &[], target, pools)
        .iter()
        .map(|hit| swept_reach(state, attacker, hit, poisons))
        .collect()
}

/// The units on the field in R68's order, the active side first, as §4.5 step 1 walks them.
fn units_in_check_order(state: &GameState) -> Vec<CardInstance> {
    active_first(state)
        .into_iter()
        .flat_map(|player| crate::state_check::units_of(state, player))
        .cloned()
        .collect()
}

/// R4379000: whether a unit leaving can change §4.5 step 1's reading of another: an aura (§10.4 layer 5) or a
/// board-set stat (layer 2, R39).
fn layers_read_the_board(state: &GameState) -> bool {
    crate::layers::aura_sources_with(state, crate::texts::Feature::aura)
        .into_iter()
        .any(|source| !source.vanilla && crate::scripts::script_of(state, source).aura.is_some())
        || PLAYER_IDS.into_iter().any(|player| {
            crate::state_check::units_of(state, player)
                .iter()
                .any(|unit| !unit.vanilla && crate::scripts::script_of(state, *unit).set_stat.is_some())
        })
}

/// R4379000: `unit` off the scratch board with its pile: what it uncovers is not foretold (R13, R4221002).
fn take_off(after: &mut GameState, unit: &CardInstance) {
    if let Some(slot) = slot_of(after, unit)
        && card_at(after, slot).is_some_and(|top| top.id == unit.id)
    {
        let buried = crate::zones::beneath_at(after, slot).to_vec();
        for card in &buried {
            crate::zones::remove_from_field(after, card, Default::default());
        }
    }
    crate::zones::remove_from_field(after, unit, Default::default());
}

/// R4379000, §4.5 steps 1 and 4: one pass's dying units off together (R463), Reborn back at 1 (R83). Its
/// other resets (R78) change nothing a later pass reads.
fn settle_pass(after: &mut GameState, dying: &[CardInstance]) {
    let reborn: Vec<bool> = {
        let auras = AuraTable::lazy(&*after);
        dying
            .iter()
            .map(|unit| auras.unit_has(unit, KeywordKind::Reborn))
            .collect()
    };
    let mut back: Vec<String> = Vec::new();
    for (unit, reborn) in dying.iter().zip(reborn) {
        if !reborn {
            take_off(after, unit);
            continue;
        }
        if let Some(body) = find_instance_mut(after, &unit.id) {
            body.granted_keywords
                .retain(|keyword| keyword.kind() != KeywordKind::Reborn);
            body.reborn_spent = Some(true);
            body.vanilla = false;
            body.marked_destroyed = None;
            body.damage = 0;
            // R78, R7770007: a returned body is linked to nothing.
            body.memory.shift_remove(crate::effects::lanes::LINKED_PAIR_KEY);
            back.push(unit.id.clone());
        }
    }
    // R7770007: a death destroys its linked partner, at the next pass.
    for unit in dying {
        crate::effects::lanes::destroy_linked_partner(after, unit);
    }
    for id in &back {
        let Some(body) = find_instance(after, id).cloned() else {
            continue;
        };
        let max_health = unit_view(after, &body).max_health;
        if let Some(card) = find_instance_mut(after, id) {
            card.damage = (max_health - 1).max(0);
        }
    }
}

/// R4379000: §4.5's check after an attack, settled on a scratch board until nothing changes: exiles (MD-D31),
/// then units at 0 or marked destroyed, so a unit an aura held up, or a dead one's linked partner (R7770007),
/// falls a pass later. No clone when nothing dies, or no layer reads the board and no dead unit is linked. Not
/// modelled: hooks, traps, replacements, R403, R446.
fn settle_deaths(state: &GameState, reached: &[Reached]) -> AttackDeaths {
    if !reached.iter().any(|hit| hit.destroyed) {
        return AttackDeaths::default();
    }
    // R7770007: a linked partner falls at the next pass.
    let linked = reached
        .iter()
        .filter(|hit| hit.destroyed && !hit.exiled)
        .filter_map(|hit| find_instance(state, &hit.id))
        .any(|unit| crate::effects::lanes::linked_partner(state, unit).is_some());
    if !linked && !layers_read_the_board(state) {
        let walk = units_in_check_order(state);
        let marked = |exiled: bool| {
            walk.iter()
                .filter(move |unit| {
                    reached
                        .iter()
                        .any(|hit| hit.id == unit.id && hit.destroyed && hit.exiled == exiled)
                })
                .map(|unit| unit.id.clone())
        };
        let pass: IndexSet<String> = marked(true).chain(marked(false)).collect();
        return AttackDeaths {
            passes: vec![pass.into_iter().collect()],
        };
    }
    let mut after = state.clone();
    for hit in reached {
        let Some(unit) = find_instance_mut(&mut after, &hit.id) else {
            continue;
        };
        if hit.dealt > 0 {
            unit.damage += hit.dealt;
        }
        if hit.exiled {
            unit.marked_exiled = Some(true);
        } else if hit.destroyed {
            unit.marked_destroyed = Some(true);
        }
    }
    let mut deaths = AttackDeaths::default();
    for _ in 0..STATE_CHECK_PASS_CAP {
        let exiles: Vec<CardInstance> = units_in_check_order(&after)
            .into_iter()
            .filter(|unit| unit.marked_exiled == Some(true))
            .collect();
        for unit in &exiles {
            take_off(&mut after, unit);
        }
        let dying: Vec<CardInstance> = {
            let auras = AuraTable::lazy(&after);
            let mut met: IndexSet<String> = IndexSet::new();
            units_in_check_order(&after)
                .into_iter()
                .filter(|unit| crate::state_check::is_dying(&auras, unit) && met.insert(unit.id.clone()))
                .collect()
        };
        if exiles.is_empty() && dying.is_empty() {
            break;
        }
        settle_pass(&mut after, &dying);
        deaths
            .passes
            .push(exiles.iter().chain(&dying).map(|unit| unit.id.clone()).collect());
    }
    deaths
}

/// R4290000, §4.4 step 9: an attack's Trample on to its hero by R44's projection (R176), net of Lifesteal;
/// none from a strike back (R1750000).
fn overflow_of(state: &GameState, attacker: &CardInstance, target: &AttackTarget) -> Option<TrampleOverflow> {
    let dealt = projected_damage(state, attacker, target);
    (dealt > 0).then(|| TrampleOverflow {
        hero_id: crate::reduce::attack_target_id(&DamageTarget::Hero {
            player: crate::subsystems::lethal::defending_hero(target),
        }),
        dealt,
        kills: is_lethal(state, attacker, target),
    })
}

/// R1124, R4111000: whether `source`'s damage exiles the Unit it lands on, counted as Poisonous by the
/// forecast and R44's First Strike projection (R4823000).
pub(crate) fn exiles_on_damage(state: &GameState, source: &CardInstance) -> bool {
    crate::scripts::flags_of(state, source).exiles_on_damage == Some(true)
}

/// Whether a hit on `unit` pops its Divine Shield (§6.1): one immune to damage keeps it (R4591004), and so
/// does one immune to a tag `source` carries, whose hit is no damage instance (R5237010, R5344003).
fn is_shielded(state: &GameState, source: &CardInstance, unit: &CardInstance) -> bool {
    unit_has(state, unit, KeywordKind::DivineShield)
        && unit.divine_shield_spent != Some(true)
        && !crate::effects::firewall::units_immune_now(state, unit)
        && !crate::restrictions::tag_cannot_reach(state, Some(source), unit)
}

/// §4.4 steps 1 to 4 on a unit, as `damage::project_hit` reads them (R4032000): a Divine Shield negates,
/// Armor takes its part unless pierced (R346), then the unit's cap (R2179005), a conversion deals nothing
/// (R3540003), the side's pool soaks (R3550004), and Indestructible takes nothing.
/// R7772002.
fn strike_on_unit(state: &GameState, attacker: &CardInstance, unit: &CardInstance, amount: i32) -> i32 {
    let target = DamageTarget::Unit {
        instance: unit.clone(),
    };
    crate::damage::project_strike(state, attacker, &target, amount, &mut ProjectedPools::default())
}

fn hit_on_unit(state: &GameState, source: &CardInstance, unit: &CardInstance, amount: i32) -> i32 {
    let target = DamageTarget::Unit {
        instance: unit.clone(),
    };
    crate::damage::project_hit(
        state,
        Some(source),
        &target,
        amount,
        &mut ProjectedPools::default(),
    )
}
