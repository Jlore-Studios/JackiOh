//! Summon, Recruit and "fill your board" (SPEC §6.3 Summon and Recruit, §3.2, §7, R64): no Cry (R1).
//! `summon_copy` (R57), `summon_random` (§5.1) and `random_keywords` (R21, #80) each add a clause; placement
//! and fizzles stay in `zone_for`/`summon_onto`.

use indexmap::{IndexMap, IndexSet};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::animated::animate_on_entry;
use crate::catalog::{CatalogQueryArgs, def_of, excluding_def_id, pick_generated_unique, query_whole};
use crate::config::{CRY_ON_PLAY_ONLY, GIGA_RUSH_ODDS_DENOMINATOR, GIGA_RUSH_STREAM, RUSH_TOKEN_DEF_ID};
use crate::damage::DamageTarget;
use crate::effects::buff::{grant_arriving_keyword, grant_arriving_random_keywords};
use crate::effects::radiant::set_radiant;
use crate::effects::targets::{
    PlayerSpec, ScopeSide, TargetSpec, instance_of, player_of, resolve_target, sides_of,
};
use crate::faces::card_type_of;
use crate::giga::{Size, enters_wide, entry_size};
use crate::mana::{effective_cost, is_x_cost};
use crate::prelude::json_as;
use crate::prompts::run_start_of_game;
use crate::resolve::lazy_part;
use crate::script::{Effect, EffectContext, EffectPart};
use crate::state::{CardInstance, GameState, SetAs, Slumber, find_instance, find_instance_mut, new_instance};
use crate::stays::exit_mark;
use crate::wire::{
    AttackHealth, CardType, CostRange, GameEvent, Keyword, OneOrMany, PlayerId, RevealAt, Row, SetName, Tag,
    Zone, ZoneName,
};
use crate::zones::{
    PlaceOnFieldOptions, ZoneSlot, fill_backrow_zones, fill_board_zones, first_entry_zone,
    first_entry_zone_where, fresh_face_down_id, is_empty, is_reserved, is_unit_token, lands_face_down,
    open_zones, place_on_field, place_standing_on_field, remove_from_any_zone, row_size, takes_move,
};

// R1: no unplayed placement fires a Cry (Transform, Flicker, Reborn, `summon_this`).
const _: () = assert!(
    CRY_ON_PLAY_ONLY,
    "R1: no summon fires a Cry (effects/summon.rs and every verb that places a card without a play)"
);

/// A scratch instance, off the state's ids, to read a def's running face from.
pub(crate) fn face_probe(def_id: &str, player: PlayerId, radiant: bool) -> CardInstance {
    let mut scratch: u32 = 0;
    let mut probe = new_instance(&mut scratch, def_id, player, Zone::Resolving { player });
    probe.radiant = radiant;
    probe
}

/// R5681003.
fn grant_before_landing(card: &mut CardInstance, at: &SummonPlacement) {
    for keyword in at.arrives_with.iter().flatten() {
        crate::effects::buff::grant_onto(card, keyword);
    }
}

/// §7: stats a token is summoned with instead of its printed ones.
pub type StatsOverride = AttackHealth;

/// Where and how a summoned card lands.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SummonPlacement {
    /// Who controls it; its owner too when created here (R12).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
    /// A named lane ("this lane", Reborn's zone): fails when occupied or reserved, Locked or not (R47, R688).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lane: Option<i32>,
    /// R10014000: `lane` is a unit zone, read for a Flexible Field Spell alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit_row: Option<bool>,
    /// §3.2: a Stack card may enter an occupied unit zone, topping the pile.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stack: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant: Option<bool>,
    /// §7: the Bread Token's "Armor X", beside `stats_override`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub armor_override: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stats_override: Option<StatsOverride>,
    /// R1184003: the X it is summoned with, as if played (B2.7; `xStats`, `tuning::x_of`; Meditative+ #20.1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x: Option<i32>,
    /// R1088: the card whose effect summoned it, for the client only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_id: Option<String>,
    /// ME-CN, R1185002: summoned in Chinese (`CardInstance.chinese`, R1300; M+ #21).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chinese: Option<bool>,
    /// R2206000: a fresh card's memory as it lands (TG #25 Trigor, R2197004); cleared on leaving (R78).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(type = "Record<string, unknown>", optional))]
    pub memory: Option<IndexMap<String, Value>>,
    /// R3557003: backrow first, standing (R1081000), else the unit row (R64).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backrow_first: Option<bool>,
    /// R4327000: a laneless Unit set by its Cloaked in the leftmost open backrow zone (R783004).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub set_cloaked: Option<bool>,
    /// R3554009 (S+ #121 Toxopid's Legs): exile the named lane's pile first, unless void or holding a Dormant
    /// card.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exile_below: Option<bool>,
    /// R3570002 (S+ #142 entry 3): the fresh card enters GIGA, taking the leftmost four-zone fit (R3546000)
    /// or nothing; R5681003: a card moved onto the field too.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub giga: Option<bool>,
    /// R5681003: keywords granted before it lands, so its arrival reads them (Crater, R783010).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arrives_with: Option<Vec<Keyword>>,
    /// R3570001 (S+ #142.2 Swarm Golem): the fresh card enters evolved (R3536002) if its text prints an
    /// Evolve hook.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enters_evolved: Option<bool>,
    /// S+ #28 Zombie-Box (R3541002): Dormant turns on entry; 0 is awake. Never a card awakened before
    /// (R3039000).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dormant_turns: Option<i32>,
    /// R3996100 (M #56 House Party): Brittle N (R385) for the fresh card and its Reborn body (`state_check`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub brittle: Option<i32>,
}

/// R3996100: the Reborn copy's Brittle (`SummonPlacement.brittle`), read off the dying snapshot (§4.5), as
/// memory goes (R78).
pub(crate) const REBORN_BRITTLE_KEY: &str = "__rebornBrittle";

/// `summon`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SummonArgs {
    /// Who controls it; its owner too when created here (R12).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
    /// A named lane (R47, R688).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lane: Option<i32>,
    /// §3.2: a Stack card may enter an occupied unit zone, topping the pile.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stack: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant: Option<bool>,
    /// §7: the Bread Token's "Armor X", beside `stats_override`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub armor_override: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stats_override: Option<StatsOverride>,
    /// R1184003: the X the card is summoned with (`SummonPlacement.x`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x: Option<i32>,
    /// Create a fresh card of this definition, a token included (§7).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub def_id: Option<String>,
    /// MD-D30, R1126: remember the landed summon's id under this key (`effects::memory::remember`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remember_as: Option<String>,
    /// Or move an existing card onto the field (from hand, library, GY or exile).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instance: Option<TargetSpec>,
    /// R21 (#80 Zao Gao): the summon's roll, as nothing else names a just-created card; its draws sit beside
    /// their summon (§9.3) and never aim at a card that did not land.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub random_keywords: Option<i32>,
    /// ST-S03-8 (R1860007, #1860): keywords the fresh summon gains as it lands, here for `random_keywords`'
    /// reason.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keywords: Option<Vec<Keyword>>,
    /// R2206000: the fresh card's memory as it lands (`SummonPlacement.memory`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(type = "Record<string, unknown>", optional))]
    pub memory: Option<IndexMap<String, Value>>,
    /// R3557003: "in the backrow if possible", standing (R1081000), else R64's row.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backrow_first: Option<bool>,
    /// R4327000: set by its Cloaked (`SummonPlacement.set_cloaked`); its `keywords` land unannounced
    /// (`give_set_keywords`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub set_cloaked: Option<bool>,
    /// R3554009 (S+ #121 Toxopid's Legs): `SummonPlacement.exile_below`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exile_below: Option<bool>,
    /// R5048000 (S+ #121 Toxopid's Flexible Legs): a backrow `lane` for a fresh Flexible Unit (R3543000) to
    /// stand in (R1081000): empty, unreserved, on the summoner's half (R3554003). R10014000: `false` with a
    /// `lane` names a Flexible Field Spell's unit zone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backrow: Option<bool>,
    /// R3541002: the fresh card enters Dormant for this many turns (`SummonPlacement.dormant_turns`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dormant_turns: Option<i32>,
    /// R4591005 (IA #154 Honeypot Protocol): the fresh summon takes the open attack
    /// (`effects::combat::redirect_open_attack`, R1122); no zone, no summon.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub takes_attack: Option<bool>,
    /// R5681003: `SummonPlacement.giga`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub giga: Option<bool>,
    /// R5681003: `SummonPlacement.arrives_with`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arrives_with: Option<Vec<Keyword>>,
}

