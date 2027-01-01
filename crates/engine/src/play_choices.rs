//! A play's choices (Zone, X, embiggen, Tribute, targets, modes), built and checked here alone so `reduce`
//! and `legal_actions` agree (SPEC §10.5 step 1, §10.6, R81, R90).
//!
//! R90: declarations read the flat `targets` list in order; one may not name a card twice, two may. An
//! unsatisfiable one fizzles, or if `required` bars the play (R703), like a failed play gate (R1851000).
//! §9.1: a `hand` pick is the chooser's; R13: a unit pick a pile's top. §6.2, R64: a Stack card enters any
//! unlocked, unreserved unit zone.
//!
//! State comes first (SURFACE §6.6); refusal text: SURFACE §4.4.9.

use std::cell::OnceCell;

use indexmap::{IndexMap, IndexSet};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::config::{LEAST_X_CAN_BE_ZERO, MAX_CHOICE_COMBINATIONS, MIN_CHOSEN_X, X_CEILING};
use crate::giga::Size;
use crate::graveyard_play::PlayPayment;
use crate::rng::Rng;
use crate::script::TargetCheckArgs;
use crate::state::{CardInstance, EngineError, GameState, ModifierKind};
use crate::wire::{
    ActionBody, CardCost, CardType, FilterOf, FilterSide, KeywordKind, ModeDecl, Phase, PlaceAt, PlagueSpend,
    PlayerId, PromptKind, RevealAt, Row, Selection, Tag, TargetDecl, TargetFilter, Zone, ZoneChoice,
    opponent_of,
};
use crate::zones::BOTH_ROWS;
use crate::zones::ZoneSlot;

// §7's Sheep Tribute values (rule 9).
pub use crate::config::{RADIANT_SHEEP_TRIBUTE_VALUE, SHEEP_TRIBUTE_VALUE};

/// `ActionBody::Play` less `playerId` and `nonce`; serializes as it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash, Default)]
#[serde(into = "ActionBody", try_from = "ActionBody")]
pub struct PlayAction {
    pub instance_id: String,
    pub zone: Option<ZoneChoice>,
    pub x: Option<i32>,
    pub embiggen: Option<bool>,
    /// R1086 (ME-EQUIP): onto the zone's host Unit.
    pub equip: Option<bool>,
    /// Units tributed (§6.3).
    pub tributes: Option<Vec<String>>,
    pub targets: Option<Vec<Selection>>,
    pub modes: Option<Vec<String>>,
    /// B5 E11, E19: Plague Counters paying a graveyard play.
    pub plague: Option<PlagueSpend>,
    /// R783004: set face-down by Cloaked.
    pub face_down: Option<RevealAt>,
}

impl PlayAction {
    /// The `play` action body.
    pub fn into_body(self) -> ActionBody {
        self.into()
    }

    /// The play a body is, or `None`.
    pub fn from_body(body: &ActionBody) -> Option<PlayAction> {
        PlayAction::try_from(body.clone()).ok()
    }
}

impl From<PlayAction> for ActionBody {
    fn from(action: PlayAction) -> ActionBody {
        ActionBody::Play {
            instance_id: action.instance_id,
            zone: action.zone,
            x: action.x,
            embiggen: action.embiggen,
            equip: action.equip,
            tributes: action.tributes,
            targets: action.targets,
            modes: action.modes,
            plague: action.plague,
            face_down: action.face_down,
        }
    }
}

impl TryFrom<ActionBody> for PlayAction {
    type Error = String;

    fn try_from(body: ActionBody) -> Result<PlayAction, String> {
        match body {
            ActionBody::Play {
                instance_id,
                zone,
                x,
                embiggen,
                equip,
                tributes,
                targets,
                modes,
                plague,
                face_down,
            } => Ok(PlayAction {
                instance_id,
                zone,
                x,
                embiggen,
                equip,
                tributes,
                targets,
                modes,
                plague,
                face_down,
            }),
            other => Err(format!("not a play action: {}", other.action_type())),
        }
    }
}

/// One answer to all a card's script declared (R81).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash, Default)]
#[serde(rename_all = "camelCase")]
pub struct PlayChoices {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub targets: Option<Vec<Selection>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub modes: Option<Vec<String>>,
}

// R90's bound, `MAX_CHOICE_COMBINATIONS` (BUILD §2), drops combinations, never a pick; Tribute sets (the
// price) are uncut.

/// §7: worth 2 Tributes on the field (§3.2, §6.3).
pub const SHEEP_TOKEN_INDEX: &str = "T-sheep";

/// `TargetFilter.of`'s kinds, in offer order.
const PICK_KIND_ORDER: [FilterOf; 6] = [
    FilterOf::Unit,
    FilterOf::Backrow,
    FilterOf::Hand,
    FilterOf::Graveyard,
    FilterOf::Zone,
    FilterOf::Hero,
];

fn name_of(state: &GameState, def_id: &str) -> String {
    crate::catalog::def_of(Some(state), def_id).name.clone()
}

fn at_most(n: i32, count: usize) -> usize {
    (n.max(0) as usize).min(count)
}

// What the card asked for

/// §10.9, R81: read off the running face.
pub fn declared_targets(state: &GameState, card: &CardInstance) -> Vec<TargetDecl> {
    crate::scripts::script_of(state, card).targets.clone()
}

/// R81, off the running face; a Heroic declaration as its price offers it (R5865020).
pub fn declared_modes(state: &GameState, card: &CardInstance) -> Vec<ModeDecl> {
    crate::scripts::script_of(state, card)
        .modes
        .iter()
        .map(|decl| crate::heroic::as_declared(decl.clone(), card))
        .collect()
}

/// R831008: whether the option may be chosen now (Meditative #98).
pub fn mode_option_allowed(state: &GameState, player: PlayerId, card: &CardInstance, option: &str) -> bool {
    crate::scripts::script_of(state, card)
        .mode_allowed
        .as_ref()
        .is_none_or(|allowed| allowed(state, player, option))
}

/// R1851000 (Meditative #53): the resolving face's play gate (a copier's copied one, R399, R1851002), read by
/// listing and refusal, never a cast (R70, R1851001).
pub fn play_allowed(state: &GameState, player: PlayerId, card: &CardInstance) -> bool {
    crate::scripts::script_of(state, card)
        .play_allowed
        .as_ref()
        .is_none_or(|allowed| allowed(state, player))
}

/// The declarations these modes answer (R90, §8 Conventions): unchosen modes' (`forModes`) take no slot; a
/// chosen mode's asks its minimum, so a damage mode names somebody when it can.
pub fn active_target_decls(decls: &[TargetDecl], modes: &[String]) -> Vec<TargetDecl> {
    decls
        .iter()
        .filter(|decl| match &decl.for_modes {
            None => true,
            Some(for_modes) => for_modes.iter().any(|mode| modes.contains(mode)),
        })
        .cloned()
        .collect()
}

/// Then the modes are chosen first.
pub fn targets_follow_modes(decls: &[TargetDecl]) -> bool {
    decls.iter().any(|decl| decl.for_modes.is_some())
}

// The face a play resolves with (§10.5 step 3, R213, R214)

/// §3.2: acting permanents, no face-down ones (R1487000).
fn permanents_of(state: &GameState, player: PlayerId) -> Vec<&CardInstance> {
    let mut out: Vec<&CardInstance> = Vec::new();
    for row in BOTH_ROWS {
        for slot in crate::zones::slots_of(player, row) {
            if let Some(held) = crate::zones::card_at(state, slot)
                && !crate::preview::lasting_text_off(state, held)
            {
                out.push(held);
            }
        }
    }
    out
}

/// §8 #64, §10.5 step 3: whether paying `cost_paid` (R56; a cast 0, R70) makes a play Radiant; R213: by the
/// player's plays (`costsPaid`), not the Field Spell's history, own side only (§8 Conventions), never its own
/// (step 3 precedes step 4, R119).
pub fn gifted_makes_radiant(state: &GameState, player: PlayerId, cost_paid: i32) -> bool {
    permanents_of(state, player).into_iter().any(|held| {
        let Some(printed) = crate::scripts::script_of(state, held).flags().gifted_program else {
            return false;
        };
        // R386: a declared `giftLimit` overrides.
        let threshold = crate::params::declared_or(state, held, "giftLimit", printed);
        if cost_paid > threshold {
            return false;
        }
        !paid_at_most(state, player, threshold)
    })
}

/// #64: a play this turn cost `limit` or less.
pub fn paid_at_most(state: &GameState, player: PlayerId, limit: i32) -> bool {
    let earlier = state.players[player].turn_log.costs_paid.as_deref();
    earlier.unwrap_or(&[]).iter().any(|paid| *paid <= limit)
}

/// R214: the face a play's choices (no cast's, R9067000) answer: §10.5 step 3 may make it Radiant (#64), and
/// Radiant faces may declare others (#87, #48), so step 1 and `legal_actions` read step 5's face.
pub fn resolving_face(
    state: &GameState,
    player: PlayerId,
    card: &CardInstance,
    cost_paid: i32,
) -> CardInstance {
    let face = if card.radiant || !play_made_radiant(state, player, card, cost_paid, false) {
        card.clone()
    } else {
        CardInstance {
            radiant: true,
            ..card.clone()
        }
    };
    // B5 E14, R399: a copier (Classic #57) declares the copied Spell's choices, on its played face.
    crate::subsystems::copied_text::text_face_of(state, &face)
}

/// Classic+ #68, R449: a permanent on this side makes this card Radiant by tag (`radiantPlaysTagged`), casts
/// included (R70), never itself (R119).
pub fn tagged_play_radiant(state: &GameState, player: PlayerId, card: &CardInstance) -> bool {
    // MD-B15, R923: granted tags count.
    let tags: Vec<Tag> = crate::query::tags_of(state, card);
    if tags.is_empty() {
        return false;
    }
    permanents_of(state, player).into_iter().any(|held| {
        match crate::scripts::script_of(state, held)
            .flags()
            .radiant_plays_tagged
            .as_ref()
        {
            None => false,
            Some(wanted) => wanted.iter().any(|tag| tags.contains(tag)),
        }
    })
}

/// §10.5 step 3: Radiant by #64 (R213), a tag rule (Classic+ #68), Meditative #40 (R983), #53's next play
/// (R831005), VG #190's first plays (R9994005; until then every play, R9067000, no `cast`) or Meditative+
/// #22's dearer price (R1181002, embiggen-stamped). Step 1 reads it for the face (R214); step 3 applies it.
pub fn play_made_radiant(
    state: &GameState,
    player: PlayerId,
    card: &CardInstance,
    cost_paid: i32,
    cast: bool,
) -> bool {
    gifted_makes_radiant(state, player, cost_paid)
        || tagged_play_radiant(state, player, card)
        || crate::subsystems::feng_shui::rewards(state, player, card)
        || radiant_next_play(state, player)
        || (!cast && radiant_plays(state, player))
        || radiant_first_plays(state, player)
        || crate::mana::garden_dearer_premium(state, card).is_some()
        // R7771005: VG #212's memory.
        || crate::ranks::memory_makes_radiant(state, player, card)
}

/// R831005: a live `radiantNextPlay` modifier makes the next play Radiant.
pub fn radiant_next_play(state: &GameState, player: PlayerId) -> bool {
    state.players[player].mods.iter().any(|modifier| {
        matches!(modifier.kind, ModifierKind::RadiantNextPlay)
            && crate::mana::modifier_is_live(state, modifier)
    })
}

/// R9067000: a live `radiantPlays` makes every play Radiant.
pub fn radiant_plays(state: &GameState, player: PlayerId) -> bool {
    state.players[player].mods.iter().any(|modifier| {
        matches!(modifier.kind, ModifierKind::RadiantPlays) && crate::mana::modifier_is_live(state, modifier)
    })
}

/// R9994005: Radiant while fewer than `plays` cards were played this turn (`cards_played_this_turn` counts a
/// play at §10.5 step 4).
pub fn radiant_first_plays(state: &GameState, player: PlayerId) -> bool {
    let played = crate::query::cards_played_this_turn(state, player);
    state.players[player].mods.iter().any(|modifier| {
        matches!(modifier.kind, ModifierKind::RadiantFirstPlays { plays } if played < plays)
            && crate::mana::modifier_is_live(state, modifier)
    })
}

/// §10.5 step 1's price (R65) wherever the card lies: a graveyard play pays the player's prices (E11, R454).
fn cost_with(state: &GameState, card: &CardInstance, x: Option<i32>, embiggen: Option<bool>) -> i32 {
    crate::mana::play_cost(state, &stamped_for_play(state, card, x, embiggen))
}

/// §10.5 step 1: choices answer the face the embiggen choice gives (R214, R1181002).
fn stamped_with_embiggen(state: &GameState, card: &CardInstance, embiggen: Option<bool>) -> CardInstance {
    if has_dearer_price(state, card) {
        CardInstance {
            embiggened: Some(embiggen == Some(true)),
            ..card.clone()
        }
    } else {
        card.clone()
    }
}

/// R1868000: stamped with embiggen and X (§10.5 step 1) for named checks (Stinkyscape #99); a set X
/// (R1848003) is already on it.
fn stamped_for_play(
    state: &GameState,
    card: &CardInstance,
    x: Option<i32>,
    embiggen: Option<bool>,
) -> CardInstance {
    CardInstance {
        x: if chooses_x(state, card) {
            Some(x.unwrap_or(0))
        } else if chooses_tribute_x(state, card) {
            x.or(card.x)
        } else {
            card.x
        },
        ..stamped_with_embiggen(state, card, embiggen)
    }
}

/// #492, R81: the embiggen price as paid, or None (R1181002), the view's `embiggenCost` (§10.8), so the
/// client never prices (rule 7).
pub fn embiggen_play_cost(state: &GameState, card: &CardInstance) -> Option<i32> {
    legal_embiggen_choices(state, card)
        .contains(&true)
        .then(|| cost_with(state, card, None, Some(true)))
}

// Zone, X and embiggen

/// §5.1: the row, by type.
pub fn row_for_card(state: &GameState, card: &CardInstance) -> Row {
    if crate::faces::card_type_of(state, card) == CardType::Unit {
        Row::Units
    } else {
        Row::Backrow
    }
}

/// §10.5 step 4: Spells take no zone; R4665000: nor a card stacking on its target (S #9).
pub fn needs_zone(state: &GameState, card: &CardInstance) -> bool {
    crate::faces::card_type_of(state, card) != CardType::Spell && !stacks_on_target(state, card)
}

/// R4665000: the play lands on its target's pile (S #9), read in hand; never a face-down set.
pub fn stacks_on_target(state: &GameState, card: &CardInstance) -> bool {
    card.set_as.is_none() && crate::scripts::flags_of(state, card).stacks_on_target == Some(true)
}

/// R4835000: whether a target-stacking card (S #9) may name `candidate`, whose zone must take a Stack card:
/// no GIGA (R3546000), wide Unit (R9699000), Locked zone's permanent (R688) or carrier with a Unit or its
/// Unit (R446).
fn stackable_target(state: &GameState, candidate: &CardInstance) -> bool {
    crate::zones::slot_of(state, candidate)
        .is_some_and(|slot| crate::zones::accepts_stack_card(state, slot, Default::default()))
}

/// §6.2 Stack: occupied zones too (§3.2), read where the card is (§10.4, B5 E38), backrow included (B5 E21,
/// R447).
pub fn plays_on_stack(state: &GameState, card: &CardInstance) -> bool {
    // ME-ALTPLAY: face-down plays never stack.
    if card.set_as.is_some() {
        return false;
    }
    if !needs_zone(state, card) {
        return false;
    }
    crate::layers::unit_has(state, card, KeywordKind::Stack)
}

