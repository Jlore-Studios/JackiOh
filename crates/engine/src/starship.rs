//! The Starship (SPEC §6.1 Starship Piece and Starship, §6.2 When launched, §6.3 Launch; R1852000–R1852007).
//!
//! - **The piece.** No rule until the card dies (§4.5, unless a replacement sends it elsewhere); after the
//!   pass's Reborn returns and graveyard report, its base copy (`piece_copy`, R2521000) fuses into the
//!   Dormant Starship of the player whose graveyard it entered (R77), one summoned if need be (R1852000,
//!   R1852002, R2618000). A discard or mill fuses nothing.
//! - **The hull.** `DORMANT_STARSHIP_DEF_ID`, a 0/0 Dormant Unit remembering its pieces
//!   (`CardInstance.starship`, R1852005), summoned into the backrow middle first, else the unit row
//!   (R2249000), else onto the lane-3 unit zone, never the Black Hole's lane (R6300000); the copy fuses at
//!   once, so no check sees it at 0/0. A Fuse never makes it a piece (R1852001).
//! - **The launch.** While Dormant, its one ability is the engine's launch (`STARSHIP_LAUNCH_COST`,
//!   R1852006, R9652000); any hull's awakening launches it: a random name (R1852004), `starshipLaunched`, fused Cries
//!   as a triggered Cry's (R467), then "When launched" (R1852003). No keyword: the layers read its tag as
//!   Flying and Ranged (R3038000, R3038001).
//! - **The exile.** A Stack card played onto it is exiled before it resolves (R1852007), the one exception to
//!   R1839003.
//!
//! In a skirmish a piece waits off the board and the ship is made as it launches (R9253000, `skirmish.rs`).
//!
//! Every field is absent on a card that is no Starship, so a game without one hashes and replays as before
//! (D14).

use crate::config::{
    DORMANT_STARSHIP_DEF_ID, PERCENT, SKIRMISH_PIECE_SHARE, STARSHIP_FULL_ROW_LANE, STARSHIP_LANE_ORDER,
    STARSHIP_LAUNCH_USES, STARSHIP_NAMES,
};
use crate::script::{ActivationCost, ActivationDecl, ActivationUses, EngineSink, TriggerDef, hook};
use crate::state::{
    CardInstance, GameState, ModifierKind, StarshipMemory, StarshipPieceRecord, find_instance,
    find_instance_mut, new_instance,
};
use crate::subsystems::fuse::{FuseArgs, fuse};
use crate::wire::{
    AttackHealth, GameEvent, GameEventType, KeywordKind, PlayerId, Row, Tag, Zone, ZoneName, has_keyword,
};
use crate::zones::{
    PlaceOnFieldOptions, ZoneSlot, is_open, place_on_field, place_standing_on_field, takes_move,
};

/// R1852003: the launch's ability id.
pub const STARSHIP_LAUNCH_ABILITY: &str = "launch";

// Reads

/// R1852000: a collected card, read before it moved, dies as a piece.
pub fn dies_as_piece(state: &GameState, card: &CardInstance) -> bool {
    is_starship_piece(state, card)
}

/// R1852000, R1859003: a Starship Piece now, through the layers; a face-down card is none (R1487000, #131).
pub fn is_starship_piece(state: &GameState, card: &CardInstance) -> bool {
    !crate::preview::is_face_down(state, card)
        && has_keyword(
            &crate::layers::unit_view(state, card).keywords,
            KeywordKind::StarshipPiece,
        )
}

/// R1852000: its running text is a hull (`StaticFlags.starship_hull`).
pub fn is_hull(state: &GameState, card: &CardInstance) -> bool {
    crate::scripts::flags_of(state, card).starship_hull == Some(true)
}

/// R1852000, R1852005: a face-up Unit hull arriving starts an empty memory; a move within the field is none
/// (R638).
pub fn start_starship_on_field(
    state: &GameState,
    card: &mut CardInstance,
    from_off_field: bool,
    as_unit: bool,
) {
    if !from_off_field || !as_unit || card.set_as.is_some() || card.starship.is_some() {
        return;
    }
    if is_hull(state, card) {
        card.starship = Some(StarshipMemory::default());
    }
}

/// R1852000: a Starship on the field, not launched.
pub fn is_dormant_starship(card: &CardInstance) -> bool {
    card.starship.is_some() && crate::slumber::is_slumbering(card)
}