impl SummonArgs {
    /// The `SummonPlacement` half of these arguments.
    pub fn placement(&self) -> SummonPlacement {
        SummonPlacement {
            player: self.player,
            lane: self.lane,
            unit_row: (self.backrow == Some(false)).then_some(true),
            stack: self.stack,
            radiant: self.radiant,
            armor_override: self.armor_override,
            stats_override: self.stats_override,
            x: self.x,
            source_id: None,
            chinese: None,
            memory: self.memory.clone(),
            backrow_first: self.backrow_first,
            set_cloaked: self.set_cloaked,
            exile_below: self.exile_below,
            giga: self.giga,
            arrives_with: self.arrives_with.clone(),
            enters_evolved: None,
            dormant_turns: self.dormant_turns,
            brittle: None,
        }
    }
}

/// §5.1: a type's row, `None` for a Spell. B2.7: the running face's type (`faces::card_type_of`), a pool's
/// base face's.
pub(crate) fn row_of(card_type: CardType) -> Option<Row> {
    match card_type {
        CardType::Unit => Some(Row::Units),
        CardType::Spell => None,
        _ => Some(Row::Backrow),
    }
}

/// §6.3 Recruit: Unit, Field Spell, Trap and Field Trap are the permanents.
fn is_permanent_type(card_type: CardType) -> bool {
    card_type != CardType::Spell
}

/// Checked before the card leaves its zone (§3.2). R688: a named summon may enter a Locked zone, so only
/// reservation is checked.
fn can_place(ctx: &EffectContext<'_>, slot: &ZoneSlot, stack: bool) -> bool {
    if is_reserved(ctx.state, slot) {
        return false;
    }
    if is_empty(ctx.state, slot) {
        return true;
    }
    slot.row == Row::Units && stack
}

/// R64 with no lane named, the named lane otherwise; `None` when the summon fizzles (§3.2).
fn zone_for(ctx: &EffectContext<'_>, player: PlayerId, row: Row, at: &SummonPlacement) -> Option<ZoneSlot> {
    zone_and_stance_for(ctx, player, row, at, false, Size::One).map(|(slot, _)| slot)
}

/// R3554003: the slashed half a running card's summon lands on (`None`: any), a Spell's its cast's choice
/// (R3554004).
pub(crate) fn summoner_half(ctx: &EffectContext<'_>) -> Option<crate::geometry::Half> {
    ctx.self_
        .as_ref()
        .and_then(|source| crate::geometry::half_of_card(ctx.state, source))
}

/// The size a fresh `probe` lands in `row` at: as it enters (R3546002), or made GIGA by its summon (R3570002).
fn fresh_size(state: &GameState, probe: &CardInstance, row: Row, at: &SummonPlacement) -> Size {
    if at.giga == Some(true) {
        Size::of(true, enters_wide(state, probe))
    } else {
        entry_size(state, probe, row)
    }
}

/// `zone_for`, and whether the card stands in a backrow zone (`entry_zone`, R1081000, R2248000).
fn zone_and_stance_for(
    ctx: &EffectContext<'_>,
    player: PlayerId,
    row: Row,
    at: &SummonPlacement,
    flies: bool,
    size: Size,
) -> Option<(ZoneSlot, bool)> {
    // R3554003: on its summoner's half.
    let half = summoner_half(ctx);
    let allow = |lane: i32| crate::geometry::lane_in_half(ctx.state, lane, half);
    let Some(lane) = at.lane else {
        // R3557003: backrow first, standing (R1081000); else R64's row.
        if at.backrow_first == Some(true)
            && row == Row::Units
            && size == Size::One
            && let Some(slot) = first_standing_zone(ctx.state, player, &|_| true)
        {
            return Some((slot, true));
        }
        return entry_zone(ctx.state, player, row, flies, size, &allow);
    };
    if !allow(lane) {
        return None;
    }
    if lane < 1 || lane > row_size(row) {
        return None;
    }
    let slot = ZoneSlot { player, row, lane };
    // R3546000, R5865215: a named lane takes a GIGA or a wide Unit only whole (R688).
    let lands = if size == Size::One {
        can_place(ctx, &slot, at.stack == Some(true))
    } else {
        size.fits(slot, |s| takes_move(ctx.state, s))
    };
    lands.then_some((slot, false))
}

/// R4327000: a `set_cloaked` Unit's backrow zone: the leftmost entry zone (R64, R688) on its summoner's half
/// (R3554003); `None` ignores the option.
fn cloaked_set_zone(
    ctx: &EffectContext<'_>,
    player: PlayerId,
    probe: &CardInstance,
    at: &SummonPlacement,
) -> Option<ZoneSlot> {
    if at.set_cloaked != Some(true) || at.lane.is_some() || at.giga == Some(true) {
        return None;
    }
    if card_type_of(ctx.state, probe) != CardType::Unit || crate::giga::enters_giga(ctx.state, probe) {
        return None;
    }
    let half = ctx
        .self_
        .as_ref()
        .and_then(|source| crate::geometry::half_of_card(ctx.state, source));
    first_entry_zone_where(ctx.state, player, Row::Backrow, |lane| {
        crate::geometry::lane_in_half(ctx.state, lane, half)
    })
}

/// The leftmost backrow zone a summoned Unit would stand in (R1081000), none in a skirmish whose backrow holds as many
/// as it takes (R9948000).
fn first_standing_zone(state: &GameState, player: PlayerId, allow: &dyn Fn(i32) -> bool) -> Option<ZoneSlot> {
    first_entry_zone_where(state, player, Row::Backrow, allow)
        .filter(|_| crate::skirmish::backrow_has_room(state, player))
}

/// R64, R688, R2248000: a laneless summon's zone: its row's leftmost entry zone, else for a flier the
/// backrow's, standing (R1081000).
fn entry_zone(
    state: &GameState,
    player: PlayerId,
    row: Row,
    flies: bool,
    size: Size,
    allow: &dyn Fn(i32) -> bool,
) -> Option<(ZoneSlot, bool)> {
    if let Some(slot) = crate::giga::entry_anchor_where(state, player, size, row, allow) {
        return Some((slot, false));
    }
    // R3546000: a GIGA or a wide Unit never stands in the backrow.
    if flies && size == Size::One {
        return match row {
            Row::Units => first_standing_zone(state, player, allow).map(|slot| (slot, true)),
            Row::Backrow => {
                first_entry_zone_where(state, player, Row::Units, allow).map(|slot| (slot, false))
            }
        };
    }
    None
}

/// R2248000: whether this Unit's face (§10.4) is Flexible (R3543000), so it may stand in the backrow;
/// R10014000: or a Flexible Field Spell, which may lie on a unit zone.
fn summon_flies(state: &GameState, card: &CardInstance) -> bool {
    match card_type_of(state, card) {
        CardType::Unit => crate::layers::is_flexible(state, card),
        CardType::FieldSpell => crate::layers::is_flexible_field_spell(state, card),
        _ => false,
    }
}

/// The row a fresh `probe` enters: its type's, or the unit row a named lane asks of a Flexible Field Spell
/// (`SummonPlacement.unit_row`, R10014000).
fn fresh_row(state: &GameState, probe: &CardInstance, at: &SummonPlacement) -> Option<Row> {
    if at.unit_row == Some(true) && at.lane.is_some() && crate::layers::is_flexible_field_spell(state, probe)
    {
        return Some(Row::Units);
    }
    row_of(card_type_of(state, probe))
}

/// R2248000: whether a laneless summon of `card` finds a zone, a Flexible Unit's backrow included (R3543000),
/// before any draw or move (R129).
pub(crate) fn summon_lands(state: &GameState, player: PlayerId, card: &CardInstance) -> bool {
    row_of(card_type_of(state, card)).is_some_and(|row| {
        entry_zone(
            state,
            player,
            row,
            summon_flies(state, card),
            entry_size(state, card, row),
            &|_| true,
        )
        .is_some()
    })
}