/// R10742011: the ways a play of `card` may enter this zone, where a Unit acts: beside it on each side its
/// Two-Man keywords name, in either row, and atop it where Stack goes. Empty: it enters as any other card does.
pub fn placements_at(
    state: &GameState,
    card: &CardInstance,
    slot: &ZoneSlot,
    tributes: &[String],
) -> Vec<PlaceAt> {
    if card.set_as.is_some()
        || !needs_zone(state, card)
        || crate::giga::entry_size(state, card, row_for_card(state, card)).is_multi_zone()
        || !crate::zones::pairs_at(state, *slot)
        || !accepts_stack(state, slot)
        || freed_by_tribute(state, slot, tributes)
    {
        return Vec::new();
    }
    let sides = crate::zones::two_man_sides(state, card);
    if sides.is_empty() {
        return Vec::new();
    }
    let mut out: Vec<PlaceAt> = sides.into_iter().map(PlaceAt::from).collect();
    if stacks_at(state, card, slot) {
        out.push(PlaceAt::Stack);
    }
    out
}

/// §6.2: whether Stack takes `card` onto this row's zones: its own row, or either for a Flexible one (R1081000,
/// R10014000).
fn stacks_at(state: &GameState, card: &CardInstance, slot: &ZoneSlot) -> bool {
    plays_on_stack(state, card)
        && (slot.row == row_for_card(state, card)
            || if slot.row == Row::Backrow {
                flies(state, card)
            } else {
                crate::layers::lies_flexibly(state, card)
            })
}

/// R10742011: one `ZoneChoice` per way in where a zone offers more than one, else the zone alone.
fn with_placements(
    state: &GameState,
    card: &CardInstance,
    slots: Vec<ZoneSlot>,
    tributes: &[String],
    player: Option<PlayerId>,
) -> Vec<ZoneChoice> {
    slots
        .into_iter()
        .flat_map(|slot| {
            let ways = placements_at(state, card, &slot, tributes);
            let places = if ways.len() > 1 {
                ways.into_iter().map(Some).collect()
            } else {
                vec![None]
            };
            places.into_iter().map(move |place| ZoneChoice {
                row: slot.row,
                lane: slot.lane,
                player,
                place,
            })
        })
        .collect()
}

/// R10742011: this side's zones a Two-Man card may join, lane order, units then backrow.
fn pair_zones(state: &GameState, side: PlayerId, card: &CardInstance, tributes: &[String]) -> Vec<ZoneSlot> {
    BOTH_ROWS
        .iter()
        .flat_map(|row| crate::zones::slots_of(side, *row))
        .filter(|slot| !placements_at(state, card, slot, tributes).is_empty())
        .collect()
}

/// §3.2: occupied or not; never Locked, reserved for a dying Reborn unit (R64) or a backrow zone carrying a
/// Unit (R446).
fn accepts_stack(state: &GameState, slot: &ZoneSlot) -> bool {
    crate::zones::accepts_stack_card(state, slot, Default::default())
}

/// R391, R9699000: or a zone its own Tribute empties, a big Unit's span among them.
fn takes_stack_play(state: &GameState, slot: &ZoneSlot, tributes: &[String]) -> bool {
    accepts_stack(state, slot) || freed_by_tribute(state, slot, tributes)
}

/// R1081000, R3828000: a Flexible Unit (Flying grants it, R3543000) played face-up as a Unit may take a
/// backrow zone (§10.4).
fn flies(state: &GameState, card: &CardInstance) -> bool {
    if card.set_as.is_some() {
        return false;
    }
    if !needs_zone(state, card) {
        return false;
    }
    if row_for_card(state, card) != Row::Units {
        return false;
    }
    crate::layers::is_flexible(state, card)
}

/// R10014000: open or Tribute-freed, an occupied one under Stack.
fn lies_in_unit_zone(state: &GameState, card: &CardInstance, slot: &ZoneSlot, tributes: &[String]) -> bool {
    if slot.row != Row::Units || !needs_zone(state, card) || !crate::layers::lies_flexibly(state, card) {
        return false;
    }
    if plays_on_stack(state, card) {
        takes_stack_play(state, slot, tributes)
    } else {
        crate::zones::is_open(state, slot) || freed_by_tribute(state, slot, tributes)
    }
}

/// R1081000, R3543000: open or Tribute-freed, any under Stack, a carrier only as its Unit (R446, R653).
fn flying_takes_backrow(
    state: &GameState,
    card: &CardInstance,
    slot: &ZoneSlot,
    tributes: &[String],
) -> bool {
    // R653, R23: an Immutable fuser takes no Unit, on it or beneath.
    if immutable_fuser(state, slot) {
        return false;
    }
    if plays_on_stack(state, card) {
        takes_stack_play(state, slot, tributes) && !holds_carrier(state, slot)
    } else {
        crate::zones::is_open(state, slot) || freed_by_tribute(state, slot, tributes)
    }
}

/// R446: the acting card is a carrier (a Unit enters only as its Unit).
fn holds_carrier(state: &GameState, slot: &ZoneSlot) -> bool {
    crate::zones::card_at(state, slot).is_some_and(|top| crate::zones::is_carrier(state, top))
}

/// MD-F12, R1281: a Unit may be played onto it.
fn onto_stack_base(state: &GameState, player: PlayerId, card: &CardInstance, slot: &ZoneSlot) -> bool {
    card.set_as.is_none()
        && row_for_card(state, card) == Row::Units
        && crate::zones::stack_base_at(state, player, slot)
}

/// R1086 (ME-EQUIP): a Unit with Equip, read where it is (§10.4).
pub fn plays_equip(state: &GameState, card: &CardInstance) -> bool {
    if !needs_zone(state, card) {
        return false;
    }
    if row_for_card(state, card) != Row::Units {
        return false;
    }
    crate::layers::unit_has(state, card, KeywordKind::Equip)
}

/// R1086: the top card, a Unit its controller acts with, not Immutable (R23), Dormant (R2260000, R1839000) or
/// tributed now; R1869000: a lender hosts in the backrow too, Unit or not.
pub fn equip_host_at(
    state: &GameState,
    player: PlayerId,
    slot: &ZoneSlot,
    tributes: &[String],
) -> Option<String> {
    if !crate::zones::accepts_card_onto(state, slot, Default::default()) {
        return None;
    }
    let top = crate::zones::card_at(state, slot)?;
    if !lends_equip_at(state, slot) {
        // R1081000: a backrow-standing Unit hosts as in a unit zone; no other backrow card is a Unit.
        if slot.row == Row::Backrow && !crate::zones::is_standing_unit(state, top) {
            return None;
        }
        if crate::faces::card_type_of(state, top) != CardType::Unit {
            return None;
        }
    }
    if crate::layers::is_immutable(state, top) {
        return None;
    }
    if crate::slumber::is_slumbering(top) {
        return None;
    }
    if top.controller != player {
        return None;
    }
    if tributes.contains(&top.id) {
        return None;
    }
    Some(top.id.clone())
}

/// R1869000: what a lending host takes as Equip.
fn plays_as_unit(state: &GameState, card: &CardInstance) -> bool {
    needs_zone(state, card) && row_for_card(state, card) == Row::Units
}

/// R1869000: the top lends Equip (`staticFlags.lendsEquip`, Stinkyscape #16) and is no fusion.
fn lends_equip_at(state: &GameState, slot: &ZoneSlot) -> bool {
    crate::zones::card_at(state, slot).is_some_and(|top| {
        crate::scripts::flags_of(state, top).lends_equip == Some(true)
            && crate::subsystems::fuse::fused_ingredients(state, &top.def_id).is_none()
    })
}

/// `equip_onto_at`, Equip already read; lending first, so a plain Unit costs no layer read.
fn equip_host_for(
    state: &GameState,
    player: PlayerId,
    equip: bool,
    slot: &ZoneSlot,
    tributes: &[String],
) -> Option<String> {
    if !equip && !lends_equip_at(state, slot) {
        return None;
    }
    equip_host_at(state, player, slot, tributes)
}

/// R1086, R1869000: any host for an Equip card, a lender for another Unit.
pub fn equip_onto_at(
    state: &GameState,
    player: PlayerId,
    card: &CardInstance,
    slot: &ZoneSlot,
    tributes: &[String],
) -> Option<String> {
    if !plays_as_unit(state, card) {
        return None;
    }
    equip_host_for(state, player, plays_equip(state, card), slot, tributes)
}

/// R1086: zones with an Equip host, lane order, units then backrow (R1081000); none unless Equip is played or
/// lent (R1869000).
pub fn legal_equip_zones_for(
    state: &GameState,
    player: PlayerId,
    card: &CardInstance,
    tributes: &[String],
) -> Vec<ZoneChoice> {
    if !plays_as_unit(state, card) {
        return Vec::new();
    }
    let equip = plays_equip(state, card);
    BOTH_ROWS
        .iter()
        .flat_map(|row| crate::zones::slots_of(player, *row))
        .filter(|slot| equip_host_for(state, player, equip, slot, tributes).is_some())
        .map(|slot| ZoneChoice {
            row: slot.row,
            lane: slot.lane,
            player: None,
            place: None,
        })
        .collect()
}

/// §3.2: the row's empty, unlocked, unreserved zones, occupied ones for a Stack card (§6.2, B5 E21), a
/// carrier's for a Unit (R446), Tribute-emptied ones (R391, B4.5: paid at §10.5 step 2, placed at step 4);
/// `refuse_zone` agrees. R7770005: the lanes the play is bound to, read where the card is; `None`: any.
pub fn bound_lanes(state: &GameState, card: &CardInstance) -> Option<Vec<i32>> {
    crate::scripts::flags_of(state, card)
        .plays_in_lanes
        .clone()
        .filter(|lanes| !lanes.is_empty())
}

/// Whether R7770005 allows `lane`.
pub fn plays_in_lane(state: &GameState, card: &CardInstance, lane: i32) -> bool {
    bound_lanes(state, card).is_none_or(|lanes| lanes.contains(&lane))
}

pub fn legal_zones_for(
    state: &GameState,
    player: PlayerId,
    card: &CardInstance,
    tributes: &[String],
) -> Vec<ZoneChoice> {
    let mut zones = legal_zones_unbound(state, player, card, tributes);
    // R7770005: its own lanes only.
    zones.retain(|zone| plays_in_lane(state, card, zone.lane));
    zones
}

fn legal_zones_unbound(
    state: &GameState,
    player: PlayerId,
    card: &CardInstance,
    tributes: &[String],
) -> Vec<ZoneChoice> {
    if !needs_zone(state, card) {
        return Vec::new();
    }
    let row = row_for_card(state, card);
    // R3546000, R5865215, R9762000: a GIGA or a wide Unit needs every zone it fills open; no Stack, carrier
    // or Flexible zone.
    let size = crate::giga::entry_size(state, card, row);
    if size.is_multi_zone() {
        return crate::zones::slots_of(player, row)
            .into_iter()
            .filter(|slot| {
                size.fits(*slot, |s| {
                    crate::zones::is_open(state, s) || freed_by_tribute(state, &s, tributes)
                })
            })
            .map(|slot| ZoneChoice {
                row: slot.row,
                lane: slot.lane,
                player: None,
                place: None,
            })
            .collect();
    }
    let stack = plays_on_stack(state, card);
    let mut slots: Vec<ZoneSlot> = crate::zones::slots_of(player, row)
        .into_iter()
        .filter(|slot| {
            if stack {
                takes_stack_play(state, slot, tributes)
            } else {
                crate::zones::is_open(state, slot)
                    || freed_by_tribute(state, slot, tributes)
                    || onto_stack_base(state, player, card, slot)
            }
        })
        .collect();
    if row == Row::Units {
        slots.extend(
            crate::zones::carrier_zones_for(state, player)
                .into_iter()
                .filter(|slot| !immutable_fuser(state, slot)),
        );
    }
    // R7770002: a Unit then the backrow stack bases its controller holds.
    if row == Row::Units && !stack {
        for slot in crate::zones::slots_of(player, Row::Backrow) {
            if onto_stack_base(state, player, card, &slot) && !slots.contains(&slot) {
                slots.push(slot);
            }
        }
    }
    // R1081000: then a Flexible Unit's backrow zones (R3543000).
    if flies(state, card) {
        for slot in crate::zones::slots_of(player, Row::Backrow) {
            if flying_takes_backrow(state, card, &slot, tributes) && !slots.contains(&slot) {
                slots.push(slot);
            }
        }
    }
    if row == Row::Backrow {
        slots.extend(
            crate::zones::slots_of(player, Row::Units)
                .into_iter()
                .filter(|slot| lies_in_unit_zone(state, card, slot, tributes)),
        );
    }
    // R10742011: then those it may only pair in.
    for slot in pair_zones(state, player, card, tributes) {
        if !slots.contains(&slot) {
            slots.push(slot);
        }
    }
    with_placements(state, card, slots, tributes, None)
}

/// R5238002 (FvH #42): may name an other-side zone, in hand; never a face-down set.
pub fn plays_on_either_side(state: &GameState, card: &CardInstance) -> bool {
    card.set_as.is_none() && crate::scripts::flags_of(state, card).plays_on_either_side == Some(true)
}

/// R5238002: `player` is the other side: open zones of the row, lane order, Stack-taking ones for a Stack
/// card, none for a GIGA or a wide Unit.
pub fn other_side_zones_for(state: &GameState, player: PlayerId, card: &CardInstance) -> Vec<ZoneChoice> {
    if !plays_on_either_side(state, card)
        || !needs_zone(state, card)
        || crate::giga::entry_size(state, card, row_for_card(state, card)).is_multi_zone()
    {
        return Vec::new();
    }
    let side = crate::wire::opponent_of(player);
    let stack = plays_on_stack(state, card);
    let mut slots: Vec<ZoneSlot> = crate::zones::slots_of(side, row_for_card(state, card))
        .into_iter()
        .filter(|slot| {
            if stack {
                accepts_stack(state, slot)
            } else {
                crate::zones::is_open(state, *slot)
            }
        })
        .collect();
    // R10742011: beside a Unit there too.
    for slot in pair_zones(state, side, card, &[]) {
        if !slots.contains(&slot) {
            slots.push(slot);
        }
    }
    // R7770005: its own lanes there too.
    slots.retain(|slot| plays_in_lane(state, card, slot.lane));
    with_placements(state, card, slots, &[], Some(side))
}

/// R10742011: whether `named` is one of `listed`; one that names no way in takes the zone's first.
fn names_listed(listed: &[ZoneChoice], named: &ZoneChoice) -> bool {
    listed
        .iter()
        .any(|zone| zone == named || (named.place.is_none() && ZoneChoice { place: None, ..*zone } == *named))
}

/// R5238002: only a plain play (no Equip or face-down set) into a listed zone passes.
fn refuse_other_side(
    state: &GameState,
    player: PlayerId,
    card: &CardInstance,
    action: &PlayAction,
) -> Result<(), EngineError> {
    let name = name_of(state, &card.def_id);
    if !plays_on_either_side(state, card) {
        return refuse(format!("{name} is played on your own side"));
    }
    if action.face_down.is_some() || action.equip == Some(true) {
        return refuse(format!("{name} goes onto the other side only as a plain play"));
    }
    let stamped = stamped_with_embiggen(state, card, action.embiggen);
    let named = action.zone.as_ref();
    if !named.is_some_and(|zone| names_listed(&other_side_zones_for(state, player, &stamped), zone)) {
        return refuse("that zone on the other side is not open".to_string());
    }
    Ok(())
}