/// R1852003: a launched Starship, on the field (R78's reset clears the memory).
pub fn is_launched_starship(card: &CardInstance) -> bool {
    card.starship
        .as_ref()
        .is_some_and(|memory| memory.launched.is_some())
}

/// R1852000, R1852005: `player`'s Dormant Starships in lane order, buried or not (R1839003); R3539000 (S+ #80
/// No Turning Back): a random launch's pool.
pub fn dormant_starships_of(state: &GameState, player: PlayerId) -> Vec<&CardInstance> {
    let side = &state.players[player];
    // R2249000: in the backrow, or beneath a pile there, too.
    side.units
        .iter()
        .flatten()
        .flatten()
        .chain(side.backrow.iter().flatten())
        .chain(side.backrow_piles.iter().flatten().flatten())
        .filter(|card| is_dormant_starship(card))
        .collect()
}

/// R1852000, R1852005: the first in lane order, buried or not (R1839003).
pub fn dormant_starship_of(state: &GameState, player: PlayerId) -> Option<&CardInstance> {
    dormant_starships_of(state, player).into_iter().next()
}

/// R6216004: a Starship's strength, its pieces' printed Costs summed.
pub fn pieces_mana(state: &GameState, card: &CardInstance) -> i32 {
    let pieces: Vec<String> = starship_pieces_of(card)
        .into_iter()
        .map(|piece| piece.def_id)
        .collect();
    loadout_mana(state, &pieces)
}

/// `pieces_mana` of a loadout not aboard yet.
pub fn loadout_mana(state: &GameState, pieces: &[String]) -> i32 {
    pieces
        .iter()
        .filter_map(|piece| crate::catalog::find_def(Some(state), piece))
        .map(crate::catalog::query_cost)
        .sum()
}

/// R1852005 (#137 Starfleet Commander): `player` has a Dormant Starship.
pub fn building_a_ship(state: &GameState, player: PlayerId) -> bool {
    dormant_starship_of(state, player).is_some()
}

/// R1852005: a Starship's pieces, oldest first.
pub fn starship_pieces_of(card: &CardInstance) -> Vec<StarshipPieceRecord> {
    card.starship
        .as_ref()
        .map(|memory| memory.pieces.clone())
        .unwrap_or_default()
}

/// R1852005 (#137.4 Space Doctrine): `player`'s last-launched Starship on the field.
pub fn launched_starship_of(state: &GameState, player: PlayerId) -> Option<&CardInstance> {
    crate::zones::units_on_field_of(state, player)
        .into_iter()
        .filter(|card| card.controller == player)
        .filter_map(|card| {
            card.starship
                .as_ref()
                .and_then(|memory| memory.launched)
                .map(|at| (at, card))
        })
        .max_by_key(|(at, _)| *at)
        .map(|(_, card)| card)
}

// A piece dies (R1852000–R1852002)

/// R2521000: the definition a dead piece's copy is of: the card it still is (R9157000), or a Fused token's last
/// ingredient (whose instance it kept, R1852001's host), walked down; else its own (R1878001, R1878003).
fn base_piece_def(state: &GameState, def_id: &str) -> String {
    let def_id = crate::catalog::identity_of(def_id);
    let kept = crate::catalog::find_def(Some(state), def_id)
        .and_then(|def| def.ingredients.as_ref())
        .and_then(|specs| specs.last());
    match kept {
        Some(kept) => base_piece_def(state, &kept.def_id),
        None => def_id.to_string(),
    }
}

/// R1852000, R2521000: a dead piece's fusing copy, a fresh card owned by the Starship's player (R2618000), of
/// `base_piece_def`, off `snapshot` (R89); of R57's copy it keeps the Radiant face, a token's X/X (R175) and
/// language (R1300), never tuning (B3.4).
fn piece_copy(state: &mut GameState, snapshot: &CardInstance) -> CardInstance {
    let owner = snapshot.controller;
    let def_id = base_piece_def(state, &snapshot.def_id);
    let mut copy = new_instance(state, &def_id, owner, Zone::Gone { player: owner });
    copy.radiant = snapshot.radiant;
    copy.stats_override = snapshot.stats_override;
    copy.armor_override = snapshot.armor_override;
    copy.chinese = snapshot.chinese;
    copy
}