/// R5663001: whether a laneless fresh `def_id` finds its whole fit (a GIGA's four zones) on `half`'s side.
pub(crate) fn fresh_lands(
    state: &GameState,
    player: PlayerId,
    def_id: &str,
    radiant: bool,
    half: Option<crate::geometry::Half>,
) -> bool {
    let probe = face_probe(def_id, player, radiant);
    row_of(card_type_of(state, &probe)).is_some_and(|row| {
        entry_zone(
            state,
            player,
            row,
            summon_flies(state, &probe),
            entry_size(state, &probe, row),
            &|lane| crate::geometry::lane_in_half(state, lane, half),
        )
        .is_some()
    })
}

/// The shared body: place (R1081000, R1879001, R2248000), §7's override, Trap face-down, Field Spell public
/// (§3.2, R33), `summoned`; returns the card as placed.
fn summon_onto(
    ctx: &mut EffectContext<'_>,
    card: &mut CardInstance,
    slot: &ZoneSlot,
    at: &SummonPlacement,
    former_id: Option<String>,
    stands: bool,
) -> bool {
    let options = PlaceOnFieldOptions {
        stack: Some(at.stack == Some(true)),
    };
    let placed = if stands {
        place_standing_on_field(ctx.state, card, slot, options)
    } else {
        place_on_field(ctx.state, card, slot, options)
    };
    if !placed {
        return false;
    }

    let turn = ctx.state.turn;
    let stats_override = at.stats_override;
    // R3548001: a Woozy counter's stamp.
    let stamp = crate::woozy::stamp_for(ctx.state, slot.player);
    if let Some(live) = find_instance_mut(ctx.state, &card.id) {
        live.summoned_turn = Some(turn);
        live.woozy = stamp;
        if let Some(stats) = stats_override {
            live.stats_override = Some(AttackHealth {
                attack: stats.attack,
                health: stats.health,
            });
        }
    }
    let placed = crate::zones::live_or(ctx.state, card);
    if card_type_of(ctx.state, &placed) == CardType::FieldSpell
        && let Some(live) = find_instance_mut(ctx.state, &card.id)
    {
        live.face_up = Some(true);
    }
    let placed = find_instance(ctx.state, &card.id).cloned().unwrap_or(placed);
    // R2089000: the summoning seat, when not the side's, for the game record.
    let creator = (ctx.controller != slot.player).then_some(ctx.controller);

    ctx.events.push(GameEvent::Summoned {
        player: slot.player,
        instance_id: placed.id.clone(),
        def_id: placed.def_id.clone(),
        row: slot.row,
        lane: slot.lane,
        former_id,
        source_id: at.source_id.clone(),
        arrived_during: None,
        exits_from: None,
        creator,
        via: None,
    });
    // R783010: a Crater Unit Locks its zone before its Cry.
    crate::crater::lock_on_arrival(ctx, &placed.id);
    // B3.1 rule 4 (R383): an Animated Field Spell, or an "Animated on your turn" card on its turn, animates
    // on entry.
    animate_on_entry(ctx, &placed);
    // R43, R151: a field arrival is a creation, so a Heroic Power rolls now (#98 via #22 or #95). §9.3, R113:
    // resumable.
    let arrived = find_instance(ctx.state, &card.id).cloned().unwrap_or(placed);
    run_start_of_game(ctx, &arrived, arrived.owner);
    *card = find_instance(ctx.state, &card.id).cloned().unwrap_or(arrived);
    true
}

/// R3554009: clear the named lane for `exile_below`, unless void or holding a Dormant card (then it fizzles);
/// R4453000: nor a card the running effect cannot reach (a Spell's on one Immune to Spells, E35).
fn exile_below(ctx: &mut EffectContext<'_>, player: PlayerId, row: Row, at: &SummonPlacement) {
    if at.exile_below != Some(true) {
        return;
    }
    let Some(lane) = at.lane else {
        return;
    };
    let slot = ZoneSlot { player, row, lane };
    if crate::geometry::is_void(ctx.state, slot) {
        return;
    }
    if crate::zones::zone_contents(ctx.state, slot)
        .iter()
        .any(|card| crate::slumber::is_slumbering(card) || crate::restrictions::unaffected_by(ctx, card))
    {
        return;
    }
    crate::geometry::exile_zone(ctx, slot);
}

/// A fresh card, created only once a zone is known so a fizzle creates nothing.
pub(crate) fn summon_fresh(
    ctx: &mut EffectContext<'_>,
    def_id: &str,
    player: PlayerId,
    at: &SummonPlacement,
) -> Option<CardInstance> {
    let mut probe = face_probe(def_id, player, at.radiant == Some(true));
    grant_before_landing(&mut probe, at);
    let row = fresh_row(ctx.state, &probe, at)?;
    // R3554009: before the zone is read, so the card lands on it.
    exile_below(ctx, player, row, at);
    // R4327000: set by its Cloaked while its backrow has an open zone.
    if let Some(slot) = cloaked_set_zone(ctx, player, &probe, at) {
        return summon_fresh_into(ctx, def_id, player, &slot, at, false, true);
    }
    let flies = summon_flies(ctx.state, &probe);
    // R3546000, R3570002: printed or granted GIGA takes the leftmost fit, else nothing.
    let size = fresh_size(ctx.state, &probe, row, at);
    let found = zone_and_stance_for(ctx, player, row, at, flies, size);
    // R8190003: a fresh Rush Token rolls to be GIGA only while a four-zone fit is open (none drawn without
    // one); a hit takes that fit. R9455000: one with a card fused into it too.
    if size == Size::One
        && found.is_some()
        && crate::catalog::is_card(def_id, RUSH_TOKEN_DEF_ID)
        && crate::catalog::rare_rolls_open(ctx.state)
        && let Some((slot, stands)) = zone_and_stance_for(ctx, player, row, at, flies, Size::Giga)
        && crate::rng::rare_side_roll(
            &ctx.state.seed,
            GIGA_RUSH_STREAM,
            &ctx.state.next_id.to_string(),
            GIGA_RUSH_ODDS_DENOMINATOR,
        )
    {
        let giant = SummonPlacement {
            giga: Some(true),
            ..at.clone()
        };
        return summon_fresh_into(ctx, def_id, player, &slot, &giant, stands, false);
    }
    let (slot, stands) = found?;
    summon_fresh_into(ctx, def_id, player, &slot, at, stands, false)
}

/// R9304000: whether `summon_fresh` would land `def_id` at the named lane `at.lane` now, a GIGA (R3546000)
/// and a wide Unit (R5865215) only whole, as `zones::place_with` takes them.
pub(crate) fn fresh_fits_at(
    ctx: &EffectContext<'_>,
    def_id: &str,
    player: PlayerId,
    at: &SummonPlacement,
) -> bool {
    let mut probe = face_probe(def_id, player, at.radiant == Some(true));
    grant_before_landing(&mut probe, at);
    let Some(row) = fresh_row(ctx.state, &probe, at) else {
        return false;
    };
    let flies = summon_flies(ctx.state, &probe);
    let size = fresh_size(ctx.state, &probe, row, at);
    zone_and_stance_for(ctx, player, row, at, flies, size).is_some()
}

/// R1879001: a fresh Unit standing in backrow zone `at.lane` (R1081000), open and unreserved, else nothing;
/// the caller vets it. R5700058: with `stack`, an occupied zone too, topping its card (R447).
pub(crate) fn summon_fresh_standing(
    ctx: &mut EffectContext<'_>,
    def_id: &str,
    player: PlayerId,
    at: &SummonPlacement,
) -> Option<CardInstance> {
    let lane = at.lane?;
    if lane < 1 || lane > row_size(Row::Backrow) {
        return None;
    }
    let slot = ZoneSlot {
        player,
        row: Row::Backrow,
        lane,
    };
    if is_reserved(ctx.state, slot) || (!is_empty(ctx.state, slot) && at.stack != Some(true)) {
        return None;
    }
    summon_fresh_into(ctx, def_id, player, &slot, at, true, false)
}