/// R653, R23: an Immutable carrier fusing its Unit in (Classic+ #33) takes no Unit, read as layered (§10.4).
fn immutable_fuser(state: &GameState, slot: &ZoneSlot) -> bool {
    match crate::zones::card_at(state, slot) {
        None => false,
        Some(top) => {
            crate::scripts::script_of(state, top).flags().fuses_carried == Some(true)
                && crate::layers::is_immutable(state, top)
        }
    }
}

/// R391 (B4.5): whether the play's Tribute empties this zone: a one-card pile (R13), tributed, no Reborn (R64),
/// the zone neither Locked nor reserved. R3546000: a tributed GIGA empties its zones, read at its anchor, Lock
/// and reservation at the zone entered. Never in the hole, where no play is offered whatever left (R3554000).
/// Backrow too; an Activate cost needs no zone (B3.2).
pub fn freed_by_tribute(state: &GameState, slot: &ZoneSlot, tributes: &[String]) -> bool {
    if tributes.is_empty() {
        return false;
    }
    if crate::zones::is_locked(state, slot)
        || crate::zones::is_reserved(state, slot)
        || crate::geometry::in_hole(state, *slot)
    {
        return false;
    }
    // R3546000: a covered zone holds no card; read its GIGA.
    let (held, at) = match crate::zones::card_at(state, slot) {
        Some(held) => (held, *slot),
        None => {
            let Some(giga) = crate::giga::covering(state, *slot) else {
                return false;
            };
            let Some(anchor) = crate::zones::slot_of(state, giga) else {
                return false;
            };
            (giga, anchor)
        }
    };
    if !tributes.contains(&held.id) {
        return false;
    }
    if at.row == Row::Units && crate::zones::pile_at(state, at).map_or(0, |pile| pile.len()) != 1 {
        return false;
    }
    // R1081000: likewise in the backrow, a Unit alone (R13; a carrier's Unit goes with its zone).
    if at.row == Row::Backrow
        && (!crate::zones::beneath_at(state, at).is_empty() || crate::zones::carried_at(state, at).is_some())
    {
        return false;
    }
    !crate::layers::unit_has(state, held, KeywordKind::Reborn)
}

/// R64, R391: the leftmost open in its row, else Tribute-emptied; R1081000: then the backrow alike for a
/// Flexible Unit (R3543000, Units-only, R3828000). `refuse_zone` and §10.5 step 4 share it.
pub fn default_zone_for(
    state: &GameState,
    player: PlayerId,
    card: &CardInstance,
    tributes: &[String],
) -> Option<ZoneSlot> {
    let row = row_for_card(state, card);
    // R7770005: the first it may name.
    if bound_lanes(state, card).is_some() {
        return legal_zones_for(state, player, card, tributes)
            .into_iter()
            .next()
            .map(|zone| ZoneSlot {
                player,
                row: zone.row,
                lane: zone.lane,
            });
    }
    // R3546000: the leftmost fit at its size, else counting R391's Tribute-emptied zones.
    let size = crate::giga::entry_size(state, card, row);
    let own = crate::giga::open_anchor(state, player, card, row).or_else(|| {
        size.first_anchor(player, row, |slot| {
            crate::zones::is_open(state, slot) || freed_by_tribute(state, &slot, tributes)
        })
    });
    if own.is_some() || size.is_multi_zone() {
        return own;
    }
    // R10014000: open before Tribute-freed.
    if row == Row::Backrow && crate::layers::lies_flexibly(state, card) {
        return crate::zones::first_free_zone(state, player, Row::Units).or_else(|| {
            crate::zones::slots_of(player, Row::Units)
                .into_iter()
                .find(|slot| freed_by_tribute(state, slot, tributes))
        });
    }
    if !flies(state, card) {
        return None;
    }
    crate::zones::first_free_zone(state, player, Row::Backrow).or_else(|| {
        crate::zones::slots_of(player, Row::Backrow)
            .into_iter()
            .find(|slot| freed_by_tribute(state, slot, tributes))
    })
}

/// §2.3: no `cost` hook fixes X (#98, R43, R65).
pub fn chooses_x(state: &GameState, instance: &CardInstance) -> bool {
    // B5 E14, R545: a copier pays its own price and chooses its copied text's X.
    if crate::subsystems::copied_text::copies_text(instance) {
        return crate::subsystems::copied_text::copied_chooses_x(state, instance);
    }
    // R1848003: nor a set X (`fixed_x`).
    crate::mana::is_x_cost(state, instance)
        && instance.fixed_x.is_none()
        && crate::scripts::script_of(state, instance).cost.is_none()
}

/// R348, R5482005: 0 if its face allows it (FvH #112).
pub fn least_x(state: &GameState, card: &CardInstance) -> i32 {
    if crate::scripts::flags_of(state, card).x_can_be_zero == Some(true) {
        LEAST_X_CAN_BE_ZERO
    } else {
        MIN_CHOSEN_X
    }
}

/// §2.3, R348, R1223, R7372001: refused unless 1 ≤ X ≤ spendable mana (credit included) and `X_CEILING`.
pub fn why_x_refused(
    state: &GameState,
    player: PlayerId,
    value: i32,
    most: Option<i32>,
) -> Result<(), EngineError> {
    why_x_refused_from(state, player, value, most, MIN_CHOSEN_X)
}

/// From `least` up (`least_x`, R5482005).
pub fn why_x_refused_from(
    state: &GameState,
    player: PlayerId,
    value: i32,
    most: Option<i32>,
    least: i32,
) -> Result<(), EngineError> {
    // R1223: credit counts.
    let mana = crate::credit::spendable_mana(state, player);
    let most = most.unwrap_or(mana);
    if value < 0 {
        return Err(EngineError::new("X cannot be negative"));
    }
    if value < least {
        return Err(EngineError::new(format!("X must be at least {least}")));
    }
    if value > most {
        return Err(EngineError::new(if most < mana {
            "X is above your mana after paying"
        } else {
            "X is above your current mana"
        }));
    }
    // R7372001: never above the ceiling.
    if value > X_CEILING {
        return Err(EngineError::new(format!("X is at most {X_CEILING}")));
    }
    Ok(())
}

/// Spendable mana (R1223), or what a copier's price leaves (B5 E14, R545); `why_x_refused` caps it
/// (R7372001).
fn most_x(state: &GameState, player: PlayerId, card: &CardInstance) -> i32 {
    // R1223: credit counts.
    let mana = crate::credit::spendable_mana(state, player);
    if !crate::subsystems::copied_text::copies_text(card) {
        return mana;
    }
    mana - crate::mana::play_cost(state, card)
}

/// §2.3, R348: lowest first.
pub fn legal_x_values(state: &GameState, player: PlayerId, card: &CardInstance) -> Vec<i32> {
    if !chooses_x(state, card) {
        return Vec::new();
    }
    let most = most_x(state, player, card);
    let least = least_x(state, card);
    (0..=most.max(0))
        .filter(|x| why_x_refused_from(state, player, *x, Some(most), least).is_ok())
        .collect()
}

/// R7203032: a Tribute X (S #86).
pub fn chooses_tribute_x(state: &GameState, card: &CardInstance) -> bool {
    crate::scripts::flags_of(state, card).tribute_x == Some(true)
}

/// R7203032: the payable ones.
pub fn tribute_x_values(state: &GameState, player: PlayerId, card: &CardInstance) -> Vec<i32> {
    let worth = tribute_total(state, &legal_tribute_units(state, player, card));
    (MIN_CHOSEN_X..=worth.min(X_CEILING)).collect()
}

/// §2.3: an "A embiggen B" card offers two prices.
pub fn has_embiggen_price(state: &GameState, card: &CardInstance) -> bool {
    matches!(
        crate::catalog::def_of(Some(state), &card.def_id).cost,
        CardCost::Embiggen { .. }
    )
}

/// R1563004: by embiggen or Mountaintop Garden's Radiant price, named by `embiggen: true`. R5865400: or a
/// Heroic card's Mighty terms.
pub fn has_dearer_price(state: &GameState, card: &CardInstance) -> bool {
    has_embiggen_price(state, card)
        || crate::heroic::has_mighty_terms(state, card)
        || crate::mana::garden_offers_radiant(state, card)
}

/// R1181002: Mountaintop Garden leaves a Radiant card only its normal price; R1563004: a non-Radiant
/// one-price card gets its dearer one too.
pub fn legal_embiggen_choices(state: &GameState, card: &CardInstance) -> Vec<bool> {
    if !has_dearer_price(state, card) {
        Vec::new()
    } else if (card.radiant && crate::mana::garden_reaches(state, card))
        || !crate::heroic::mighty_open(state, card)
    {
        // R5865401: a Mighty its terms keep shut.
        vec![false]
    } else if crate::heroic::mighty_forced(state, card) {
        // R8513000: met terms asking no premium leave only the Mighty play.
        vec![true]
    } else {
        vec![false, true]
    }
}

// Tribute (§6.3, §3.2)

// #55 may tribute enemy units, no other Tribute card (R101).

/// R3565000: the Tribute X a hand-adding effect set (Stinkyscape #129, #138), replacing the printed one.
pub const TRIBUTE_SET_KEY: &str = "tributeSet";

/// R5382004: added with no Overload (Stinkyscape+ #129).
pub const NO_OVERLOAD_KEY: &str = "noOverload";

/// R5382004: added with no Overload, so its "Overload (X)" pays nothing; kept like `TRIBUTE_SET_KEY` (R78,
/// R215).
pub fn overload_waived_on(card: &CardInstance) -> bool {
    card.memory.get(NO_OVERLOAD_KEY).and_then(Value::as_bool) == Some(true)
}

/// R3565000: kept until a graveyard, exile or field reset (R78, R215).
pub fn tribute_set_on(card: &CardInstance) -> Option<i32> {
    card.memory
        .get(TRIBUTE_SET_KEY)
        .and_then(Value::as_i64)
        .map(|set| i32::try_from(set).unwrap_or(0).max(0))
}

/// §6.3 "Tribute X": units sacrificed, after Nerf or Buff (R386) less its owner's Floats (R1841003);
/// R3565000: an adding effect may replace the printed X.
pub fn tribute_cost_of(state: &GameState, card: &CardInstance) -> i32 {
    let declared = declared_targets(state, card)
        .into_iter()
        .find(|decl| decl.kind == PromptKind::Tribute)
        .and_then(|decl| decl.amount);
    let flagged = crate::scripts::flags_of(state, card);
    // R7203032: the chosen X, else its least.
    if flagged.tribute_x == Some(true) {
        return card.x.unwrap_or(MIN_CHOSEN_X).max(0);
    }
    // R5865400: a Mighty play's Tribute premium joins it.
    let printed = tribute_set_on(card)
        .unwrap_or_else(|| declared.or(flagged.tribute).unwrap_or(0))
        .max(0)
        + crate::heroic::mighty_tribute(state, card);
    // R386: Nerf or Buff (`tuning.x`), floor 1.
    let tuned = crate::tuning::tuned_count(card, crate::numbers::NumberedKey::Tribute.as_str(), printed);
    // R1841003: one per owner's Float, floor 0.
    (tuned - crate::float::tribute_lowered(card)).max(0)
}

pub fn may_tribute_enemy_units(state: &GameState, card: &CardInstance) -> bool {
    crate::scripts::script_of(state, card).flags().tribute_enemies == Some(true)
}

/// §3.2: a Sheep Token is worth 2 Tributes on the field, others 1, off the face up (§7's Radiant Sheep 3,
/// `staticFlags.tributeWorth`); a Vanilla Sheep (radiant #61's copy) 1 (§6.3, R115); a fusion the larger
/// (#85, R102); face-down 1 (R1487000).
pub fn tribute_value_of(state: &GameState, unit: &CardInstance) -> i32 {
    let flag = if crate::preview::lasting_text_dormant(state, unit) {
        None
    } else {
        crate::scripts::script_of(state, unit).flags().tribute_worth
    };
    // B3.4 rule 5, R386: a declared `worth` (C #82) after Degrade, Upgrade and KY's Constant.
    let worth = if flag.is_some() && crate::params::param_decl_of(state, &unit.def_id, "worth").is_some() {
        Some(crate::params::param_value(
            state,
            Some(unit),
            "worth",
            Default::default(),
        ))
    } else {
        flag
    };
    match worth {
        Some(worth) if worth > 1 => worth,
        _ => 1,
    }
}

/// R9280004: never Dormant (R1839000) nor Untributable (R1220).
pub fn tributed_like_units(state: &GameState, side: PlayerId) -> Vec<&CardInstance> {
    crate::zones::backrow_and_lying_of(state, side)
        .into_iter()
        .filter(|&card| {
            crate::scripts::script_of(state, card)
                .flags()
                .tributed_like_a_unit
                == Some(true)
                && !crate::preview::lasting_text_dormant(state, card)
                && !crate::slumber::is_slumbering(card)
                && !crate::query::is_untributable(state, card)
        })
        .collect()
}

fn sides_paid(state: &GameState, player: PlayerId, card: &CardInstance) -> Vec<PlayerId> {
    if may_tribute_enemy_units(state, card) {
        vec![player, opponent_of(player)]
    } else {
        vec![player]
    }
}

/// §6.3: own units, the enemy's if the card says so (#55), cheap permanents anywhere for a wide Tribute
/// (#97.4, R1282: up to 20); never under a pile (R13) or Dormant (R1839000, R4555000).
pub fn legal_tribute_units<'a>(
    state: &'a GameState,
    player: PlayerId,
    card: &CardInstance,
) -> Vec<&'a CardInstance> {
    let mut out: Vec<&'a CardInstance> = Vec::new();
    for side in sides_paid(state, player, card) {
        for unit in crate::zones::active_units_of(state, side) {
            // R1220: never an Untributable card.
            if unit.id != card.id && !crate::query::is_untributable(state, unit) {
                out.push(unit);
            }
        }
    }
    for side in sides_paid(state, player, card) {
        out.extend(
            tributed_like_units(state, side)
                .into_iter()
                .filter(|c| c.id != card.id),
        );
    }
    // R9663143: its player's backrow, face-down cards too.
    if crate::scripts::script_of(state, card).flags().tribute_backrow == Some(true) {
        for c in crate::zones::backrow_and_lying_of(state, player) {
            if c.id != card.id
                && !crate::slumber::is_slumbering(c)
                && !out.iter().any(|existing| existing.id == c.id)
                && !crate::query::is_untributable(state, c)
            {
                out.push(c);
            }
        }
    }
    // R1282's wide Tribute; R1220 again.
    if let Some(printed) = crate::scripts::script_of(state, card).flags().tribute_cheap {
        let cheap = crate::params::declared_or(state, card, "cheap", printed);
        for side in [player, opponent_of(player)] {
            if side == opponent_of(player) {
                for unit in crate::zones::active_units_of(state, side) {
                    if unit.id != card.id
                        && !out.iter().any(|c| c.id == unit.id)
                        && !crate::query::is_untributable(state, unit)
                        && crate::mana::cost_now(state, unit) <= cheap
                    {
                        out.push(unit);
                    }
                }
            }
            for c in crate::zones::backrow_and_lying_of(state, side) {
                if c.id != card.id
                    && !crate::slumber::is_slumbering(c)
                    && !out.iter().any(|existing| existing.id == c.id)
                    && !crate::query::is_untributable(state, c)
                    && crate::mana::cost_now(state, c) <= cheap
                {
                    out.push(c);
                }
            }
        }
    }
    out
}