/// R2249000: where a new Dormant Starship goes and whether it stacks: middle first, backrow before unit row,
/// open before empty Locked (R688); with both rows full, on their lane-3 unit zone (R1852000). R6300000:
/// never the Black Hole's lane: no Locked zone there, and the stack takes the first lane of
/// `STARSHIP_LANE_ORDER` outside it.
fn starship_zone(state: &GameState, player: PlayerId) -> (ZoneSlot, bool) {
    let in_order = |row: Row| {
        STARSHIP_LANE_ORDER
            .into_iter()
            .map(move |lane| ZoneSlot { player, row, lane })
    };
    // Not BOTH_ROWS: a Starship looks in the backrow before the unit row, so the order is the rule.
    let rows = [Row::Backrow, Row::Units];
    let open = rows
        .iter()
        .flat_map(|row| in_order(*row))
        .find(|slot| is_open(state, *slot));
    // R6300000: the hole's lane is no entry zone (R3554000), Locked or stacked.
    let outside_hole = |slot: &ZoneSlot| !crate::geometry::in_hole(state, *slot);
    let locked = || {
        rows.iter()
            .flat_map(|row| in_order(*row))
            .find(|slot| takes_move(state, *slot) && outside_hole(slot))
    };
    let stack = || {
        let full_row = ZoneSlot {
            player,
            row: Row::Units,
            lane: STARSHIP_FULL_ROW_LANE,
        };
        std::iter::once(full_row)
            .chain(in_order(Row::Units))
            .find(outside_hole)
            .unwrap_or(full_row)
    };
    match open.or_else(locked) {
        Some(slot) => (slot, false),
        None => (stack(), true),
    }
}

/// R9255005: whether `player`'s board is full and a Starship can still land, on a pile.
pub(crate) fn may_top_a_full_board(state: &GameState, player: PlayerId) -> bool {
    let (slot, stack) = starship_zone(state, player);
    stack && crate::zones::accepts_stack_card(state, slot, Default::default())
}

/// R1852000: summons `player` a Dormant Starship, in the backrow as a Flying Unit may stand (R1081000);
/// `None` when no catalog holds it, the zone is held for a Reborn (R64) or it would top a wide Unit (R9699000).
fn summon_dormant_starship(sink: &mut EngineSink<'_>, player: PlayerId) -> Option<String> {
    crate::catalog::find_def(Some(&*sink.state), DORMANT_STARSHIP_DEF_ID)?;
    let (slot, stack) = starship_zone(sink.state, player);
    if !crate::zones::is_reserved(sink.state, slot) && !(stack && crate::giga::is_wide_at(sink.state, slot)) {
        let mut card = new_instance(
            sink.state,
            DORMANT_STARSHIP_DEF_ID,
            player,
            Zone::Resolving { player },
        );
        let options = PlaceOnFieldOptions { stack: Some(stack) };
        let placed = if slot.row == Row::Backrow {
            place_standing_on_field(sink.state, &mut card, slot, options)
        } else {
            place_on_field(sink.state, &mut card, slot, options)
        };
        if placed {
            let turn = sink.state.turn;
            let id = card.id.clone();
            if let Some(live) = find_instance_mut(sink.state, &id) {
                live.summoned_turn = Some(turn);
            }
            sink.events.push(GameEvent::Summoned {
                player,
                instance_id: id.clone(),
                def_id: DORMANT_STARSHIP_DEF_ID.to_string(),
                row: slot.row,
                lane: slot.lane,
                former_id: None,
                source_id: None,
                arrived_during: None,
                exits_from: None,
                creator: None,
                via: None,
            });
            return Some(id);
        }
    }
    None
}

/// R1852000–R1852002: a dead piece (`snapshot`, R89) fuses its base copy (R2521000) into the Dormant Starship
/// of the player whose graveyard it entered (R1852002, R2618000), one summoned if need be: R77's fusion, the
/// Starship kept, the copy on its face (R469), the Starship no piece (R1852001). Nothing when no Starship can
/// be had or past `FUSED_CARDS_CAP` (R874000).
pub fn fuse_dead_piece(sink: &mut EngineSink<'_>, snapshot: &CardInstance) {
    fuse_piece(sink, snapshot, false);
}