/// R5048000: a fresh Flexible Unit (R3543000) standing in backrow zone `at.lane` on its summoner's half
/// (R3554003), else nowhere.
fn summon_fresh_in_backrow(
    ctx: &mut EffectContext<'_>,
    def_id: &str,
    player: PlayerId,
    at: &SummonPlacement,
) -> Option<CardInstance> {
    let probe = face_probe(def_id, player, at.radiant == Some(true));
    if !summon_flies(ctx.state, &probe) || crate::giga::enters_giga(ctx.state, &probe) {
        return None;
    }
    if !crate::geometry::lane_in_half(ctx.state, at.lane?, summoner_half(ctx)) {
        return None;
    }
    summon_fresh_standing(ctx, def_id, player, at)
}

/// A fresh card in `slot`, standing if `stands` (R1081000), set by its Cloaked if `set` (R4327000).
pub(super) fn summon_fresh_into(
    ctx: &mut EffectContext<'_>,
    def_id: &str,
    player: PlayerId,
    slot: &ZoneSlot,
    at: &SummonPlacement,
    stands: bool,
    set: bool,
) -> Option<CardInstance> {
    let mut card = new_instance(&mut *ctx.state, def_id, player, Zone::Resolving { player });
    if at.radiant == Some(true) {
        card.radiant = true;
    }
    // R4327000: set first, as a Cloaked play (R783004), so it lands a face-down Field Trap
    // (`alt_play::set_type_of`); never public, no fresh id (R227).
    if set {
        card.set_as = Some(SetAs {
            reveal: RevealAt::Cloaked,
            set_turn: ctx.state.turn,
            echo: None,
            revealing: None,
        });
    }
    if let Some(armor) = at.armor_override {
        card.armor_override = Some(armor);
    }
    if at.chinese == Some(true) {
        card.chinese = Some(true);
    }
    // R1184003: before it lands, so it arrives at its X stats and keywords.
    if let Some(x) = at.x {
        card.x = Some(x);
    }
    if let Some(memory) = &at.memory {
        card.memory.extend(memory.clone());
    }
    // R3570002: so `place_on_field` stamps the size as a printed one (R3546002).
    if at.giga == Some(true) {
        card.granted_keywords.push(Keyword::Giga);
    }
    grant_before_landing(&mut card, at);
    // R3570001: only with a printed Evolve hook (R3536002).
    if at.enters_evolved == Some(true) && crate::evolution::can_evolve(&*ctx.state, &card) {
        card.enters_evolved = Some(true);
    }
    // R3541002: asleep before it lands, as a printed Dormant (`slumber::start_slumber_on_field` then keeps
    // its countdown).
    if at.dormant_turns.is_some_and(|turns| turns > 0) {
        card.slumber = Some(Slumber {
            turns: at.dormant_turns,
        });
    }
    // R3996100: before it lands, its cycle started by the arrival (R638), and its Reborn copy's count.
    if let Some(count) = at.brittle {
        crate::brittle_count::give_brittle_count(&*ctx.state, &mut card, count);
        card.memory.insert(REBORN_BRITTLE_KEY.to_string(), json!(count));
    }
    crate::generators::record_generator(ctx, &card);
    if summon_onto(ctx, &mut card, slot, at, None, stands) {
        Some(card)
    } else {
        None
    }
}

/// ME-ATTACKSUMMON (R1202): an existing hand Unit into its row's leftmost open zone (R64), no Cry (R1).
pub fn summon_existing_card(
    ctx: &mut EffectContext<'_>,
    card: &CardInstance,
    player: PlayerId,
) -> Option<CardInstance> {
    summon_existing(ctx, card, player, &SummonPlacement::default())
}

/// Read before R3554009's exile: the row `card` enters, or `None` if it lands nowhere.
fn existing_row(
    state: &GameState,
    card: &CardInstance,
    player: PlayerId,
    at: &SummonPlacement,
) -> Option<Row> {
    if card.zone.z() == ZoneName::Field {
        return None;
    }
    // R2533000: a tutorial-only seat's unplayable hand card is summoned by no effect.
    if let Zone::Hand { player: holder } = card.zone
        && crate::state::barred_from_play(state, holder, card)
    {
        return None;
    }
    let probe = face_probe(&card.def_id, player, card.radiant || at.radiant == Some(true));
    row_of(card_type_of(state, &probe))
}

/// Read after R3554009's exile: the zone in `row` and whether it stands, or `None` on a fizzle.
fn existing_zone(
    ctx: &EffectContext<'_>,
    card: &CardInstance,
    player: PlayerId,
    row: Row,
    at: &SummonPlacement,
) -> Option<(ZoneSlot, bool)> {
    // R2248000: its Flying where it is.
    let flies = summon_flies(ctx.state, card);
    // R3546002: size read with the summon's riders, as `place_with` does.
    let mut probe = card.clone();
    if at.radiant == Some(true) {
        probe.radiant = true;
    }
    if let Some(x) = at.x {
        probe.x = Some(x);
    }
    if at.giga == Some(true) {
        crate::effects::buff::grant_onto(&mut probe, &Keyword::Giga);
    }
    grant_before_landing(&mut probe, at);
    let size = entry_size(ctx.state, &probe, row);
    zone_and_stance_for(ctx, player, row, at, flies, size)
}

/// R4238000: whether `summon_existing` would place `card` now (R2248000, R3546002, R3554003), bar
/// `exile_below` (R3554009), which no Recruit names.
fn existing_lands(
    ctx: &EffectContext<'_>,
    card: &CardInstance,
    player: PlayerId,
    at: &SummonPlacement,
) -> bool {
    existing_row(ctx.state, card, player, at)
        .is_some_and(|row| existing_zone(ctx, card, player, row, at).is_some())
}

/// A card that already exists, moved onto the field "from anywhere else" (§6.3 Summon).
fn summon_existing(
    ctx: &mut EffectContext<'_>,
    card: &CardInstance,
    player: PlayerId,
    at: &SummonPlacement,
) -> Option<CardInstance> {
    let row = existing_row(ctx.state, card, player, at)?;
    // R3554009: before the zone is read, so the card lands on it.
    exile_below(ctx, player, row, at);
    let (slot, stands) = existing_zone(ctx, card, player, row, at)?;

    let mut moving = card.clone();
    remove_from_any_zone(ctx.state, &mut moving);
    // R227: a Trap a Recruit sets takes a fresh id, as one played face-down, so its public id never names it.
    let former_id = if lands_face_down(ctx.state, &moving, slot.row) {
        Some(fresh_face_down_id(ctx.state, &mut moving))
    } else {
        None
    };
    if at.radiant == Some(true) {
        moving.radiant = true;
    }
    if let Some(armor) = at.armor_override {
        moving.armor_override = Some(armor);
    }
    if let Some(x) = at.x {
        moving.x = Some(x);
    }
    if at.giga == Some(true) {
        crate::effects::buff::grant_onto(&mut moving, &Keyword::Giga);
    }
    grant_before_landing(&mut moving, at);
    if summon_onto(ctx, &mut moving, &slot, at, former_id, stands) {
        Some(moving)
    } else {
        None
    }
}

/// R21's roll on the landed card through `effects::buff::grant_random_keywords` (distinct keywords new to
/// it).
fn roll_random_keywords(ctx: &mut EffectContext<'_>, card: &CardInstance, count: Option<i32>) {
    let Some(count) = count.filter(|count| *count > 0) else {
        return;
    };
    // R174: named from a mark of its new stay, taken now. R5113000: an Immutable card takes it too, as how it
    // arrives.
    let effect = grant_arriving_random_keywords(json_as(json!({
        "target": { "of": "instance", "instanceId": card.id },
        "count": count,
    })));
    let before = ctx.exits_from;
    ctx.exits_from = Some(exit_mark(ctx.state));
    (effect.apply)(ctx);
    ctx.exits_from = before;
}