fn tribute_total(state: &GameState, units: &[&CardInstance]) -> i32 {
    units.iter().map(|unit| tribute_value_of(state, unit)).sum()
}

/// Every set paying the Tribute, enough and minimal (a Sheep's 2 may overshoot). R90, R1282: uncut, as an
/// unlisted set is unpayable (clients and the §10.7 policy play only listed actions, rule 7).
pub fn legal_tribute_sets(state: &GameState, player: PlayerId, card: &CardInstance) -> Vec<Vec<String>> {
    let need = tribute_cost_of(state, card);
    if need == 0 {
        return vec![Vec::new()];
    }

    let units = legal_tribute_units(state, player, card);
    let mut out: Vec<Vec<String>> = Vec::new();
    let mut chosen: Vec<&CardInstance> = Vec::new();

    fn walk<'a>(
        state: &GameState,
        need: i32,
        units: &[&'a CardInstance],
        from: usize,
        chosen: &mut Vec<&'a CardInstance>,
        out: &mut Vec<Vec<String>>,
    ) {
        let paid = tribute_total(state, chosen);
        if paid >= need {
            if is_minimal_tribute(state, chosen, need) {
                out.push(chosen.iter().map(|unit| unit.id.clone()).collect());
            }
            return;
        }
        for at in from..units.len() {
            chosen.push(units[at]);
            walk(state, need, units, at + 1, chosen, out);
            chosen.pop();
        }
    }

    walk(state, need, &units, 0, &mut chosen, &mut out);
    out
}

fn is_minimal_tribute(state: &GameState, units: &[&CardInstance], need: i32) -> bool {
    let paid = tribute_total(state, units);
    units
        .iter()
        .all(|unit| paid - tribute_value_of(state, unit) < need)
}

// Declared targets: the options one declaration admits

/// The chooser's side first for a stable order: a Tribute's own only (§6.3 "*your* units"), others both
/// (§10.6); `legal_selections_for` holds `hand` to the chooser (§9.1).
fn sides_for(player: PlayerId, decl: &TargetDecl) -> Vec<PlayerId> {
    let side =
        decl.filter
            .as_ref()
            .and_then(|filter| filter.side)
            .unwrap_or(if decl.kind == PromptKind::Tribute {
                FilterSide::Ally
            } else {
                FilterSide::Any
            });
    match side {
        FilterSide::Ally => vec![player],
        FilterSide::Enemy => vec![opponent_of(player)],
        FilterSide::Any => vec![player, opponent_of(player)],
    }
}

/// §10.6: `of`, else its own kind.
fn pick_kinds_for(decl: &TargetDecl) -> Vec<FilterOf> {
    if let Some(named) = decl.filter.as_ref().and_then(|filter| filter.of.as_ref())
        && !named.is_empty()
    {
        return PICK_KIND_ORDER
            .into_iter()
            .filter(|kind| named.contains(kind))
            .collect();
    }
    if decl.kind == PromptKind::Hand {
        return vec![FilterOf::Hand];
    }
    if decl.kind == PromptKind::Zone {
        return vec![FilterOf::Zone];
    }
    // R90: declaring nothing takes nothing; a bare `target` or `tribute` means a unit.
    vec![FilterOf::Unit]
}

fn type_allows(filter: Option<&TargetFilter>, card_type: CardType) -> bool {
    match filter.and_then(|filter| filter.type_.as_ref()) {
        None => true,
        Some(named) => named.includes(&card_type),
    }
}

/// §10.6: `tags` wants all it names, `notTags` none, as §5.1's query.
fn tags_allow(filter: Option<&TargetFilter>, tags: &[Tag]) -> bool {
    if let Some(wanted) = filter.and_then(|filter| filter.tags.as_ref())
        && !wanted.iter().all(|tag| tags.contains(tag))
    {
        return false;
    }
    if let Some(barred) = filter.and_then(|filter| filter.not_tags.as_ref())
        && barred.iter().any(|tag| tags.contains(tag))
    {
        return false;
    }
    true
}

fn card_allowed(
    state: &GameState,
    filter: Option<&TargetFilter>,
    held: &CardInstance,
    self_: &CardInstance,
    player: PlayerId,
) -> bool {
    if filter.and_then(|filter| filter.exclude_self) == Some(true) && held.id == self_.id {
        return false;
    }
    // MD-B15, R923: granted tags count. MD-B16, R924: a face-down backrow card the chooser cannot read skips
    // the tag check, revealing nothing.
    let tags: Vec<Tag> = crate::query::tags_of(state, held);
    let unreadable_backrow = matches!(
        held.zone,
        Zone::Field {
            row: Row::Backrow,
            ..
        }
    ) && crate::preview::is_face_down(state, held)
        && held.controller != player;
    if !type_allows(filter, crate::faces::card_type_of(state, held))
        || (!unreadable_backrow && !tags_allow(filter, &tags))
    {
        return false;
    }
    // §10.6, B5: R65's cost where the card is (R9456000: on the field at R396's, never the price paid).
    if let Some(range) = filter.and_then(|filter| filter.cost_range) {
        let cost = crate::mana::cost_where_it_stands(state, held);
        if let Some(min) = range.min
            && cost < min
        {
            return false;
        }
        if let Some(max) = range.max
            && cost > max
        {
            return false;
        }
    }
    if filter.and_then(|filter| filter.damaged) == Some(true) && held.damage <= 0 {
        return false;
    }
    if filter.and_then(|filter| filter.plague) == Some(true) && held.counters.plague.unwrap_or(0) <= 0 {
        return false;
    }
    check_allows(
        state,
        filter,
        self_,
        player,
        Some(held),
        &Selection::Instance {
            instance_id: held.id.clone(),
        },
    )
}

/// §10.6: `TargetFilter.check` on the candidate (`None` for a hero or zone); a misspelt name admits nothing.
fn check_allows(
    state: &GameState,
    filter: Option<&TargetFilter>,
    self_: &CardInstance,
    player: PlayerId,
    candidate: Option<&CardInstance>,
    selection: &Selection,
) -> bool {
    let Some(name) = filter.and_then(|filter| filter.check.as_ref()) else {
        return true;
    };
    let script = crate::scripts::script_of(state, self_);
    let Some(check) = script.target_checks.get(name.as_str()) else {
        return false;
    };
    check(TargetCheckArgs {
        state,
        self_,
        player,
        radiant: self_.radiant,
        candidate,
        selection,
    })
}

/// A hero has no type, tags, cost, damage or Plague Counters to filter.
fn hero_allowed(
    state: &GameState,
    filter: Option<&TargetFilter>,
    self_: &CardInstance,
    player: PlayerId,
    selection: &Selection,
) -> bool {
    if let Some(filter) = filter {
        if filter.type_.is_some() || filter.tags.is_some() {
            return false;
        }
        if filter.cost_range.is_some() || filter.damaged == Some(true) || filter.plague == Some(true) {
            return false;
        }
    }
    // R5865204: never one Immune to Spells.
    if let Selection::Hero { player: hero } = selection
        && crate::items::spell_cannot_reach_hero(state, Some(self_), *hero)
    {
        return false;
    }
    check_allows(state, filter, self_, player, None, selection)
}

/// B5 E5, E35, R450: past the filter, a Spell picks none Immune to Spells, a `target` none whose targeting
/// cost (Classic #89) the rest of the hand cannot pay, and (R3554003) on a slashed board a source with a half
/// none across the slash.
fn reachable(
    state: &GameState,
    player: PlayerId,
    card: &CardInstance,
    decl: &TargetDecl,
    candidate: &CardInstance,
) -> bool {
    // R1839000: never a Dormant card.
    if crate::slumber::is_slumbering(candidate) {
        return false;
    }
    if decl.kind == PromptKind::Tribute {
        // R1220: no Untributable card.
        return !crate::query::is_untributable(state, candidate);
    }
    // R3554003: `effects::targets` drops it at resolution.
    if !crate::geometry::reaches(state, Some(card), candidate) {
        return false;
    }
    if crate::restrictions::spell_cannot_reach(state, Some(card), candidate) {
        return false;
    }
    // R4353002: a Spell or Field Spell never targets an Evasive card in play.
    if decl.kind == PromptKind::Target && crate::restrictions::evasive_bars(state, Some(card), candidate) {
        return false;
    }
    // MD-B1, R940: a harmful tribal-tag filter skips an immune card.
    if crate::targeting::target_aim(decl) == crate::wire::TargetAim::Harm {
        let (tags, not_tags) = match decl.filter.as_ref() {
            Some(filter) => (filter.tags.as_deref(), filter.not_tags.as_deref()),
            None => (None, None),
        };
        if crate::restrictions::tribal_hate_cannot_reach(state, candidate, tags, not_tags) {
            return false;
        }
    }
    decl.kind != PromptKind::Target
        || crate::targeting::can_pay_to_target(state, player, candidate, Some(card.id.as_str()))
}

/// The chooser's side first, units by lane, backrow, hand, zones, hero. R90: a unit pick offers a pile's top,
/// never a dormant card (R13) or the card played. None: the play fizzles.
pub fn legal_selections_for(
    state: &GameState,
    player: PlayerId,
    card: &CardInstance,
    decl: &TargetDecl,
) -> Vec<Selection> {
    let filter = decl.filter.as_ref();
    let kinds = pick_kinds_for(decl);
    let mut out: Vec<Selection> = Vec::new();
    let mut offer = |selection: Selection| {
        if !out.contains(&selection) {
            out.push(selection);
        }
    };

    // R4835000: only a permanent it can land on.
    let stacks = stacks_on_target(state, card);
    let on_field = |held: &CardInstance| -> bool {
        card_allowed(state, filter, held, card, player)
            && reachable(state, player, card, decl, held)
            && (!stacks || stackable_target(state, held))
    };

    for side in sides_for(player, decl) {
        for kind in &kinds {
            match kind {
                FilterOf::Unit => {
                    for unit in crate::zones::active_units_of(state, side) {
                        if on_field(unit) {
                            offer(Selection::Instance {
                                instance_id: unit.id.clone(),
                            });
                        }
                    }
                }
                FilterOf::Backrow => {
                    for slot in crate::zones::slots_of(side, Row::Backrow) {
                        let Some(held) = crate::zones::card_at(state, slot) else {
                            continue;
                        };
                        // R1081000: a Unit standing there is no backrow card (§6.1 Animated).
                        if on_field(held) && !crate::zones::is_standing_unit(state, held) {
                            offer(Selection::Instance {
                                instance_id: held.id.clone(),
                            });
                        }
                    }
                    // R4665000: a card lying on a unit zone is backrow, no Unit.
                    for slot in crate::zones::slots_of(side, Row::Units) {
                        if let Some(held) = crate::zones::card_at(state, slot)
                            && crate::zones::lies_on_unit_zone(state, held)
                            && on_field(held)
                        {
                            offer(Selection::Instance {
                                instance_id: held.id.clone(),
                            });
                        }
                    }
                }
                FilterOf::Hand => {
                    // §9.1: only the chooser's own hand.
                    if side != player {
                        continue;
                    }
                    for held in &state.players[player].hand {
                        if held.id == card.id {
                            continue;
                        }
                        if card_allowed(state, filter, held, card, player) {
                            offer(Selection::Instance {
                                instance_id: held.id.clone(),
                            });
                        }
                    }
                }
                FilterOf::Graveyard => {
                    // B5 (Classic #54): graveyards are public (§3); the played card is never in one.
                    for held in &state.players[side].graveyard {
                        if held.id == card.id {
                            continue;
                        }
                        if card_allowed(state, filter, held, card, player) {
                            offer(Selection::Instance {
                                instance_id: held.id.clone(),
                            });
                        }
                    }
                }
                FilterOf::Zone => {
                    let any_zone = filter.and_then(|filter| filter.any_zone) == Some(true);
                    // R8389004: `lockedOk` adds an empty Locked zone a move may enter.
                    let locked_ok = filter.and_then(|filter| filter.locked_ok) == Some(true);
                    for row in BOTH_ROWS {
                        for slot in crate::zones::slots_of(side, row) {
                            // R8341005: `anyZone` takes a filled zone too, never one in a hole.
                            let offered = if any_zone {
                                !crate::geometry::in_hole(state, slot)
                            } else {
                                crate::zones::is_open(state, slot)
                                    || (locked_ok
                                        && crate::zones::is_locked(state, slot)
                                        && crate::zones::takes_move(state, slot)
                                        && !crate::geometry::in_hole(state, slot))
                            };
                            if !offered {
                                continue;
                            }
                            let selection = Selection::Zone {
                                player: slot.player,
                                row: slot.row,
                                lane: slot.lane,
                            };
                            if check_allows(state, filter, card, player, None, &selection) {
                                offer(selection);
                            }
                        }
                    }
                }
                FilterOf::Hero => {
                    let selection = Selection::Hero { player: side };
                    if hero_allowed(state, filter, card, player, &selection) {
                        offer(selection);
                    }
                }
            }
        }
    }

    out
}

/// B5 E5, R450: each flat `targets` pick's declaration if a `target` one (only these owe a cost or are
/// intercepted), else `None` (R90); `declared` is an activation's ability's (B3.2, R384), else the card's.
pub fn targeting_decls_of(
    state: &GameState,
    player: PlayerId,
    card: &CardInstance,
    selections: &[Selection],
    modes: &[String],
    declared: Option<&[TargetDecl]>,
) -> Vec<Option<TargetDecl>> {
    let own;
    let declared: &[TargetDecl] = match declared {
        Some(declared) => declared,
        None => {
            own = declared_targets(state, card);
            &own
        }
    };
    let decls = active_target_decls(declared, modes);
    if decls.is_empty() {
        return selections.iter().map(|_| None).collect();
    }
    let offered: Vec<Vec<Selection>> = decls
        .iter()
        .map(|decl| legal_selections_for(state, player, card, decl))
        .collect();
    let slices = split_selections(&decls, &offered, selections);
    slices
        .iter()
        .enumerate()
        .flat_map(|(index, slice)| {
            let decl = decls.get(index);
            slice.iter().map(move |_| match decl {
                Some(decl) if decl.kind == PromptKind::Target => Some(decl.clone()),
                _ => None,
            })
        })
        .collect()
}

/// B5 E5, R450: the discards its targets cost (Classic #89), against the resolving face (R214) or an
/// activation's ability.
pub fn targeting_discards_required(
    state: &GameState,
    player: PlayerId,
    card: &CardInstance,
    selections: &[Selection],
    modes: &[String],
    declared: Option<&[TargetDecl]>,
) -> i32 {
    // Costs first: nearly every pick costs nothing, and then no declaration needs listing.
    let costs: Vec<i32> = selections
        .iter()
        .map(|selection| match selection {
            Selection::Instance { instance_id } => crate::state::find_instance(state, instance_id)
                .map_or(0, |candidate| {
                    crate::targeting::targeting_discards_of(state, candidate)
                }),
            _ => 0,
        })
        .collect();
    if costs.iter().all(|cost| *cost == 0) {
        return 0;
    }
    targeting_decls_of(state, player, card, selections, modes, declared)
        .iter()
        .zip(costs)
        .filter(|(decl, _)| decl.is_some())
        .map(|(_, cost)| cost)
        .sum()
}