/// `fuse_dead_piece`'s fusion; `made` when no death is behind it, a card made to fuse (R7373000).
fn fuse_piece(sink: &mut EngineSink<'_>, snapshot: &CardInstance, made: bool) {
    let owner = snapshot.controller;
    if crate::skirmish::is_skirmish(sink.state) {
        set_piece_aside(sink, snapshot);
        return;
    }
    let ship_id = match dormant_starship_of(sink.state, owner) {
        Some(ship) => ship.id.clone(),
        None => match summon_dormant_starship(sink, owner) {
            Some(id) => id,
            None => return,
        },
    };
    fuse_copy_into(sink, &ship_id, snapshot, false, made);
}

/// R1852005, R9253000: what is kept of a fused copy.
fn record_of(state: &GameState, copy: &CardInstance) -> StarshipPieceRecord {
    StarshipPieceRecord {
        def_id: copy.def_id.clone(),
        radiant: copy.radiant.then_some(true),
        stats: copy
            .stats_override
            .filter(|_| crate::skirmish::is_skirmish(state)),
    }
}

/// R9264002: rounded up.
fn piece_share(stat: i32) -> i32 {
    (stat * SKIRMISH_PIECE_SHARE + PERCENT - 1).div_euclid(PERCENT)
}

/// R9253000: in a skirmish a piece waits off the board, until its side has launched.
fn set_piece_aside(sink: &mut EngineSink<'_>, snapshot: &CardInstance) {
    let player = snapshot.controller;
    let mut copy = piece_copy(sink.state, snapshot);
    let kept = crate::skirmish::fighters_of(sink.state, player)
        .into_iter()
        .filter_map(|unit| crate::scripts::flags_of(sink.state, unit).keeps_piece_gains)
        .max();
    let gained = AttackHealth {
        attack: snapshot.buffs.attack.max(0),
        health: snapshot.buffs.health.max(0),
    };
    let face = crate::layers::face_of(sink.state, &copy);
    let times = kept.unwrap_or(0);
    copy.stats_override = Some(AttackHealth {
        attack: piece_share(face.attack) + times * gained.attack,
        health: piece_share(face.health) + times * gained.health,
    });
    let record = record_of(sink.state, &copy);
    if let Some(skirmish) = sink.state.skirmish.as_mut()
        && !skirmish.starships[player].launched
    {
        skirmish.starships[player].pieces.push(record);
    }
}

/// R9253000: `player`'s waiting pieces as one Starship, launched free. One a card asked for is a copy, and the pieces
/// go on waiting (R9264003).
pub(crate) fn launch_waiting(sink: &mut EngineSink<'_>, player: PlayerId) {
    let Some(skirmish) = sink.state.skirmish.as_mut() else {
        return;
    };
    let waiting = &mut skirmish.starships[player];
    let gained = waiting.gained;
    let pieces = if std::mem::take(&mut waiting.asked) {
        waiting.pieces.clone()
    } else {
        waiting.launched = true;
        std::mem::take(&mut waiting.pieces)
    };
    let Some(ship) = summon_dormant_starship(sink, player) else {
        return;
    };
    for piece in &pieces {
        fuse_recorded_piece_into(sink, &ship, piece);
    }
    if let Some(ship) = find_instance_mut(sink.state, &ship) {
        ship.buffs.attack += gained.attack;
        ship.buffs.health += gained.health;
    }
    crate::slumber::awaken_card(sink, &ship);
}

/// R3539001, R3539004: fuses `snapshot`'s base copy into `ship_id` as above (R469, R1852001). `fresh` when
/// the fusing effect has just made the ship (`FuseArgs::fresh`, R4353003, R5344000): an Immutable piece fused
/// before it then refuses no later piece of that effect. Nothing when the ship is gone or past
/// `FUSED_CARDS_CAP` (R874000). `made` as `fuse_piece`'s, the event's `fresh` (R7373000).
fn fuse_copy_into(
    sink: &mut EngineSink<'_>,
    ship_id: &str,
    snapshot: &CardInstance,
    fresh: bool,
    made: bool,
) {
    let owner = snapshot.controller;
    let Some(ship) = find_instance(sink.state, ship_id).cloned() else {
        return;
    };
    let copy = piece_copy(sink.state, snapshot);
    let radiant_ingredients = if copy.radiant {
        Some(vec![copy.id.clone()])
    } else {
        None
    };
    // R2521000: memory and event name the base definition.
    let base_def_id = copy.def_id.clone();
    let record = record_of(sink.state, &copy);
    let fused = fuse(
        sink,
        FuseArgs {
            ingredients: vec![ship.clone(), copy],
            target: Some(ship),
            radiant_ingredients,
            fresh: fresh.then_some(true),
            ..FuseArgs::default()
        },
    );
    if fused.is_none() {
        return;
    }
    let Some(live) = find_instance_mut(sink.state, ship_id) else {
        return;
    };
    let memory = live.starship.get_or_insert_with(StarshipMemory::default);
    memory.pieces.push(record);
    let pieces = memory.pieces.len() as u32;
    sink.events.push(GameEvent::StarshipFused {
        player: owner,
        instance_id: ship_id.to_string(),
        piece_id: snapshot.id.clone(),
        def_id: base_def_id,
        pieces,
        fresh: made.then_some(true),
    });
}