/// The `keywords` rider, granted stay-marked (R174) and announced. R5113000: Immutable takes it too
/// (S+ #142.1).
fn grant_summon_keywords(ctx: &mut EffectContext<'_>, card: &CardInstance, keywords: Vec<Keyword>) {
    if keywords.is_empty() {
        return;
    }
    let before = ctx.exits_from;
    ctx.exits_from = Some(exit_mark(ctx.state));
    for keyword in keywords {
        let effect = grant_arriving_keyword(json_as(json!({
            "target": { "of": "instance", "instanceId": card.id },
            "keyword": keyword,
        })));
        (effect.apply)(ctx);
    }
    ctx.exits_from = before;
}

/// R4327000: on a set card, without `keywordGranted`, which would tell the opponent which back took it (R33,
/// CLAUDE.md rule 7).
fn give_set_keywords(ctx: &mut EffectContext<'_>, card: &CardInstance, keywords: Vec<Keyword>) {
    let Some(live) = find_instance_mut(ctx.state, &card.id) else {
        return;
    };
    for keyword in keywords {
        crate::effects::buff::grant_onto(live, &keyword);
    }
}

/// §6.3 Summon, no Cry: laneless, the row's leftmost empty, unlocked, unreserved zone (R64), else an empty
/// Locked one (R688); a named lane fails when occupied or reserved (R47).
pub fn summon(args: SummonArgs) -> Effect {
    Effect::new("summon", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        let at = args.placement();

        if let Some(spec) = &args.instance {
            let Some(DamageTarget::Unit { instance }) = resolve_target(ctx, spec) else {
                return;
            };

            if let Some(moved) = summon_existing(ctx, &instance, player, &at) {
                roll_random_keywords(ctx, &moved, args.random_keywords);
            }
            return;
        }
        let Some(def_id) = &args.def_id else {
            return;
        };
        let made = if args.backrow == Some(true) {
            summon_fresh_in_backrow(ctx, def_id, player, &at)
        } else {
            summon_fresh(ctx, def_id, player, &at)
        };
        if let Some(made) = made {
            roll_random_keywords(ctx, &made, args.random_keywords);
            let keywords = args.keywords.clone().unwrap_or_default();
            if made.set_as.is_some() {
                give_set_keywords(ctx, &made, keywords);
            } else {
                grant_summon_keywords(ctx, &made, keywords);
            }
            // MD-D30, R1126: as `effects::memory::remember` writes.
            if let Some(key) = &args.remember_as
                && let Some(this) = super::targets::self_on_its_stay(ctx)
                && let Some(card) = find_instance_mut(ctx.sink.state, &this.id)
            {
                crate::work::remember_on(&mut card.memory, &ctx.data, key, json!(made.id.clone()));
            }
            // R4591005: take the open attack.
            if args.takes_attack == Some(true) {
                super::combat::redirect_open_attack(ctx, &made.id, None);
            }
        }
    })
}

/// `summonPile`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SummonPileArgs {
    /// Bottom first; the last is the top, which acts (§3.2).
    pub def_ids: Vec<String>,
    /// Who controls the pile; its owner too (R12).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
    /// A named lane; nothing when occupied or reserved (R47).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lane: Option<i32>,
    /// Every card Radiant (the Radiant Drone Battleship).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant: Option<bool>,
}

/// R1842000: `def_ids` as one §3.2 Stack pile, bottom first (Drone Battleship's Shield fought first), in
/// `zone_for`'s zone (R64, R688), each its own summon (no Cry, R1), non-Units passed. The zone is the memo,
/// so a resumed question (R151) lands on it (R113).
pub fn summon_pile(args: SummonPileArgs) -> Effect {
    lazy_part("summonPile", move |ctx, memo| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        let remembered = memo
            .as_ref()
            .and_then(Value::as_i64)
            .and_then(|lane| i32::try_from(lane).ok());
        let lane = match remembered {
            Some(lane) => lane,
            None => {
                let at = SummonPlacement {
                    lane: args.lane,
                    ..SummonPlacement::default()
                };
                let Some(slot) = zone_for(ctx, player, Row::Units, &at) else {
                    return EffectPart::default();
                };
                slot.lane
            }
        };
        let source_id = ctx.self_.as_ref().map(|me| me.id.clone());
        let effects: Vec<Effect> = args
            .def_ids
            .iter()
            .enumerate()
            .map(|(index, def_id)| {
                let def_id = def_id.clone();
                let placement = SummonPlacement {
                    lane: Some(lane),
                    stack: (index > 0).then_some(true),
                    radiant: args.radiant,
                    source_id: source_id.clone(),
                    ..SummonPlacement::default()
                };
                Effect::new("summonPileCard", move |at| {
                    let probe = face_probe(&def_id, player, placement.radiant == Some(true));
                    if card_type_of(at.state, &probe) != CardType::Unit {
                        return;
                    }
                    summon_fresh(at, &def_id, player, &placement);
                })
            })
            .collect();
        EffectPart {
            effects,
            memo: Some(json!(lane)),
        }
    })
}

/// What §10.7's copy semantics need on top of a placement: R57's two #61 deviations.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SummonCopyArgs {
    /// The card to copy (#12: `{ of: "self" }`; #61: the play's unit).
    pub of: TargetSpec,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lane: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stack: Option<bool>,
    /// #61: textless, which R23 allows even from an Immutable source.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vanilla: Option<bool>,
    /// #61: `false` drops the granted keywords R57 would carry.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub granted_keywords: Option<bool>,
}

impl SummonCopyArgs {
    /// The `SummonPlacement` half (`player`, `lane`, `stack`).
    fn placement(&self) -> SummonPlacement {
        SummonPlacement {
            player: self.player,
            lane: self.lane,
            stack: self.stack,
            ..SummonPlacement::default()
        }
    }
}

/// §10.7's `cloneInstance` and R57: radiant, buffs (none if Vanilla, R781003), granted keywords, Vanilla and
/// `statsOverride` carry; damage, exertion, counters and `summonedTurn` reset (sick, §4.1). Auras (§10.4
/// layer 5) apply afresh (§8.3 #61).
pub fn clone_of(
    ctx: &mut EffectContext<'_>,
    source: &CardInstance,
    player: PlayerId,
    args: &SummonCopyArgs,
) -> CardInstance {
    let mut copy = new_instance(
        &mut *ctx.state,
        &source.def_id,
        player,
        Zone::Resolving { player },
    );
    copy.radiant = source.radiant;
    // ME-CN, R1300: Chinese carries.
    copy.chinese = source.chinese;
    // MD-B15, R923: granted tags carry.
    copy.granted_tags = source.granted_tags.clone();
    // ME-GRANT (MD-D13): granted Death abilities carry (R57).
    copy.grants = source.grants.clone();
    copy.buffs = AttackHealth {
        attack: source.buffs.attack,
        health: source.buffs.health,
    };
    // R4587000: the this-turn buff carries (R57).
    copy.turn_buff = source.turn_buff.clone();
    // R5237001: so do N-turn grants, each to the same caster's turn.
    copy.timed_buffs = source.timed_buffs.clone();
    copy.vanilla = args.vanilla == Some(true) || source.vanilla;
    if args.granted_keywords != Some(false) {
        copy.granted_keywords = source.granted_keywords.clone();
        // R6554000: with what they cancelled.
        copy.given_luck_cancelled = source.given_luck_cancelled.clone();
    }
    if let Some(stats) = source.stats_override {
        copy.stats_override = Some(AttackHealth {
            attack: stats.attack,
            health: stats.health,
        });
    }
    // §7: a Bread Token's "Armor X" carries with its X/X (R57).
    if let Some(armor) = source.armor_override {
        copy.armor_override = Some(armor);
    }
    // B3.4 rule 4, R443: tuning and enchantments carry, Brittle not (R57).
    if let Some(tuning) = source.tuning.clone() {
        copy.tuning = Some(tuning);
    }
    if let Some(enchantments) = crate::enchantments::united_enchantments([source]) {
        copy.enchantments = Some(enchantments);
    }
    // R781003: a Vanilla copy at printed stats (#61).
    if args.vanilla == Some(true) {
        super::transform::to_printed_stats(&mut copy);
    }
    crate::generators::record_generator(ctx, &copy);
    copy
}