/// Classic #33, R450: whether `interceptor`, as summoned at `giga::summon_anchor` (R4990000), fits, or the
/// pick stays.
pub fn interceptor_fits_decl(
    state: &GameState,
    player: PlayerId,
    card: &CardInstance,
    decl: &TargetDecl,
    interceptor: &CardInstance,
) -> bool {
    let defender = interceptor.controller;
    if !sides_for(player, decl).contains(&defender) || !pick_kinds_for(decl).contains(&FilterOf::Unit) {
        return false;
    }
    let Some(zone) = crate::giga::summon_anchor(state, defender, interceptor) else {
        return false;
    };
    let probe = CardInstance {
        zone: Zone::Field {
            player: defender,
            row: Row::Units,
            lane: zone.lane,
        },
        ..interceptor.clone()
    };
    card_allowed(state, decl.filter.as_ref(), &probe, card, player)
        && !crate::restrictions::spell_cannot_reach(state, Some(card), &probe)
        // R4353002: nor to an Evasive one the source bars.
        && !(decl.kind == PromptKind::Target && crate::restrictions::evasive_bars(state, Some(card), &probe))
        // MD-B1, R940: nor, for a harmful tribal filter, to an immune interceptor.
        && !(crate::targeting::target_aim(decl) == crate::wire::TargetAim::Harm
            && {
                let (tags, not_tags) = match decl.filter.as_ref() {
                    Some(filter) => (filter.tags.as_deref(), filter.not_tags.as_deref()),
                    None => (None, None),
                };
                crate::restrictions::tribal_hate_cannot_reach(state, &probe, tags, not_tags)
            })
}

// R90: reading the flat list, and enumerating it

/// R90: its minimum, or the board's offer if less (an unsatisfiable one takes none; the next keeps its slot);
/// the last takes the rest.
fn take_for(decl: &TargetDecl, offered: usize) -> usize {
    at_most(decl.min, offered)
}

/// R703: bars listing (`subsets_for`) and acceptance (`refuse_targets`) instead of fizzling (R90).
pub(crate) fn unmet_requirement(decl: &TargetDecl, offered: usize) -> bool {
    decl.required == Some(true) && (offered as i64) < i64::from(decl.min)
}

/// R90: one slice per declaration, in order, against what each is offered now; a fused card's per ingredient
/// (R102).
pub fn selections_per_declaration(
    state: &GameState,
    player: PlayerId,
    card: &CardInstance,
    decls: &[TargetDecl],
    selections: &[Selection],
) -> Vec<Vec<Selection>> {
    let offered: Vec<Vec<Selection>> = decls
        .iter()
        .map(|decl| legal_selections_for(state, player, card, decl))
        .collect();
    split_selections(decls, &offered, selections)
}

/// R90, R102: the play's split in Cry `data`, so a fused card's ingredients resolve with §10.5 step 1's
/// slices, not step 5's board (which may offer the played card).
pub const DECLARATION_SLICES_KEY: &str = "__declarationSlices";

/// Each active declaration's take now (R90).
pub fn declaration_slices(
    state: &GameState,
    player: PlayerId,
    card: &CardInstance,
    selections: &[Selection],
    modes: &[String],
) -> Vec<usize> {
    let decls = active_target_decls(&declared_targets(state, card), modes);
    let offered: Vec<Vec<Selection>> = decls
        .iter()
        .map(|decl| legal_selections_for(state, player, card, decl))
        .collect();
    split_selections(&decls, &offered, selections)
        .iter()
        .map(Vec::len)
        .collect()
}

/// The lengths, each a number back through JSON (SURFACE §4.4.10).
pub fn stored_declaration_slices(data: &IndexMap<String, Value>) -> Option<Vec<usize>> {
    let raw = data.get(DECLARATION_SLICES_KEY)?.as_array()?;
    raw.iter()
        .map(|value| value.as_f64().map(|n| n.max(0.0) as usize))
        .collect()
}

/// R221, R90: picks per declaration in offer order (step 1 accepts any listing of an offered set), unnamed
/// picks last; `target_decls` defaults to the card's own.
pub fn in_declared_order(
    state: &GameState,
    player: PlayerId,
    card: &CardInstance,
    selections: &[Selection],
    modes: &[String],
    target_decls: Option<&[TargetDecl]>,
) -> Vec<Selection> {
    let own;
    let target_decls: &[TargetDecl] = match target_decls {
        Some(target_decls) => target_decls,
        None => {
            own = declared_targets(state, card);
            &own
        }
    };
    let decls = active_target_decls(target_decls, modes);
    if decls.is_empty() {
        return selections.to_vec();
    }
    let offered: Vec<Vec<Selection>> = decls
        .iter()
        .map(|decl| legal_selections_for(state, player, card, decl))
        .collect();
    let mut out: Vec<Selection> = Vec::new();
    for (index, slice) in split_selections(&decls, &offered, selections)
        .into_iter()
        .enumerate()
    {
        let order: Vec<String> = offered
            .get(index)
            .map(|options| options.iter().map(crate::prompts::option_key).collect())
            .unwrap_or_default();
        let rank = |selection: &Selection| -> usize {
            let key = crate::prompts::option_key(selection);
            order
                .iter()
                .position(|offered| *offered == key)
                .unwrap_or(usize::MAX)
        };
        let mut entries: Vec<(Selection, usize, usize)> = slice
            .into_iter()
            .enumerate()
            .map(|(at, selection)| {
                let ranked = rank(&selection);
                (selection, at, ranked)
            })
            .collect();
        // Stable: rank, then listing order (SURFACE §4.4.1).
        entries.sort_by(|a, b| a.2.cmp(&b.2).then(a.1.cmp(&b.1)));
        out.extend(entries.into_iter().map(|(selection, _, _)| selection));
    }
    out
}

/// R123: an `amount` `tribute` declaration is one Tribute in `tributes` (paid at §10.5 step 2) and `targets`
/// (script picks): each pick tributed, perhaps fewer (§3.2's Sheep). True with none.
fn tribute_picks_agree(
    state: &GameState,
    player: PlayerId,
    card: &CardInstance,
    selections: &[Selection],
    modes: &[String],
    tributes: &[String],
) -> bool {
    let decls = active_target_decls(&declared_targets(state, card), modes);
    let Some(at) = decls
        .iter()
        .position(|decl| decl.kind == PromptKind::Tribute && decl.amount.is_some())
    else {
        return true;
    };
    let offered: Vec<Vec<Selection>> = decls
        .iter()
        .map(|decl| legal_selections_for(state, player, card, decl))
        .collect();
    let slice = split_selections(&decls, &offered, selections)
        .into_iter()
        .nth(at)
        .unwrap_or_default();
    let paid: IndexSet<&String> = tributes.iter().collect();
    slice.iter().all(|selection| match selection {
        Selection::Instance { instance_id } => paid.contains(instance_id),
        _ => false,
    })
}

/// A Tribute in both lists (R123).
fn declares_bound_tribute(state: &GameState, card: &CardInstance) -> bool {
    declared_targets(state, card)
        .iter()
        .any(|decl| decl.kind == PromptKind::Tribute && decl.amount.is_some())
}

fn split_selections(
    decls: &[TargetDecl],
    offered: &[Vec<Selection>],
    selections: &[Selection],
) -> Vec<Vec<Selection>> {
    let mut out: Vec<Vec<Selection>> = Vec::new();
    let mut at = 0usize;
    for (index, decl) in decls.iter().enumerate() {
        if index == decls.len() - 1 {
            out.push(selections[at.min(selections.len())..].to_vec());
            at = selections.len();
            continue;
        }
        let available = offered.get(index).map_or(0, Vec::len);
        let take = take_for(decl, available).min(selections.len().saturating_sub(at));
        out.push(selections[at..at + take].to_vec());
        at += take;
    }
    out
}

/// Subsets by size then index, to R90's bound, and whether any dropped; none for an unsatisfiable needed pick
/// (R703).
fn subsets_for(options: &[Selection], decl: &TargetDecl, is_last: bool) -> (Vec<Vec<Selection>>, bool) {
    // R90's bound plus one, to see a drop.
    const SEEN: usize = MAX_CHOICE_COMBINATIONS + 1;
    if unmet_requirement(decl, options.len()) {
        return (Vec::new(), false);
    }
    let low = take_for(decl, options.len());
    let high = if is_last {
        at_most(decl.max, options.len())
    } else {
        low
    };
    let mut out: Vec<Vec<Selection>> = Vec::new();

    fn walk(
        options: &[Selection],
        size: usize,
        from: usize,
        picked: &mut Vec<Selection>,
        out: &mut Vec<Vec<Selection>>,
    ) {
        if out.len() >= SEEN {
            return;
        }
        if picked.len() == size {
            out.push(picked.clone());
            return;
        }
        for at in from..options.len() {
            picked.push(options[at].clone());
            walk(options, size, at + 1, picked, out);
            picked.pop();
            if out.len() >= SEEN {
                return;
            }
        }
    }

    let mut size = low;
    while size <= high {
        let mut picked: Vec<Selection> = Vec::new();
        walk(options, size, 0, &mut picked, &mut out);
        if out.len() >= SEEN {
            break;
        }
        size += 1;
    }

    let truncated = out.len() > MAX_CHOICE_COMBINATIONS;
    out.truncate(MAX_CHOICE_COMBINATIONS);
    (out, truncated)
}

/// The cross of lists, first varying slowest, and whether `cap` dropped any (R90): combinations, never a
/// pick, as the first offer every item of every list (rule 7: clients play only listed actions).
fn cross_product<T: Clone>(lists: &[Vec<T>], cap: usize) -> (Vec<Vec<T>>, bool) {
    if lists.iter().any(Vec::is_empty) {
        return (Vec::new(), false);
    }
    let total = lists
        .iter()
        .fold(1usize, |product, list| product.saturating_mul(list.len()));
    let mut out: Vec<Vec<T>> = Vec::new();
    let mut kept: IndexSet<String> = IndexSet::new();
    let mut keep = |indices: &[usize], out: &mut Vec<Vec<T>>| {
        let key = indices
            .iter()
            .map(usize::to_string)
            .collect::<Vec<String>>()
            .join(",");
        if kept.contains(&key) || out.len() >= cap {
            return;
        }
        kept.insert(key);
        out.push(
            indices
                .iter()
                .enumerate()
                .map(|(at, index)| lists[at][*index].clone())
                .collect(),
        );
    };
    if total > cap {
        let width = lists.iter().map(Vec::len).max().unwrap_or(0);
        for place in 0..width {
            let indices: Vec<usize> = lists.iter().map(|list| place % list.len()).collect();
            keep(&indices, &mut out);
        }
    }
    // Then an odometer, last wheel fastest.
    let mut wheel: Vec<usize> = vec![0; lists.len()];
    loop {
        if out.len() >= cap {
            break;
        }
        keep(&wheel, &mut out);
        let mut at: isize = wheel.len() as isize - 1;
        while at >= 0 {
            let index = at as usize;
            let length = lists[index].len();
            wheel[index] = (wheel[index] + 1) % length;
            if wheel[index] != 0 {
                break;
            }
            at -= 1;
        }
        if at < 0 {
            break;
        }
    }
    (out, total > cap)
}

/// R90: answer groups (one per `forModes` choice) under one bound: all if they fit, else round-robin so every
/// mode choice keeps some; and whether any dropped.
fn interleaved<T: Clone>(groups: &[Vec<T>], cap: usize) -> (Vec<T>, bool) {
    let total: usize = groups.iter().map(Vec::len).sum();
    if total <= cap {
        return (groups.iter().flatten().cloned().collect(), false);
    }
    let mut out: Vec<T> = Vec::new();
    let mut round = 0usize;
    while out.len() < cap {
        let mut any = false;
        for group in groups {
            let Some(item) = group.get(round) else {
                continue;
            };
            any = true;
            out.push(item.clone());
            if out.len() >= cap {
                break;
            }
        }
        if !any {
            break;
        }
        round += 1;
    }
    (out, true)
}

/// Combinations under R90's bound.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct ListedChoices {
    /// The combinations, in order.
    pub combos: Vec<PlayChoices>,
    /// The first `combos` still offer every pick (R90). False when `combos` is empty.
    pub truncated: bool,
}

/// R90: every legal combination up to `MAX_CHOICE_COMBINATIONS`, the first declaration slowest; declaring
/// nothing yields one empty answer, so the card is offered. `declared` defaults to the card's own.
pub fn play_choice_combinations(
    state: &GameState,
    player: PlayerId,
    card: &CardInstance,
    declared: Option<&DeclaredChoices>,
) -> Vec<PlayChoices> {
    listed_play_choices(state, player, card, declared).combos
}

/// `play_choice_combinations`, and whether R90's bound cut it.
pub fn listed_play_choices(
    state: &GameState,
    player: PlayerId,
    card: &CardInstance,
    declared: Option<&DeclaredChoices>,
) -> ListedChoices {
    let target_decls: Vec<TargetDecl> = match declared {
        Some(declared) => declared.targets.clone(),
        None => declared_targets(state, card),
    };
    let mode_decls: Vec<ModeDecl> = match declared {
        Some(declared) => declared.modes.clone(),
        None => declared_modes(state, card),
    };
    // R1851000: a failed play gate leaves no combination.
    if declared.is_none() && !play_allowed(state, player, card) {
        return ListedChoices {
            combos: Vec::new(),
            truncated: false,
        };
    }
    if target_decls.is_empty() && mode_decls.is_empty() {
        return ListedChoices {
            combos: vec![PlayChoices::default()],
            truncated: false,
        };
    }

    let target_combos_for = |decls: &[TargetDecl]| -> (Vec<Vec<Selection>>, bool) {
        let mut subsets_cut = false;
        let per_decl: Vec<Vec<Vec<Selection>>> = decls
            .iter()
            .enumerate()
            .map(|(index, decl)| {
                let (subsets, cut) = subsets_for(
                    &legal_selections_for(state, player, card, decl),
                    decl,
                    index == decls.len() - 1,
                );
                subsets_cut |= cut;
                subsets
            })
            .collect();
        let (crossed, cross_cut) = cross_product(&per_decl, MAX_CHOICE_COMBINATIONS);
        let truncated = !crossed.is_empty() && (subsets_cut || cross_cut);
        (
            crossed
                .into_iter()
                .map(|slices| slices.into_iter().flatten().collect())
                .collect(),
            truncated,
        )
    };
    // R831008: only options allowed now; a mode left with none drops the card.
    let mode_option_lists: Vec<Vec<String>> = mode_decls
        .iter()
        .map(|decl| {
            decl.options
                .iter()
                .filter(|option| declared.is_some() || mode_option_allowed(state, player, card, option))
                .cloned()
                .collect()
        })
        .collect();
    let (mode_combos, modes_cut) = cross_product(&mode_option_lists, MAX_CHOICE_COMBINATIONS);

    if targets_follow_modes(&target_decls) {
        // `forModes`: each mode choice with its own targets (R90).
        let mode_choices: Vec<Vec<String>> = if mode_decls.is_empty() {
            vec![Vec::new()]
        } else {
            mode_combos
        };
        let mut targets_cut = false;
        let groups: Vec<Vec<PlayChoices>> = mode_choices
            .into_iter()
            .map(|modes| {
                let active = active_target_decls(&target_decls, &modes);
                let answers: Vec<Option<Vec<Selection>>> = if active.is_empty() {
                    vec![None]
                } else {
                    let (combos, cut) = target_combos_for(&active);
                    targets_cut |= cut;
                    combos.into_iter().map(Some).collect()
                };
                answers
                    .into_iter()
                    .map(|targets| PlayChoices {
                        targets,
                        modes: if mode_decls.is_empty() {
                            None
                        } else {
                            Some(modes.clone())
                        },
                    })
                    .collect()
            })
            .collect();
        let (combos, interleave_cut) = interleaved(&groups, MAX_CHOICE_COMBINATIONS);
        let truncated = !combos.is_empty() && (modes_cut || targets_cut || interleave_cut);
        return ListedChoices { combos, truncated };
    }

    let (target_answers, targets_cut) = if target_decls.is_empty() {
        (vec![None], false)
    } else {
        let (combos, cut) = target_combos_for(&target_decls);
        (
            combos
                .into_iter()
                .map(Some)
                .collect::<Vec<Option<Vec<Selection>>>>(),
            cut,
        )
    };
    let mode_answers: Vec<Option<Vec<String>>> = if mode_decls.is_empty() {
        vec![None]
    } else {
        mode_combos.into_iter().map(Some).collect()
    };

    // Crossed by index; answers read back.
    let index_lists: Vec<Vec<usize>> = vec![
        (0..target_answers.len()).collect(),
        (0..mode_answers.len()).collect(),
    ];
    let (pairs, pairs_cut) = cross_product(&index_lists, MAX_CHOICE_COMBINATIONS);
    let truncated = !pairs.is_empty() && (targets_cut || modes_cut || pairs_cut);
    ListedChoices {
        combos: pairs
            .into_iter()
            .map(|pair| PlayChoices {
                targets: target_answers[pair[0]].clone(),
                modes: mode_answers[pair[1]].clone(),
            })
            .collect(),
        truncated,
    }
}