/// R1882008 (Stinkyscape #151): a fresh card of `def_id`, base face, fuses as a dead piece's copy.
pub fn fuse_fresh_piece(sink: &mut EngineSink<'_>, player: PlayerId, def_id: &str) {
    let fresh = new_instance(sink.state, def_id, player, Zone::Gone { player });
    fuse_piece(sink, &fresh, true);
}

/// R3539001, R3539004: a fresh card of `def_id`, the ship's controller's, Radiant when `radiant`, fuses into
/// `ship_id` if it is there. `ship_made` when the fusing effect has just made the ship (a summon's or a
/// launch's hull): all its pieces go in, though one made the hull Immutable (R5344000).
pub fn fuse_fresh_piece_into(
    sink: &mut EngineSink<'_>,
    ship_id: &str,
    def_id: &str,
    radiant: bool,
    ship_made: bool,
) {
    let record = StarshipPieceRecord {
        def_id: def_id.to_string(),
        radiant: radiant.then_some(true),
        stats: None,
    };
    fuse_record(sink, ship_id, &record, ship_made);
}

/// `fuse_fresh_piece_into` a ship just made, of a piece another Starship holds or held.
pub(crate) fn fuse_recorded_piece_into(
    sink: &mut EngineSink<'_>,
    ship_id: &str,
    piece: &StarshipPieceRecord,
) {
    fuse_record(sink, ship_id, piece, true);
}

fn fuse_record(sink: &mut EngineSink<'_>, ship_id: &str, piece: &StarshipPieceRecord, ship_made: bool) {
    let Some(ship) = find_instance(sink.state, ship_id) else {
        return;
    };
    let owner = ship.controller;
    let mut fresh = new_instance(sink.state, &piece.def_id, owner, Zone::Gone { player: owner });
    fresh.radiant = piece.radiant == Some(true);
    fresh.stats_override = piece.stats;
    fuse_copy_into(sink, ship_id, &fresh, ship_made, true);
}

/// `base_piece_def`'s mirror: a Fused token's first ingredient instead (R3539001: Terminus Starships pick by hull).
pub fn hull_def_of(state: &GameState, def_id: &str) -> String {
    let def_id = crate::catalog::identity_of(def_id);
    let kept = crate::catalog::find_def(Some(state), def_id)
        .and_then(|def| def.ingredients.as_ref())
        .and_then(|specs| specs.first());
    match kept {
        Some(kept) => hull_def_of(state, &kept.def_id),
        None => def_id.to_string(),
    }
}

/// R3539001: where a made Starship goes: the first open zone, backrow then unit row in `STARSHIP_LANE_ORDER`,
/// else the first empty Locked one (R688, R5380001); never a pile.
pub fn open_starship_zone(state: &GameState, player: PlayerId) -> Option<ZoneSlot> {
    let in_order = || {
        // Not BOTH_ROWS: the backrow is tried before the unit row (R3539001).
        [Row::Backrow, Row::Units].into_iter().flat_map(move |row| {
            STARSHIP_LANE_ORDER
                .into_iter()
                .map(move |lane| ZoneSlot { player, row, lane })
        })
    };
    in_order().find(|slot| is_open(state, *slot)).or_else(|| {
        // R3554000: the hole's lane is no entry zone.
        in_order().find(|slot| takes_move(state, *slot) && !crate::geometry::in_hole(state, *slot))
    })
}