/// §6.3 Summon with §10.7's copy semantics (#12, #61), via `summon`'s path (R64), no Cry (§6.2, R1), so #12
/// does not fill the board for 2 mana.
pub fn summon_copy(args: SummonCopyArgs) -> Effect {
    summon_copy_with(SummonCopyWithArgs {
        copy: args,
        radiant: None,
        stats: None,
    })
}

/// `SummonCopyArgs` plus riders, apart so cards spelling `SummonCopyArgs` out compile (CLAUDE.md rule 6).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SummonCopyWithArgs {
    #[serde(flatten)]
    pub copy: SummonCopyArgs,
    /// R9663073 (VG+ #14 Radiant Crystals): "a Radiant copy", whichever face the original wears.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant: Option<bool>,
    /// R9663073: "a 1/1 copy": the copy's stats set (R1185002) as it is made, so it arrives at them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stats: Option<AttackHealth>,
}

/// `summon_copy` with riders (R9663073).
pub fn summon_copy_with(with: SummonCopyWithArgs) -> Effect {
    Effect::new("summonCopy", move |ctx| {
        // R57: "a unit on the field": one gone earlier in the list (#22's sacrifice) is not copied (R174),
        // nor a graveyard card.
        let Some(source) = instance_of(ctx, &with.copy.of) else {
            return;
        };
        if source.zone.z() != ZoneName::Field {
            return;
        }
        summon_copy_ridden(ctx, &source, &with, false);
    })
}

/// `summon_mirror`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SummonMirrorArgs {
    pub of: TargetSpec,
    /// The copy lands Radiant; else on its original's face.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant: Option<bool>,
}

/// R9663142: the memory key naming the Unit a `summon_mirror` copied.
pub const MIRROR_OF_KEY: &str = "mirrorOf";

/// R9663142 (VG+ #13 Soul Mirror): `summon_copy` for the controller, the copy remembering its original, so the
/// list can send each at its own.
pub fn summon_mirror(args: SummonMirrorArgs) -> Effect {
    Effect::new("summonMirror", move |ctx| {
        let Some(source) = instance_of(ctx, &args.of).filter(|card| card.zone.z() == ZoneName::Field) else {
            return;
        };
        let with = SummonCopyWithArgs {
            copy: SummonCopyArgs {
                of: args.of.clone(),
                player: None,
                lane: None,
                stack: None,
                vanilla: None,
                granted_keywords: None,
            },
            radiant: args.radiant,
            stats: None,
        };
        summon_copy_ridden(ctx, &source, &with, true);
    })
}

/// `summon_copy` of `source` as handed over, wherever it is by now.
pub(crate) fn summon_copy_of(ctx: &mut EffectContext<'_>, source: &CardInstance, args: &SummonCopyArgs) {
    let with = SummonCopyWithArgs {
        copy: args.clone(),
        radiant: None,
        stats: None,
    };
    summon_copy_ridden(ctx, source, &with, false);
}

/// `mirrored`: the copy remembers its original (R9663142).
fn summon_copy_ridden(
    ctx: &mut EffectContext<'_>,
    source: &CardInstance,
    with: &SummonCopyWithArgs,
    mirrored: bool,
) {
    let args = &with.copy;
    let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
    let Some(row) = row_of(card_type_of(ctx.state, source)) else {
        return;
    };

    // Zone first, so a fizzle creates nothing and takes no id. R2248000: a Flying copy may stand in the
    // backrow.
    let at = args.placement();
    let flies = summon_flies(ctx.state, source);
    // R3546000: a copy of a GIGA or a wide Unit lands whole or not at all.
    let size = entry_size(ctx.state, source, row);
    let Some((slot, stands)) = zone_and_stance_for(ctx, player, row, &at, flies, size) else {
        return;
    };
    let mut copy = clone_of(ctx, source, player, args);
    copy.radiant |= with.radiant == Some(true);
    if let Some(stats) = with.stats {
        super::health::write_set_stats(ctx.state, &mut copy, stats);
    }
    if mirrored {
        copy.memory
            .insert(MIRROR_OF_KEY.to_string(), Value::String(source.id.clone()));
    }
    summon_onto(ctx, &mut copy, &slot, &at, None, stands);
}

/// `summonRandom`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SummonRandomArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub query: Option<CatalogQueryArgs>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lane: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stack: Option<bool>,
}

impl SummonRandomArgs {
    /// The `SummonPlacement` half of these arguments.
    fn placement(&self) -> SummonPlacement {
        SummonPlacement {
            player: self.player,
            lane: self.lane,
            stack: self.stack,
            radiant: self.radiant,
            ..SummonPlacement::default()
        }
    }
}

/// `SummonRandomArgs` plus riders, apart so cards spelling `SummonRandomArgs` out compile (CLAUDE.md rule 6).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SummonRandomWithArgs {
    #[serde(flatten)]
    pub random: SummonRandomArgs,
    /// R3570006 (S+ #142.1 Mindustrial Golem): keywords the drawn card gains as it lands
    /// (`SummonArgs.keywords`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keywords: Option<Vec<Keyword>>,
    /// R3570002 (S+ #142 entry 3): enters GIGA (`SummonPlacement.giga`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub giga: Option<bool>,
    /// R3570001 (S+ #142.2 Swarm Golem): enters evolved where it prints an Evolve hook
    /// (`SummonPlacement.enters_evolved`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enters_evolved: Option<bool>,
    /// R5239001 (FvH #97): enters Dormant for this many controller turns, as `summon`'s `dormantTurns`
    /// (R3541002); absent or 0 awake.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dormant_turns: Option<i32>,
}

/// §6.3 Summon from a random pool (#67, #95 Call to Chaos): one `rng.pick` over `query({ …, excludeDefId })`
/// (§10.7, §5.1, R387) in `apply`, lest replays desync (§9.3, R60), before placement, as the def picks the
/// row (R64, R47, §3.2/R33). R129: only when a pool card fits. R3563000: the run's tally.
pub fn summon_random(args: SummonRandomArgs) -> Effect {
    summon_random_with(SummonRandomWithArgs {
        random: args,
        ..SummonRandomWithArgs::default()
    })
}

/// `summon_random` with riders (R3570001, R3570002, R3570006); one pick, only when a zone fits (R129), a
/// GIGA's included (R3570002).
pub fn summon_random_with(with: SummonRandomWithArgs) -> Effect {
    let args = with.random.clone();
    Effect::new("summonRandom", move |ctx| {
        // §5.1: never the card that generated it.
        let own = ctx
            .self_
            .as_ref()
            .map(|me| me.def_id.clone())
            .or_else(|| ctx.def_id.clone());
        let asked: CatalogQueryArgs = args.query.clone().unwrap_or_default();
        // R6369000: every set's, the pick preferring the format.
        let pool = query_whole(&excluding_def_id(Some(&*ctx.state), &asked, own.as_deref()));
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        let at = SummonPlacement {
            giga: with.giga,
            enters_evolved: with.enters_evolved,
            // R5239001: as `summon`'s `dormantTurns` (R3541002).
            dormant_turns: with.dormant_turns,
            ..args.placement()
        };
        let rows: IndexSet<Row> = pool.iter().filter_map(|def| row_of(def.type_)).collect();
        // R2248000: a Flexible pool Unit (R3543000) may stand in the backrow.
        let giga = at.giga == Some(true);
        let size = Size::of(giga, false);
        let a_flier_lands = || {
            // R3570002: a GIGA never stands, so a flier saves no draw.
            !giga
                && at.lane.is_none()
                && pool.iter().any(|def| {
                    def.type_ == CardType::Unit
                        && def
                            .base
                            .keywords
                            .iter()
                            .any(|keyword| crate::layers::grants_flexible(keyword.kind()))
                })
                && first_standing_zone(ctx.state, player, &|_| true).is_some()
        };
        // R3570002: a GIGA draw needs its four-zone fit (R129).
        if !rows
            .iter()
            .any(|row| zone_and_stance_for(ctx, player, *row, &at, false, size).is_some())
            && !a_flier_lands()
        {
            return;
        }

        let Some(def_id) =
            pick_generated_unique(ctx.sink.rng, &pool, None, &mut ctx.draw_tally).map(|def| def.id.clone())
        else {
            return;
        };
        // R3570006: keywords after landing, as `summon`'s rider.
        if let Some(made) = summon_fresh(ctx, &def_id, player, &at) {
            grant_summon_keywords(ctx, &made, with.keywords.clone().unwrap_or_default());
        }
    })
}