/// R81's five choice kinds crossed, unpayable prices skipped.
pub fn play_actions_for(state: &GameState, player: PlayerId, card: &CardInstance) -> Vec<PlayAction> {
    // R2533000: only the tutorial's cards for a seat held to them.
    if crate::state::barred_from_play(state, player, card) {
        return Vec::new();
    }
    // R1223, R3548004: credit or infinite mana affords; R1180004: health-priced Spells need no mana, except
    // face-down (a Trap's).
    let health = crate::mana::health_priced(state, card);
    let mut out = priced_play_actions(state, player, card, |_, cost| {
        if health || crate::credit::can_pay(state, player, cost) {
            vec![PlayPayment::default()]
        } else {
            Vec::new()
        }
    });
    out.extend(face_down_play_actions(state, player, card, |cost| {
        if crate::credit::can_pay(state, player, cost) {
            vec![PlayPayment::default()]
        } else {
            Vec::new()
        }
    }));
    out
}

/// #992, R90, §10.8: the view's `choicesTruncated`: R90's bound cut this card's plays, while plays list
/// (§10.2, R211, R265), at a payable price, one face-up.
pub fn hand_play_choices_truncated(state: &GameState, player: PlayerId, card: &CardInstance) -> bool {
    if state.result.is_some()
        || state.pending.is_some()
        || state.mulligan.is_some()
        || state.active != player
        || state.phase != Phase::Main
    {
        return false;
    }
    // R1180004, R3548004: health or infinite mana pays.
    let health = crate::mana::health_priced(state, card);
    let cut_prices: Vec<PlayPrice> = play_prices(state, player, card)
        .into_iter()
        .filter(|price| {
            (health || crate::credit::can_pay(state, player, price.cost))
                && listed_play_choices(
                    state,
                    player,
                    &resolving_face(
                        state,
                        player,
                        &stamped_for_play(state, card, price.x, price.embiggen),
                        price.cost,
                    ),
                    None,
                )
                .truncated
        })
        .collect();
    // Face-down plays carry no choices (R783004); a price listing no play has no cut.
    !cut_prices.is_empty()
        && play_actions_for(state, player, card).iter().any(|play| {
            play.face_down.is_none()
                && cut_prices
                    .iter()
                    .any(|price| price.x == play.x && price.embiggen == play.embiggen)
        })
}

/// R90, R8353002: whether the bound cut a graveyard card's plays (E11, R454): one listing some play, at any
/// price, payable or not, so a cut is never missed.
pub fn graveyard_play_choices_truncated(state: &GameState, player: PlayerId, card: &CardInstance) -> bool {
    if graveyard_play_actions_for(state, player, card).is_empty() {
        return false;
    }
    play_prices(state, player, card).into_iter().any(|price| {
        listed_play_choices(
            state,
            player,
            &resolving_face(
                state,
                player,
                &stamped_for_play(state, card, price.x, price.embiggen),
                price.cost,
            ),
            None,
        )
        .truncated
    })
}

/// R783004: `play`s of a Cloaked hand card, no targets or modes; a Spell resolving as set (R3806000) needs
/// its picks (R703). R10232002: and of one an aura may replace.
fn face_down_play_actions(
    state: &GameState,
    player: PlayerId,
    card: &CardInstance,
    payments: impl Fn(i32) -> Vec<PlayPayment>,
) -> Vec<PlayAction> {
    let mut out: Vec<PlayAction> = Vec::new();
    for (_, reveal) in crate::alt_play::face_down_options(state, card, false) {
        let probe = crate::alt_play::face_down_form(state, card, reveal);
        for price in play_prices(state, player, &probe) {
            if set_resolution_blocked(state, player, card, price.x, price.embiggen) {
                continue;
            }
            let paid = payments(price.cost);
            if paid.is_empty() {
                continue;
            }
            // R3546002: zones at the embiggened size.
            let zones = crate::alt_play::face_down_zones(state, player, &price.probe, reveal);
            // R783004: a Cloaked card pays its own price, Tribute included.
            let tribute_probe = if chooses_tribute_x(state, card) {
                &price.probe
            } else {
                &probe
            };
            for tributes in &legal_tribute_sets(state, player, tribute_probe) {
                for &zone in &zones {
                    for payment in &paid {
                        out.push(PlayAction {
                            instance_id: card.id.clone(),
                            zone: Some(zone),
                            x: price.x,
                            embiggen: price.embiggen,
                            equip: None,
                            tributes: if tributes.is_empty() {
                                None
                            } else {
                                Some(tributes.clone())
                            },
                            targets: None,
                            modes: None,
                            plague: payment.plague.clone(),
                            face_down: Some(reveal),
                        });
                    }
                }
            }
        }
    }
    out
}

/// R3806000, R703: resolving as set at this X and embiggen, a needed declaration would be unpickable or its
/// gate fail: neither listed nor accepted.
fn set_resolution_blocked(
    state: &GameState,
    player: PlayerId,
    card: &CardInstance,
    x: Option<i32>,
    embiggen: Option<bool>,
) -> bool {
    crate::alt_play::resolves_as_set(state, player, card)
        && !crate::alt_play::spell_text_can_resolve(
            state,
            player,
            &stamped_for_play(state, card, x, embiggen),
        )
}

/// E11, R454: crossed as a hand card's, per way a permission pays.
pub fn graveyard_play_actions_for(
    state: &GameState,
    player: PlayerId,
    card: &CardInstance,
) -> Vec<PlayAction> {
    if !crate::graveyard_play::playable_from_graveyard(state, card)
        || card.zone.player() != player
        // R2533000: nor from the graveyard.
        || crate::state::barred_from_play(state, player, card)
    {
        return Vec::new();
    }
    // R4285000: stamped, as a Plague payment meets the price before Flashback's floor.
    priced_play_actions(state, player, card, |probe, price| {
        crate::graveyard_play::graveyard_payments_for(state, player, probe, price)
    })
}

/// One X and embiggen price (R65).
struct PlayPrice {
    x: Option<i32>,
    embiggen: Option<bool>,
    probe: CardInstance,
    cost: i32,
}

/// R65: X outermost, banned (R455) included.
fn every_play_price(state: &GameState, player: PlayerId, card: &CardInstance) -> Vec<PlayPrice> {
    let x_values: Vec<Option<i32>> = if chooses_x(state, card) {
        legal_x_values(state, player, card)
            .into_iter()
            .map(Some)
            .collect()
    } else if chooses_tribute_x(state, card) {
        tribute_x_values(state, player, card)
            .into_iter()
            .map(Some)
            .collect()
    } else {
        vec![None]
    };
    let embiggens: Vec<Option<bool>> = if has_dearer_price(state, card) {
        legal_embiggen_choices(state, card)
            .into_iter()
            .map(Some)
            .collect()
    } else {
        vec![None]
    };
    let mut out: Vec<PlayPrice> = Vec::new();
    for x in &x_values {
        for embiggen in &embiggens {
            let probe = CardInstance {
                x: x.or(card.x),
                embiggened: embiggen.or(card.embiggened),
                ..card.clone()
            };
            let cost = crate::mana::play_cost(state, &probe);
            out.push(PlayPrice {
                x: *x,
                embiggen: *embiggen,
                probe,
                cost,
            });
        }
    }
    out
}

/// R65, R455: every unbanned price, before payment.
fn play_prices(state: &GameState, player: PlayerId, card: &CardInstance) -> Vec<PlayPrice> {
    every_play_price(state, player, card)
        .into_iter()
        .filter(|price| crate::cost_rules::why_play_banned(state, player, &price.probe, price.cost).is_ok())
        .collect()
}

/// R667: costs payable now, whatever mana is left.
pub fn offered_play_costs(state: &GameState, player: PlayerId, card: &CardInstance) -> Vec<i32> {
    play_prices(state, player, card)
        .into_iter()
        .map(|price| price.cost)
        .collect::<IndexSet<i32>>()
        .into_iter()
        .collect()
}

/// R979000, §10.8: why a hand card cannot be played now, as `UnitView.attack_reason` (R849000) for attacks;
/// `None` if a play lists or nothing refuses. Branches read what `legal_actions` and §10.5 step 1 call, so
/// reason and listing agree. First of: ban (R455), price, zone, Tribute, choices, choices' costs (R2975000);
/// price first, since refused at every price is refused whatever the board.
pub fn why_hand_card_unplayable(state: &GameState, player: PlayerId, card: &CardInstance) -> Option<String> {
    // R1223, R3548004: credit and infinite mana pay; R1180004: a health-priced Spell needs no mana.
    let health = crate::mana::health_priced(state, card);
    why_unplayable(
        state,
        player,
        card,
        |_, cost| health || crate::credit::can_pay(state, player, cost),
        |_, cost| {
            crate::credit::why_unaffordable(state, card, cost)
                .err()
                .map(|error| error.message)
        },
    )
}

/// R979000, R1571000: that order for any source; `refuse_price` words an unpayable price, given the stamped
/// probe and price.
fn why_unplayable(
    state: &GameState,
    player: PlayerId,
    card: &CardInstance,
    payable: impl Fn(&CardInstance, i32) -> bool,
    refuse_price: impl Fn(&CardInstance, i32) -> Option<String>,
) -> Option<String> {
    // (a) Ban: every price banned (R455).
    let every = every_play_price(state, player, card);
    let mut banned = 0;
    let mut ban_message: Option<String> = None;
    for price in &every {
        if let Err(error) = crate::cost_rules::why_play_banned(state, player, &price.probe, price.cost) {
            banned += 1;
            ban_message.get_or_insert(error.message);
        }
    }
    if !every.is_empty() && banned == every.len() {
        return ban_message;
    }
    // (b) Price: an X card without legal X names its smallest refusal (R348); else the cheapest unpayable
    // price; none unbanned means no legal X (#7162).
    let prices = play_prices(state, player, card);
    if prices.is_empty() && chooses_tribute_x(state, card) {
        // R7203032: no Tribute X is payable (R979000).
        if let Err(error) = refuse_tributes(state, player, card, None) {
            return Some(error.message);
        }
    }
    if prices.is_empty() {
        // R2975000: held to the most X, as step 1's refuse_x; a copier's is what its price leaves (B5 E14,
        // R545).
        let least = least_x(state, card);
        return why_x_refused_from(state, player, least, None, least)
            .and_then(|()| why_x_refused_from(state, player, least, Some(most_x(state, player, card)), least))
            .err()
            .map(|error| error.message);
    }
    let Some(cheapest) = prices
        .iter()
        .filter(|price| payable(&price.probe, price.cost))
        .min_by_key(|price| price.cost)
    else {
        let cheapest = prices.iter().min_by_key(|price| price.cost)?;
        return refuse_price(&cheapest.probe, cheapest.cost);
    };
    let tribute_sets = legal_tribute_sets(state, player, card);
    // (c) Zone: no payable Tribute set leaves an open, emptied (R391) or Equip host zone (R1086, on this
    // price's probe).
    if needs_zone(state, card) {
        let sets: Vec<&[String]> = if tribute_sets.is_empty() {
            vec![&[]]
        } else {
            tribute_sets.iter().map(Vec::as_slice).collect()
        };
        let nowhere = sets.iter().all(|tributes| {
            // R3546002: on this price's probe, so "Embiggen: GIGA" refuses at its embiggened size.
            default_zone_for(state, player, &cheapest.probe, tributes).is_none()
                && legal_zones_for(state, player, &cheapest.probe, tributes).is_empty()
                && legal_equip_zones_for(state, player, &cheapest.probe, tributes).is_empty()
                // R5238002: or the other side, for an either-side card.
                && other_side_zones_for(state, player, &cheapest.probe).is_empty()
        });
        if nowhere {
            // R3546002: so a card payable only as an embiggened GIGA says why.
            return refuse_zone(state, player, &cheapest.probe, None, &[])
                .err()
                .map(|error| error.message);
        }
    }
    // (d) Tribute: unpayable (§6.3).
    if tribute_sets.is_empty() {
        return refuse_tributes(state, player, card, None)
            .err()
            .map(|error| error.message);
    }
    // (e) Choices: the cheapest price's resolving face declares what the board cannot answer (R703, R831008,
    // R1851000); probing the listing's default (this price, zone, first Tribute set, no picks) gives §10.5
    // step 1's refusal.
    // R3546002: stamped, so embiggened here too.
    let stamped = stamped_for_play(state, card, cheapest.x, cheapest.embiggen);
    let face = resolving_face(state, player, &stamped, cheapest.cost);
    let combos = play_choice_combinations(state, player, &face, None);
    let paid: &[String] = tribute_sets.first().map(Vec::as_slice).unwrap_or(&[]);
    // R979000 (#7334): a listed zone, as (c) found one: the default, else the first plain zone (a Stack
    // card's occupied one, a carrier's, §6.2, R446), Equip host (R1086) or other-side zone (R5238002), so a
    // full row's Stack unit is not probed zoneless.
    let (zone, equip) = if needs_zone(state, card) {
        default_zone_for(state, player, &stamped, paid)
            .map(|slot| ZoneChoice {
                row: slot.row,
                lane: slot.lane,
                player: None,
                place: None,
            })
            .or_else(|| legal_zones_for(state, player, &stamped, paid).into_iter().next())
            .map(|zone| (Some(zone), None))
            .or_else(|| {
                legal_equip_zones_for(state, player, &stamped, paid)
                    .into_iter()
                    .next()
                    .map(|zone| (Some(zone), Some(true)))
            })
            .or_else(|| {
                other_side_zones_for(state, player, &stamped)
                    .into_iter()
                    .next()
                    .map(|zone| (Some(zone), None))
            })
            .unwrap_or((None, None))
    } else {
        (None, None)
    };
    let probe = PlayAction {
        instance_id: card.id.clone(),
        zone,
        x: cheapest.x,
        embiggen: cheapest.embiggen,
        equip,
        tributes: if paid.is_empty() {
            None
        } else {
            Some(paid.to_vec())
        },
        targets: None,
        modes: None,
        plague: None,
        face_down: None,
    };
    if combos.is_empty() {
        return why_choices_refused(state, player, card, &probe)
            .err()
            .map(|error| error.message);
    }
    // (f) Choice costs (R2975000): the listing drops combinations whose discards the hand cannot pay (R682)
    // or whose Tribute pick is untributed (R123); unless §10.5 step 1 accepts one, give the first's refusal.
    let mut refusal: Option<String> = None;
    for choices in &combos {
        let picked = PlayAction {
            targets: choices.targets.clone(),
            modes: choices.modes.clone(),
            ..probe.clone()
        };
        match why_choices_refused(state, player, card, &picked) {
            Ok(()) => return None,
            Err(error) => {
                refusal.get_or_insert(error.message);
            }
        }
    }
    refusal
}