/// R3539004 (S+ #157 Phantom Shipyard): at `player`'s turn start each yard-printing Dormant Starship fuses in
/// a random Piece (Radiant on Radiant) off the match rng; no yard, no draw (R129).
pub fn yard_at_turn_start(sink: &mut EngineSink<'_>, player: PlayerId) {
    let yards: Vec<(String, bool)> = crate::zones::units_on_field_of(sink.state, player)
        .into_iter()
        .filter(|card| card.controller == player)
        .filter(|card| {
            is_dormant_starship(card)
                && !crate::zones::is_buried(sink.state, card)
                && crate::scripts::flags_of(sink.state, card).starship_yard == Some(true)
        })
        .map(|card| (card.id.clone(), card.radiant))
        .collect();
    if yards.is_empty() {
        return;
    }
    let pool = crate::catalog::query(&crate::prelude::json_as(
        crate::subsystems::call_to_chaos_scape::starship_pieces_query(),
    ));
    for (id, radiant) in yards {
        let Some(piece) = sink.rng.pick(&pool) else {
            continue;
        };
        let def_id = piece.id.clone();
        fuse_fresh_piece_into(sink, &id, &def_id, radiant, false);
    }
}

// The launch (R1852003–R1852006)

/// R1852006: the least "launch costs (N)" `player` holds.
fn least_launch_mod(state: &GameState, player: PlayerId) -> Option<i32> {
    state.players[player]
        .mods
        .iter()
        .filter(|modifier| crate::mana::modifier_is_live(state, modifier))
        .filter_map(|modifier| match modifier.kind {
            ModifierKind::StarshipLaunchCost { cost } => Some(cost),
            _ => None,
        })
        .min()
}

/// R1852006: `player`'s launch cost: the least "launch costs (N)", else `standard_launch_cost`, at least 0.
pub fn launch_cost(state: &GameState, player: PlayerId) -> i32 {
    least_launch_mod(state, player)
        .unwrap_or_else(crate::catalog::standard_launch_cost)
        .max(0)
}

/// R3539000 (S+ #155 The Far Vagabond, S+ #80 No Turning Back): `card`'s hand launch cost: its maker's
/// `StarshipMemory.price` or a lower "launch costs (N)", none for `no_hand_launch`, else `launch_cost`.
pub fn hand_launch_cost(state: &GameState, card: &CardInstance) -> Option<i32> {
    let own = card.starship.as_ref().and_then(|memory| memory.price);
    match own {
        Some(price) => Some(
            least_launch_mod(state, card.controller)
                .map_or(price, |least| least.min(price))
                .max(0),
        ),
        None if crate::scripts::flags_of(state, card).no_hand_launch == Some(true) => None,
        None => Some(launch_cost(state, card.controller)),
    }
}

/// R1852003: the launch ability, priced now (R1852006, R3539000); `subsystems::activate` runs it
/// (`pay_launch`), so its list is empty. `None` with no hand launch (R3539000).
pub fn launch_decl(state: &GameState, card: &CardInstance) -> Option<ActivationDecl> {
    let cost = hand_launch_cost(state, card)?;
    Some(ActivationDecl {
        id: STARSHIP_LAUNCH_ABILITY.to_string(),
        label: format!("Launch ({cost})"),
        uses: ActivationUses::Count(STARSHIP_LAUNCH_USES),
        cost: Some(ActivationCost {
            mana: Some(cost),
            ..ActivationCost::default()
        }),
        targets: Vec::new(),
        modes: Vec::new(),
        can_activate: None,
        has: None,
        run: hook(|_ctx| Vec::new()),
    })
}

/// R1852003: the activation is the launch.
pub fn is_launch(card: &CardInstance, ability: &str) -> bool {
    ability == STARSHIP_LAUNCH_ABILITY && is_dormant_starship(card)
}

/// R1852003, R1852006: a paid launch spends every "launch costs (N)" `player` holds and awakens the Starship.
pub fn pay_launch(sink: &mut EngineSink<'_>, player: PlayerId, instance_id: &str) {
    let spent: Vec<String> = sink.state.players[player]
        .mods
        .iter()
        .filter(|modifier| matches!(modifier.kind, ModifierKind::StarshipLaunchCost { .. }))
        .map(|modifier| modifier.id.clone())
        .collect();
    for id in &spent {
        crate::modifiers::remove_modifier(sink, player, id);
    }
    crate::slumber::awaken_card(sink, instance_id);
}

/// R1852004: a Starship's possible names: those of the tags it and its pieces hold if any, else the untagged ones.
pub fn launch_names(tags: &[Tag]) -> Vec<&'static str> {
    let tagged: Vec<&'static str> = STARSHIP_NAMES
        .iter()
        .filter(|(_, tag)| tag.is_some_and(|tag| tags.contains(&tag)))
        .map(|(name, _)| *name)
        .collect();
    if !tagged.is_empty() {
        return tagged;
    }
    STARSHIP_NAMES
        .iter()
        .filter(|(_, tag)| tag.is_none())
        .map(|(name, _)| *name)
        .collect()
}