/// Which library cards a Recruit considers beyond "a permanent" (§6.3).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct RecruitFilter {
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    pub type_: Option<OneOrMany<CardType>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tags: Option<Vec<Tag>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub not_tags: Option<Vec<Tag>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_range: Option<CostRange>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub def_id: Option<OneOrMany<String>>,
    /// R5238005: only these sets (`CardDef.set`); absent, any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub set: Option<OneOrMany<SetName>>,
}

/// No value is an empty list, one value a list of one.
fn as_list<T: Clone + PartialEq>(value: Option<&OneOrMany<T>>) -> Vec<T> {
    match value {
        None => Vec::new(),
        Some(values) => values.as_slice().to_vec(),
    }
}

/// A Recruit's filter at R65's cost (`effective_cost`), as #30 and #94 read library cards (R24, R66): X is 0,
/// `costMod` and `costOverride` kept (R78, R766).
fn matches_filter(ctx: &EffectContext<'_>, card: &CardInstance, filter: &RecruitFilter) -> bool {
    let def = def_of(Some(&*ctx.state), &card.def_id);
    let types = as_list(filter.type_.as_ref());
    if !types.is_empty() && !types.contains(&card_type_of(ctx.state, card)) {
        return false;
    }
    let def_ids = as_list(filter.def_id.as_ref());
    if !def_ids.is_empty() && !def_ids.contains(&def.id) {
        return false;
    }
    // R5238005: its definition's set, as a catalog pool reads it.
    let sets = as_list(filter.set.as_ref());
    if !sets.is_empty() && !sets.contains(&def.set) {
        return false;
    }
    // MD-B15, R923: granted tags count.
    let tags = crate::query::tags_of(ctx.state, card);
    if let Some(wanted) = &filter.tags
        && !wanted.iter().all(|tag| tags.contains(tag))
    {
        return false;
    }
    if let Some(not_tags) = &filter.not_tags
        && not_tags.iter().any(|tag| tags.contains(tag))
    {
        return false;
    }

    let cost = effective_cost(ctx.state, card, Default::default());
    if let Some(wanted) = filter.cost
        && cost != wanted
    {
        return false;
    }
    if let Some(min) = filter.cost_range.and_then(|range| range.min)
        && cost < min
    {
        return false;
    }
    if let Some(max) = filter.cost_range.and_then(|range| range.max)
        && cost > max
    {
        return false;
    }
    true
}

/// Where a Recruit scans (B5 E25): a library top down (§6.3) or an exile newest first (chronological, §3;
/// Classic #1 Radiant).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum RecruitSource {
    Library,
    Exile,
}

/// The pile a Recruit scans, in scan order: a library top down, an exile newest first.
fn recruit_pile(ctx: &EffectContext<'_>, from: RecruitSource, whose: PlayerId) -> Vec<CardInstance> {
    let side = &ctx.state.players[whose];
    match from {
        RecruitSource::Exile => side.exile.iter().rev().cloned().collect(),
        RecruitSource::Library => side.library.clone(),
    }
}

/// A permanent (§6.3, R43) matching the filter, never a unit-token card, which leaves a library only by draw
/// (R11, R218).
fn recruitable(ctx: &EffectContext<'_>, card: &CardInstance, filter: &RecruitFilter) -> bool {
    is_permanent_type(card_type_of(ctx.state, card))
        && !is_unit_token(ctx.state, card)
        && matches_filter(ctx, card, filter)
}

/// R690: the first valid (R4238000) non-(X)-cost card, recruited with no X; an (X)-cost one only when alone.
fn skip_x_cost(ctx: &EffectContext<'_>, cards: Vec<CardInstance>) -> Vec<CardInstance> {
    if cards.is_empty() {
        return cards;
    }
    let solid: Vec<CardInstance> = cards
        .iter()
        .filter(|card| !is_x_cost(ctx.state, card))
        .cloned()
        .collect();
    if solid.is_empty() { cards } else { solid }
}

/// One scan's valid targets in scan order (before R690): recruitable cards a summon would place now
/// (R4238000).
fn valid_in_pile(
    ctx: &EffectContext<'_>,
    from: RecruitSource,
    whose: PlayerId,
    filter: &RecruitFilter,
    player: PlayerId,
    at: &SummonPlacement,
) -> Vec<CardInstance> {
    let mut valid = Vec::new();
    for card in recruit_pile(ctx, from, whose) {
        if recruitable(ctx, &card, filter) && existing_lands(ctx, &card, player, at) {
            valid.push(card);
        }
    }
    valid
}

/// #98 radiant: §6.3's Make Radiant, cued (§10.3) as `radiantSet` (§10.10) even on a Radiant card (R177).
fn announce_radiant(ctx: &mut EffectContext<'_>, recruited: Option<&CardInstance>, radiant: Option<bool>) {
    if let Some(recruited) = recruited
        && radiant == Some(true)
    {
        ctx.events.push(GameEvent::RadiantSet {
            instance_id: recruited.id.clone(),
            def_id: recruited.def_id.clone(),
            zone: recruited.zone.clone(),
        });
    }
}

/// `recruit`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct RecruitArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filter: Option<RecruitFilter>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lane: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<RecruitSource>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub whose: Option<PlayerSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<i32>,
    /// R9663074 (VG+ #14 Unending Stampede): "your most expensive": each scan takes the match of the highest cost
    /// (R65), the first of a tie in scan order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dearest: Option<bool>,
}

/// §6.3 Recruit: the pile's first matching permanent that lands, top down, per R64 (R4238000). B5 E25: `from:
/// "exile"` newest first; `whose` names the pile (Classic #1 Radiant: owner unchanged, §3.2, R12; dies to its
/// controller's graveyard, R2618000); `count` is N scans in turn (Classic #31 and #65 Radiant, Core #69).
/// (X)-cost cards last (R690).
pub fn recruit(args: RecruitArgs) -> Effect {
    Effect::new("recruit", move |ctx| {
        let scan = RecruitScan::of(ctx, &args);
        let scans = args.count.unwrap_or(1).max(1);
        for _ in 0..scans {
            let Some(found) = scan.target(ctx) else {
                return;
            };

            let recruited = summon_existing(ctx, &found, scan.player, &scan.at);
            announce_radiant(ctx, recruited.as_ref(), args.radiant);
        }
    })
}

/// What one `recruit` scan reads off its arguments, the same for each of its scans.
struct RecruitScan {
    /// Who summons the card.
    player: PlayerId,
    /// Whose pile is scanned.
    whose: PlayerId,
    from: RecruitSource,
    filter: RecruitFilter,
    at: SummonPlacement,
    dearest: bool,
}

impl RecruitScan {
    fn of(ctx: &EffectContext<'_>, args: &RecruitArgs) -> Self {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        let whose = match args.whose {
            None => player,
            Some(spec) => player_of(ctx, spec),
        };
        RecruitScan {
            player,
            whose,
            from: args.from.unwrap_or(RecruitSource::Library),
            filter: args.filter.clone().unwrap_or_default(),
            at: SummonPlacement {
                lane: args.lane,
                radiant: args.radiant,
                ..SummonPlacement::default()
            },
            dearest: args.dearest == Some(true),
        }
    }

    /// The first valid target (R4238000) in R690's order; R9663074: the dearest of them, first of a tie.
    fn target(&self, ctx: &EffectContext<'_>) -> Option<CardInstance> {
        let valid = valid_in_pile(ctx, self.from, self.whose, &self.filter, self.player, &self.at);
        let valid = skip_x_cost(ctx, valid);
        if !self.dearest {
            return valid.into_iter().next();
        }
        let cost = |card: &CardInstance| effective_cost(ctx.state, card, Default::default());
        valid.into_iter().rev().max_by_key(|card| cost(card))
    }
}

/// R4238000: what `recruit(args)`'s first scan would take now, moving nothing (`query::recruit_takes`).
pub(crate) fn recruit_target(ctx: &EffectContext<'_>, args: &RecruitArgs) -> Option<CardInstance> {
    RecruitScan::of(ctx, args).target(ctx)
}