/// R1571000, §10.8: R979000's refusal for a permitted card in the player's own graveyard; else `None`.
pub fn why_graveyard_card_unplayable(
    state: &GameState,
    player: PlayerId,
    card: &CardInstance,
) -> Option<String> {
    if !crate::graveyard_play::playable_from_graveyard(state, card) || card.zone.player() != player {
        return None;
    }
    why_unplayable(
        state,
        player,
        card,
        |probe, cost| !crate::graveyard_play::graveyard_payments_for(state, player, probe, cost).is_empty(),
        |probe, cost| crate::graveyard_play::why_graveyard_price_unpaid(state, player, probe, cost),
    )
}

/// R1200 (ME-RANDOMTARGETS): the face §10.5 step 1 reads.
pub fn face_for_action(
    state: &GameState,
    player: PlayerId,
    card: &CardInstance,
    action: &PlayAction,
) -> CardInstance {
    resolving_face(
        state,
        player,
        &stamped_for_play(state, card, action.x, action.embiggen),
        cost_with(state, card, action.x, action.embiggen),
    )
}

/// R1200 (ME-RANDOMTARGETS): picks less `target` slices, as offered while a Mayor acts, cut by
/// `split_selections` so the draw inverts them; `None` if empty.
pub fn without_target_picks(
    state: &GameState,
    player: PlayerId,
    card: &CardInstance,
    decls: &[TargetDecl],
    targets: &[Selection],
    modes: &[String],
) -> Option<Vec<Selection>> {
    let active = active_target_decls(decls, modes);
    let offered: Vec<Vec<Selection>> = active
        .iter()
        .map(|decl| legal_selections_for(state, player, card, decl))
        .collect();
    let kept: Vec<Selection> = split_selections(&active, &offered, targets)
        .into_iter()
        .enumerate()
        .filter(|(index, _)| active[*index].kind != PromptKind::Target)
        .flat_map(|(_, slice)| slice)
        .collect();
    if kept.is_empty() { None } else { Some(kept) }
}

/// R1200 (ME-RANDOMTARGETS): refill a stripped play's targets, each `target` declaration's picks drawn at
/// random within `subsets_for`'s bounds so it splits as listed, others taking their slice of the given picks;
/// leftovers refuse (no named target while a Mayor acts).
pub fn with_drawn_target_picks(
    state: &GameState,
    rng: &mut Rng,
    player: PlayerId,
    card: &CardInstance,
    decls: &[TargetDecl],
    given: &[Selection],
    modes: &[String],
) -> Result<Vec<Selection>, EngineError> {
    let active = active_target_decls(decls, modes);
    let offered: Vec<Vec<Selection>> = active
        .iter()
        .map(|decl| legal_selections_for(state, player, card, decl))
        .collect();
    let mut out: Vec<Selection> = Vec::new();
    let mut at = 0usize;
    for (index, decl) in active.iter().enumerate() {
        let is_last = index + 1 == active.len();
        if decl.kind == PromptKind::Target {
            let options = &offered[index];
            let low = take_for(decl, options.len()) as i32;
            let high = if is_last {
                at_most(decl.max, options.len()) as i32
            } else {
                low
            };
            let drawn = crate::random_targets::draw_picks(
                state,
                rng,
                player,
                options,
                low,
                high,
                crate::targeting::target_aim(decl),
            );
            // I22: the fuzz monitor checks this draw.
            #[cfg(feature = "testkit")]
            crate::testkit::seams::record_target_draw(
                state,
                Some(card),
                player,
                crate::testkit::seams::TargetDrawBy::Mayor,
                &drawn,
            );
            out.extend(drawn);
            continue;
        }
        let rest = &given[at.min(given.len())..];
        if is_last {
            out.extend_from_slice(rest);
            at = given.len();
            continue;
        }
        let take = take_for(decl, offered[index].len()).min(rest.len());
        out.extend_from_slice(&rest[..take]);
        at += take;
    }
    if at != given.len() {
        return Err(EngineError::new("targets are drawn at random while a Mayor acts"));
    }
    Ok(out)
}

/// R81, R90's enumeration: `payments` maps a stamped probe and price to ways to pay (none: unoffered; `{}`:
/// mana alone; maybe Plague Counters, `graveyard_play.rs`). R455: no banned price. R391: a Tribute set pairs
/// only with zones it leaves open.
pub fn priced_play_actions(
    state: &GameState,
    player: PlayerId,
    card: &CardInstance,
    payments: impl Fn(&CardInstance, i32) -> Vec<PlayPayment>,
) -> Vec<PlayAction> {
    let mut out: Vec<PlayAction> = Vec::new();
    // Read once, for the first price that can be paid.
    let tribute_sets = OnceCell::new();
    // R1200: read once; nothing below changes it.
    let mut random: Option<bool> = None;

    for PlayPrice {
        x,
        embiggen,
        probe,
        cost,
    } in play_prices(state, player, card)
    {
        let paid = payments(&probe, cost);
        if paid.is_empty() {
            continue;
        }
        // R214: step 5's face at this price (#64, R1181002).
        let face = resolving_face(state, player, &stamped_for_play(state, card, x, embiggen), cost);
        let bound = declares_bound_tribute(state, &face);
        // #1889: payable choices ignore Tribute set and zone, so list once per price with a zone.
        let mut payable: Option<Vec<PlayChoices>> = None;
        // R5865400: a Mighty Tribute premium pays its own sets.
        let premium_sets;
        let sets = if crate::heroic::mighty_tribute(state, &probe) > 0 || chooses_tribute_x(state, card) {
            premium_sets = legal_tribute_sets(state, player, &probe);
            &premium_sets
        } else {
            tribute_sets.get_or_init(|| legal_tribute_sets(state, player, card))
        };
        for tributes in sets {
            // R1086: plain zones, then Equip hosts (D14: a game without Equip lists as before).
            let zones: Vec<(Option<ZoneChoice>, Option<bool>)> = if needs_zone(state, card) {
                // R3546002: zones at the embiggened size.
                let mut paired: Vec<(Option<ZoneChoice>, Option<bool>)> =
                    legal_zones_for(state, player, &probe, tributes)
                        .into_iter()
                        .map(|zone| (Some(zone), None))
                        .collect();
                // R831013: the probe's embiggen, which an Equip may hang on (Core #56).
                paired.extend(
                    legal_equip_zones_for(state, player, &probe, tributes)
                        .into_iter()
                        .map(|zone| (Some(zone), Some(true))),
                );
                // R5238002: then the other side's.
                paired.extend(
                    other_side_zones_for(state, player, &probe)
                        .into_iter()
                        .map(|zone| (Some(zone), None)),
                );
                paired
            } else {
                vec![(None, None)]
            };
            for (zone, equip) in &zones {
                let listed = payable.get_or_insert_with(|| payable_play_choices(state, player, card, &face));
                for choices in listed.iter() {
                    let targets: &[Selection] = choices.targets.as_deref().unwrap_or(&[]);
                    let modes: &[String] = choices.modes.as_deref().unwrap_or(&[]);
                    // R123: the Tribute pick names exactly the tributed units.
                    if bound && !tribute_picks_agree(state, player, &face, targets, modes, tributes) {
                        continue;
                    }
                    for payment in &paid {
                        let mut pushed = PlayAction {
                            instance_id: card.id.clone(),
                            zone: *zone,
                            x,
                            embiggen,
                            equip: *equip,
                            tributes: if tributes.is_empty() {
                                None
                            } else {
                                Some(tributes.clone())
                            },
                            targets: choices.targets.clone(),
                            modes: choices.modes.clone(),
                            plague: payment.plague.clone(),
                            face_down: None,
                        };
                        // R1200: a Mayor's reducer draws targets, so collapsed choices list once; R4590001:
                        // likewise under a random-targets modifier or Jailbreaker's aura.
                        if *random.get_or_insert_with(|| {
                            crate::random_targets::play_targets_random(state, player, card)
                        }) {
                            pushed.targets = without_target_picks(
                                state,
                                player,
                                &face,
                                &declared_targets(state, &face),
                                targets,
                                modes,
                            );
                            if out.contains(&pushed) {
                                continue;
                            }
                        }
                        out.push(pushed);
                    }
                }
            }
        }
    }
    out
}

/// B5 E5, R450, R682: `face`'s combinations (R90) with payable discards (random at pay time: no sets listed);
/// the played `card` pays none.
fn payable_play_choices(
    state: &GameState,
    player: PlayerId,
    card: &CardInstance,
    face: &CardInstance,
) -> Vec<PlayChoices> {
    play_choice_combinations(state, player, face, None)
        .into_iter()
        .filter(|choices| {
            let targets: &[Selection] = choices.targets.as_deref().unwrap_or(&[]);
            let modes: &[String] = choices.modes.as_deref().unwrap_or(&[]);
            let owed = targeting_discards_required(state, player, face, targets, modes, None);
            crate::targeting::why_targeting_discards_unpayable(state, player, owed, &play_uses(card, targets))
                .is_ok()
        })
        .collect()
}

// §10.5 step 1: the refusal

fn plural(count: i32, one: &str) -> String {
    if count == 1 {
        format!("{count} {one}")
    } else {
        format!("{count} {one}s")
    }
}

fn refuse(message: String) -> Result<(), EngineError> {
    Err(EngineError::new(message))
}

/// R1086: `equip: false` is plain; the card must play or be lent Equip (R1869000), onto a host
/// `equip_onto_at` finds.
fn refuse_equip(
    state: &GameState,
    player: PlayerId,
    card: &CardInstance,
    zone: Option<&ZoneChoice>,
    tributes: &[String],
) -> Result<(), EngineError> {
    let name = name_of(state, &card.def_id);
    if !plays_as_unit(state, card) {
        return refuse(format!("{name} is not Equip"));
    }
    let Some(zone) = zone else {
        return refuse(format!("{name} played as Equip takes a zone"));
    };
    if zone.lane < 1 || zone.lane > crate::zones::row_size(zone.row) {
        return refuse(format!("there is no {} zone {}", zone.row, zone.lane));
    }
    let slot = crate::zones::ZoneSlot {
        player,
        row: zone.row,
        lane: zone.lane,
    };
    if equip_host_at(state, player, &slot, tributes).is_none() {
        return refuse(format!("that {} zone holds no Unit for {name}", zone.row));
    }
    if equip_onto_at(state, player, card, &slot, tributes).is_none() {
        return refuse(format!("{name} is not Equip"));
    }
    Ok(())
}

fn refuse_zone(
    state: &GameState,
    player: PlayerId,
    card: &CardInstance,
    zone: Option<&ZoneChoice>,
    tributes: &[String],
) -> Result<(), EngineError> {
    let name = name_of(state, &card.def_id);
    let needs = needs_zone(state, card);

    let Some(zone) = zone else {
        if !needs {
            return Ok(());
        }
        let row = row_for_card(state, card);
        // §3.2: it needs an open or Tribute-emptied zone (R391).
        if default_zone_for(state, player, card, tributes).is_none() {
            // R3546000, R9762000: it needs every zone it fills free.
            return refuse(match crate::giga::entry_size(state, card, row) {
                Size::Giga => format!("{name} is GIGA: it needs two lanes side by side free in both rows"),
                Size::Side => format!("{name} is GIGA: it needs every zone on its side free"),
                Size::Wide | Size::One => format!("no free {row} zone"),
            });
        }
        return Ok(());
    };
    if !needs {
        return refuse(format!("{name} takes no zone"));
    }
    // R7770005: only its own lanes.
    if let Some(lanes) = bound_lanes(state, card)
        && !lanes.contains(&zone.lane)
    {
        let listed: Vec<String> = lanes.iter().map(i32::to_string).collect();
        return refuse(format!(
            "{name} can only be played in lane {}",
            listed.join(" or ")
        ));
    }
    let row = row_for_card(state, card);
    // R3546000, R5865944, R9762000: a GIGA or a wide Unit only where it fits, as listed.
    let size = crate::giga::entry_size(state, card, row);
    if size.is_multi_zone() && legal_zones_for(state, player, card, tributes).contains(zone) {
        return Ok(());
    }
    match size {
        Size::Giga => {
            return refuse(format!(
                "{name} is GIGA: it needs that lane and the next free in both rows"
            ));
        }
        Size::Wide => {
            return refuse(format!(
                "{name} takes up 3 unit zones: it needs that lane and the next two open"
            ));
        }
        Size::Side => {
            return refuse(format!(
                "{name} is GIGA: it goes in lane 1 and needs every zone on its side free"
            ));
        }
        Size::One => {}
    }

    // R10742011: beside or atop the Unit that acts there; unnamed, its Two-Man side.
    let in_range = zone.lane >= 1 && zone.lane <= crate::zones::row_size(zone.row);
    let ways = if in_range {
        let slot = ZoneSlot {
            player,
            row: zone.row,
            lane: zone.lane,
        };
        placements_at(state, card, &slot, tributes)
    } else {
        Vec::new()
    };
    match zone.place {
        Some(place) if ways.contains(&place) => return Ok(()),
        Some(_) => return refuse(format!("{name} cannot enter that {} zone that way", zone.row)),
        None if !ways.is_empty() => return Ok(()),
        None => {}
    }

    // R446: a Unit may name a backrow zone whose card carries one (Classic+ #33, R653).
    if row == Row::Units && zone.row == Row::Backrow {
        if zone.lane < 1 || zone.lane > crate::zones::row_size(zone.row) {
            return refuse(format!("there is no {} zone {}", zone.row, zone.lane));
        }
        let slot = ZoneSlot {
            player,
            row: zone.row,
            lane: zone.lane,
        };
        // R7770002: a backrow stack base takes any Unit its controller plays.
        if !plays_on_stack(state, card) && onto_stack_base(state, player, card, &slot) {
            return Ok(());
        }
        // R1081000: a Flying Unit's backrow zones; a carrier's only as its Unit (R446 below, R653).
        if flies(state, card) {
            if flying_takes_backrow(state, card, &slot, tributes) {
                return Ok(());
            }
            if !holds_carrier(state, &slot) {
                return refuse(format!("that {} zone is not open", zone.row));
            }
        }
        crate::zones::why_cannot_carry(state, slot)?;
        if immutable_fuser(state, &slot) {
            return refuse("an Immutable card takes no Unit in".to_string());
        }
        return Ok(());
    }
    if row == Row::Backrow && zone.row == Row::Units && crate::layers::lies_flexibly(state, card) {
        let slot = ZoneSlot {
            player,
            row: zone.row,
            lane: zone.lane,
        };
        if (1..=crate::zones::row_size(zone.row)).contains(&zone.lane)
            && lies_in_unit_zone(state, card, &slot, tributes)
        {
            return Ok(());
        }
        return refuse(format!("that {} zone is not open", zone.row));
    }
    if zone.row != row {
        return refuse(format!("{name} goes in the {row} row"));
    }
    // §3.2: lanes number from 1.
    if zone.lane < 1 || zone.lane > crate::zones::row_size(row) {
        return refuse(format!("there is no {row} zone {}", zone.lane));
    }

    // §6.2 Stack waives only occupancy, never a Lock or reservation (R64).
    let slot = ZoneSlot {
        player,
        row: zone.row,
        lane: zone.lane,
    };
    // R391: a zone its own Tribute empties is open.
    let takes_it = if plays_on_stack(state, card) {
        takes_stack_play(state, &slot, tributes)
    } else {
        crate::zones::is_open(state, slot)
            || freed_by_tribute(state, &slot, tributes)
            || onto_stack_base(state, player, card, &slot)
    };
    if !takes_it {
        return refuse(format!("that {row} zone is not open"));
    }
    Ok(())
}