/// R1852003: an awakened hull launches: a random name (R1852004), fused Cries as a triggered Cry's (R467),
/// then "When launched" answers `starshipLaunched` (R113: work drains first). R3038001: no keyword; the
/// layers read its tag as Flying and Ranged (R3038000).
pub fn launch(sink: &mut EngineSink<'_>, instance_id: &str) {
    let Some(card) = find_instance(sink.state, instance_id).cloned() else {
        return;
    };
    if card.starship.is_none() || card.zone.z() != ZoneName::Field {
        return;
    }
    // R9157000: a fused piece's tags are not the hull's, so the name reads the pieces too.
    let mut tags = crate::query::tags_of(sink.state, &card);
    for piece in card.starship.iter().flat_map(|memory| &memory.pieces) {
        let def = crate::catalog::find_def(Some(&*sink.state), &piece.def_id);
        tags.extend(def.iter().flat_map(|def| def.tags.iter().copied()));
    }
    let names = launch_names(&tags);
    let name = sink
        .rng
        .pick(&names)
        .map(|name| (*name).to_string())
        .unwrap_or_default();
    let seq = sink.state.next_seq;
    sink.state.next_seq += 1;
    let Some(live) = find_instance_mut(sink.state, instance_id) else {
        return;
    };
    let memory = live.starship.get_or_insert_with(StarshipMemory::default);
    memory.name = Some(name.clone());
    memory.launched = Some(seq);
    let pieces: Vec<String> = memory.pieces.iter().map(|piece| piece.def_id.clone()).collect();
    let controller = live.controller;
    let event = GameEvent::StarshipLaunched {
        player: controller,
        instance_id: live.id.clone(),
        def_id: live.def_id.clone(),
        name,
        pieces,
    };
    sink.events.push(event);
    note_launch(sink.state, controller);
    if let Some(launched) = find_instance(sink.state, instance_id).cloned() {
        crate::cry_trigger::trigger_cry_of(sink, &launched, controller);
    }
}

/// R9652003: whether the game counts launches: once one is, or while a card in it reads the count.
fn counts_launches(state: &GameState) -> bool {
    state.players.p1.launches.is_some()
        || state.players.p2.launches.is_some()
        || crate::state::every_instance(state).any(|card| {
            let scripts = crate::scripts::scripts_ref(state, &card.def_id);
            [&scripts.base, &scripts.radiant]
                .into_iter()
                .any(|script| script.flags().counts_launches == Some(true))
        })
}

/// R9652003.
pub fn launch_count(state: &GameState, player: PlayerId) -> i32 {
    state.players[player].launches.unwrap_or(0)
}

fn note_launch(state: &mut GameState, player: PlayerId) {
    if counts_launches(state) {
        state.players[player].launches = Some(launch_count(state, player) + 1);
    }
}

/// R1852003: `event` is the launch of the trigger's card.
fn launches_self(ctx: &crate::script::EffectContext<'_>, event: &GameEvent) -> bool {
    matches!(
        event,
        GameEvent::StarshipLaunched { instance_id, .. }
            if ctx.self_.as_ref().is_some_and(|this| &this.id == instance_id)
    )
}

/// §6.2 "When launched" (R1852003): a piece's trigger, answering only its own Starship's `starshipLaunched`;
/// checked in `run` too, which a queued trigger reads at resolution (R2271000).
pub fn when_launched(
    id: impl Into<String>,
    run: impl Fn(&mut crate::script::EffectContext<'_>, &GameEvent) -> Vec<crate::script::Effect>
    + Send
    + Sync
    + 'static,
) -> TriggerDef {
    TriggerDef::new(id, &[GameEventType::StarshipLaunched], move |ctx, event| {
        if launches_self(ctx, event) {
            run(ctx, event)
        } else {
            Vec::new()
        }
    })
    .with_when(|ctx, event| launches_self(ctx, event))
}

// The Stack onto it (R1852007)

/// R1852007: a Stack card played onto a Dormant Starship `base` is exiled before it resolves (an exception to
/// R1839003).
pub fn exiles_stacked_play(base: &CardInstance) -> bool {
    is_dormant_starship(base)
}