/// `recruitAll`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct RecruitAllArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filter: Option<RecruitFilter>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<RecruitSource>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub whose: Option<PlayerSpec>,
}

/// B5 E25, Classic #60 Pile On: the pile read once, landable matches at the start (R4238000), each summoned
/// where its row (or a flier's backrow, R2248000) has a zone; Spells, unit-token cards (§6.3, R218) and
/// (X)-cost ones unless alone (R690) stay. The list is the memo (R151, R113).
pub fn recruit_all(args: RecruitAllArgs) -> Effect {
    lazy_part("recruitAll", move |ctx, memo| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        let whose = match args.whose {
            None => player,
            Some(spec) => player_of(ctx, spec),
        };
        let filter = args.filter.clone().unwrap_or_default();
        let pile = args.from.unwrap_or(RecruitSource::Library);
        let ids: Vec<String> = match memo.as_ref().and_then(Value::as_array) {
            Some(listed) => listed
                .iter()
                .filter_map(|id| id.as_str().map(str::to_string))
                .collect(),
            None => skip_x_cost(
                ctx,
                valid_in_pile(ctx, pile, whose, &filter, player, &SummonPlacement::default()),
            )
            .into_iter()
            .map(|card| card.id)
            .collect(),
        };
        let effects: Vec<Effect> = ids
            .iter()
            .map(|id| {
                let id = id.clone();
                Effect::new("recruitOne", move |at| {
                    let Some(card) = recruit_pile(at, pile, whose)
                        .into_iter()
                        .find(|candidate| candidate.id == id)
                    else {
                        return;
                    };
                    summon_existing(at, &card, player, &SummonPlacement::default());
                })
            })
            .collect();
        EffectPart {
            effects,
            memo: Some(json!(ids)),
        }
    })
}

/// `fillBoard`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct FillBoardArgs {
    pub def_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stats_override: Option<StatsOverride>,
    /// §7: "Armor X" beside `stats_override` (#22 radiant's copies).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub armor_override: Option<i32>,
    /// MD-B3, R942: the row; default units (Meditative #26 fills the backrow).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub row: Option<Row>,
    /// MD-B3, R942: default `player`'s side; `any` fills both, active side first (R68), each zone for its
    /// side's player.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side: Option<ScopeSide>,
    /// MD-B3, R942: the side whose summons are Radiant (Meditative #26's Radiant face).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant_for: Option<PlayerSpec>,
    /// ME-CN, R1185002: in Chinese (M+ #21 Harmony Spirit's Radiant face).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chinese: Option<bool>,
    /// R3996100: Brittle N, Reborn copy too (`SummonPlacement.brittle`; M #56 House Party).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub brittle: Option<i32>,
}

/// §7, R64: the token into every empty, unreserved unit zone, Locked included (`fill_board_zones`, R1136000),
/// then a flier's backrow zones (R2248000, `fill_backrow_zones`); both passes skip the Black Hole's lane
/// (R3554000, R6299000); `row: backrow`, unlocked backrow zones only (MD-B3, R942).
pub fn fill_board(args: FillBoardArgs) -> Effect {
    Effect::new("fillBoard", move |ctx| {
        let row = args.row.unwrap_or(Row::Units);
        let players: Vec<PlayerId> = match args.side {
            Some(side) => sides_of(ctx, Some(side)),
            None => vec![player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide))],
        };
        for player in players {
            let probe = face_probe(&args.def_id, player, args.radiant == Some(true));
            if row_of(card_type_of(ctx.state, &probe)) != Some(row) {
                continue;
            }
            let radiant = args.radiant == Some(true)
                || args.radiant_for.map(|spec| player_of(ctx, spec)) == Some(player);
            let slots = match row {
                Row::Units => fill_board_zones(ctx.state, player),
                Row::Backrow => open_zones(ctx.state, player, row),
            };
            let at = |lane: i32| SummonPlacement {
                lane: Some(lane),
                radiant: if radiant { Some(true) } else { None },
                stats_override: args.stats_override,
                armor_override: args.armor_override,
                chinese: args.chinese,
                brittle: args.brittle,
                ..SummonPlacement::default()
            };
            for slot in slots {
                summon_fresh(ctx, &args.def_id, player, &at(slot.lane));
            }
            if row == Row::Units && summon_flies(ctx.state, &probe) {
                for slot in fill_backrow_zones(ctx.state, player) {
                    if !crate::skirmish::backrow_has_room(ctx.state, player) {
                        break;
                    }
                    summon_fresh_standing(ctx, &args.def_id, player, &at(slot.lane));
                }
            }
        }
    })
}

/// `fillBoardRandom`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct FillBoardRandomArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub query: Option<CatalogQueryArgs>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant: Option<bool>,
}

/// R1080 (M #51): a pick (R60) per zone `fill_board` fills (R64, R1136000), repeats unless
/// `UNIQUE_RANDOM_DRAWS` (R3563000), from `summon_random`'s Units (R380, R387); none, no draw (R129).
pub fn fill_board_random(args: FillBoardRandomArgs) -> Effect {
    Effect::new("fillBoardRandom", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        let slots = fill_board_zones(ctx.state, player);
        if slots.is_empty() {
            return;
        }
        let own = ctx
            .self_
            .as_ref()
            .map(|me| me.def_id.clone())
            .or_else(|| ctx.def_id.clone());
        let asked: CatalogQueryArgs = args.query.clone().unwrap_or_default();
        // R6369000: every set's Units, the pick preferring the format.
        let pool: Vec<_> = query_whole(&excluding_def_id(Some(&*ctx.state), &asked, own.as_deref()))
            .into_iter()
            .filter(|def| def.type_ == CardType::Unit)
            .collect();
        if pool.is_empty() {
            return;
        }
        for slot in slots {
            let Some(def_id) = pick_generated_unique(ctx.sink.rng, &pool, None, &mut ctx.draw_tally)
                .map(|def| def.id.clone())
            else {
                return;
            };
            let at = SummonPlacement {
                lane: Some(slot.lane),
                radiant: args.radiant,
                ..SummonPlacement::default()
            };
            summon_fresh(ctx, &def_id, player, &at);
        }
    })
}

/// `summonRandomFromHand`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SummonRandomFromHandArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant: Option<bool>,
}

/// R1083 (M #63): a random hand Unit, placed as `summon` (R64, R688, R2248000); drawn only with a zone, empty
/// Locked included (R5380002), and a Unit in hand (R129); hidden until it lands (R177); Radiant on the
/// Radiant face.
pub fn summon_random_from_hand(args: SummonRandomFromHandArgs) -> Effect {
    Effect::new("summonRandomFromHand", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        let units: Vec<_> = ctx.state.players[player]
            .hand
            .iter()
            .filter(|card| card_type_of(ctx.state, card) == CardType::Unit)
            // R2533000: among Units the hand may play.
            .filter(|card| !crate::state::barred_from_play(ctx.state, player, card))
            .cloned()
            .collect();
        // R129: no zone, no pick; R5380002: empty Locked counts (R688); R2248000: a backrow zone for a Flying
        // hand Unit too.
        let a_flier_lands = || {
            first_standing_zone(ctx.state, player, &|_| true).is_some()
                && units.iter().any(|card| summon_flies(ctx.state, card))
        };
        if first_entry_zone(ctx.state, player, Row::Units).is_none() && !a_flier_lands() {
            return;
        }
        let Some(picked) = ctx.sink.rng.pick(&units).cloned() else {
            return;
        };
        let source_id = ctx.self_.as_ref().map(|me| me.id.clone());
        let at = SummonPlacement {
            source_id,
            ..SummonPlacement::default()
        };
        let Some(moved) = summon_existing(ctx, &picked, player, &at) else {
            return;
        };
        if args.radiant == Some(true) {
            // R174: aimed at the new stay, as `roll_random_keywords` aims.
            let effect = set_radiant(json_as(json!({ "instanceId": moved.id })));
            let before = ctx.exits_from;
            ctx.exits_from = Some(exit_mark(ctx.state));
            (effect.apply)(ctx);
            ctx.exits_from = before;
        }
    })
}