pub(crate) fn refuse_x(
    state: &GameState,
    player: PlayerId,
    card: &CardInstance,
    x: Option<i32>,
) -> Result<(), EngineError> {
    let name = name_of(state, &card.def_id);
    // B5 E14, R545: up to the mana a copier's own price leaves.
    if crate::subsystems::copied_text::copies_text(card) {
        if !chooses_x(state, card) {
            return match x {
                None => Ok(()),
                Some(_) => refuse(format!("{name} has no X to choose now")),
            };
        }
        return why_x_refused(state, player, x.unwrap_or(0), Some(most_x(state, player, card)));
    }
    if chooses_tribute_x(state, card) {
        return match x {
            Some(x) if tribute_x_values(state, player, card).contains(&x) => Ok(()),
            _ => refuse(format!(
                "{name}'s X must be from {MIN_CHOSEN_X} to the Tribute you can pay"
            )),
        };
    }
    if !crate::mana::is_x_cost(state, card) {
        return match x {
            None => Ok(()),
            Some(_) => refuse(format!("{name} does not cost X")),
        };
    }
    // R1848003: the action names a set X or nothing.
    if let Some(fixed) = card.fixed_x {
        return match x {
            Some(other) if other != fixed => refuse(format!("{name}'s X is set at {fixed}")),
            _ => Ok(()),
        };
    }
    // R43: an X the cost hook fixes (#98) ignores the action's.
    if !chooses_x(state, card) {
        return Ok(());
    }
    // R348: omitted X reads 0, refused unless X can be 0 (R5482005).
    why_x_refused_from(state, player, x.unwrap_or(0), None, least_x(state, card))
}

pub(crate) fn refuse_embiggen(
    state: &GameState,
    card: &CardInstance,
    embiggen: Option<bool>,
) -> Result<(), EngineError> {
    let choices = legal_embiggen_choices(state, card);
    if embiggen != Some(true) && choices == [true] {
        // R8513000: an omitted choice is the normal play, refused too.
        return refuse(format!("{} is played Mighty now", name_of(state, &card.def_id)));
    }
    if embiggen != Some(true) || choices.contains(&true) {
        return Ok(());
    }
    if has_embiggen_price(state, card) {
        // R1181002: a Radiant card under Mountaintop Garden.
        return refuse(format!(
            "{} has only its normal price now",
            name_of(state, &card.def_id)
        ));
    }
    refuse(format!("{} has no embiggen price", name_of(state, &card.def_id)))
}

fn refuse_tributes(
    state: &GameState,
    player: PlayerId,
    card: &CardInstance,
    tributes: Option<&[String]>,
) -> Result<(), EngineError> {
    let name = name_of(state, &card.def_id);
    let need = tribute_cost_of(state, card);
    let picked: &[String] = tributes.unwrap_or(&[]);
    if need == 0 {
        if picked.is_empty() {
            return Ok(());
        }
        return refuse(format!("{name} needs no Tribute"));
    }

    let legal: IndexMap<String, &CardInstance> = legal_tribute_units(state, player, card)
        .into_iter()
        .map(|unit| (unit.id.clone(), unit))
        .collect();
    // §6.3: Tribute is an additional *cost*, so an unpayable one refuses the play (#66).
    let every: Vec<&CardInstance> = legal.values().copied().collect();
    if tribute_total(state, &every) < need {
        return refuse(format!("{name} needs Tribute {need}"));
    }

    let mut chosen: Vec<&CardInstance> = Vec::new();
    let mut seen: IndexSet<&str> = IndexSet::new();
    for id in picked {
        let Some(unit) = legal.get(id) else {
            return refuse(format!("{id} cannot be tributed to play {name}"));
        };
        if seen.contains(id.as_str()) {
            return refuse(format!("{name} cannot tribute the same unit twice"));
        }
        seen.insert(id.as_str());
        chosen.push(*unit);
    }

    if tribute_total(state, &chosen) < need {
        return refuse(format!("{name} needs Tribute {need}"));
    }
    if !is_minimal_tribute(state, &chosen, need) {
        return refuse(format!("{name} tributes {need}, no more"));
    }
    Ok(())
}

fn refuse_targets(
    state: &GameState,
    player: PlayerId,
    card: &CardInstance,
    selections: &[Selection],
    modes: &[String],
    declared: Option<&[TargetDecl]>,
) -> Result<(), EngineError> {
    let own;
    let declared: &[TargetDecl] = match declared {
        Some(declared) => declared,
        None => {
            own = declared_targets(state, card);
            &own
        }
    };
    let name = name_of(state, &card.def_id);
    // R90: unchosen modes' declarations ask nothing.
    let decls = active_target_decls(declared, modes);
    if decls.is_empty() && !declared.is_empty() {
        if selections.is_empty() {
            return Ok(());
        }
        return refuse(format!("{name} takes no targets for that choice"));
    }
    // R90: "a card that declared nothing takes nothing".
    if decls.is_empty() {
        if selections.is_empty() {
            return Ok(());
        }
        return refuse(format!("{name} takes no targets"));
    }

    let offered: Vec<Vec<Selection>> = decls
        .iter()
        .map(|decl| legal_selections_for(state, player, card, decl))
        .collect();
    let slices = split_selections(&decls, &offered, selections);

    for (index, decl) in decls.iter().enumerate() {
        let got: &[Selection] = slices.get(index).map(Vec::as_slice).unwrap_or(&[]);
        let options: &[Selection] = offered.get(index).map(Vec::as_slice).unwrap_or(&[]);

        // R703: unless needed: refused.
        if unmet_requirement(decl, options.len()) {
            return refuse(format!(
                "{name} cannot be played without {}",
                plural(decl.min, "legal target")
            ));
        }
        // R90: unsatisfiable, it asks for what the board has.
        let required = take_for(decl, options.len());
        if got.len() < required {
            return refuse(format!(
                "{name} needs {} for that choice",
                plural(required as i32, "target")
            ));
        }
        if (got.len() as i64) > i64::from(decl.max) {
            return refuse(format!(
                "{name} takes at most {} for that choice",
                plural(decl.max, "target")
            ));
        }

        let keys: IndexSet<String> = options.iter().map(crate::prompts::option_key).collect();
        let mut used: IndexSet<String> = IndexSet::new();
        for selection in got {
            let key = crate::prompts::option_key(selection);
            if !keys.contains(&key) {
                return refuse(format!("that is not a legal target for {name}"));
            }
            // R90: one declaration may not pick a card twice; two may.
            if used.contains(&key) {
                return refuse(format!("{name} cannot name the same target twice in one choice"));
            }
            used.insert(key);
        }
    }
    Ok(())
}

fn refuse_modes(
    state: &GameState,
    player: PlayerId,
    card: &CardInstance,
    modes: &[String],
    decls: Option<&[ModeDecl]>,
) -> Result<(), EngineError> {
    let own_modes = decls.is_none();
    let own;
    let decls: &[ModeDecl] = match decls {
        Some(decls) => decls,
        None => {
            own = declared_modes(state, card);
            &own
        }
    };
    let name = name_of(state, &card.def_id);
    if decls.is_empty() {
        if modes.is_empty() {
            return Ok(());
        }
        return refuse(format!("{name} takes no mode choices"));
    }
    if modes.len() > decls.len() {
        return refuse(format!(
            "{name} takes {}, not {}",
            plural(decls.len() as i32, "mode choice"),
            modes.len()
        ));
    }

    for (index, decl) in decls.iter().enumerate() {
        let Some(option) = modes.get(index) else {
            return refuse(format!(
                "{name} needs a mode choice for each of its {}",
                plural(decls.len() as i32, "mode declaration")
            ));
        };
        if !decl.options.contains(option) {
            return refuse(format!("\"{option}\" is not a mode of {name}"));
        }
        // R831008: the check `legalActions` offers by.
        if own_modes && !mode_option_allowed(state, player, card, option) {
            return refuse(format!("{name} cannot choose \"{option}\" now"));
        }
    }
    Ok(())
}

/// R783004: refused face-down: no Cloaked or in a graveyard, a timing not Cloaked's (not R1044's three), a
/// zone outside the open backrow, any target or mode. X, embiggen and tributes still checked; a Spell
/// resolving as set needs its picks (R3806000, R703).
fn why_face_down_refused(
    state: &GameState,
    player: PlayerId,
    card: &CardInstance,
    action: &PlayAction,
) -> Result<(), EngineError> {
    let Some(reveal) = action.face_down else {
        return refuse("no face-down timing".to_string());
    };
    let from_graveyard = matches!(card.zone, crate::wire::Zone::Graveyard { .. });
    let options = crate::alt_play::face_down_options(state, card, from_graveyard);
    if options.is_empty() {
        return refuse(format!(
            "{} cannot be played face-down",
            name_of(state, &card.def_id)
        ));
    }
    if !options.iter().any(|(_, timing)| *timing == reveal) {
        return refuse(format!(
            "{} cannot reveal at that time",
            name_of(state, &card.def_id)
        ));
    }
    if let Some(zone) = action.zone.as_ref() {
        // R3546002: set and embiggen-stamped, as listed.
        let form = crate::alt_play::face_down_form(state, card, reveal);
        let form = stamped_with_embiggen(state, &form, action.embiggen);
        let open = crate::alt_play::face_down_zones(state, player, &form, reveal);
        if !names_listed(&open, zone) {
            return refuse("no free backrow zone".to_string());
        }
    }
    if action.targets.is_some() || action.modes.is_some() {
        return refuse(format!(
            "{} declares no targets or modes face-down",
            name_of(state, &card.def_id)
        ));
    }
    // R1086 beside R1044: face-down never takes a host.
    if action.equip == Some(true) {
        return refuse(format!(
            "{} is not played Equip face-down",
            name_of(state, &card.def_id)
        ));
    }
    refuse_x(state, player, card, action.x)?;
    if set_resolution_blocked(state, player, card, action.x, action.embiggen) {
        return refuse(format!(
            "{} cannot resolve as it is set now",
            name_of(state, &card.def_id)
        ));
    }
    // R1181002: Mountaintop Garden misses a face-down set, so prices read the card as set.
    let set = crate::alt_play::face_down_form(state, card, reveal);
    refuse_embiggen(state, &set, action.embiggen)?;
    let tributed = CardInstance {
        x: if chooses_tribute_x(state, card) {
            action.x
        } else {
            card.x
        },
        ..card.clone()
    };
    refuse_tributes(state, player, &tributed, action.tributes.as_deref())?;
    // B5 E5 discards still apply to a face-down play.
    let face = resolving_face(
        state,
        player,
        card,
        cost_with(state, &set, action.x, action.embiggen),
    );
    let required = targeting_discards_required(state, player, &face, &[], &[], None);
    crate::targeting::why_targeting_discards_unpayable(state, player, required, &play_uses(card, &[]))
}

/// §10.5 step 1, R90: `reduce` refuses with state untouched (§9.3); affordability is §10.5 step 2's.
pub fn why_choices_refused(
    state: &GameState,
    player: PlayerId,
    card: &CardInstance,
    action: &PlayAction,
) -> Result<(), EngineError> {
    // R5238002: own side reads as none; the other side only for an either-side card's plain play into a
    // listed zone.
    let own_side;
    let action = if action.zone.is_some_and(|zone| zone.player == Some(player)) {
        own_side = PlayAction {
            zone: action.zone.map(|zone| ZoneChoice { player: None, ..zone }),
            ..action.clone()
        };
        &own_side
    } else {
        action
    };
    let other_side = action.zone.is_some_and(|zone| zone.player.is_some());
    if other_side {
        refuse_other_side(state, player, card, action)?;
    }
    if action.face_down.is_some() {
        return why_face_down_refused(state, player, card, action);
    }
    let tributes: &[String] = action.tributes.as_deref().unwrap_or(&[]);
    // R831013: Equip and (R1181002) the face read the embiggen-stamped card, as listed (Core #56).
    let stamped = stamped_with_embiggen(state, card, action.embiggen);
    if action.equip == Some(true) {
        refuse_equip(state, player, &stamped, action.zone.as_ref(), tributes)?;
    } else if !other_side {
        // R3546002: embiggen-stamped, as listed.
        refuse_zone(state, player, &stamped, action.zone.as_ref(), tributes)?;
    }
    refuse_x(state, player, card, action.x)?;
    refuse_embiggen(state, card, action.embiggen)?;
    // R5865400: stamped, so a Mighty premium's Tribute is asked.
    let tributed = if chooses_tribute_x(state, card) {
        stamped_for_play(state, card, action.x, action.embiggen)
    } else {
        stamped
    };
    refuse_tributes(state, player, &tributed, action.tributes.as_deref())?;
    // R214: targets and modes against the resolving face; the Tribute, paid at step 2 before step 3 can
    // change the face, is the hand face's. R1868000: the face carries the X.
    let face = resolving_face(
        state,
        player,
        &stamped_for_play(state, card, action.x, action.embiggen),
        cost_with(state, card, action.x, action.embiggen),
    );
    // R1851000: a failed play gate refuses whatever the play carried.
    if !play_allowed(state, player, &face) {
        return refuse(format!(
            "{} cannot be played without something to act on",
            name_of(state, &face.def_id)
        ));
    }
    let targets: &[Selection] = action.targets.as_deref().unwrap_or(&[]);
    let modes: &[String] = action.modes.as_deref().unwrap_or(&[]);
    refuse_targets(state, player, &face, targets, modes, None)?;
    refuse_modes(state, player, &face, modes, None)?;
    // R123: an amount-Tribute names the same units in both lists.
    if !tribute_picks_agree(state, player, &face, targets, modes, tributes) {
        return refuse(format!(
            "{}'s Tribute pick must be a unit it tributes",
            name_of(state, &face.def_id)
        ));
    }
    // B5 E5, R450, R682: discard-costing targets need that many other cards held; discards are random at pay
    // time, so the action names none.
    let required = targeting_discards_required(state, player, &face, targets, modes, None);
    crate::targeting::why_targeting_discards_unpayable(state, player, required, &play_uses(card, targets))
}

/// R450: the card and its hand picks, which pay no cost.
pub fn play_uses(card: &CardInstance, targets: &[Selection]) -> Vec<String> {
    let mut out: Vec<String> = vec![card.id.clone()];
    for selection in targets {
        if let Selection::Instance { instance_id } = selection {
            out.push(instance_id.clone());
        }
    }
    out
}

// Activate and turn (B3.2 activation choices, R384)

/// An Activate ability's choices (B3.2 rule 5, R384), carried in `activate` as a play's in `play` (R81), same
/// rules (R90).
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct DeclaredChoices {
    pub targets: Vec<TargetDecl>,
    pub modes: Vec<ModeDecl>,
}

/// R384, R90: checked as a play's, so refusals cannot drift; `excludeSelf` reads `card`, the ability's owner.
pub fn why_declared_choices_refused(
    state: &GameState,
    player: PlayerId,
    card: &CardInstance,
    declared: &DeclaredChoices,
    targets: &[Selection],
    modes: &[String],
) -> Result<(), EngineError> {
    refuse_targets(state, player, card, targets, modes, Some(&declared.targets))?;
    refuse_modes(state, player, card, modes, Some(&declared.modes))
}
